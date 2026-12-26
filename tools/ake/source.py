"""Versioned TableCfg and separately revisioned shared assets from AKEData."""
import hashlib
import json
import os
import re
import tempfile
import subprocess
from copy import deepcopy
from pathlib import Path
from urllib.parse import quote

BASE = "https://data.akedata.wiki/"


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
    os.replace(tmp.name, path)


def fetch(path):
    result = subprocess.run(
        ["curl", "-q", "--fail", "--silent", "--show-error", "--location",
         "--proto", "=https", "--max-time", "90", "--retry", "2", BASE + quote(path)],
        stdout=subprocess.PIPE,
    )
    if result.returncode:
        raise OSError(f"cannot download {path} (curl {result.returncode})")
    return result.stdout


def select(manifest, index, version=None):
    if manifest["schemaVersion"] != 1 or index["schemaVersion"] != 2:
        raise ValueError("unsupported AKEData manifest/index schema")
    key = version or manifest["latest"]
    roots = [v["tableCfgPath"] for v in manifest["versions"] if v["id"] == key]
    tables = index["tableCfgData"]["versions"][key]
    if roots != [tables["root"]]:
        raise ValueError(f"inconsistent TableCfg root for {key}")
    return key, tables, index["datasets"]["json"]


class Source:
    def __init__(self, cache, version, offline):
        self.cache = cache
        self.offline = offline
        self.used = {}
        self.downloaded = 0
        self.pending = {}
        paths = [cache / name for name in ("manifest.json", "asset-sync-index.json")]
        raw = [p.read_bytes() if offline else fetch(p.name) for p in paths]
        manifest, index = map(json.loads, raw)
        self.version, self.tables, self.assets = select(manifest, index, version)
        self.revision = index["revision"]
        self.metadata = dict(zip(paths, raw))

    def commit(self):
        """Publish only after every requested file passed verification."""
        if not self.offline:
            for path, data in self.pending.items():
                save(path, data)
            for path, data in self.metadata.items():
                save(path, data)
            self.pending.clear()

    def read(self, name, *, asset=False, cached_only=False):
        dataset = self.assets if asset else self.tables
        record = dataset["files"][name]
        relative = dataset["root"] + "/" + name
        if "\\" in relative or any(s in ("", ".", "..") for s in relative.split("/")):
            raise ValueError(f"invalid asset path {relative}")
        if not asset and record["version"] != self.version:
            raise ValueError(f"wrong table version for {relative}")
        path = self.cache / relative
        if not path.resolve().is_relative_to(self.cache.resolve()):
            raise ValueError("asset outside cache")
        def matches(data):
            return len(data) == record["size"] and hashlib.md5(data, usedforsecurity=False).hexdigest() == record["md5"]

        data = self.pending.get(path)
        if data is None:
            data = path.read_bytes() if path.is_file() else b""
        if not matches(data):
            if cached_only:
                return None
            if self.offline:
                raise ValueError(f"missing or stale cache: {relative}")
            data = fetch(relative)
            if not matches(data):
                raise ValueError(f"size or MD5 mismatch: {relative}")
            self.pending[path] = data
            self.downloaded += 1
        self.used[relative] = record["md5"]
        return json.loads(data)


TABLES = ("CharGrowthTable", "CharacterTable", "SkillPatchTable", "I18nTextTable_CN",
          "ItemTable", "WeaponBasicTable", "EquipTable", "EquipSuitTable")


def branch_stats(patches, skill, rank):
    rows = [r for r in patches.get(skill, {}).get("SkillPatchDataBundle", [])
            if r.get("level") == rank and r.get("skillId") == skill]
    if len(rows) != 1:
        return None
    return {k: rows[0].get(k) for k in ("coolDown", "costType", "costValue")}


def roster(growth, texts, patches=None, rank=None):
    """Compact local descriptions for team selection. Keep unresolved placeholders."""
    def label(ref):
        text = ref["text"] or texts.get(str(ref["id"]), "")
        return re.sub(r"<[^>]+>", "", text).strip()

    result = {}
    for key, row in growth.items():
        result[key] = {
            "name": label(row["name"]),
            "rarity": row["rarity"],
            "charTypeId": row["charTypeId"],
            "profession": row["profession"],
            "weaponType": row["weaponType"],
            "skills": [
                {"name": label(group["name"]), "description": label(group["desc"]),
                 "type": group["skillGroupType"], "ids": group["skillIdList"],
                 "stats": [branch_stats(patches or {}, skill, rank)
                           for skill in group["skillIdList"]]}
                for group in row["skillGroupMap"].values()
            ],
        }
    return result


