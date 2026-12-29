import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, writeFile, rename, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';

export const UPSTREAM_REPO = 'mattpocock/skills';
export const EXPECTED_SKILLS = Object.freeze([
  'grill-with-docs', 'grilling', 'domain-modeling',
  'implement', 'tdd', 'code-review', 'codebase-design', 'writing-for-agents',
]);
const SHA = /^[a-f0-9]{40}$/;
const MAX_ARCHIVE = 16 * 1024 * 1024;
const MAX_UNPACKED = 48 * 1024 * 1024;
const MAX_FILES = 500;

function fail(code, message) {
  return Object.assign(new Error(message), { code });
}
function digest(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}
function text(bytes, name) {
  try { return new TextDecoder('utf-8', { fatal: true }).decode(bytes); }
  catch { throw fail('INVALID_UTF8', `${name} is not valid UTF-8`); }
}

function parseNumber(field, name) {
  if (field[0] & 0x80) throw fail('UNSAFE_TAR', `${name}: base-256 numbers are rejected`);
  const value = field.toString('ascii').replace(/\0.*$/s, '').trim();
  if (!/^[0-7]+$/.test(value)) throw fail('UNSAFE_TAR', `${name}: invalid tar number`);
  return Number.parseInt(value, 8);
}

/** Parse a gzip tar without extracting links, devices or traversal names. */
export function parseArchive(compressed) {
  if (!Buffer.isBuffer(compressed) || compressed.length === 0 || compressed.length > MAX_ARCHIVE) {
    throw fail('ARCHIVE_SIZE', 'archive is empty or exceeds limit');
  }
  let tar;
  try { tar = gunzipSync(compressed, { maxOutputLength: MAX_UNPACKED + 1024 }); }
  catch { throw fail('INVALID_ARCHIVE', 'archive is not a bounded gzip stream'); }
  if (tar.length > MAX_UNPACKED) throw fail('ARCHIVE_SIZE', 'unpacked archive exceeds limit');
  const files = new Map();
  let offset = 0;
  let pendingName = null;
  let count = 0;
  while (offset + 512 <= tar.length) {
    const header = tar.subarray(offset, offset + 512);
    if (header.every((byte) => byte === 0)) break;
    const stored = parseNumber(header.subarray(148, 156), 'checksum');
    let sum = 0;
    for (let i = 0; i < 512; i++) sum += i >= 148 && i < 156 ? 32 : header[i];
    if (sum !== stored) throw fail('INVALID_TAR_CHECKSUM', 'tar header checksum mismatch');
    const type = String.fromCharCode(header[156] || 48);
    let name = header.subarray(0, 100).toString('utf8').replace(/\0.*$/s, '');
    const prefix = header.subarray(345, 500).toString('utf8').replace(/\0.*$/s, '');
    if (prefix) name = `${prefix}/${name}`;
    const size = parseNumber(header.subarray(124, 136), 'size');
    if (!Number.isSafeInteger(size) || size < 0 || size > MAX_UNPACKED) throw fail('ARCHIVE_SIZE', 'invalid tar entry size');
    const start = offset + 512;
    const end = start + size;
    if (end > tar.length) throw fail('TRUNCATED_ARCHIVE', 'tar entry exceeds archive');
    const body = tar.subarray(start, end);
    offset = start + Math.ceil(size / 512) * 512;
    if (type === 'x' || type === 'g' || type === 'L') {
      if (type === 'L') pendingName = body.toString('utf8').replace(/\0.*$/s, '');
      else {
        const pax = text(body, 'pax header');
        let position = 0;
        while (position < pax.length) {
          const space = pax.indexOf(' ', position);
          if (space < 0) throw fail('UNSAFE_TAR', 'malformed pax record');
          const length = Number.parseInt(pax.slice(position, space), 10);
          if (!Number.isSafeInteger(length) || length <= space - position || position + length > pax.length) {
            throw fail('UNSAFE_TAR', 'malformed pax record length');
          }
          const record = pax.slice(space + 1, position + length).replace(/\n$/, '');
          position += length;
          const equals = record.indexOf('=');
          if (equals <= 0) throw fail('UNSAFE_TAR', 'malformed pax key');
          const key = record.slice(0, equals);
          const value = record.slice(equals + 1);
          if (key === 'path') {
            if (type === 'g') throw fail('UNSAFE_TAR', 'global pax path override is rejected');
            pendingName = value;
          } else if (key === 'linkpath') throw fail('UNSAFE_TAR', 'pax link targets are rejected');
          // GitHub's global pax comment and standard timestamps carry no path semantics.
          else if (!['comment', 'mtime', 'atime', 'ctime'].includes(key)) throw fail('UNSAFE_TAR', `unsupported pax key ${key}`);
        }
      }
      continue;
    }
    if (pendingName !== null) { name = pendingName; pendingName = null; }
    if (!['0', '\0', '5'].includes(type)) throw fail('UNSAFE_TAR', `entry type ${type} is rejected`);
    const clean = name.replace(/^\.\/+/, '').replace(/\/$/, '');
    if (!clean || clean.startsWith('/') || /^[A-Za-z]:/.test(clean) || clean.includes('\\') ||
        clean.split('/').some((part) => !part || part === '.' || part === '..')) {
      throw fail('UNSAFE_PATH', `unsafe archive path: ${name}`);
    }
    if (type !== '5') {
      if (files.has(clean)) throw fail('DUPLICATE_ENTRY', `duplicate archive path: ${clean}`);
      if (++count > MAX_FILES) throw fail('ARCHIVE_TOO_MANY_FILES', 'archive contains too many files');
      files.set(clean, Buffer.from(body));
    }
  }
  return files;
}

