import { homedir } from 'node:os';
import { join } from 'node:path';
import { spawnCli } from './cli.js';
import { applyMutation, buildQueryArgs, planMutation, QUERY_ACTIONS } from './plan.js';
import { prepareCreationSkills } from './upstream-runtime.js';
import { CreationRuntime, providerFor } from './state.js';

const CREATION_SKILL = 'skillzentrale-create';
const CREATION_ROUTE = '/skillzentrale/create';
const CREATION_TRANSPORT = 'skillzentrale-create-run';
const text = (value) => [{ type: 'text', text: JSON.stringify(value) }];
const MESSAGES = {
  en: {
    success: (r) => `Skill creation session ${r.sessionId} is ready with upstream commit ${r.commit}. Open it in Sessions and personally send /grill-with-docs.`,
    upstreamFailed: (r) => `Could not refresh the latest upstream skills (${r.code}). Retry, or explicitly use the cached-skill command if a cached commit is listed.`,
    noSession: () => 'A calling Agent Session is required.',
    noWorking: () => 'The current Workspace or working directory could not be resolved.',
    createFailed: () => 'The new Session could not be created.',
    noId: () => 'Session creation did not return a sessionId.',
    stageFailed: (r) => `The Session was created, but staged skills could not be opened (${r.code}). No prompt was sent.`,
  },
  zh: {
    success: (r) => `技能创建会话 ${r.sessionId} 已就绪，上游提交为 ${r.commit}。请从会话列表打开它，并亲自发送 /grill-with-docs。`,
    upstreamFailed: (r) => `无法刷新上游最新技能（${r.code}）。请重试；如果列出了缓存提交，可明确使用缓存技能命令。`,
    noSession: () => '需要调用方 Agent 会话。',
    noWorking: () => '无法确定当前工作区或工作目录。',
    createFailed: () => '无法创建新会话。',
    noId: () => '会话创建未返回 sessionId。',
    stageFailed: (r) => `会话已创建，但无法开放分阶段技能（${r.code}）。未发送任何提示词。`,
  },
};

function localizedResult(locale, kind, key, receipt) {
  const lang = locale === 'zh' ? 'zh' : 'en';
  return { kind, text: `${MESSAGES[lang][key](receipt)}\n${JSON.stringify(receipt)}` };
}

function service(ctx, key) {
  return ctx[key] ?? ctx.get?.(key);
}

