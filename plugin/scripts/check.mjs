import { access, readFile, readdir } from 'node:fs/promises';
import { constants } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const readJson = async (path) => JSON.parse(await readFile(join(root, path), 'utf8'));
const pkg = await readJson('package.json');
const errors = [];
if (pkg.name !== 'local.skillzentrale.dsh') errors.push('unexpected package name');
if (pkg.engines?.dsh !== '^0.4.0-rc.1') errors.push('engines.dsh must be ^0.4.0-rc.1');
if (pkg.dependencies || pkg.scripts?.install || pkg.scripts?.postinstall) errors.push('runtime install dependencies are forbidden');
for (const target of ['.', './client', './package.json', './icon', './locale/en.json', './locale/zh.json']) {
  const key = Object.keys(pkg.exports ?? {}).find((candidate) => {
    if (!candidate.includes('*')) return candidate === target;
    const [before, after] = candidate.split('*');
    return target.startsWith(before) && target.endsWith(after);
  });
  const raw = key ? pkg.exports[key] : undefined;
  const value = raw && typeof raw === 'object' ? raw.default : raw;
  const concrete = typeof value === 'string' && value.includes('*') && key
    ? value.replace('*', target.slice(key.split('*')[0].length, target.length - key.split('*')[1].length))
    : value;
  if (!concrete) errors.push(`missing export ${target}`);
  else await access(join(root, concrete), constants.R_OK).catch(() => errors.push(`missing exported file ${concrete}`));
}
for (const pattern of pkg.files) {
  if (pattern.includes('*')) {
    const [dir, glob] = pattern.split('/');
    const prefix = glob.replace('*', '');
    const entries = await readdir(join(root, dir)).catch(() => []);
    if (!entries.some((entry) => entry.endsWith(prefix))) errors.push(`empty files pattern ${pattern}`);
  } else await access(join(root, pattern), constants.R_OK).catch(() => errors.push(`missing files entry ${pattern}`));
}
for (const locale of ['en', 'zh']) {
  const meta = (await readJson(`locale/${locale}.json`)).meta;
  if (!meta?.title || !meta?.description || !meta?.detail) errors.push(`${locale}: incomplete meta`);
  else await access(join(root, meta.detail), constants.R_OK).catch(() => errors.push(`${locale}: missing detail document`));
}
const patch = await readFile(join(root, pkg.dsh.bundle.patch), 'utf8');
if (!patch.includes('name: local.skillzentrale.dsh')) errors.push('bundle patch row does not reference package');
if (errors.length) { console.error(errors.join('\n')); process.exit(1); }
console.log(`manifest and packaged resources valid (${pkg.name} ${pkg.version})`);
