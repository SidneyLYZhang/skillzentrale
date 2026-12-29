import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Script, createContext } from 'node:vm';

test('actual create commands and cached action localize live and send locale without auto prompt', async () => {
  let definition;
  const requests = [];
  const notices = [];
  const sandbox = {
    window: { __ModuleLoader__: { load(value) { definition = value; } } },
    fetch: async (url, init) => {
      requests.push({ url, ...init, body: JSON.parse(init.body) });
      return { ok: true, status: 200, json: async () => ({ ok: true, result: { text: `receipt-${requests.length}` } }) };
    },
  };
  new Script(readFileSync(new URL('../client.js', import.meta.url), 'utf8')).runInContext(createContext(sandbox));
  assert.equal(definition.id, 'local.skillzentrale.dsh');
  const plugin = definition.factory();
  assert.deepEqual([...plugin.inject], ['locale']);
  const contributions = new Map();
  const dictionaries = {};
  let active = 'en';
  const locale = {
    register(ns, dicts) { dictionaries[ns] = dicts; return () => {}; },
    bind(ns) { return (key) => dictionaries[ns]?.[active]?.[key] ?? dictionaries[ns]?.en?.[key] ?? key; },
    getLocale() { return { active }; },
  };
  const ctx = {
    locale,
    get(name) { return name === 'commandUi' ? { register(value) { contributions.set(value.name, value); return () => contributions.delete(value.name); } } : undefined; },
    effect(callback) { return callback(); },
  };
  plugin.apply(ctx);
  assert.deepEqual([...contributions.keys()].sort(), ['skillzentrale-create', 'skillzentrale-create-cached']);
  const create = contributions.get('skillzentrale-create');
  const cached = contributions.get('skillzentrale-create-cached');
  assert.equal(create.ui.kind, 'action');
  assert.equal(create.available(), false);
  assert.equal(create.available({ sessionId: 'caller' }), true);
  assert.equal(create.label(), 'Skillzentrale: create skill');
  assert.match(create.description(), /guided skill-creation Session/);
  active = 'zh';
  assert.equal(create.label(), 'Skillzentrale：创建技能');
  assert.match(create.description(), /引导式技能创建会话/);
  assert.equal(cached.label(), 'Skillzentrale：使用缓存创建技能');
  await create.ui.run({ sessionId: 'caller', input: { notify(...value) { notices.push(value); } } });
  await cached.ui.run({ sessionId: 'caller', input: { notify(...value) { notices.push(value); } } });
  assert.equal(requests.length, 2);
  assert.equal(requests[0].url, '/skillzentrale/create');
  assert.equal(requests[0].method, 'POST');
  assert.equal(requests[0].credentials, 'same-origin');
  assert.equal(requests[0].body.locale, 'zh');
  assert.equal(requests[0].body.allowCached, false);
  assert.equal(requests[1].body.allowCached, true);
  assert.equal(requests.every((item) => !('prompt' in item.body)), true);
  assert.deepEqual(notices, [['info', 'receipt-1'], ['info', 'receipt-2']]);
});