export function parseSkillFrontmatter(raw, expectedName) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/.exec(raw);
  if (!match) throw fail('INVALID_SKILL', `${expectedName}: missing frontmatter`);
  const fields = {};
  for (const line of match[1].split(/\r?\n/)) {
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    const pair = /^([a-z0-9-]+):\s*(.*?)\s*$/i.exec(line);
    if (pair) fields[pair[1].toLowerCase()] = pair[2].replace(/^(['"])(.*)\1$/, '$2');
  }
  if (fields.name !== expectedName) throw fail('INVALID_SKILL', `${expectedName}: frontmatter name mismatch`);
  if (!fields.description) throw fail('INVALID_SKILL', `${expectedName}: missing description`);
  for (const key of ['disable-model-invocation', 'user-invocable']) {
    if (fields[key] !== undefined && !['true', 'false'].includes(fields[key])) {
      throw fail('INVALID_SKILL', `${expectedName}: ${key} must be boolean`);
    }
  }
  const invocation = {
    modelInvocable: fields['disable-model-invocation'] !== 'true',
    userInvocable: fields['user-invocable'] !== 'false',
  };
  if ((expectedName === 'grill-with-docs' || expectedName === 'implement') &&
      (invocation.modelInvocable || !invocation.userInvocable)) {
    throw fail('INVOCATION_POLICY', `${expectedName}: expected user-only invocation`);
  }
  return { name: expectedName, description: fields.description, invocation, content: raw.slice(match[0].length) };
}

function selectSkills(files) {
  const selected = Object.fromEntries(EXPECTED_SKILLS.map((name) => [name, new Map()]));
  const sources = {};
  for (const [path, content] of files) {
    const parts = path.split('/');
    const base = parts.indexOf('skills');
    if (base < 0) continue;
    const direct = EXPECTED_SKILLS.includes(parts[base + 1]);
    const skillIndex = direct ? base + 1 : EXPECTED_SKILLS.includes(parts[base + 2]) ? base + 2 : -1;
    if (skillIndex < 0) continue;
    const name = parts[skillIndex];
    const relative = parts.slice(skillIndex + 1).join('/');
    if (!relative) continue;
    const source = parts.slice(0, skillIndex + 1).join('/');
    if (sources[name] !== undefined && sources[name] !== source) {
      throw fail('DUPLICATE_SKILL', `multiple source directories for ${name}`);
    }
    sources[name] = source;
    selected[name].set(relative, content);
  }
  return selected;
}

export async function resolveAndDownload({ fetchImpl = fetch, signal, allowCached = false, cacheRoot } = {}) {
  let commit;
  try {
    const response = await fetchImpl(`https://api.github.com/repos/${UPSTREAM_REPO}/commits/main`, {
      headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'skillzentrale' }, signal,
    });
    if (!response.ok) throw fail('UPSTREAM_FETCH_FAILED', `GitHub API returned ${response.status}`);
    const info = await response.json();
    if (typeof info?.sha !== 'string' || !SHA.test(info.sha)) throw fail('INVALID_COMMIT', 'latest commit SHA is invalid');
    commit = info.sha;
    const archive = await fetchImpl(`https://codeload.github.com/${UPSTREAM_REPO}/tar.gz/${commit}`, { signal });
    if (!archive.ok) throw fail('UPSTREAM_FETCH_FAILED', `GitHub archive returned ${archive.status}`);
    const compressed = await readLimited(archive, MAX_ARCHIVE);
    const selected = selectSkills(parseArchive(compressed));
    const output = {};
    const hashes = {};
    for (const name of EXPECTED_SKILLS) {
      const map = selected[name];
      if (!map || map.size === 0) throw fail('MISSING_UPSTREAM_SKILL', `${name} is missing from archive`);
      if (!map.has('SKILL.md')) throw fail('MISSING_UPSTREAM_SKILL', `${name}/SKILL.md is missing`);
      const entries = [...map.entries()].sort(([a], [b]) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
      const files = {};
      const hash = createHash('sha256');
      for (const [relative, bytes] of entries) {
        if (relative === 'agents/openai.yaml') continue;
        text(bytes, `${name}/${relative}`);
        files[relative] = bytes;
        hash.update(relative, 'utf8'); hash.update('\0'); hash.update(bytes);
      }
      const skill = parseSkillFrontmatter(text(files['SKILL.md'], `${name}/SKILL.md`), name);
      if (!skill.content.trim()) throw fail('INVALID_SKILL', `${name}: empty instructions`);
      output[name] = files;
      hashes[name] = { sha256: hash.digest('hex'), invocation: skill.invocation, description: skill.description };
    }
    return await publish({ commit, skills: output, hashes, cacheRoot });
  } catch (error) {
    const networkFailure = error.name === 'TypeError' || ['UPSTREAM_FETCH_FAILED', 'ABORT_ERR'].includes(error.code) ||
      ['AbortError', 'TimeoutError'].includes(error.name);
    if (allowCached && cacheRoot && networkFailure) {
      const cached = await listCached(cacheRoot);
      for (const metadata of cached) {
        if (await verifyCached(metadata).catch(() => false)) {
          return { ...metadata, stale: true, reused: true, warning: `Latest lookup failed: ${error.message}` };
        }
      }
    }
    error.availableCache = cacheRoot ? await listCached(cacheRoot).catch(() => []) : [];
    throw error;
  }
}

async function publish({ commit, skills, hashes, cacheRoot }) {
  const digestAll = createHash('sha256').update(commit);
  for (const name of EXPECTED_SKILLS) digestAll.update(name).update(hashes[name].sha256);
  const digest = digestAll.digest('hex');
  const directoryName = `${commit}-${digest.slice(0, 16)}`;
  const directory = join(cacheRoot, directoryName);
  const metadata = { schemaVersion: 1, source: UPSTREAM_REPO, commit, digest, directory, skills: hashes };
  if (cacheRoot) await mkdir(cacheRoot, { recursive: true });
  let staging;
  try {
    staging = await mkdtemp(join(cacheRoot, '.staging-'));
    for (const name of EXPECTED_SKILLS) {
      for (const [relative, bytes] of Object.entries(skills[name])) {
        const target = join(staging, 'skills', name, ...relative.split('/'));
        await mkdir(join(target, '..'), { recursive: true });
        await writeFile(target, bytes, { flag: 'wx' });
      }
    }
    await writeFile(join(staging, 'metadata.json'), `${JSON.stringify(metadata, null, 2)}\n`, { flag: 'wx' });
    const existing = await readFile(join(directory, 'metadata.json'), 'utf8').catch(() => null);
    if (existing !== null) {
      const cached = JSON.parse(existing);
      if (cached.commit !== commit || cached.digest !== digest) throw fail('CACHE_CONFLICT', 'cache directory digest mismatch');
      if (!await verifyCached(cached)) throw fail('CACHE_CORRUPT', 'cached skill content failed digest verification');
      await rm(staging, { recursive: true, force: true });
      staging = undefined;
      return { ...cached, stale: false, reused: true };
    }
    try { await rename(staging, directory); }
    catch (error) {
      if (!['EEXIST', 'ENOTEMPTY', 'EPERM', 'EACCES'].includes(error.code)) throw error;
      const existing = JSON.parse(await readFile(join(directory, 'metadata.json'), 'utf8'));
      if (existing.commit !== commit || existing.digest !== digest) throw fail('CACHE_CONFLICT', 'cache directory digest mismatch');
      if (!await verifyCached(existing)) throw fail('CACHE_CORRUPT', 'cached skill content failed digest verification');
      await rm(staging, { recursive: true, force: true });
      staging = undefined;
      return { ...existing, stale: false, reused: true };
    }
    return { ...metadata, stale: false, reused: false };
  } finally {
    if (staging) await rm(staging, { recursive: true, force: true });
  }
}

async function readLimited(response, limit) {
  const declared = Number(response.headers?.get?.('content-length'));
  if (Number.isFinite(declared) && declared > limit) throw fail('UPSTREAM_FETCH_FAILED', 'archive exceeds size limit');
  if (!response.body?.getReader) {
    const bytes = Buffer.from(await response.arrayBuffer());
    if (bytes.length > limit) throw fail('ARCHIVE_SIZE', 'archive exceeds size limit');
    return bytes;
  }
  const reader = response.body.getReader();
  const chunks = [];
  let total = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > limit) {
        await reader.cancel();
        throw fail('ARCHIVE_SIZE', 'archive exceeds size limit');
      }
      chunks.push(Buffer.from(value));
    }
  } finally { reader.releaseLock?.(); }
  return Buffer.concat(chunks, total);
}

