import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { CreationRuntime } from '../lib/state.js';
import { skillNames, skillText } from './helpers.js';

test('creation stages require a real grill invocation, completed turn, then a real implement invocation', async () => {
  const root = await mkdtemp(join(tmpdir(), 'skillzentrale-state-'));
  const skills = Object.fromEntries(skillNames.map((name) => [name, {
    sha256: 'a'.repeat(64), description: `Test ${name} workflow. Trigger when ${name} is needed.`,
    invocation: { modelInvocable: !['grill-with-docs', 'implement'].includes(name), userInvocable: true },
  }]));
  for (const name of skillNames) {
    await mkdir(join(root, 'skills', name), { recursive: true });
    await writeFile(join(root, 'skills', name, 'SKILL.md'), skillText(name));
  }
  const runtime = new CreationRuntime();
  try {
    runtime.registerSession('s1', { directory: root, commit: 'a'.repeat(40), digest: 'b'.repeat(64), skills });
    assert.deepEqual(runtime.names('s1'), ['grill-with-docs']);
    assert.equal(runtime.onTurnEnd('s1', { status: 'cancelled' }), false);
    assert.equal(runtime.onTurnEnd('s1', { status: 'completed' }), false);
    assert.deepEqual(runtime.names('s1'), ['grill-with-docs']);
    assert.equal(runtime.onDecision('s1', [{ source: { kind: 'skill-invocation', name: 'grill-with-docs' } }]), false);
    assert.equal(runtime.onDecision('s1', [{ source: { kind: 'skill-invocation', name: 'grill-with-docs', form: 'instructions' } }]), true);
    assert.equal(runtime.onTurnEnd('s1', { status: 'completed' }), true);
    assert.deepEqual(runtime.names('s1'), ['grill-with-docs', 'implement']);
    assert.equal(runtime.onDecision('s1', [{ source: { kind: 'skill-invocation', name: 'implement' } }]), false);
    assert.equal(runtime.onDecision('s1', [{ source: { kind: 'skill-invocation', name: 'implement', form: 'instructions' } }]), true);
    assert.deepEqual(runtime.names('s1'), ['grill-with-docs', 'implement', 'writing-for-agents']);
    const grill = await runtime.definitions('s1', 'grill-with-docs');
    assert.equal(grill.invocation.modelInvocable, false);
    const writing = await runtime.definitions('s1', 'writing-for-agents');
    assert.equal(writing.invocation.modelInvocable, true);
    assert.equal((await runtime.definitions('s2', 'grill-with-docs')), null);
  } finally { await rm(root, { recursive: true, force: true }); }
});
