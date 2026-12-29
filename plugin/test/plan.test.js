import test from 'node:test';
import assert from 'node:assert/strict';
import { applyMutation, buildArgs, hashPlan, planMutation } from '../lib/plan.js';

test('query and mutation argv are allow-listed', () => {
  assert.deepEqual(buildArgs('skill.list'), ['skill', 'list', '--json']);
  assert.deepEqual(buildArgs('skill.remove', { skill: 'demo', agent: 'dsh', scope: 'global' }), ['skill', 'remove', 'demo', '--agent', 'dsh', '--global', '--json']);
  assert.throws(() => buildArgs('agent.redirect', { agent: 'dsh', target: 'x' }), /unsupported action/);
  assert.throws(() => buildArgs('skill.add', { source: '--purge', skills: ['x'], agents: ['dsh'], scope: 'global' }), /non-option/);
  assert.throws(() => buildArgs('skill.add', { source: 'repo', skills: ['x'], agents: ['dsh'], scope: 'all' }), /scope/);
});

test('apply requires a matching plan hash and explicit confirmation', async () => {
  let calls = 0;
  const execute = async (_binary, args) => {
    calls++;
    return { args, dryRun: args.includes('--dry-run') };
  };
  const input = { skill: 'demo', agent: 'dsh', scope: 'global' };
  const planned = await planMutation('skill.remove', input, { binary: 'sz', execute });
  assert.equal(planned.planHash, hashPlan({ action: 'skill.remove', input, preview: planned.preview }));
  await assert.rejects(applyMutation('skill.remove', input, { binary: 'sz', execute, expectedPlanHash: planned.planHash, confirm: false }), /confirmation/);
  await assert.rejects(applyMutation('skill.remove', input, { binary: 'sz', execute, expectedPlanHash: 'a'.repeat(64), confirm: true }), /differs/);
  const applied = await applyMutation('skill.remove', input, { binary: 'sz', execute, expectedPlanHash: planned.planHash, confirm: true });
  assert.equal(calls, 4);
  assert.equal(applied.args.includes('--yes'), true);
  assert.equal(applied.args.includes('--purge'), false);
});
