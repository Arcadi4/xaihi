#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, delimiter, dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { installCommand } from '../skills/xaihi/scripts/install-command.mjs';

const source = fileURLToPath(new URL('../skills/xaihi/', import.meta.url));
const launcher = 'scripts/xaihi.mjs';
const args = process.argv.slice(2);

function sameSkill(dir) {
  // Never replace an existing or linked Skill, including a locally edited launcher.
  if (!lstatSync(dir).isDirectory()) return false;
  return readdirSync(source, { recursive: true }).every(name => {
    const dest = join(dir, name);
    const src = join(source, name);
    const entry = lstatSync(dest, { throwIfNoEntry: false });
    if (lstatSync(src).isDirectory()) return entry?.isDirectory();
    return entry?.isFile() && readFileSync(src).equals(readFileSync(dest));
  });
}

function install() {
  const parent = join(homedir(), '.agents', 'skills');
  const skill = join(parent, 'xaihi');
  const existing = existsSync(skill);
  if (existing && !sameSkill(skill))
    throw new Error('已有不同版本或自定义的 xaihi Skill，已保留。去掉 install 即可直接运行。');

  // Check the actual release before changing the user's profile. Never download the catalog here.
  const probe = spawnSync(process.execPath, [join(source, launcher), '--version'],
    { stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8' });
  if (probe.status !== 0) throw new Error('CLI 尚未就绪，未修改 Skill 和终端配置。');
  console.log(probe.stdout.trim() + ' 已就绪');
  if (!existing) {
    mkdirSync(parent, { recursive: true });
    const stage = mkdtempSync(join(parent, '.xaihi-'));
    try {
      cpSync(source, stage, { recursive: true });
      renameSync(stage, skill);
    } finally {
      rmSync(stage, { force: true, recursive: true });
    }
  }
  console.log('Agent Skill 已就绪，重新打开会话后可用 $xaihi。');

  // npx adds temporary node_modules/.bin directories to PATH. The persistent
  // command must reference the user Skill, never the temporary package.
  const paths = (process.env.PATH || '').split(delimiter).filter(p => p &&
    !(basename(p) === '.bin' && basename(dirname(p)) === 'node_modules'));
  process.env.PATH = paths.join(delimiter);
  const self = fileURLToPath(import.meta.url);
  if (paths.some(dir => {
    const candidate = process.platform === 'win32' ? join(dir, 'node_modules/xaihi/bin/xaihi.mjs') : join(dir, 'xaihi');
    return existsSync(candidate) && realpathSync(candidate) === self;
  })) {
    console.log('全局命令已就绪，输入 xaihi 即可启动。');
    return;
  }
  installCommand(pathToFileURL(join(skill, launcher)));
}

if (args[0] === 'install' || args[0] === '--install-cli') {
  if (args.length === 2 && ['--help', '-h'].includes(args[1])) {
    console.log('xaihi install  安装当前用户的 Agent Skill 和终端命令。必要时更新用户 PATH 或 shell 配置。首次启动后按 i 下载图鉴。');
  } else if (args.length > 1) {
    console.error('请单独运行 install。查看说明请用 install --help。');
    process.exitCode = 2;
  } else {
    try {
      install();
    } catch (e) {
      console.error(e.code ? '无法完成安装，请检查用户目录权限和磁盘空间。已有文件会保留。' : e.message);
      process.exitCode = 1;
    }
  }
} else {
  if (['--help', '-h'].includes(args[0]))
    console.log('安装 Skill 和终端命令用 install，查看安装说明用 install --help。\n');
  await import('../skills/xaihi/scripts/xaihi.mjs');
}
