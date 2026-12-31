// Run with node --test tools/dist/launcher.test.mjs. Never touch a real profile.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

function setup(t) {
  const home = mkdtempSync(join(tmpdir(), "xaihi 测试 ' "));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const scripts = join(home, '.agents/skills/xaihi/scripts');
  cpSync(new URL('../../skills/xaihi/scripts/', import.meta.url), scripts, { recursive: true });
  const tools = join(home, 'tools');
  mkdirSync(tools);
  symlinkSync(process.execPath, join(tools, 'node'));
  const env = { HOME: home, PATH: tools, SHELL: '/bin/bash' };
  const run = (...args) => spawnSync(process.execPath, [join(scripts, 'xaihi.mjs'), ...args],
    { env, cwd: home, encoding: 'utf8' });
  return { home, env, run, file: join(home, '.local/bin/xaihi'), rc: join(home, '.bashrc') };
}

test('offline first use does not register or download', { skip: process.platform === 'win32' }, t => {
  const { home, run, file, rc } = setup(t);
  const result = run('init', '--offline');
  assert.match(result.stderr, /尚未缓存/);
  assert.equal(result.status, 1);
  for (const p of [rc, file, join(home, '.cache')]) assert.ok(!existsSync(p));
});

test('opt-in registration is idempotent and forwards arguments', { skip: process.platform === 'win32' }, t => {
  const { env, run, rc } = setup(t);
  writeFileSync(rc, '# existing\n');
  for (let i = 0; i < 2; ++i) assert.equal(run('--install-cli').status, 0);
  const content = readFileSync(rc, 'utf8');
  assert.ok(content.startsWith('# existing\n'));
  assert.equal(content.split('# xaihi').length, 2);
  const result = spawnSync('/bin/bash', ['-c', '. "$HOME/.bashrc"; xaihi init --offline'], { env, encoding: 'utf8' });
  assert.match(result.stderr, /尚未缓存/);
});

test('registration preserves existing commands and profile', { skip: process.platform === 'win32' }, t => {
  const { home, run, file, rc } = setup(t);
  mkdirSync(join(home, '.local/bin'), { recursive: true });
  writeFileSync(file, 'existing');
  assert.equal(run('--install-cli').status, 1);
  assert.equal(readFileSync(file, 'utf8'), 'existing');
  assert.ok(!existsSync(rc));
});

function githubEntry(t) {
  const home = mkdtempSync(join(tmpdir(), 'xaihi npx '));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const dir = join(home, 'temporary/node_modules/.bin');
  const bin = join(home, '.local/bin');
  const skill = join(home, '.agents/skills/xaihi');
  const rc = join(home, '.bashrc');
  const entry = new URL('../../bin/xaihi.mjs', import.meta.url);
  const tools = join(home, 'tools');
  mkdirSync(dir, { recursive: true });
  mkdirSync(tools);
  symlinkSync(entry, join(dir, 'xaihi'));
  symlinkSync(process.execPath, join(tools, 'node'));
  const env = { HOME: home, PATH: dir + ':' + tools, SHELL: '/bin/bash' };
  const run = (...args) => spawnSync('xaihi', args, { env, cwd: home, encoding: 'utf8' });
  function cacheCli() {
    const pkg = JSON.parse(readFileSync(new URL('../../package.json', import.meta.url)));
    const cpu = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
    const os = process.platform === 'darwin' ? 'macos' : 'linux';
    const cache = join(home, '.cache/xaihi/cli', 'xaihi-' + pkg.version + '-' + os + '-' + cpu);
    mkdirSync(cache, { recursive: true });
    writeFileSync(join(cache, 'xaihi'), '#!/bin/sh\necho "test-cli $*"\n', { mode: 0o755 });
  }
  return { home, skill, dir, tools, rc, bin, run, cacheCli };
}

test('GitHub runner forwards CLI args and only installs on request', { skip: process.platform === 'win32' }, t => {
  const { home, skill, dir, tools, rc, bin, run, cacheCli } = githubEntry(t);
  assert.equal(run('install', '--help').status, 0);
  assert.equal(run('install', '--unknown').status, 2);
  assert.equal(run('install').status, 1); // No curl or cache.
  cacheCli();
  assert.equal(run('data', 'roster', '--names').stdout.trim(), 'test-cli data roster --names');
  assert.ok(!existsSync(rc) && !existsSync(skill));
  for (let i = 0; i < 2; ++i) assert.equal(run('install').status, 0);
  assert.ok(existsSync(join(skill, 'SKILL.md')));
  assert.ok(!existsSync(join(home, '.cache/xaihi/ake')));
  assert.equal(readFileSync(rc, 'utf8').split('# xaihi').length, 2);
  rmSync(dir, { recursive: true });
  const result = spawnSync(join(bin, 'xaihi'), ['--version'], {
    env: { HOME: home, PATH: tools }, encoding: 'utf8',
  });
  assert.equal(result.stdout.trim(), 'test-cli --version');
});

test('GitHub installer leaves a custom Skill untouched', { skip: process.platform === 'win32' }, t => {
  const { skill, run, rc, cacheCli } = githubEntry(t);
  cacheCli();
  mkdirSync(skill, { recursive: true });
  const guide = join(skill, 'SKILL.md');
  writeFileSync(guide, 'custom');
  assert.equal(run('install').status, 1);
  assert.equal(readFileSync(guide, 'utf8'), 'custom');
  assert.ok(!existsSync(rc));
});
