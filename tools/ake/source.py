"""Versioned TableCfg and separately revisioned shared assets from AKEData."""
import errno
import hashlib
import tomllib
import json
import math
import os
import re
import tempfile
import subprocess
from copy import deepcopy
from pathlib import Path
from urllib.parse import quote

if "RELATION_TOML" not in globals():
    from relations import relation_rules, facts, attach_timing
    from timeline import timeline

BASE = "https://data.akedata.wiki/"


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
    os.replace(tmp.name, path)


class DownloadError(OSError):
    pass


def fetch(path):
    result = subprocess.run(
        ["curl", "-q", "--fail", "--silent", "--show-error", "--location",
         "--proto", "=https", "--max-time", "90", "--retry", "2", BASE + quote(path)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if result.returncode:
        raise DownloadError(result.returncode, result.stderr.decode("utf8", "replace").strip())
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


def rank_patch(patches, skill, rank):
    rows = [r for r in patches.get(skill, {}).get("SkillPatchDataBundle", [])
            if r.get("level") == rank and r.get("skillId") == skill]
    return rows[0] if len(rows) == 1 else None


def bindings(text, branches, *, bare=False):
    """Resolve agreed display values, never execute upstream expressions."""
    def value(patch, expression):
        factors = []
        for key in expression.removeprefix("1-").split("*"):
            items = [v for v in (patch or {}).get("blackboard", []) if v.get("key") == key]
            if len(items) != 1 or items[0].get("valueStr"):
                return None
            n = items[0].get("value")
            if type(n) not in (int, float) or not math.isfinite(n):
                return None
            factors.append(n)
        result = math.prod(factors)
        return 1 - result if expression.startswith("1-") else result

    result = {}
    for token, key, fmt in re.findall(r"(\{(1-\w+|\w+(?:\*\w+)?) *(?::(0(?:\.0+)?%?))?\})", text):
        if not fmt and not bare:
            continue
        values = {value(patch, key) for patch in branches}
        if len(values) != 1 or None in values:
            continue
        n = values.pop()
        if not math.isfinite(n):
            continue
        decimals = len(fmt.removesuffix("%").partition(".")[2])
        unit = "%" if fmt.endswith("%") else "f"
        result[token] = format(n, f".{decimals}{unit}" if fmt else ".7g")
    return result


def annotate(body, combo, values):
    """Only split explicit boundaries. Keep target, negation and alternatives together."""
    text = body["description"]
    for token, value in values.items():
        text = text.replace(token, value)
    gaps = []
    if not text:
        gaps.append("说明缺失")
    if "{" in text:
        gaps.append("有未解析数值")
    if "conditionId" in body and (not body["when"] or "{" in body["when"]):
        gaps.append("分型需核对角色面板")
    if combo:
        match = re.match(r"([^。！？\n]+?)(?<!不)可以发动。", text)
        if match:
            body["trigger"] = match[1]
            text = text[match.end():].strip()
        else:
            gaps.append("触发条件未识别")
    # A list introduced by 随机开出 does not apply to the preceding effect.
    effects = []
    for line in text.splitlines():
        if effects and "choices" in effects[-1] and re.match(r"^[^：。]+：.+", line):
            effects[-1]["choices"].append(line)
            continue
        base, sep, choice = line.partition("，随机开出")
        if sep and "以下" in choice and choice.endswith("："):
            effects.extend([dict(text=base + "，"), dict(text="随机开出" + choice, choices=[])])
        elif line:
            effects.append(dict(text=line))
    for effect in effects:
        if "choices" in effect:
            if len(effect["choices"]) < 2:
                gaps.append("随机选项不完整")
            if "概率" not in effect["text"]:
                gaps.append("说明未列各选项概率")
        for delay in re.finditer(r"延迟(?:(\d+(?:\.\d+)?)秒)?", effect["text"]):
            if delay[1]:
                effect.setdefault("delaysSeconds", []).append(float(delay[1]))
            elif "说明未列具体延迟" not in gaps:
                gaps.append("说明未列具体延迟")
    body["effects"] = effects
    return gaps


def roster(growth, texts, patches=None, rank=None, rules=None):
    """Compact local descriptions for team selection. Keep unresolved placeholders."""
    rules = rules or relation_rules()

    def raw(ref):
        return (ref.get("text") or texts.get(str(ref.get("id")), "")) if ref else ""

    def label(ref):
        return re.sub(r"<[^>]+>", "", raw(ref)).strip()

    def description(ref):
        # Offsets refer to UTF-8 bytes of the original, unexpanded plain text.
        # Ignore unfamiliar markup rather than guessing a term's scope.
        plain = label(ref)
        terms, parts = [], []
        end = offset = 0
        rich = raw(ref).strip()
        for match in re.finditer(r"<([#@]ba\.\w+)>([^<>]+)</>", rich):
            tag, word = match.groups()
            prefix = rich[end:match.start()]
            offset += len(prefix.encode())
            terms.append(dict(offset=offset, tag=tag, text=word))
            offset += len(word.encode())
            parts.extend((prefix, word))
            end = match.end()
        if "".join(parts) + rich[end:] != plain:
            terms = []
        return dict(description=plain, terms=terms)

    def skill(group):
        ids = group["skillIdList"]
        base = description(group["desc"])
        branches = [rank_patch(patches or {}, key, rank) for key in ids]
        modes = []
        for key, condition in group.items():
            if not condition or not re.fullmatch(r"conditionId\d+", key):
                continue
            suffix = key.removeprefix("conditionId")
            when = label(group.get("conditionDesc" + suffix))
            modes.append(dict(conditionId=condition, name=label(group.get("conditionName" + suffix)),
                              when=when.removeprefix("/*").removesuffix("*/"),
                              **description(group.get("conditionPostDesc" + suffix))))
        # Keep the upstream caption, units, branch and condition together.
        stats = []
        for patch in branches:
            if patch is None:
                stats.append(None)
                continue
            stat = {k: patch.get(k) for k in ("coolDown", "costType", "costValue")}
            stat["parameters"] = [
                dict(name=label(item["name"]), value=item["desc"],
                     conditionId=item.get("conditionId", ""))
                for item in patch.get("subDescDataList", [])]
            stats.append(stat)
        text = "\n".join([base["description"], *(m["description"] for m in modes)])
        values = bindings(text, branches)
        combo = group["skillGroupType"] == 3
        gaps = []
        if not ids:
            gaps.append("技能 ID 缺失")
        if any(not st or any(st[k] is None for k in ("coolDown", "costType", "costValue"))
               for st in stats):
            gaps.append("分支数值缺失")
        if base["description"] or not modes:
            gaps.extend(annotate(base, combo, values))
        for mode in modes:
            issues = annotate(mode, combo and not base["description"], values)
            gaps.extend(f"[{mode['name']}] {issue}" for issue in issues)
        item = dict(name=label(group["name"]), **base, type=group["skillGroupType"],
                    ids=ids, stats=stats, modes=modes, bindings=values, gaps=gaps)
        if item["type"] in (1, 2, 3):
            sections = [base] if base["description"] or not modes else []
            item["facts"] = [facts(body, item, rules, combo and (body is base or not base["description"]))
                             for body in sections + modes]
            if any("trigger" in f and not f["events"] for f in item["facts"]):
                gaps.append("连携条件仅有原文，关联待核对")
        return item

    result = {}
    for key, row in growth.items():
        result[key] = {
            "name": label(row["name"]),
            "rarity": row["rarity"],
            "charTypeId": row["charTypeId"],
            "profession": row["profession"],
            "weaponType": row["weaponType"],
            "skills": [skill(group) for group in row["skillGroupMap"].values()],
        }
    unused = rules["entries"].keys() - rules["used"]
    if unused:
        raise ValueError(f"unmatched mechanism facts: {sorted(unused)}")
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


def read_tables(source):
    return {table: source.read(table + ".json") for table in TABLES}


def gear_catalog(inputs):
    """Same versioned gear evidence for the cache and XAIP. Never choose a player's build."""
    def label(ref):
        raw = ref.get("text") or inputs["I18nTextTable_CN"].get(str(ref.get("id")), "")
        return re.sub(r"<[^>]+>", "", raw).strip()

    def passive(key, level=None):
        patches = inputs["SkillPatchTable"]
        levels = {}
        for p in patches.get(key, {}).get("SkillPatchDataBundle", []):
            rank = p.get("level")
            if level is not None and rank != level:
                continue
            if rank_patch(patches, key, rank) is not p:
                raise ValueError(f"invalid passive rank {key} {rank}")
            text = label(p.get("description", {}))
            for token, value in bindings(text, [p], bare=True).items():
                text = text.replace(token, value)
            levels[str(rank)] = dict(name=label(p.get("skillName", {})), text=text)
        return dict(id=key, levels=levels)

    gear = {}
    for table in ("WeaponBasicTable", "EquipTable"):
        for key, item in inputs[table].items():
            if key not in inputs["ItemTable"] or item.get("isStoryWeapon"):
                continue
            attrs = item.get("displayAttrModifiers", [])
            weapons = item.get("weaponSkillList", [])
            traits = weapons or [v["packAttrType"] for v in attrs if v.get("packAttrType")]
            suit_id = item.get("suitID")
            suit = inputs["EquipSuitTable"].get(suit_id, {})
            bonuses = [dict(id=suit_id, name=label(b["suitName"]), count=b["equipCnt"],
                            rank=b["skillLv"], skill=passive(b["skillID"], b["skillLv"]))
                       for b in suit.get("list", [])]
            modifiers = [{k: m[k] for k in ("packAttrType", "attrType", "attrValue", "modifierType", "compositeAttr") if k in m}
                         for m in [item.get("displayBaseAttrModifier"), *attrs] if m]
            gear[key] = dict(id=key, name=label(inputs["ItemTable"][key]["name"]),
                             traits=" / ".join(traits), weapon=item.get("weaponType"),
                             part=item.get("partType"), level=item.get("minWearLv"),
                             facts=dict(skills=[passive(k) for k in weapons], modifiers=modifiers,
                                        suit=suit_id or None, bonuses=bonuses))
    return gear


def refresh(source, profile):
    inputs = read_tables(source)
    profile, _ = resolve_profile(profile, inputs["CharGrowthTable"])
    for spec in profile["operators"].values():
        for code in GROUP:
            for skill in spec.get(code, []):
                source.read(f"SkillData/{skill}.json", asset=True)
        for buff in spec.get("buffs", []):
            source.read(f"BuffData/{buff}.json", asset=True)
    local = dict(version=source.version, rank=profile["rank"], operators=roster(
        inputs["CharGrowthTable"], inputs["I18nTextTable_CN"], inputs["SkillPatchTable"], profile["rank"],
        relation_rules(source.cache, source.version, profile["rank"])))
    def cached_timeline(key):
        asset = f"SkillData/{key}.json"
        if asset not in source.assets["files"]:
            return None
        raw = source.read(asset, asset=True, cached_only=True)
        if raw is None:
            return None
        if raw.get("skillId") != key:
            raise ValueError(f"asset ID mismatch: {asset}")
        result = timeline(raw.get("actionGroupData", {}).get("timelineActions", []))
        if "durationFrame" in raw:
            result["durationFrame"] = raw["durationFrame"]
        return result

    attach_timing(local["operators"], cached_timeline, source.revision)
    local["gear"] = list(gear_catalog(inputs).values())
    encoded = json.dumps(local, ensure_ascii=False, indent=2).encode()
    source.commit()
    save(source.cache / "roster.json", encoded)


def refresh_error(error, offline, profile):
    if isinstance(error, DownloadError):
        if error.errno == 28:
            return "下载图鉴超时。请检查网络后重试。"
        if error.errno in (35, 60):
            return "无法验证图鉴服务器的安全连接。请检查系统时间和网络设置。"
        if error.errno == 22:
            return "图鉴服务器暂时无法提供所需文件。请稍后重试。"
        return "无法连接图鉴服务器。请检查网络或代理设置后重试。"
    if isinstance(error, FileNotFoundError) and error.filename == "curl":
        return "找不到 curl。请先安装 curl 并确保终端能运行它。"
    if isinstance(error, PermissionError) or getattr(error, "errno", None) == errno.EROFS:
        return "没有权限读写图鉴文件。请检查缓存目录和配置文件的权限。"
    if getattr(error, "errno", None) == errno.ENOSPC:
        return "磁盘空间不足。请腾出空间后重试。"
    if profile and (getattr(error, "filename", None) == str(profile) or isinstance(error, tomllib.TOMLDecodeError)):
        return "无法读取指定的配置。请检查 --profile 文件路径和 TOML 格式。"
    if offline:
        return "本地原始图鉴缺失或不完整。请联网运行 xaihi data refresh。"
    if isinstance(error, OSError):
        return "读写图鉴失败。请检查缓存目录是否可用。"
    return "图鉴数据校验失败。请检查指定版本和配置，或稍后重新下载。"


def main():
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, default=Path(".xaihi/ake"))
    parser.add_argument("--version")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--profile", type=Path)
    args = parser.parse_args()
    try:
        text = args.profile.read_text(encoding="utf-8") if args.profile else os.environ.get("XAIHI_DEFAULT_PROFILE")
        profile = catalog_profile() if text is None else tomllib.loads(text)
        source = Source(args.cache, args.version or profile.get("version"), args.offline)
        refresh(source, profile)
        print(f"AKEData version={source.version} shared={source.revision} "
              f"verified={len(source.used)} downloaded={source.downloaded} cache={args.cache}")
    except (KeyError, ValueError, TypeError, OSError) as error:
        if os.environ.get("XAIHI_DEBUG") == "1":
            raise
        parser.exit(1, "xaihi: " + refresh_error(error, args.offline, args.profile) + "\n")


if __name__ == "__main__":
    main()
