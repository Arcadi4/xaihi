// The source Skill installed by npx is platform independent. Fetch only the
// matching, pinned portable build and keep it outside the user's project.
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const windows = process.platform === 'win32';
const exe = windows ? 'xaihi.exe' : 'xaihi';
const bundled = fileURLToPath(new URL('../bin/' + exe, import.meta.url));
const version = '0.4.0';
const checksums = {
  'linux-aarch64': '460f46b5ebed85711f697b3e375056d18af290fdba44db6d33f87fe622f8b6c5',
  'linux-x86_64': '550c9392002ec885f820eb18d581d8cf0b691c1f942efd27fe2c4097bcef84b6',
  'macos-aarch64': '9166d4306ee4523875f80ac7f4c1bb7f8ac31647e1a4aa06c02dc069236a79bc',
  'macos-x86_64': 'dadd0f9fb4416e3be81ba9ad8e3c53ec953af54ae05798e0f6e50799c9380584',
  'windows-x86_64': 'dc5458e55c54d746375a9eb9230eb5533df3ded9d55220cffbebda192f7a3533',
};

function resolveCli(offline) {
  if (existsSync(bundled)) return bundled;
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

// The pinned v0.4.0 portable worker predates friendly catalog errors.
function run(cli, args) {
  if (process.env.XAIHI_DEBUG === '1' || cli === bundled)
    return spawnSync(cli, args, { stdio: 'inherit' });
  const tui = process.stdin.isTTY && process.stdout.isTTY && (!args.length || args[0] === 'tui');
  const check = tui ? ['doctor'] : args;
  const result = spawnSync(cli, check, { stdio: ['inherit', tui ? 'ignore' : 'inherit', 'pipe'], encoding: 'utf8' });
  if (result.error) return result;
  if (tui && result.status === 0) return spawnSync(cli, args, { stdio: 'inherit' });
  const err = result.stderr || '';
  if (result.status && /invalid roster[.]json/.test(err))
    throw new Error(err.includes('Errno 2') ? '尚未初始化图鉴，请用同一入口运行 init。' : '图鉴读取失败，请运行 data refresh --offline 重建索引。');
  if (result.status && (args[0] === 'init' || args[0] === 'data' && args[1] === 'refresh'))
    throw new Error(args.includes('--offline') ? '本地图鉴不完整，请联网运行 data refresh。' : '图鉴准备失败，请检查网络和缓存目录权限后重试。');
  if (err) process.stderr.write(err);
  return result;
}

try {
  const args = process.argv.slice(2);
  const cli = resolveCli(args.includes('--offline'));
  const result = run(cli, args);
  if (result.error) throw new Error('无法启动 xaihi，请检查执行权限或重新安装对应平台的 Skill 包。');
  process.exitCode = result.status ?? 1;
} catch (e) {
  console.error(e.code ? '无法写入 xaihi 缓存，请检查用户目录权限和磁盘空间。' : e.message);
  process.exitCode = 1;
}
