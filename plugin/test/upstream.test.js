import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { archiveEntries, response, skillNames, skillText, tarGz } from './helpers.js';
import { parseArchive, resolveAndDownload } from '../lib/upstream.js';

const SHA = 'abcdef0123456789abcdef0123456789abcdef01';

test('pinned upstream downloads a strict tar archive into immutable content-addressed cache', async () => {
  const root = await mkdtemp(join(process.cwd(), '.test-tmp-upstream-'));
  const archive = tarGz(archiveEntries());
  const seen = [];
  const fetchImpl = async (url) => {
    seen.push(url);
    return url.includes('/commits/main') ? response({ sha: SHA }) : response(archive);
  };
  try {
    const first = await resolveAndDownload({ cacheRoot: root, fetchImpl });
    assert.equal(first.commit, SHA);
    assert.equal(first.stale, false);
    assert.equal(seen[1], `https://codeload.github.com/mattpocock/skills/tar.gz/${SHA}`);
    assert.deepEqual(Object.keys(first.skills), skillNames);
    assert.equal(first.skills['grill-with-docs'].invocation.modelInvocable, false);
    assert.deepEqual(JSON.parse(await readFile(join(first.directory, 'metadata.json'), 'utf8')), {
      schemaVersion: 1, source: 'mattpocock/skills', commit: SHA, digest: first.digest, directory: first.directory, skills: first.skills,
    });
    const second = await resolveAndDownload({ cacheRoot: root, fetchImpl });
    assert.equal(second.reused, true);
    assert.equal(second.directory, first.directory);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test('malicious archive paths are rejected even when a valid cache exists', async () => {
  const root = await mkdtemp(join(process.cwd(), '.test-tmp-upstream-'));
  let fail = false;
  const good = tarGz(archiveEntries());
  const bad = tarGz(archiveEntries([['owner-main/skills/engineering/../escape.md', 'bad']]));
  const fetchImpl = async (url) => url.includes('/commits/') ? response({ sha: SHA }) : response(fail ? bad : good);
  try {
    await resolveAndDownload({ cacheRoot: root, fetchImpl });
    fail = true;
    await assert.rejects(resolveAndDownload({ cacheRoot: root, fetchImpl }), /unsafe archive path/);
    assert.throws(() => parseArchive(tarGz([['x/SKILL.md', 'x', '2']])), /entry type 2/);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test('network failure never pretends cached commit is latest without explicit allowCached', async () => {
  const root = await mkdtemp(join(process.cwd(), '.test-tmp-upstream-'));
  const archive = tarGz(archiveEntries());
  let offline = false;
  const fetchImpl = async (url) => {
    if (offline) throw new TypeError('network down');
    return url.includes('/commits/') ? response({ sha: SHA }) : response(archive);
  };
  try {
    const fresh = await resolveAndDownload({ cacheRoot: root, fetchImpl });
    offline = true;
    const error = await resolveAndDownload({ cacheRoot: root, fetchImpl }).catch((e) => e);
    assert.match(error.message, /network down/);
    assert.equal(error.availableCache.length, 1);
    const stale = await resolveAndDownload({ cacheRoot: root, fetchImpl, allowCached: true });
    assert.equal(stale.stale, true);
    assert.equal(stale.reused, true);
    assert.equal(stale.commit, fresh.commit);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test('frontmatter invocation contract is validated', async () => {
  const archive = tarGz(archiveEntries().map(([path, content]) =>
    path.endsWith('implement/SKILL.md') ? [path, content.replace('disable-model-invocation: true\n', '')] : [path, content]));
  const fetchImpl = async (url) => response(url.includes('/commits/') ? { sha: SHA } : archive);
  const root = await mkdtemp(join(process.cwd(), '.test-tmp-upstream-'));
  try { await assert.rejects(resolveAndDownload({ cacheRoot: root, fetchImpl }), /user-only invocation/); }
  finally { await rm(root, { recursive: true, force: true }); }
});
