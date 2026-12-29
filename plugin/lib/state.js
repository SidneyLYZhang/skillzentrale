import { readFile } from 'node:fs/promises';
import { join } from 'node:path';

const MAIN = {
  'grill-with-docs': { modelInvocable: false, userInvocable: true },
  implement: { modelInvocable: false, userInvocable: true },
  'writing-for-agents': { modelInvocable: true, userInvocable: true },
};
const byStage = {
  grill: ['grill-with-docs'],
  implement: ['grill-with-docs', 'implement'],
  writing: ['grill-with-docs', 'implement', 'writing-for-agents'],
};

export function turnCompleted(event) {
  const status = event?.status ?? event?.outcome ?? event?.result?.status ?? event?.turn?.status;
  return status === 'completed' || status === 'success';
}

/** Per-session, fail-closed stage state. Only genuinely observed completion/gestures advance. */
export class CreationRuntime {
  constructor() {
    this.sessions = new Map();
    this.listeners = new Set();
  }

  registerSession(sessionId, metadata) {
    if (this.sessions.has(sessionId)) throw Object.assign(new Error('session already registered'), { code: 'DUPLICATE_SESSION' });
    this.sessions.set(sessionId, { stage: 'grill', metadata, grillInvoked: false });
    this.emit();
  }

  get(sessionId) { return this.sessions.get(sessionId); }

  emit() { for (const listener of this.listeners) listener(); }
  subscribe(listener) { this.listeners.add(listener); return () => this.listeners.delete(listener); }

  onTurnEnd(sessionId, event) {
    const state = this.sessions.get(sessionId);
    if (!state || state.stage !== 'grill' || !state.grillInvoked || !turnCompleted(event)) return false;
    state.stage = 'implement';
    this.emit();
    return true;
  }

  onDecision(sessionId, messages = []) {
    const state = this.sessions.get(sessionId);
    if (!state || !['grill', 'implement'].includes(state.stage)) return false;
    const invoked = (name) => messages.some((message) =>
      message?.source?.kind === 'skill-invocation' &&
      message.source.name === name &&
      message.source.form === 'instructions');
    if (state.stage === 'grill') {
      if (!invoked('grill-with-docs')) return false;
      if (state.grillInvoked) return false;
      state.grillInvoked = true;
      return true;
    }
    if (!invoked('implement')) return false;
    state.stage = 'writing';
    this.emit();
    return true;
  }

  names(sessionId) {
    const state = this.sessions.get(sessionId);
    return state ? [...byStage[state.stage]] : [];
  }

  async definitions(sessionId, name) {
    const state = this.sessions.get(sessionId);
    if (!state || !this.names(sessionId).includes(name)) return null;
    const info = state.metadata.skills[name];
    if (!info) return null;
    const file = join(state.metadata.directory, 'skills', name, 'SKILL.md');
    const raw = await readFile(file, 'utf8');
    const match = /^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/.exec(raw);
    if (!match) throw Object.assign(new Error(`${name}: invalid cached skill`), { code: 'INVALID_CACHE' });
    return {
      name,
      description: info.description,
      content: raw.slice(match[0].length),
      invocation: MAIN[name] ?? info.invocation,
      provider: 'skillzentrale-creation',
      source: 'runtime',
      resourceBase: { kind: 'directory', path: join(state.metadata.directory, 'skills', name) },
      path: file,
    };
  }

  async candidates(sessionId) {
    const state = this.sessions.get(sessionId);
    if (!state) return [];
    const output = [];
    for (const name of this.names(sessionId)) {
      const info = state.metadata.skills[name];
      if (!info) continue;
      output.push({
        name,
        description: info.description,
        invocation: MAIN[name] ?? info.invocation,
        provider: 'skillzentrale-creation',
        source: 'runtime',
        rank: 260,
        locator: join(state.metadata.directory, 'skills', name, 'SKILL.md'),
        resourceBase: { kind: 'directory', path: join(state.metadata.directory, 'skills', name) },
      });
    }
    return output;
  }

  remove(sessionId) { return this.sessions.delete(sessionId); }
  clear() { this.sessions.clear(); this.emit(); }
}

export function providerFor(runtime, sessionId) {
  return {
    name: 'skillzentrale-creation',
    list: () => runtime.candidates(sessionId),
    get: async (candidate) => {
      const skill = await runtime.definitions(sessionId, candidate.name);
      if (!skill) throw Object.assign(new Error('skill is not available in this stage'), { code: 'SKILL_NOT_AVAILABLE' });
      return skill;
    },
  };
}
