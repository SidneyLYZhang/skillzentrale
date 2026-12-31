import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm } from 'node:fs/promises';
import { join } from 'node:path';
import { createHostPlugin } from '../lib/host.js';
import { archiveEntries, response, tarGz } from './helpers.js';

const receipt = (text) => JSON.parse(text.slice(text.indexOf('\n') + 1));

test('authenticated Host transport creates gated localized Sessions without sending prompts', async () => {
  const cacheRoot = await mkdtemp(join(process.cwd(), '.test-tmp-host-'));
  const tools = new Map();
  const commands = new Map();
  const listeners = new Map();
  const agents = new Map();
  let route;
  let createdRequest;
  let created = 0;
  let lastOptions;
  let lastArgs;
  const caller = { id: 'caller', session: { id: 'caller' } };
  agents.set('caller', caller);
  const ctx = {
    tools: { register(tool) { tools.set(tool.name, tool); return () => tools.delete(tool.name); } },
    commands: {
      register(command) { commands.set(command.name, command); return () => commands.delete(command.name); },
      async execute(agent, line) {
        const definition = commands.get(line.slice(1));
        return { commandId: 'cmd-1', result: await definition.handler({ agent, signal: new AbortController().signal }) };
      },
    },
    skills: {
      async get(name, { scope }) {
        const provider = scope.providerFactory?.();
        return provider ? provider.get({ name }) : undefined;
      },
    },
    sessionController: {
      async create(request) {
        createdRequest = request;
        const id = `new-session-${++created}`;
        const agent = {
          id, session: { id },
          ctx: { skills: { registerProvider(factory) { this.agent.providerFactory = factory; return () => { delete this.agent.providerFactory; }; }, agent: null } },
        };
        agent.ctx.skills.agent = agent;
        agents.set(id, agent);
        return { sessionId: id, agentPreset: 'standard' };
      },
      async resolveAgent(id) { return agents.has(id) ? { agent: agents.get(id) } : { error: new Error('missing') }; },
    },
    workspaceRegistry: { resolveBySession(session) { assert.equal(session.id, 'caller'); return { id: 'workspace-1' }; } },
    workingDirectory: {
      get(session) {
        if (session?.id === 'caller') return 'K:/caller-project';
        throw new Error('workspace must win');
      },
    },
    agentPresets: { presetForSession() { return 'standard'; } },
    agents: { list() { return []; }, get(id) { return agents.get(id); }, currentInitiator() { return caller; } },
    webServer: { register(value) { route = value; return () => { route = undefined; }; } },
    on(name, handler) { listeners.set(name, handler); return () => listeners.delete(name); },
    effect() { return () => {}; }, get() { return undefined; },
  };
  const archive = tarGz(archiveEntries());
  const fetchImpl = async (url) => response(url.includes('/commits/') ? { sha: 'a'.repeat(40) } : archive);
  let calls = 0;
  const execute = async (_binary, args, options) => { calls++; lastOptions = options; lastArgs = args; return { args, changed: true }; };
  const plugin = createHostPlugin(ctx, {}, (tool) => tool, { cacheRoot, fetchImpl, execute });
  const request = (locale) => new Request('http://localhost/skillzentrale/create', {
    method: 'POST',
    headers: { 'content-type': 'application/json', origin: 'http://localhost', 'sec-fetch-site': 'same-origin', 'x-skillzentrale-action': 'create' },
    body: JSON.stringify({ sessionId: 'caller', locale }),
  });
  try {
    assert.deepEqual([...tools.keys()].sort(), ['skillzentrale_mutate', 'skillzentrale_query']);
    assert.equal(commands.size, 0, 'no permanently visible fixed-English Host command');
    assert.equal(route.path, '/skillzentrale/create');
    assert.equal(route.auth, 'required');
    const english = await route.resource(request('en'), { principal: { kind: 'owner' } });
    assert.equal(english.status, 200);
    const enBody = await english.json();
    assert.equal(enBody.ok, true);
    assert.match(enBody.result.text, /^Skill creation session new-session-1 is ready/);
    const enReceipt = receipt(enBody.result.text);
    assert.equal(enReceipt.promptSent, false);
    assert.equal(enReceipt.commit, 'a'.repeat(40));
    assert.deepEqual(createdRequest, { workspaceId: 'workspace-1', agentPreset: 'standard' });
    assert.equal(commands.size, 0, 'transport command registration is removed after execution');
    const firstAgent = agents.get('new-session-1');
    assert.deepEqual((await firstAgent.providerFactory().list()).map((skill) => skill.name), ['grill-with-docs']);
    assert.equal(plugin.runtime.names('new-session-1')[0], 'grill-with-docs');
    listeners.get('turn/end')({ agent: firstAgent, status: 'completed' });
    assert.deepEqual((await firstAgent.providerFactory().list()).map((skill) => skill.name), ['grill-with-docs']);
    await listeners.get('agent/pre-step')({ agent: firstAgent }, async () => ({
      kind: 'accept', messages: [{ source: { kind: 'skill-invocation', name: 'grill-with-docs', form: 'instructions' } }],
    }));
    listeners.get('turn/end')({ agent: firstAgent, status: 'completed' });
    assert.deepEqual((await firstAgent.providerFactory().list()).map((skill) => skill.name), ['grill-with-docs', 'implement']);
    const decision = await listeners.get('agent/pre-step')({ agent: firstAgent }, async () => ({
      kind: 'accept', messages: [{ source: { kind: 'skill-invocation', name: 'implement', form: 'instructions' } }],
    }));
    assert.equal(decision.kind, 'accept');
    assert.deepEqual((await firstAgent.providerFactory().list()).map((skill) => skill.name), ['grill-with-docs', 'implement', 'writing-for-agents']);

    const chinese = await route.resource(request('zh'), { principal: { kind: 'owner' } });
    const zhBody = await chinese.json();
    assert.equal(zhBody.ok, true);
    assert.match(zhBody.result.text, /^技能创建会话 new-session-2 已就绪/);
    assert.equal(receipt(zhBody.result.text).promptSent, false);

    const denied = await route.resource(request('en'), { principal: { kind: 'visitor' } });
    assert.equal(denied.status, 403);
    const missingAction = new Request('http://localhost/skillzentrale/create', {
      method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ sessionId: 'caller' }),
    });
    assert.equal((await route.resource(missingAction, { principal: { kind: 'owner' } })).status, 403);
    await assert.rejects(tools.get('skillzentrale_mutate').execute({ action: 'plan', operation: 'agent.redirect' }, {}), /unsupported action/);
    await assert.rejects(tools.get('skillzentrale_query').execute({ action: 'skill.add' }, {}), /unsupported query/);
    const signal = new AbortController().signal;
    await tools.get('skillzentrale_query').execute({ action: 'skill.list' }, { agent: caller, signal });
    assert.equal(lastOptions.cwd, 'K:/caller-project');
    await tools.get('skillzentrale_query').execute({ action: 'skill.list' }, { signal });
    assert.equal(lastOptions.cwd, 'K:/caller-project');
    await tools.get('skillzentrale_query').execute({ action: 'skill.list' }, { agent: caller, signal, host: { id: 'remote', cwd: 'K:/remote-project' } });
    assert.equal(lastOptions.cwd, 'K:/remote-project');
    await tools.get('skillzentrale_query').execute({ action: 'agent.scan', all: true, scope: 'project' }, { agent: caller, signal });
    assert.deepEqual(lastArgs, ['agent', 'scan', '--all', '--project', '--json']);
    await tools.get('skillzentrale_query').execute({ action: 'skill.available', source: 'repo', exclude: ['a*'] }, { agent: caller, signal });
    assert.deepEqual(lastArgs, ['skill', 'add', 'repo', '--list', '--exclude', 'a*', '--json']);
    await tools.get('skillzentrale_mutate').execute({ action: 'plan', operation: 'skill.clean', agent: 'dsh', scope: 'global' }, { agent: caller, signal });
    assert.deepEqual(lastArgs, ['skill', 'clean', '--agent', 'dsh', '--global', '--json', '--dry-run']);
    await tools.get('skillzentrale_mutate').execute({
      action: 'plan', operation: 'skill.add', source: 'repo', all: true, agents: ['dsh'], skipExisting: true, scope: 'project',
    }, { agent: caller, signal });
    assert.deepEqual(lastArgs, ['skill', 'add', 'repo', '--all', '--agent', 'dsh', '--skip-existing', '--project', '--json', '--dry-run']);
    await tools.get('skillzentrale_mutate').execute({
      action: 'plan', operation: 'skill.adopt', all: true, fromAgent: 'dsh', scope: 'global',
    }, { agent: caller, signal });
    assert.deepEqual(lastArgs, ['skill', 'adopt', '--all', '--from-agent', 'dsh', '--global', '--json', '--dry-run']);
  } finally { plugin.dispose(); await rm(cacheRoot, { recursive: true, force: true }); }
});
