import { gzipSync } from 'node:zlib';

export function tarHeader(name, size, type = '0') {
  const header = Buffer.alloc(512);
  header.write(name, 0, 100, 'utf8');
  header.write('0000644\0', 100, 8, 'ascii');
  header.write('0000000\0', 108, 8, 'ascii');
  header.write('0000000\0', 116, 8, 'ascii');
  header.write(`${size.toString(8).padStart(11, '0')}\0`, 124, 12, 'ascii');
  header.write('00000000000\0', 136, 12, 'ascii');
  header.fill(32, 148, 156);
  header.write(type, 156, 1, 'ascii');
  header.write('ustar\0', 257, 6, 'ascii');
  header.write('00', 263, 2, 'ascii');
  let sum = 0;
  for (const byte of header) sum += byte;
  header.write(`${sum.toString(8).padStart(6, '0')}\0 `, 148, 8, 'ascii');
  return header;
}

export function tarGz(entries) {
  const chunks = [];
  for (const [name, content, type = '0'] of entries) {
    const body = Buffer.from(content);
    chunks.push(tarHeader(name, type === '5' ? 0 : body.length, type));
    if (type !== '5') {
      chunks.push(body);
      const padding = (512 - (body.length % 512)) % 512;
      if (padding) chunks.push(Buffer.alloc(padding));
    }
  }
  chunks.push(Buffer.alloc(1024));
  return gzipSync(Buffer.concat(chunks));
}

export const skillNames = [
  'grill-with-docs', 'grilling', 'domain-modeling', 'implement',
  'tdd', 'code-review', 'codebase-design', 'writing-for-agents',
];
export function skillText(name) {
  const lines = ['---', `name: ${name}`, `description: Test ${name} workflow. Trigger when ${name} is needed.`];
  if (['grill-with-docs', 'implement'].includes(name)) lines.push('disable-model-invocation: true');
  lines.push('---', '', 'Read the workflow.', '');
  return lines.join('\n');
}
export function archiveEntries(extra = [], main = 'owner-main') {
  const entries = [];
  for (const name of skillNames) {
    entries.push([`${main}/skills/engineering/${name}/SKILL.md`, skillText(name)]);
  }
  return [...entries, ...extra];
}
export function response(value, status = 200) {
  return { ok: status >= 200 && status < 300, status, async json() { return value; }, async arrayBuffer() { return value; } };
}