export function createHostPlugin(ctx, config = {}, defineTool = (tool) => tool, options = {}) {
  const binary = config.binaryPath || options.binaryPath || process.env.SKILLZENTRALE_BIN || 'skillzentrale';
  const cacheRoot = config.cacheRoot || options.cacheRoot || join(homedir(), '.skillzentrale', 'creation-skills');
  const execute = options.execute || spawnCli;
  const fetchImpl = options.fetchImpl || fetch;
  const timeoutMs = config.timeoutMs || 120000;
  const runtime = new CreationRuntime();
  const attached = new Map();
  const owned = [];
  const disposer = (value) => { if (typeof value === 'function') owned.push(value); return value; };
  const callerAgent = (exec) => exec.agent ?? service(ctx, 'agents')?.currentInitiator?.();
  const callerCwd = (agent, exec) => {
    if (typeof exec.host?.cwd === 'string' && exec.host.cwd) return exec.host.cwd;
    if (!agent?.session) return undefined;
    try { return service(ctx, 'workingDirectory')?.get?.(agent.session); } catch { return undefined; }
  };

  const parameters = {
    action: { type: 'string', required: true, description: 'Allow-listed operation name.' },
    operation: { type: 'string', description: 'For mutate: allowed skill.add, skill.adopt, skill.update, skill.remove, or skill.clean.' },
    scope: { type: 'string', description: 'Required for mutations: global or project.' },
    source: { type: 'string', description: 'Local path or Git URL for skill.add.' },
    skills: { type: 'array', description: 'One or more skill names for add/update. For skill.add, omit when all is true.' },
    skill: { type: 'string', description: 'Skill name for show/remove, or single-skill adopt when all is false.' },
    agents: { type: 'array', description: 'One or more Agent IDs for skill.add.' },
    agent: { type: 'string', description: 'Agent ID for agent.show, skill.remove, or skill.clean.' },
    all: { type: 'boolean', description: 'For agent.scan, include non-installed discovery states. For skill.add, install every discovered skill in the source. For skill.adopt, adopt every skill in the selected Agent root.' },
    skipExisting: { type: 'boolean', description: 'For skill.add, skip a skill when its name exists in the Canonical Store or any target Agent root.' },
    exclude: { type: 'array', description: 'Skill names or * and ? patterns to exclude for skill.available or skill.add.' },
    subdir: { type: 'string', description: 'Optional source subdirectory containing skills.' },
    gitRef: { type: 'string', description: 'Optional Git branch or tag to fetch for skill.available or skill.add.' },
    fromAgent: { type: 'string', description: 'Source Agent ID for skill.adopt.' },
    expectedPlanHash: { type: 'string', description: 'Hash returned by a previous plan operation.' },
    confirm: { type: 'boolean', description: 'Must be true when applying an approved plan.' },
  };

  disposer(ctx.tools.register(defineTool({
    name: 'skillzentrale_query',
    host: 'independent',
    description: 'Read local Agent and skill inventory, list available source skills, or diagnose links. Actions: agent.scan, agent.list, agent.show, skill.list, skill.show, skill.available, doctor. This tool never changes files.',
    parameters,
    output: { schema: { type: 'json' }, render: (_args, value) => text(value) },
    async execute(args, exec) {
      if (!QUERY_ACTIONS.includes(args?.action)) throw Object.assign(new Error('unsupported query action'), { code: 'UNSUPPORTED_ACTION' });
      return execute(binary, buildQueryArgs(args.action, args), { signal: exec.signal, timeoutMs, cwd: callerCwd(callerAgent(exec), exec) });
    },
  })));

  disposer(ctx.tools.register(defineTool({
    name: 'skillzentrale_mutate',
    host: 'independent',
    description: 'Plan or apply local skill changes. Allowed operations are skill.add, skill.adopt, skill.update, skill.remove and skill.clean. Plan first, show the preview to the user, then call apply with that exact plan hash and confirm=true only after explicit user approval.',
    parameters,
    output: { schema: { type: 'json' }, render: (_args, value) => text(value) },
    async execute(args, exec) {
      const { action, operation, expectedPlanHash, confirm, ...input } = args ?? {};
      const cwd = callerCwd(callerAgent(exec), exec);
      if (action === 'plan') return planMutation(operation, input, { binary, execute, signal: exec.signal, timeoutMs, cwd });
      if (action === 'apply') return applyMutation(operation, input, {
        expectedPlanHash, confirm,
        binary, execute, signal: exec.signal, timeoutMs, cwd,
      });
      throw Object.assign(new Error('action must be plan or apply'), { code: 'UNSUPPORTED_ACTION' });
    },
  })));

  let refreshing = null;
  async function refresh(allowCached, signal) {
    if (refreshing) return refreshing;
    refreshing = prepareCreationSkills({ cacheRoot, fetchImpl, signal, allowCached }).finally(() => { refreshing = null; });
    return refreshing;
  }

  function attachAgent(agent) {
    const id = agent?.id ?? agent?.session?.id;
    if (!id || !runtime.get(id) || attached.has(id)) return;
    const skills = agent.ctx?.skills;
    if (!skills?.registerProvider) return;
    const dispose = skills.registerProvider(() => providerFor(runtime, id));
    attached.set(id, dispose);
  }

  disposer(ctx.on?.('agent/created', (agent) => { attachAgent(agent); }) ?? (() => {}));
  disposer(ctx.on?.('agent/pre-step', async (payload, next) => {
    const decision = await next();
    if (decision?.kind !== 'reject') {
      const id = payload?.agent?.id ?? payload?.agent?.session?.id;
      if (id) runtime.onDecision(id, decision?.messages ?? []);
    }
    return decision;
  }) ?? (() => {}));
  disposer(ctx.on?.('turn/end', (payload) => {
    const id = payload?.agent?.id ?? payload?.agent?.session?.id ?? payload?.sessionId ?? payload?.session?.id;
    if (id) runtime.onTurnEnd(id, payload);
  }) ?? (() => {}));
  disposer(ctx.on?.('agent/disposed', (agent) => {
    const id = agent?.id ?? agent?.session?.id;
    if (!id) return;
    attached.get(id)?.();
    attached.delete(id);
    runtime.remove(id);
  }) ?? (() => {}));
  for (const agent of service(ctx, 'agents')?.list?.() ?? []) attachAgent(agent);

  async function runCreate(locale, allowCached, caller, signal) {
    let metadata;
    try {
      metadata = await refresh(allowCached, signal);
    } catch (error) {
      const receipt = { code: error.code || 'UPSTREAM_FAILED', message: error.message, cached: error.availableCache ?? [], nextStep: 'Retry, or explicitly choose the cached-skill command to reuse a reported cached commit.' };
      return localizedResult(locale, 'error', 'upstreamFailed', receipt);
    }
    if (!caller?.session) return localizedResult(locale, 'error', 'noSession', { code: 'NO_CALLER_SESSION' });
    const registry = service(ctx, 'workspaceRegistry');
    const working = service(ctx, 'workingDirectory');
    const workspace = registry?.resolveBySession?.(caller.session);
    const cwd = workspace ? undefined : working?.get?.(caller.session);
    if (!workspace && !cwd) return localizedResult(locale, 'error', 'noWorking', { code: 'NO_WORKING_DIRECTORY' });
    const presets = service(ctx, 'agentPresets');
    const preset = presets?.presetForSession?.(caller.session);
    const request = workspace ? { workspaceId: workspace.id } : { cwd };
    if (preset) request.agentPreset = preset;
    let created;
    try { created = await ctx.sessionController.create(request); }
    catch (error) { return localizedResult(locale, 'error', 'createFailed', { code: 'SESSION_CREATE_FAILED', message: error.message }); }
    const sessionId = created?.sessionId;
    if (!sessionId) return localizedResult(locale, 'error', 'noId', { code: 'SESSION_CREATE_NO_ID' });
    try {
      signal?.throwIfAborted();
      runtime.registerSession(sessionId, metadata);
      const agent = service(ctx, 'agents')?.get?.(sessionId);
      if (agent) attachAgent(agent);
      if (!agent || !attached.has(sessionId)) throw Object.assign(new Error('Unable to attach staged skill provider to the new Agent.'), { code: 'PROVIDER_ATTACH_FAILED' });
      const winner = await service(ctx, 'skills')?.get?.('grill-with-docs', { scope: agent });
      if (winner?.provider !== 'skillzentrale-creation') {
        throw Object.assign(new Error('grill-with-docs is shadowed or unavailable in the new Agent; no stage was opened.'), { code: 'SKILL_WINNER_CONFLICT' });
      }
    } catch (error) {
      attached.get(sessionId)?.();
      attached.delete(sessionId);
      runtime.remove(sessionId);
      return localizedResult(locale, 'error', 'stageFailed', { code: error.code || 'SKILL_STAGE_FAILED', message: error.message, sessionId, commit: metadata.commit, partial: true });
    }
    const receipt = {
      sessionId, agentPreset: created.agentPreset ?? preset ?? null,
      commit: metadata.commit, digest: metadata.digest,
      skills: Object.fromEntries(Object.entries(metadata.skills).map(([name, info]) => [name, info.sha256])),
      stale: metadata.stale, warning: metadata.warning,
      promptSent: false, nextStep: 'Open this Session in Sessions and personally send /grill-with-docs followed by your requirements.',
    };
    return localizedResult(locale, 'success', 'success', receipt);
  }

  let invocationQueue = Promise.resolve();
  function serialize(operation) {
    const current = invocationQueue.then(operation, operation);
    invocationQueue = current.then(() => {}, () => {});
    return current;
  }

  async function handleCreateRequest(request, peer) {
    const json = (value, status = 200) => new Response(JSON.stringify(value), {
      status, headers: { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' },
    });
    if (request.method !== 'POST') return json({ ok: false, code: 'METHOD_NOT_ALLOWED' }, 405);
    if (!/^application\/json(?:\s*;|$)/i.test(request.headers.get('content-type') ?? '')) return json({ ok: false, code: 'INVALID_CONTENT_TYPE' }, 415);
    if (request.headers.get('x-skillzentrale-action') !== 'create') return json({ ok: false, code: 'ACTION_HEADER_REQUIRED' }, 403);
    const requestUrl = new URL(request.url);
    const origin = request.headers.get('origin');
    if ((origin && origin !== requestUrl.origin) || !['same-origin', 'none'].includes(request.headers.get('sec-fetch-site') ?? 'same-origin')) {
      return json({ ok: false, code: 'CROSS_ORIGIN_FORBIDDEN' }, 403);
    }
    if (!peer || peer.principal?.kind !== 'owner') return json({ ok: false, code: 'OWNER_AUTH_REQUIRED' }, 403);
    const declared = Number(request.headers.get('content-length'));
    if (Number.isFinite(declared) && declared > 4096) return json({ ok: false, code: 'BODY_TOO_LARGE' }, 413);
    const chunks = [];
    let received = 0;
    if (request.body) {
      for await (const chunk of request.body) {
        const bytes = typeof chunk === 'string' ? Buffer.byteLength(chunk, 'utf8') : chunk.byteLength;
        received += bytes;
        if (received > 4096) return json({ ok: false, code: 'BODY_TOO_LARGE' }, 413);
        chunks.push(Buffer.from(chunk));
      }
    }
    const raw = Buffer.concat(chunks).toString('utf8');
    let body;
    try { body = JSON.parse(raw); } catch { return json({ ok: false, code: 'INVALID_JSON' }, 400); }
    const sessionId = body?.sessionId;
    if (typeof sessionId !== 'string' || !/^[A-Za-z0-9._:-]{1,200}$/.test(sessionId)) return json({ ok: false, code: 'INVALID_SESSION_ID' }, 400);
    const locale = body?.locale === 'zh' ? 'zh' : 'en';
    const allowCached = body?.allowCached === true;
    let resolved;
    try { resolved = await ctx.sessionController.resolveAgent?.(sessionId); }
    catch (error) { return json({ ok: false, code: 'SESSION_RESOLVE_FAILED', message: error.message }, 409); }
    if (!resolved || resolved.error || !resolved.agent?.session) return json({ ok: false, code: 'SESSION_UNAVAILABLE' }, 409);
    const agent = resolved.agent;
    return serialize(async () => {
      let dispose;
      try {
        dispose = ctx.commands.register({
          name: CREATION_TRANSPORT,
          description: 'Internal Skillzentrale create transport.',
          handler: async ({ signal } = {}) => runCreate(locale, allowCached, agent, signal),
        });
        const execution = await ctx.commands.execute(agent, `/${CREATION_TRANSPORT}`, [], request.signal);
        if (!execution) return json({ ok: false, code: 'COMMAND_NOT_ADMITTED' }, 500);
        return json({ ok: execution.result.kind === 'success', commandId: execution.commandId, result: execution.result });
      } catch (error) {
        return json({ ok: false, code: 'CREATE_INVOCATION_FAILED', message: error.message }, 500);
      } finally { dispose?.(); }
    });
  }

  function registerCreationRoute(owner) {
    const webServer = service(owner, 'webServer');
    if (!webServer?.register) return;
    const dispose = webServer.register({
      kind: 'exact', path: CREATION_ROUTE, auth: 'required',
      resource: (request, peer) => handleCreateRequest(request, peer),
    });
    owned.push(dispose);
  }
  if (typeof ctx.inject === 'function') {
    ctx.inject(['webServer'], (child) => {
      const webServer = service(child, 'webServer');
      if (!webServer?.register) return;
      child.effect(() => webServer.register({
        kind: 'exact', path: CREATION_ROUTE, auth: 'required',
        resource: (request, peer) => handleCreateRequest(request, peer),
      }), 'skillzentrale.dsh: create route');
    });
  } else registerCreationRoute(ctx);

  return {
    binary, cacheRoot, runtime, attached,
    refresh,
    handleCreateRequest,
    dispose() { for (const dispose of owned.splice(0)) { try { dispose(); } catch { /* cleanup continues */ } } attached.clear(); runtime.clear(); },
  };
}
