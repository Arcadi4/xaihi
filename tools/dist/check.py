"""Run the extracted CLI from a clean workspace without Python or curl on PATH."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ake"))
from source import TABLES
from test_compiler import tables, HEAD, BODY


def cache(path):
    inputs = tables()
    folder = path / "tables"
    folder.mkdir(parents=True)
    meta = dict(schemaVersion=1, latest="v", versions=[dict(id="v", tableCfgPath="tables")])
    (path / "manifest.json").write_text(json.dumps(meta))
    files = {}
    for key in TABLES:
        data = json.dumps(inputs.get(key, {})).encode()
        name = key + ".json"
        (folder / name).write_bytes(data)
        files[name] = dict(version="v", size=len(data), md5=hashlib.md5(data, usedforsecurity=False).hexdigest())
    index = dict(schemaVersion=2, revision="r", datasets=dict(json=dict(root="shared", files={})),
                 tableCfgData=dict(versions=dict(v=dict(root="tables", files=files))))
    (path / "asset-sync-index.json").write_text(json.dumps(index))


def check(archive):
    with tempfile.TemporaryDirectory(prefix="xaihi 验收 ") as tmp:
        if archive.suffix == ".zip":
            shutil.unpack_archive(archive, tmp)
        else:
            shutil.unpack_archive(archive, tmp, filter="data")
        root, = Path(tmp).iterdir()
        native = archive.name.startswith("xaihi-skill-")
        skill = root if native else root / ".agents/skills/xaihi"
        if native:
            assert root.name == "xaihi"
            root = root / "bin"
        cli = root / ("xaihi.exe" if os.name == "nt" else "xaihi")
        assert not (root / ".xaihi").exists()
        config_home = Path(tmp) / "config"
        cache_home = Path(tmp) / "cache"
        env = {
            **os.environ,
            "PATH": "",
            "XDG_CONFIG_HOME": str(config_home),
            "XDG_CACHE_HOME": str(cache_home),
        }
        assert not (skill / "scripts/xaihi.mjs").exists()
        for name in ["SKILL.md", "rotation.md", "lab.md", "agents/openai.yaml", "LICENSE"]:
            assert (skill / name).is_file()
        assert (root / "tools/endaxis/run.mjs").is_file()
        assert (root / "licenses").is_dir()
        if not native:
            for name in ["fixtures/rotation/mimino.axis", "fixtures/rotation/attacks.toml",
                         "start.cmd" if os.name == "nt" else "start.command"]:
                assert (root / name).is_file()

        def run(*args, expect=0, cwd=root):
            p = subprocess.run([cli, *args], cwd=cwd, capture_output=True, encoding="utf-8",
                               env=env, timeout=40)
            assert p.returncode == expect, (p.args, p.stderr, p.stdout[:250])
            if expect:
                assert not any(t in p.stderr for t in ("Traceback", "[Errno", "usage:", "invalid roster.json")), p.stderr
            return p.stdout

        assert "tui" in run("--help")
        run("data", "roster", "--names", expect=1)
        run("init", "--offline", expect=1)
        cache(root / ".xaihi/ake")
        run("data", "refresh", "--cache", str(root / ".xaihi/ake"), "--offline")
        owned = root / ".xaihi/owned.txt"
        owned.parent.mkdir(parents=True, exist_ok=True)
        owned.write_text("甲\n", encoding="utf-8")
        assert "甲" in run("data", "roster", "--owned", "--names")
        assert "图鉴已就绪" in run("init", "--offline")
        index = cache_home / "xaihi/ake/roster.json"
        global_owned = config_home / "xaihi/owned.txt"
        assert index.is_file() and owned.is_file() and global_owned.read_bytes() == owned.read_bytes()
        previous = index.stat().st_mtime_ns
        assert "图鉴已就绪" in run("init")
        if not native:
            # Launch from outside the workspace, as a desktop file manager may do.
            if os.name == "nt":
                launcher = [os.environ["COMSPEC"], "/d", "/c", str(root / "start.cmd")]
            else:
                launcher = [root / "start.command"]
            launcher_env = {**env, "PATH": os.environ.get("PATH", "")}
            started = subprocess.run(launcher, input=b"\n", cwd=tmp, capture_output=True, env=launcher_env,
                                     timeout=30)
            assert started.returncode == 0 and "图鉴已就绪".encode() in started.stdout, started
        assert not (Path(tmp) / ".xaihi").exists()
        assert previous == index.stat().st_mtime_ns and global_owned.read_bytes().strip().decode() == "甲"
        assert "甲" in run("data", "roster", "--owned", "--names", cwd=tmp)
        assert "乙" in run("data", "roster", "--include", "甲,乙,丙,丁")
        (root / "测试 轴.axis").write_text(HEAD + BODY, encoding="utf-8")
        assert json.loads(run("compile", "测试 轴.axis"))["ok"]
        index.write_bytes(b"corrupt")
        run("init", expect=1)
        assert index.read_bytes() == b"corrupt"
        print(archive.name, "OK")


if __name__ == "__main__":
    for file in sys.argv[1:]:
        check(Path(file))
