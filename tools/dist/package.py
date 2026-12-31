"""Build a native portable workspace from a locked release build. Run from repo root."""
import json
import shutil
import subprocess
import sys
import sysconfig
import tempfile
import tomllib
from importlib.metadata import distribution
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WINDOWS = sys.platform == "win32"
EXE = ".exe" if WINDOWS else ""


def notices(dest):
    dest.mkdir()
    for folder in [Path(sys.base_prefix), Path(sysconfig.get_path("stdlib"))]:
        if (folder / "LICENSE.txt").exists():
            shutil.copyfile(folder / "LICENSE.txt", dest / "Python.txt")
            break
    else:
        raise FileNotFoundError("Missing Python license")
    pkg = distribution("pyinstaller")
    license_path = next(f for f in pkg.files if f.name == "COPYING.txt")
    shutil.copyfile(license_path.locate(), dest / "PyInstaller.txt")
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version=1",
                                                  "--filter-platform", host()]))
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        folder = Path(package["manifest_path"]).parent
        for f in folder.iterdir():
            if f.is_file() and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE")):
                shutil.copyfile(f, dest / f"{folder.name}-{f.name}")


def host():
    return next(line.split()[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
                if line.startswith("host:"))


def package(tmp):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    system = {"darwin": "macos", "linux": "linux", "win32": "windows"}[sys.platform]
    cpu = host().split("-")[0]
    assert cpu in ("aarch64", "x86_64"), cpu
    name = f"xaihi-{version}-{system}-{cpu}"
    dest = tmp / name
    dest.mkdir()
    cli = ROOT / "target/release" / ("xaihi" + EXE)
    assert subprocess.check_output([cli, "--version"], text=True).strip() == "xaihi " + version
    shutil.copy2(cli, dest)
    subprocess.run([sys.executable, "-m", "PyInstaller", "--clean", "--noconfirm", "--onedir",
                    "--noupx", "--name", "xaihi-data", "--specpath", tmp, "--distpath", tmp,
                    "--workpath", tmp / "work", "--add-data", f"{ROOT / 'tools/ake/relations.toml'}:.",
                    ROOT / "tools/ake/worker.py"], check=True)
    (tmp / "xaihi-data").rename(dest / "libexec")
    notices(dest / "licenses")
    for pattern in ["LICENSE", "fixtures/rotation/*.axis", "fixtures/rotation/attacks.toml", "tools/endaxis/*.mjs"]:
        for src in ROOT.glob(pattern):
            out = dest / src.relative_to(ROOT)
            out.parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(src, out)
    skill = dest / ".agents/skills/xaihi"
    # The repository launcher pins the hashes of these archives. Both native
    # layouts already carry the executable, so omit that download-only entry.
    source_skill = ROOT / "skills/xaihi"
    shutil.copytree(source_skill, skill, ignore=shutil.ignore_patterns("scripts"))
    with (skill / "SKILL.md").open("a", encoding="utf-8") as f:
        f.write("\n## 便携发行包\n\n这个 Skill 与 CLI 一起安装。在用户信任的解压根目录工作，"
                "将命令中的 xaihi 替换为 " + (r".\xaihi.exe" if WINDOWS else "./xaihi") +
                "。缺图鉴时运行同目录的 CLI 并传入 init。不要从其他工作目录寻找同名程序。\n")
    shutil.copyfile(ROOT / "tools/dist/START.md", dest / "START.md")
    start = "start.cmd" if WINDOWS else "start.command"
    shutil.copyfile(ROOT / "tools/dist" / start, dest / start)
    (dest / start).chmod(0o755)
    archive = shutil.make_archive(str(ROOT / "target/dist" / name), "zip" if WINDOWS else "gztar", tmp, name)
    print(archive)

    # Keep a standalone native Skill usable offline without PATH, Node or Python.
    standalone = tmp / "native" / "xaihi"
    shutil.copytree(source_skill, standalone, ignore=shutil.ignore_patterns("scripts"))
    runtime = standalone / "bin"
    runtime.mkdir()
    for part in [cli.name, "libexec", "licenses", "LICENSE", "tools"]:
        (dest / part).rename(runtime / part)
    skill_name = f"xaihi-skill-{version}-{system}-{cpu}"
    print(shutil.make_archive(str(ROOT / "target/dist" / skill_name),
                              "zip" if WINDOWS else "gztar", standalone.parent, standalone.name))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        package(Path(folder))
