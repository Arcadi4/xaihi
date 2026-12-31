// The source Skill installed by npx is platform independent. Fetch only the
// matching, pinned portable build and keep it outside the user's project.
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { installCommand } from './install-command.mjs';

const windows = process.platform === 'win32';
const exe = windows ? 'xaihi.exe' : 'xaihi';
const version = '0.4.1';
const checksums = {
  'linux-aarch64': 'de883d825b9ecd12a4d43cd10c57e476ed3a81b13121f9ed9e67afe0bccc45b0',
  'linux-x86_64': '8d51f2069eb9ea9ccbc7b826ebe73f40d8f65b345f61c3c28d5a05f0ec694cfc',
  'macos-aarch64': '1cfef4d135550f73d71bff3b8cafd507ec30057ddb00256fbccd295235ec89eb',
  'macos-x86_64': '65afe83460aa737667d1f3302f0e022001907b264fdb9242550395fe6efdd386',
  'windows-x86_64': 'aa579b98ffb871beff384bbd91b958fe2565e6956317e1abd74f22f005d1559b',
};

function resolveCli(offline) {
  const os = { linux: 'linux', darwin: 'macos', win32: 'windows' }[process.platform];
  const cpu = { x64: 'x86_64', arm64: 'aarch64' }[process.arch];
  const platform = os + '-' + cpu;
  if (!checksums[platform]) throw new Error('暂无适合此系统的便携包，请从源码构建 xaihi。');
  const base = [process.env.XDG_CACHE_HOME, windows && process.env.LOCALAPPDATA]
    .find(p => p && isAbsolute(p)) || join(homedir(), '.cache');
  const cache = join(base, 'xaihi', 'cli');
  const name = 'xaihi-' + version + '-' + platform;
  const target = join(cache, name);
  const cli = join(target, exe);
  if (existsSync(cli)) return cli;
  if (offline) throw new Error('本机尚未缓存 xaihi。请使用自带 CLI 的分平台 Skill 包。');

  mkdirSync(cache, { recursive: true, mode: 0o700 });
  const tmp = mkdtempSync(join(cache, 'download-'));
  try {
    const asset = name + (windows ? '.zip' : '.tar.gz');
    const archive = join(tmp, asset);
    console.error('正在准备 xaihi ' + version + ' · ' + platform + '…');
    const url = 'https://github.com/Arcadi4/xaihi/releases/download/v' + version + '/' + asset;
    const result = spawnSync('curl', ['-q', '-fsSL', '--proto', '=https', '--max-time', '180',
      '--retry', '1', '--output', archive, url]);
    if (result.error?.code === 'ENOENT') throw new Error('缺少 curl，请安装 curl 或使用含 CLI 的分平台 Skill 包。');
    if (result.status !== 0) throw new Error('下载 xaihi 失败，请检查 GitHub 连接或代理后重试。');
    if (createHash('sha256').update(readFileSync(archive)).digest('hex') !== checksums[platform])
      throw new Error('xaihi 文件校验失败，已停止安装。请更新 Skill 后重试。');
    if (spawnSync('tar', ['-xf', archive, '-C', tmp]).status !== 0 || !existsSync(join(tmp, name, exe)))
      throw new Error('无法解压 xaihi，请检查 tar 和磁盘空间，或使用分平台 Skill 包。');
    try {
      renameSync(join(tmp, name), target);
    } catch (e) {
      if (!existsSync(cli)) throw e;
    }
    return cli;
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

try {
  const args = process.argv.slice(2);
  if (args[0] === '--install-cli') {
    if (args.length !== 1) throw new Error('请单独使用 --install-cli 注册终端命令。');
    installCommand(import.meta.url);
  } else {
    const cli = resolveCli(args.includes('--offline'));
    const result = spawnSync(cli, args, { stdio: 'inherit' });
    if (result.error) throw new Error('无法启动 xaihi，请检查执行权限或重新安装对应平台的 Skill 包。');
    process.exitCode = result.status ?? 1;
  }
} catch (e) {
  console.error(e.code ? '无法写入 xaihi 用户目录，请检查权限和磁盘空间。' : e.message);
  process.exitCode = 1;
}