async function verifyCached(metadata) {
  if (metadata.schemaVersion !== 1 || metadata.source !== UPSTREAM_REPO || !SHA.test(metadata.commit)) return false;
  for (const name of EXPECTED_SKILLS) {
    const info = metadata.skills?.[name];
    if (!info || !/^[a-f0-9]{64}$/.test(info.sha256)) return false;
    const directory = join(metadata.directory, 'skills', name);
    const files = [];
    async function walk(current, relative) {
      for (const entry of await readdir(current, { withFileTypes: true })) {
        const childRelative = relative ? `${relative}/${entry.name}` : entry.name;
        const child = join(current, entry.name);
        if (entry.isSymbolicLink()) throw fail('CACHE_CORRUPT', 'cache contains a link');
        if (entry.isDirectory()) await walk(child, childRelative);
        else if (entry.isFile()) files.push([childRelative, await readFile(child)]);
        else throw fail('CACHE_CORRUPT', 'cache contains an unsupported entry');
      }
    }
    await walk(directory, '');
    files.sort(([a], [b]) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
    const hash = createHash('sha256');
    for (const [relative, bytes] of files) { hash.update(relative, 'utf8'); hash.update('\0'); hash.update(bytes); }
    if (hash.digest('hex') !== info.sha256) return false;
  }
  return true;
}

export async function listCached(cacheRoot) {
  const entries = await readdir(cacheRoot, { withFileTypes: true }).catch(() => []);
  const result = [];
  for (const entry of entries) {
    if (!entry.isDirectory()) continue;
    try { result.push(JSON.parse(await readFile(join(cacheRoot, entry.name, 'metadata.json'), 'utf8'))); }
    catch { /* incomplete or foreign directory */ }
  }
  return result.sort((a, b) => String(b.createdAt ?? '').localeCompare(String(a.createdAt ?? '')));
}
