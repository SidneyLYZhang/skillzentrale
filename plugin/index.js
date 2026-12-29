import { defineTool } from '@deepseek-ai/dsh-tools';
import { createHostPlugin } from './lib/host.js';

export const name = 'skillzentrale-dsh';
export const inject = ['tools', 'commands', 'skills', 'sessionController', 'agents'];

export function apply(ctx, config = {}) {
  const plugin = createHostPlugin(ctx, config, defineTool);
  ctx.effect(() => () => plugin.dispose(), 'skillzentrale.dsh: plugin resources');
  return plugin;
}
