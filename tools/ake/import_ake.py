"""Generate a local AKEData catalog and optionally a lab pack. Python 3.11+."""
import argparse
import json
import re
import sqlite3
import sys
import tomllib
from pathlib import Path

from mechanics import audit
from relations import relation_rules, attach_timing
from convert import convert, encode, patch_at
from source import Source, save, roster, resolve_profile, catalog_profile, gear_catalog, read_tables
from xaip import write_bundle


def build(source, profile, path):
    inputs = read_tables(source)
    growth, chars = inputs["CharGrowthTable"], inputs["CharacterTable"]
    patches, texts, items = inputs["SkillPatchTable"], inputs["I18nTextTable_CN"], inputs["ItemTable"]

    def name(ref):
        return ref["text"] or texts[str(ref["id"])]

    operators = {}
    for key, row in growth.items():
        groups = {k: g["skillIdList"] for k, g in row["skillGroupMap"].items()}
        operators[key] = dict(name=name(row["name"]), weaponType=row["weaponType"],
                              profession=row["profession"], rarity=row["rarity"],
                              skillGroups=groups, hasAttributes=key in chars)

    def equipment(table):
        return {key: dict(name=name(items[key]["name"]) if key in items else None, data=row)
                for key, row in inputs[table].items()}

    skills = {}
    for actor in operators.values():
        for ids in actor["skillGroups"].values():
            for skill in ids:
                asset = f"SkillData/{skill}.json"
                row = patch_at(patches, skill, profile["rank"])
                skills[skill] = dict(level=row["level"], coolDown=row["coolDown"],
                                     costType=row["costType"], costValue=row["costValue"],
                                     blackboard=row["blackboard"],
                                     asset=asset if asset in source.assets["files"] else None)
    suits = inputs["EquipSuitTable"]
    for suit in suits.values():
        suit["names"] = [name(entry["suitName"]) for entry in suit["list"]]
    catalog = dict(operators=operators, skills=skills, weapons=equipment("WeaponBasicTable"),
                   equipment=equipment("EquipTable"), suits=suits, gear=gear_catalog(inputs))
    pack = None
    report = dict(version=source.version, sharedRevision=source.revision, files=source.used,
                  profile=profile, evidence={}, assumptions=[])
    if path is not None:
        profile, pack = resolve_profile(profile, growth)
        if pack is None:
            pack = tomllib.loads((path.parent / profile["template"]).read_text())
        pack, evidence = convert(source, profile, pack, growth, patches, name)
        report.update(profile=profile, evidence=evidence, assumptions=pack["provenance"])
    rules = relation_rules(source.cache, source.version, profile["rank"])
    return catalog, report, pack, roster(growth, texts, patches, profile["rank"], rules)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", type=Path, help="also build this optional lab pack")
    parser.add_argument("--version", help="override profile or manifest.latest")
    parser.add_argument("--cache", type=Path, default=Path(".xaihi/ake"))
    parser.add_argument("--out", type=Path, default=Path("target/ake/generated"))
    parser.add_argument("--asset", action="append", default=[], metavar="skill/ID|buff/ID",
                        help="include this indexed root and its static BuffData references (repeatable)")
    parser.add_argument("--all-assets", action="store_true",
                        help="require all indexed roster/weapon/suit skills and referenced BuffData")
    parser.add_argument("--offline", action="store_true", help="verify cached data only")
    args = parser.parse_args()
    profile = tomllib.loads(args.profile.read_text()) if args.profile else catalog_profile()
    source = Source(args.cache, args.version or profile.get("version"), args.offline)
    catalog, report, pack, operators = build(source, profile, args.profile)
    if pack is not None and not re.fullmatch("[A-Za-z0-9_-]+", pack["pack_id"]):
        raise ValueError("invalid pack id")
    catalog["mechanics"] = audit(source, catalog, report["profile"], fetch_all=args.all_assets,
                                    requested=args.asset)
    attach_timing(operators, lambda key: catalog["mechanics"]["skill/" + key].get("events"),
                  source.revision)
    report["coverage"] = catalog["mechanics"]["summary"]
    data = encode(pack) if pack is not None else None
    source.commit()
    for key, value in (("catalog", catalog), ("report", report)):
        save(args.out / f"{key}.json", json.dumps(value, ensure_ascii=False, allow_nan=False).encode())
    if pack is not None:
        target = args.out / "packs" / (pack["pack_id"] + ".toml")
        save(target, data)
        print(f"{target} (hybrid reference only, see {args.out}/report.json)")
    bundle = args.out / "endfield.xaip"
    write_bundle(bundle, report, catalog, operators, [] if pack is None else [pack])
    print(bundle)
    print(source.version, *(f"{k}={len(v)}" for k,v in catalog.items()))


if __name__ == "__main__":
    try:
        main()
    except (KeyError, ValueError, TypeError, OSError, sqlite3.Error) as e:
        sys.exit(f"AKEData import failed: {e}")
