import test from 'node:test';
import assert from 'node:assert/strict';
import { applyMutation, buildArgs, hashPlan, planMutation } from '../lib/plan.js';

test('query and mutation argv are allow-listed', () => {
  assert.deepEqual(buildArgs('skill.list'), ['skill', 'list', '--json']);
  assert.deepEqual(buildArgs('skill.list', { scope: 'project' }), ['skill', 'list', '--project', '--json']);
  assert.deepEqual(buildArgs('agent.scan', { all: true, scope: 'project' }), ['agent', 'scan', '--all', '--project', '--json']);
  assert.deepEqual(buildArgs('skill.remove', { skill: 'demo', agent: 'dsh', scope: 'global' }), ['skill', 'remove', 'demo', '--agent', 'dsh', '--global', '--json']);
  assert.deepEqual(buildArgs('skill.clean', { agent: 'dsh', scope: 'project' }), ['skill', 'clean', '--agent', 'dsh', '--project', '--json']);
  assert.deepEqual(buildArgs('skill.adopt', { all: true, fromAgent: 'dsh', scope: 'global' }), ['skill', 'adopt', '--all', '--from-agent', 'dsh', '--global', '--json']);
  assert.deepEqual(buildArgs('skill.adopt', { skill: 'demo', fromAgent: 'dsh', scope: 'global' }), ['skill', 'adopt', 'demo', '--from-agent', 'dsh', '--global', '--json']);
  assert.deepEqual(buildArgs('skill.available', { source: 'repo', subdir: 'skills', gitRef: 'main', exclude: ['a*', 'b'] }), [
    'skill', 'add', 'repo', '--list', '--subdir', 'skills', '--ref', 'main', '--exclude', 'a*', '--exclude', 'b', '--json',
  ]);
  assert.deepEqual(buildArgs('skill.add', {
    source: 'repo', all: true, agents: ['dsh'], skipExisting: true, exclude: ['a*'], subdir: 'skills', gitRef: 'main', scope: 'global',
  }), [
    'skill', 'add', 'repo', '--all', '--agent', 'dsh', '--skip-existing', '--exclude', 'a*', '--subdir', 'skills', '--ref', 'main', '--global', '--json',
  ]);
  assert.throws(() => buildArgs('agent.redirect', { agent: 'dsh', target: 'x' }), /unsupported action/);
  assert.throws(() => buildArgs('skill.add', { source: '--purge', skills: ['x'], agents: ['dsh'], scope: 'global' }), /non-option/);
  assert.throws(() => buildArgs('skill.add', { source: 'repo', skills: ['x'], agents: ['dsh'], scope: 'all' }), /scope/);
  assert.throws(() => buildArgs('skill.add', { source: 'repo', all: true, skills: ['x'], agents: ['dsh'], scope: 'global' }), /mutually exclusive/);
  assert.throws(() => buildArgs('skill.add', { source: 'repo', all: true, agents: [], scope: 'global' }), /1 to 64/);
  assert.throws(() => buildArgs('skill.add', { source: 'repo', skills: ['x'], agents: ['dsh'], skipExisting: 'yes', scope: 'global' }), /boolean/);
  assert.throws(() => buildArgs('skill.available', { source: 'repo', scope: 'global' }), /unsupported|scope/i);
  assert.throws(() => buildArgs('skill.adopt', { all: true, skill: 'demo', fromAgent: 'dsh', scope: 'global' }), /mutually exclusive/);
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
