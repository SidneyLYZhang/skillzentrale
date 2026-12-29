import { buildArgs } from './plan.js';
import { QUERY_ACTIONS } from './plan.js';

const READ_ACTIONS = new Set(QUERY_ACTIONS);

export function buildQueryArgs(action, input = {}) {
  if (!READ_ACTIONS.has(action)) {
    throw Object.assign(new Error('unsupported query action'), { code: 'UNSUPPORTED_ACTION' });
  }
  return buildArgs(action, input);
}
