"""Build a portable, read-only runtime snapshot. Never package an unverified cache."""
import json
import os
import sqlite3
import tempfile
from contextlib import closing
from pathlib import Path

from roster import ELEMENTS, describe


def encode(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def card(row, compact=False, combo=False, overview=False):
    lines = []
    for skill in row["skills"]:
        if (compact and skill["type"] == 0) or (combo and skill["type"] != 3):
            continue
        text = describe(skill, compact, overview)
        if text:
            lines.append(text)
    return "\n".join(lines)


def write_bundle(path, report, catalog, operators, programs):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    # Build beside the destination. Existing readers keep the previous snapshot.
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        candidate = Path(tmp) / "build.sqlite"
        with closing(sqlite3.connect(candidate)) as db, db:
            db.executescript("""
                PRAGMA application_id = 0x58414950;
                PRAGMA user_version = 1;
                CREATE TABLE manifest(version TEXT NOT NULL, rank INTEGER NOT NULL,
                                      shared_revision TEXT NOT NULL, report TEXT NOT NULL);
                CREATE TABLE programs(id TEXT PRIMARY KEY, payload TEXT NOT NULL);
                CREATE TABLE catalog(kind TEXT, id TEXT, payload TEXT NOT NULL,
                                     PRIMARY KEY(kind,id)) WITHOUT ROWID;
                CREATE TABLE roster(id TEXT PRIMARY KEY, name TEXT, stars INTEGER,
                                    element TEXT, profession INTEGER, weapon INTEGER,
                                    full_text TEXT, compact TEXT, overview TEXT,
                                    combo TEXT, combo_compact TEXT);
            """)
            db.execute("INSERT INTO manifest VALUES(?,?,?,?)", (
                report["version"], report["profile"]["rank"], report["sharedRevision"], encode(report)))
            db.executemany("INSERT INTO programs VALUES(?,?)",
                           ((p["pack_id"], encode(p)) for p in programs))
            db.executemany("INSERT INTO catalog VALUES(?,?,?)",
                           ((kind, key, encode(row)) for kind, rows in catalog.items()
                            for key, row in rows.items()))
            for key, row in operators.items():
                db.execute("INSERT INTO catalog VALUES('roster',?,?)", (key, encode(row)))
                element = ELEMENTS.get(row["charTypeId"], row["charTypeId"])
                db.execute("INSERT INTO roster VALUES(?,?,?,?,?,?,?,?,?,?,?)", (
                    key, row["name"] or key, row["rarity"], element, row["profession"],
                    row["weaponType"], card(row), card(row, compact=True),
                    card(row, compact=True, overview=True), card(row, combo=True),
                    card(row, compact=True, combo=True)))
            if db.execute("PRAGMA quick_check").fetchall() != [("ok",)]:
                raise ValueError("invalid xaip database")
        os.replace(candidate, path)


if __name__ == "__main__":
    import argparse
    import tomllib

    parser = argparse.ArgumentParser(description="Bundle local TOML simulation packs without AKEData")
    parser.add_argument("packs", type=Path, nargs="+")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    if args.out.suffix != ".xaip" or any(p.suffix != ".toml" for p in args.packs):
        parser.error("expected .toml inputs and .xaip output")
    programs = [tomllib.loads(p.read_text(encoding="utf-8")) for p in args.packs]
    write_bundle(args.out, dict(version="local", profile=dict(rank=0), sharedRevision="local"),
                 {}, {}, programs)