GROUP = {"M": 0, "C": 1, "U": 2, "E": 3}


def group_ids(actor, code):
    return {skill for group in actor["skillGroupMap"].values()
            if group["skillGroupType"] == GROUP[code] for skill in group["skillIdList"]}


def catalog_profile():
    """The standard roster never needs a simulated operator or a timing template."""
    return dict(rank=9, operators={})


def resolve_profile(profile, growth):
    """Lower an inline pack to the same skill mapping used by legacy templates."""
    if "template" in profile:
        return profile, None
    pack = deepcopy(profile)
    mapping = {"rank": pack.pop("rank"), "operators": {}}
    if "version" in pack:
        mapping["version"] = pack.pop("version")
    for op in pack["operators"]:
        alias = op["id"]
        if alias in mapping["operators"]:
            raise ValueError(f"duplicate operator {alias}")
        spec = mapping["operators"][alias] = {"id": op.pop("source_id"), "buffs": op.pop("buffs", [])}
        actor = growth[spec["id"]]
        for action in op["actions"]:
            code = action["code"]
            options = group_ids(actor, code)
            ids = action.pop("skill_ids", None)
            if ids is None:
                if len(options) != 1:
                    raise ValueError(f"{alias}.{code}: set skill_ids explicitly, candidates: {sorted(options)}")
                ids = list(options)
            if code in spec or not isinstance(ids, list) or not ids or not options.issuperset(ids):
                raise ValueError(f"{alias}.{code}: duplicate action or invalid skill_ids {ids}")
            spec[code] = ids
    return mapping, pack


def refresh(source, profile):
    inputs = {}
    for table in TABLES:
        data = source.read(table + ".json")
        if table in ("CharGrowthTable", "I18nTextTable_CN", "SkillPatchTable", "ItemTable", "WeaponBasicTable", "EquipTable"):
            inputs[table] = data
    profile, _ = resolve_profile(profile, inputs["CharGrowthTable"])
    for spec in profile["operators"].values():
        for code in GROUP:
            for skill in spec.get(code, []):
                source.read(f"SkillData/{skill}.json", asset=True)
        for buff in spec.get("buffs", []):
            source.read(f"BuffData/{buff}.json", asset=True)
    local = dict(version=source.version, rank=profile["rank"], operators=roster(
        inputs["CharGrowthTable"], inputs["I18nTextTable_CN"], inputs["SkillPatchTable"], profile["rank"]))
    local["gear"] = []
    for table in ("WeaponBasicTable", "EquipTable"):
        for key, item in inputs[table].items():
            if key not in inputs["ItemTable"] or item.get("isStoryWeapon"):
                continue
            ref = inputs["ItemTable"][key]["name"]
            name = ref["text"] or inputs["I18nTextTable_CN"][str(ref["id"])]
            traits = item.get("weaponSkillList", []) or [
                mod["packAttrType"] for mod in item.get("displayAttrModifiers", []) if mod.get("packAttrType")]
            local["gear"].append(dict(id=key, name=name, traits=" / ".join(traits), weapon=item.get("weaponType"),
                                      part=item.get("partType"), level=item.get("minWearLv")))
    encoded = json.dumps(local, ensure_ascii=False, indent=2).encode()
    source.commit()
    save(source.cache / "roster.json", encoded)


if __name__ == "__main__":
    import argparse
    import tomllib

    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, default=Path(".xaihi/ake"))
    parser.add_argument("--version")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--profile", type=Path)
    args = parser.parse_args()
    try:
        text = args.profile.read_text() if args.profile else os.environ.get("XAIHI_DEFAULT_PROFILE")
        profile = catalog_profile() if text is None else tomllib.loads(text)
        source = Source(args.cache, args.version or profile.get("version"), args.offline)
        refresh(source, profile)
        print(f"AKEData version={source.version} shared={source.revision} "
              f"verified={len(source.used)} downloaded={source.downloaded} cache={args.cache}")
    except (KeyError, ValueError, TypeError, OSError) as error:
        parser.error(str(error))
