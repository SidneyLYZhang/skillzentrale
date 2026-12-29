import { createHash } from 'node:crypto';

export const QUERY_ACTIONS = Object.freeze([
  'agent.scan', 'agent.list', 'agent.show', 'skill.list', 'skill.show', 'doctor',
]);
export const MUTATE_ACTIONS = Object.freeze([
  'skill.add', 'skill.adopt', 'skill.update', 'skill.remove',
]);
const ID = /^[a-z0-9][a-z0-9._-]{0,127}$/i;

function requireString(value, field, pattern = null) {
  if (typeof value !== 'string' || !value.trim() || value.startsWith('-') || value.includes('\0')) {
    throw Object.assign(new Error(`${field} must be a non-option string`), { code: 'INVALID_INPUT' });
  }
  if (pattern && !pattern.test(value)) {
    throw Object.assign(new Error(`${field} has an invalid format`), { code: 'INVALID_INPUT' });
  }
  return value.trim();
}

function requireScope(scope) {
  if (scope !== 'global' && scope !== 'project') {
    throw Object.assign(new Error('scope must be global or project'), { code: 'INVALID_INPUT' });
  }
  return scope === 'global' ? '--global' : '--project';
}

function requireArray(value, field) {
  if (!Array.isArray(value) || value.length === 0 || value.length > 64) {
    throw Object.assign(new Error(`${field} must contain 1 to 64 entries`), { code: 'INVALID_INPUT' });
  }
  return value.map((item) => requireString(item, field));
}

/** Build an allow-listed argv for the Rust CLI. No caller-controlled flag or shell text is accepted. */
export function buildArgs(action, input = {}) {
  if (QUERY_ACTIONS.includes(action)) {
    const args = [];
    if (action.startsWith('agent.')) args.push('agent', action.slice(6));
    else if (action === 'skill.list' || action === 'skill.show') args.push('skill', action.slice(6));
    else if (action === 'doctor') args.push('doctor');
    if (action.endsWith('.show')) {
      const value = requireString(action.startsWith('agent.') ? input.agent : input.skill, 'name', ID);
      args.push(value);
    }
    return [...args, '--json'];
  }
  if (!MUTATE_ACTIONS.includes(action)) {
    throw Object.assign(new Error('unsupported action'), { code: 'UNSUPPORTED_ACTION' });
  }
  const args = ['skill', action.slice(6)];
  if (action === 'skill.add') {
    args.push(requireString(input.source, 'source'));
    for (const skill of requireArray(input.skills, 'skills')) args.push('--skill', skill);
    for (const agent of requireArray(input.agents, 'agents')) args.push('--agent', requireString(agent, 'agent', ID));
  } else if (action === 'skill.adopt') {
    args.push(requireString(input.skill, 'skill', ID));
    args.push('--from-agent', requireString(input.fromAgent, 'fromAgent', ID));
  } else if (action === 'skill.update') {
    for (const skill of requireArray(input.skills, 'skills')) args.push(skill);
  } else {
    args.push(requireString(input.skill, 'skill', ID));
    args.push('--agent', requireString(input.agent, 'agent', ID));
  }
  args.push(requireScope(input.scope), '--json');
  return args;
}

export function buildQueryArgs(action, input = {}) {
  if (!QUERY_ACTIONS.includes(action)) {
    throw Object.assign(new Error('unsupported query action'), { code: 'UNSUPPORTED_ACTION' });
  }
  return buildArgs(action, input);
}

export async function runCli(binary, args, { execute, signal, timeoutMs = 120000, maxOutput = 4 * 1024 * 1024, cwd }) {
  if (typeof execute !== 'function') throw new Error('execute adapter is required');
  return execute(binary, args, { signal, timeoutMs, maxOutput, ...(typeof cwd === 'string' && cwd ? { cwd } : {}) });
}

export function hashPlan(value) {
  return createHash('sha256').update(JSON.stringify(value)).digest('hex');
}

/**
 * Plan first, then re-plan on apply so approval is bound to the exact CLI preview.
 */
export async function planMutation(action, input, { binary, execute, signal, timeoutMs, maxOutput, cwd }) {
  const args = buildArgs(action, input);
  const preview = await runCli(binary, [...args, '--dry-run'], { execute, signal, timeoutMs, maxOutput, cwd });
  const planHash = hashPlan({ action, input, preview });
  return { action, planHash, preview, requiresConfirmation: true };
}

export async function applyMutation(action, input, { expectedPlanHash, confirm, binary, execute, signal, timeoutMs, maxOutput, cwd }) {
  if (confirm !== true) throw Object.assign(new Error('explicit confirmation is required'), { code: 'CONFIRMATION_REQUIRED' });
  if (typeof expectedPlanHash !== 'string' || !/^[a-f0-9]{64}$/.test(expectedPlanHash)) {
    throw Object.assign(new Error('expectedPlanHash must be a plan hash'), { code: 'PLAN_HASH_REQUIRED' });
  }
  const planned = await planMutation(action, input, { binary, execute, signal, timeoutMs, maxOutput, cwd });
  if (planned.planHash !== expectedPlanHash) {
    throw Object.assign(new Error('the current plan differs from the approved plan'), { code: 'PLAN_CHANGED' });
  }
  const args = [...buildArgs(action, input), '--yes'];
  return runCli(binary, args, { execute, signal, timeoutMs, maxOutput, cwd });
}
