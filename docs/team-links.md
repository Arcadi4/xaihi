# 数据驱动的队伍关联

## 日常查询

短名单直接查询一次。大名单先加 `--overview` 初筛，再点名确认候选。库存、同名、必带、排除等检查沿用 roster。

```sh
xaihi data roster --include 佩丽卡,弧光,艾维文娜,管理员
xaihi data roster --include 佩丽卡,弧光,艾维文娜,管理员 --links --combo-only
```

默认卡片在筛选后剩 2 到 6 个名字时附带连携分析。第一条命令同时考虑战技、连携与终结技。第二条只看连携之间的候选关系，仍保留重击、受击等外部事件。已经建档的用户可加 `--owned`。需要单人或更大范围的关系时显式用 `--links`。大量结果建议交给程序读取。关联分析不写入库存或配队单。

- 佩丽卡的连携可能让目标新进入导电，弧光据此具备一次候选触发事件。仅知道目标已有导电，不足以认定刚发生了进入事件。
- 对艾维文娜，导电只是状态来源之一。主控还要在同一目标具备条件时再次重击。5 秒来自导电时长，不可当作输入窗口。
- 管理员要求另一名干员的连携实际造成伤害。出现技能名、发动、命中和产生伤害需要分清。随机物品产生的伤害不能当作稳定来源。
- 多人名单只表示待选池。所有输出是单步候选，不能证明存在四人可行解、每轮都能触发或能得到指定分数。没有自动执行任何活动或战斗规则。状态冲突、循环依赖、资源与输入时序需由选定后端和回执核对。

## 新增干员

1. 新角色沿用上游格式和已知机制时，更新原表并执行 `xaihi data refresh`。若原表已在本地，执行 `xaihi data refresh --offline`。不需要改干员枚举、Skill、模拟模板或核心代码。
2. 用 `xaihi data roster --include 新人 --mechanics=gaps` 检查缺口。用 `--mechanics=json` 查看对应等级、技能组 ID、术语、原文、分型和事实。将新人和一个来源一起查询，再排除该来源，检查有无误判。
3. 如需独立快照，运行 `python3 -B tools/ake/import_ake.py --offline --out target/ake/new`。在同样缓存上比较 `xaihi --bundle target/ake/new/endfield.xaip data roster --include 名单 --links=json` 和缓存查询。既有 XAIP 不会随刷新改写。

触发句或效果不够明确时，可以在缓存根目录放置可选的 `mechanism-facts.json`，再离线刷新或重建包。它是普通 JSON 数据。以下虚构示例只用于说明格式，版本、等级、原文、ID 都要换成实际值。完整可运行例子见[新增干员回归](../tools/ake/test_relations.py)。

```json
{
  "version": "fixture",
  "rank": 9,
  "families": {"示例状态类": ["新印记"]},
  "entries": [
    {
      "id": "example_combo",
      "description": "目标身上出现异象。未施加新印记。",
      "source": "fixture",
      "events": [{"event": "enter", "state": ["新印记"]}]
    }
  ]
}
```

`families` 可给状态集合增加成员，不会把属于同一集合的不同状态当作彼此等价。每条补充记录作用于一个技能组的公共段或特定分型。用该组首个技能 ID，分型另填 `conditionId`。填写可复查的 `source` 和该段未替换占位符的纯文本 `description`。提供的 `events` 或 `outputs` 整列替换自动提取的对应部分，省略的部分继续自动提取。空列表可撤销误判。补充数据不能设置伤害数值、冷却或结算脚本。版本或等级不同、原文不符、来源缺失、重复或无法匹配时拒绝构建。已有索引保留到刷新成功。跨版本请先复核补充数据。

## 事实及匹配约定

[导入器](../tools/ake/relations.py)读取[通用词表和句式](../tools/ake/relations.toml)，按技能组生成 `facts[]`。结构化等级表直接提供各分支基础参数。只有明确对应单个分支、分型和上游标题时才把时长附在效果上。可用的已校验技能资产另附 `timing.byId`，只保留启用的顶层伤害、发射弹体和资源动作。未缓存的资产不会因普通查询而下载。弹体发射帧和命中帧不等价。

- `events` 各项为替代条件。事件包括主控重击 `heavy`、处决 `execute`、受击 `attacked`、其他干员连携伤害 `otherComboDamage`、施加 `apply`、进入 `enter`、消耗 `consume`、吸收 `absorb`、爆发伤害 `burst`、同时存在 `joint`、次数耗尽 `depleted`、已满 `full`、失衡 `stagger` 和失衡节点 `breakpoint`。
- `state` 是事件涉及的状态列表，默认取任一，`joint` 要求全部。另用 `needs` 表示同目标需已有任一状态，`absent` 表示列出的状态均不得存在。层数 `stacks` 和额外门槛 `gate` 保留为字符串。查询列出条件，不会假定门槛满足。
- `outputs` 各项的 `event` 可为 `apply`、`consume`、`absorb`、`damage`、`burst`、`heal`。`state` 为术语名称。可用布尔值 `conditional`、`random`、`delayed` 及秒数字符串 `seconds`。自动提取保留原文 UTF-8 字节位置。未标出风险不保证无条件或必定生效。
- [关联匹配](../crates/xaihi-pack/src/relations.rs)不识别具体干员。按事件和状态匹配同一份筛选结果，排除同名替代形态互相供给、同一连携自触发及互斥分型。在 `--links=json` 中，每个 `combos[].alternatives[]` 都有触发候选 `triggers`、状态提供者 `prerequisites`、未找到的来源 `missing`。来源没有被识别不能证明不存在。事件未识别时保留原句和空的 `alternatives`。旧档案没有关联记录时列入 `incomplete`。同名的不同档案保留独立 ID。
- 这是带证据位置的文本匹配。通用规则只识别明确句式和标注术语，仍可能遗漏、错分条件作用范围或效果归属。缺少数据时保留未知。常见新句式可集中扩展导入规则，发行 CLI 内嵌的规则随构建更新。新增真正不同的事件语义时再扩展匹配器。装备被动和实战逐帧结算不在本层范围内。

当前样本覆盖、原题调用次数与残留误判见[队伍关联六题盲测](team-evaluation-p3.md)。

选好候选后，可把每个输入写进[轴源文件](rotation-compiler.md)。编译器会按当前行之前的固定输入再次检查候选来源。装备词条和后端实际使用的修正分别由 `data gear` 和回放回执提供。
