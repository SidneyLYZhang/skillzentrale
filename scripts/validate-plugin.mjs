#!/usr/bin/env node
// Static checks for the local DSH bundle. Run from the repository root.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { extname, join, relative, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';

const root = resolve(process.argv[2] ?? 'plugin');
const failures = [];
const check = (condition, message) => { if (!condition) failures.push(message); };
const inside = (base, target) => {
  const rel = relative(resolve(base), resolve(target));
  return rel === '' || (!rel.startsWith('..') && !rel.includes(`..${sep}`));
};
const manifestPath = join(root, 'package.json');
if (!existsSync(manifestPath)) {
  console.error(`Plugin validation failed: missing ${manifestPath}`);
  process.exit(1);
}
let manifest;
try { manifest = JSON.parse(readFileSync(manifestPath, 'utf8')); }
catch (error) { console.error(`Plugin validation failed: invalid package.json: ${error.message}`); process.exit(1); }
check(typeof manifest.name === 'string' && manifest.name.length > 0, 'package name is required');
check(
  typeof manifest.name === 'string' && manifest.name.length > 0
    && !manifest.name.startsWith('@deepseek') && !manifest.name.startsWith('@deepseek-ai'),
  'use a local/third-party package name, not an official DSH identifier',
);
check(/^\d+\.\d+\.\d+/.test(manifest.version ?? ''), 'version must be semver');
check(Boolean(manifest.dsh?.bundle?.patch), 'dsh.bundle.patch is required');
check(typeof manifest.engines?.dsh === 'string' && manifest.engines.dsh.length > 0, 'engines.dsh is required');
check(manifest.exports?.['./locale/*.json'] && manifest.exports?.['./icon'], 'exports must expose ./locale/*.json and ./icon');
if (manifest.exports && !manifest.exports['./package.json']) check(false, 'exports should expose ./package.json');
const patch = typeof manifest.dsh?.bundle?.patch === 'string' ? resolve(root, manifest.dsh.bundle.patch) : '';
check(Boolean(patch) && existsSync(patch), 'bundle patch file is missing');
if (patch && existsSync(patch)) {
  const text = readFileSync(patch, 'utf8');
  check(!text.includes('\t'), 'bundle patch contains a tab');
  if (typeof manifest.name === 'string') check(text.includes(manifest.name), 'bundle patch must name the package');
}
const locales = join(root, 'locale');
const localeFiles = existsSync(locales) ? readdirSync(locales).filter(file => file.endsWith('.json')) : [];
const localeData = new Map();
for (const file of localeFiles) {
  try { localeData.set(file, JSON.parse(readFileSync(join(locales, file), 'utf8'))); }
  catch (error) { failures.push(`locale/${file}: invalid JSON: ${error.message}`); }
}
for (const prefix of ['en', 'zh']) {
  check([...localeData.keys()].some(file => file === `${prefix}.json` || file.startsWith(`${prefix}-`)), `missing ${prefix} locale`);
}
for (const [file, data] of localeData) {
  check(typeof data.meta?.title === 'string' && data.meta.title.length > 0, `locale/${file}: meta.title is required`);
  check(typeof data.meta?.description === 'string' && data.meta.description.length > 0, `locale/${file}: meta.description is required`);
  if (typeof data.meta?.detail === 'string') {
    check(!data.meta.detail.startsWith('/') && !data.meta.detail.includes('\\'), `locale/${file}: meta.detail must be relative`);
    const detail = resolve(root, data.meta.detail);
    check(inside(root, detail) && existsSync(detail), `locale/${file}: declared detail is missing or escapes package`);
  }
}
const icon = typeof manifest.exports?.['./icon'] === 'string' ? resolve(root, manifest.exports['./icon']) : '';
check(Boolean(icon) && existsSync(icon), 'icon export is missing');
if (icon && existsSync(icon)) {
  check(inside(root, icon), 'icon must stay inside package');
  check(statSync(icon).size <= 256 * 1024, 'icon exceeds 256 KiB');
  check(['.svg', '.png', '.jpg', '.jpeg', '.webp'].includes(extname(icon).toLowerCase()), 'icon format must be SVG, PNG, JPEG or WebP');
}
const runtime = manifest.exports?.['.'];
for (const entry of [runtime]) {
  check(typeof entry === 'string' && existsSync(resolve(root, entry)), 'runtime export is missing');
}
if (manifest.exports?.['./client']) {
  const client = typeof manifest.exports['./client'] === 'string' ? resolve(root, manifest.exports['./client']) : '';
  check(Boolean(client) && existsSync(client), 'client export is missing');
  check(Boolean(manifest.dsh?.client), 'dsh.client manifest is required when exporting a Client module');
}
for (const declared of manifest.files ?? []) {
  if (declared.includes('*')) continue;
  check(existsSync(resolve(root, declared)), `files entry is missing: ${declared}`);
}
const jsFiles = [];
const walk = directory => {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (['node_modules', '.git', 'tests', 'test'].includes(entry.name)) continue;
    const path = join(directory, entry.name);
    if (entry.isDirectory()) walk(path);
    else if (['.js', '.mjs', '.cjs'].includes(extname(entry.name))) jsFiles.push(path);
  }
};
if (existsSync(root)) walk(root);
for (const file of jsFiles) {
  const result = spawnSync(process.execPath, ['--check', file], { encoding: 'utf8' });
  if (result.error) {
    if (['EPERM', 'EACCES'].includes(result.error.code)) {
      console.warn(`Skipping child-process syntax checks: Node cannot spawn under the current sandbox (${result.error.code}).`);
      break;
    }
    console.error(`Unable to launch Node syntax check for ${relative(root, file)}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) failures.push(`JS syntax error in ${relative(root, file)}: ${(result.stderr ?? '').trim()}`);
}
if (failures.length) {
  console.error('Plugin validation failed:\n- ' + failures.join('\n- '));
  process.exit(1);
}
console.log(`Plugin validation passed: ${manifest.name}@${manifest.version}, ${localeFiles.length} locale(s), ${jsFiles.length} script(s).`);
