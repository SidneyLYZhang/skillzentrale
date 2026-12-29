import { spawn } from 'node:child_process';

/** Spawn directly, never through a shell. Reject oversized output and timeouts. */
export function spawnCli(binary, args, { signal, timeoutMs = 120000, maxOutput = 4 * 1024 * 1024, cwd } = {}) {
  return new Promise((resolve, reject) => {
    if (typeof binary !== 'string' || !binary || binary.includes('\0')) {
      reject(Object.assign(new Error('binaryPath must be a nonempty path'), { code: 'INVALID_BINARY' }));
      return;
    }
    let settled = false;
    let out = Buffer.alloc(0);
    let err = Buffer.alloc(0);
    const child = spawn(binary, args, { shell: false, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], ...(typeof cwd === 'string' && cwd ? { cwd } : {}) });
    const timer = setTimeout(() => finish(Object.assign(new Error('CLI command timed out'), { code: 'CLI_TIMEOUT' })), timeoutMs);
    const abort = () => finish(Object.assign(new Error('CLI command cancelled'), { code: 'CLI_CANCELLED' }));
    if (signal?.aborted) abort();
    else signal?.addEventListener('abort', abort, { once: true });
    function finish(error, value) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener('abort', abort);
      if (error) child.kill();
      if (error) reject(error);
      else resolve(value);
    }
    child.on('error', (error) => finish(Object.assign(error, { code: 'CLI_SPAWN_FAILED' })));
    child.stderr.on('data', (chunk) => {
      if (out.length + err.length + chunk.length > maxOutput) finish(Object.assign(new Error('CLI output exceeded limit'), { code: 'CLI_OUTPUT_LIMIT' }));
      else err = Buffer.concat([err, chunk]);
    });
    child.stdout.on('data', (chunk) => {
      if (out.length + chunk.length > maxOutput) finish(Object.assign(new Error('CLI output exceeded limit'), { code: 'CLI_OUTPUT_LIMIT' }));
      else out = Buffer.concat([out, chunk]);
    });
    child.on('close', (code) => {
      if (settled) return;
      const text = out.toString('utf8').trim();
      let json;
      try { json = text ? JSON.parse(text) : null; } catch {
        finish(Object.assign(new Error(`CLI did not return JSON${err.length ? `: ${err.toString('utf8').trim()}` : ''}`), { code: 'CLI_INVALID_JSON' }));
        return;
      }
      if (code !== 0) {
        const error = Object.assign(new Error(json?.error?.message || json?.message || `CLI exited with code ${code}`), { code: json?.error?.code || json?.code || 'CLI_FAILED', exitCode: code, diagnostics: json });
        finish(error);
        return;
      }
      finish(null, json);
    });
  });
}
