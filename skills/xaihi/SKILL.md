---
name: xaihi
description: 根据玩家干员、装备库存和操作偏好，使用 xaihi CLI 筛选队伍、配装、生成并验证终末地战斗轴，比较连携、增益、循环和操作余量。
---

# xaihi 配队与排轴

## 配队

先看玩家给出的条件。人数、持有、星级或禁用明确冲突时说明无解和最小改动。只提活动、没给规则时问活动名或词条原文。自拟规则直接用，未改动的机制按技能原文。

用 `xaihi data roster` 查本地图鉴。已有 `.xaip` 时可用 `xaihi --bundle 文件.xaip data roster`，不要混用 `--cache`。`data evidence` 仅供有包时查机制来源。缓存缺索引可试一次 `xaihi data refresh --offline`，不联网。

| 玩家提供的范围 | 追加参数 |
| --- | --- |
| 明确几名干员 | `--include 甲,乙 --compact`，只看连携可加 `--combo-only` |
| 星级加额外持有 | `--rarity 4,5 --include 甲,乙 --overview`，两者取并集 |
| 没重报完整名单 | `--owned --overview`，没建档再问。后续查自有队员保留 `--owned` |

- `--must 甲 --exclude 乙` 约束已有名单。同名只占一位。大名单按关键词初筛，再用 `--include 四人名单 --compact` 核对。截断只补缺失者。
- 玩家要求记住时，首次给持有范围加 `--save-owned`，后续单用 `--add 甲` 或 `--remove 乙`。错字候选不算持有，影响选人或写入才确认。临时借人用明确名单查询，不改档。
- 逐步核对资源、触发事件、手动施放、命中、消耗和得分。区分延迟或随机效果。日常默认零终结能量，优先生存、少切人。
- 给四人、主控、起手、失误补救和代价。只有文字依据就标明未模拟和必要前提，别保证能连上、循环或满分。

## 配装与导出

`--include 四人名单 --gear-options 点剑` 同时列出所有适配武器和名称含“点剑”的装备。只传一个片段或 `all`。按库存与穿戴等级分配，未知时只给候选。

`xaihi data roster --include 主控,甲,乙,丙 --step '主控/战技 起手' --step '甲/连携@择机 受击后' --tip '补救' --export team.html`

用真实姓名，动作选普攻、战技、连携或终结。常规步骤全部标秒（如 `战技@2.5`）或都不标，择机放最后。配装逐人加 `--loadout 干员/武器/护甲/护手/配件/配件`，空位用 `-`。交付 HTML 链接，结构化或转 Endaxis 用 JSON。

## 验证

已有回执直接查摘要，按需加 `--min-combos N --max-inputs N --max-switches N --no-sp-loss --require-target-check`。看 `ok` 判定，目标证据未知时无法保证全程有效。

- 战斗或搜索结果用 `xaihi review endaxis --report 文件 --pretty`。`damageCasts` 按产生伤害的动作计数。
- 偏移样本用 `xaihi tolerance endaxis --report 文件 --pretty`。先看基线，用 `steps[].input` 确认动作。联合偏移每步独立取值，整组偏移逐轮重复，只对实测点下结论。

要编辑、复跑或排循环，按需读 [rotation.md](rotation.md) 或运行 `xaihi guide`。只用可信本地 Endaxis 结算。旧 `.xai` 或合成实验见实验版 `xaihi lab-guide`。
