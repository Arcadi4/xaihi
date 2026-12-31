// Explicit opt-in only. Forward to the installed Skill so its updates and
// cache recovery also work for the terminal command.
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { basename, delimiter, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const windows = process.platform === 'win32';
const home = homedir();

function wrapper(entry) {
  if (!windows) return "#!/bin/sh\nexec node '" + entry.replaceAll("'", "'\\''") + "' \"$@\"\n";
  const rel = relative(home, entry);
  const path = rel.startsWith('..') || rel.includes(':') ? entry : '%USERPROFILE%\\' + rel;
  if (/[^\x20-\x7e]|%/.test(path.replace(/^%USERPROFILE%/, '')))
    throw new Error('请通过 npx skills 全局安装到用户目录，再注册命令。');
  return '@echo off\r\nsetlocal DisableDelayedExpansion\r\nnode "' + path + '" %*\r\n';
}

function addToPath(dir) {
  if (windows) {
    const update = [
      "$ErrorActionPreference='Stop'",
      "$dir=$env:XAIHI_COMMAND_DIR",
      "$path=[Environment]::GetEnvironmentVariable('Path','User')",
      "if ($path -split ';' -notcontains $dir) { [Environment]::SetEnvironmentVariable('Path', (($path + ';' + $dir).TrimStart(';')), 'User') }",
    ].join('\n');
    const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', update],
      { env: { ...process.env, XAIHI_COMMAND_DIR: dir } });
    return result.status === 0;
  }

  const shell = basename(process.env.SHELL || '');
  const rc = {
    bash: join(home, '.bashrc'),
    zsh: join(process.env.ZDOTDIR || home, '.zshrc'),
    fish: join(process.env.XDG_CONFIG_HOME || join(home, '.config'), 'fish', 'config.fish'),
  }[shell];
  if (!rc) return false;
  const line = shell === 'fish' ? 'fish_add_path --append "$HOME/.local/bin"'
    : 'case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="$PATH:$HOME/.local/bin" ;; esac';
  mkdirSync(resolve(rc, '..'), { recursive: true });
  if (!existsSync(rc) || !readFileSync(rc, 'utf8').split('\n').includes(line))
    appendFileSync(rc, '\n# xaihi\n' + line + '\n');
  return true;
}

export function installCommand(url) {
  const dir = windows ? join(process.env.LOCALAPPDATA || join(home, 'AppData', 'Local'), 'xaihi', 'bin')
    : join(home, '.local', 'bin');
  const file = join(dir, windows ? 'xaihi.cmd' : 'xaihi');
  const paths = (process.env.PATH || '').split(delimiter).filter(Boolean).map(p => resolve(p));
  const body = wrapper(fileURLToPath(url));
  const conflict = '已有 xaihi 命令，已保留原文件。可直接使用 Skill 启动器。';
  for (const folder of new Set([dir, ...paths])) {
    for (const name of windows ? ['xaihi.exe', 'xaihi.cmd', 'xaihi.bat', 'xaihi.com', 'xaihi.ps1'] : ['xaihi']) {
      const candidate = join(folder, name);
      if (relative(file, candidate) && existsSync(candidate)) throw new Error(conflict);
    }
  }
  mkdirSync(dir, { recursive: true });
  try {
    writeFileSync(file, body, { flag: 'wx', mode: 0o755 });
  } catch (e) {
    if (e.code !== 'EEXIST' || readFileSync(file, 'utf8') !== body) throw new Error(conflict);
  }
  if (paths.some(p => !relative(dir, p))) console.log('已注册命令。输入 xaihi 即可启动。');
  else if (addToPath(dir)) console.log('已注册命令并更新用户 PATH。请重新打开终端，输入 xaihi。');
  else throw new Error('已创建命令。请手动将此目录加入 PATH 后再运行 xaihi：' + dir);
}
