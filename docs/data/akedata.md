# AKEData 导入与覆盖边界

[上游调用指南](https://github.com/NagiYume/AKEDatabase/blob/main/DATA_API.md) · [版本清单](https://data.akedata.wiki/manifest.json) · [资产索引](https://data.akedata.wiki/asset-sync-index.json)

使用 Python 3.11+ 与 curl。默认跟随 manifest.latest，在线运行刷新清单，按大小和 MD5 复用文件。首次下载约 57 MiB。保持原始数据与生成物在忽略目录中，发布前另核对上游使用范围。

```sh
cargo build --release --locked
target/release/xaihi data refresh
target/release/xaihi data refresh --offline
python3 -B tools/ake/import_ake.py --offline
target/release/xaihi --bundle target/ake/generated/endfield.xaip data evidence summary
python3 -B -m unittest discover -s tools/ake
```

## 刷新范围

`xaihi init` 默认在用户级缓存目录初始化图鉴，已有索引时读取并检查干员和装备。Linux/macOS 默认路径为 `~/.cache/xaihi/ake/`，Windows 为 `%LOCALAPPDATA%\xaihi\ake\`。用 `init --offline` 禁止首次联网。已有损坏索引时需要显式刷新。

`data refresh` 默认刷新用户级缓存，不改模拟包、轴和其他文件格式。用 `--cache` 可指定另一目录。原样保存 manifest.json、asset-sync-index.json、public/.../TableCfg/ 下的八张表和 public/Json/ 下映射引用的 SkillData、BuffData。默认只拉清单与八张表，不需要任何参考干员的模拟脚本。[普攻连段的时间轴](../rotation-compiler.md#attack-data)需单独获取。只有显式指定 `--profile` 才额外读取映射中的技能与效果资源。每次联网重新获取两份清单，downloaded 仅统计重新下载的数据文件。下载或校验失败时不发布待写入内容。文件逐个替换，请勿并发写入同一缓存。

刷新与离线导入可传相同的 --cache、--profile 和 --version。优先级为命令行版本、配置中的 version、清单最新版本。历史版本若只在刷新时指定，离线导入也需显式传入。日常本地查询不会自动联网。

## 本地配队查询

已有旧索引时执行一次 `xaihi data refresh --offline` 补齐星级、属性、职业及武器类型。没有缓存时先联网刷新一次。查询不联网，也不会写入缓存。持有名单默认在 Linux/macOS 的 `~/.config/xaihi/owned.txt`，Windows 的 `%APPDATA%\xaihi\owned.txt`。旧工作区名单会在 `xaihi init` 时复制到用户级位置，原件保留。

```sh
xaihi data roster --rarity 4,5 --include 管理员,洛茜
xaihi data roster --include chr_0004_pelica
xaihi data roster --rarity 5 --include 小刻,洁尔佩塔 --must 小刻 --exclude 昼雪 --overview
xaihi data roster --include 佩丽卡,艾维文娜 --combo-only
```

可以指定 --cache 覆盖默认缓存目录。星级和额外姓名或 ID 取并集，未指定条件时显示全部。名字精确匹配，同名记录按资料和技能说明归组。加 `--full` 可查看普攻、技能名称、职业与武器枚举。每条技能说明保留触发前提，避免仅凭“治疗”等关键词推断稳定性。

--must 与 --exclude 接收逗号分隔的姓名。先用 --rarity 和 --include 指定持有池，必带不会扩大它。未指定持有池时范围是全图鉴。必带缺失、必带与禁用冲突、必带超过四位、未知姓名会报错。查询允许少于四人，方便单独查技能。星级人数上限和最终四人约束仍由选队者核对。

大名单可用 --overview 查看完整连携说明和战技、终结技的部分关键词。关键词仅表示原文出现过，可能附有条件，遗漏也不等于没有。选定后用 --include 四个名字 查完整技能说明。--combo-only 只看连携，和 --overview 互斥。

## 技能机制

普通配队用 `data roster --include 名单`。2 到 6 个名字会自动列出候选联动。只看关系用 `--links`，分析程序用 `--links=json`。已有缓存或包缺少关联数据时可按[队伍关联说明](../team-links.md)重建。


默认卡片显示战技、连携、终结技和常用的时间、概率、技力参数。需要普攻和来源 ID 时用 `--full`。旧的 `--compact` 与 `--mechanics` 调用仍可读默认卡片。缓存和新 XAIP 共用卡片生成器。旧包保留生成时的文字，更新缓存后还需重新导入。

```sh
xaihi --bundle "$bundle" data roster --include 佩丽卡 --full
xaihi --bundle "$bundle" data evidence skill/技能ID
```

导入时按技能 ID 和等级唯一匹配补丁。仅当所有分支的数值一致且格式已知时替换占位符。连携以明确的“可以发动。”分隔，复合前提保留整句。明确列出的随机追加与前文分开。未量化的延迟、面板变量和缺失参数保留未知。条件、命中和生效时间仍需结合战斗回执验证。

排查导入问题时可在同一查询加 `--mechanics=json` 读取非普攻记录，或加 `--mechanics=gaps` 按档案汇总已发现的缺口。可配合 `--combo-only`，不用于写入、导出或初筛。JSON 的 `operators[].variants[].skills[]` 直接沿用图鉴字段。

- `type`、`ids` 和按相同顺序排列的 `stats` 保留各分支数值。`stats[].parameters` 保留上游标题、值与 conditionId。
- `description` 为未替换的纯文本，`terms[].offset` 按该段 UTF-8 字节计。`bindings` 记录替换值。公共说明和 `modes[]` 各自保留可识别的 `trigger` 和按原文分行的 `effects`，其中 `choices` 是明确列出的随机选项。缺少触发字段不能推断为无条件。
- `facts[]` 保留公共说明和分型各自的触发事件、前提、效果候选及来源。默认只解析能匹配完整触发句的规则。已有并且校验通过的技能资产还会提供 `timing.byId` 中的顶层动作帧与条件。普通查询全程离线。
- `timing.stateOpsById` 分技能 ID 保留启用的状态检查、读写、结束和黑板运算。路径从时间段下标、动作下标开始，后接条件或分支名及内层下标，均从 0 开始。`gates` 保留主控和守卫限制。任一分支都只是静态可能性。完整 XAIP 的 `data evidence skill/技能ID` 可查 `stateOps`，含已缓存的普攻。见[与回放对读的方法](../combat-causality.md)。
- `gaps` 只列已识别的缺口。旧索引可用 `data refresh --offline` 从原表重建。

## 怎样读输出

- `target/ake/generated/endfield.xaip` 由 import_ake.py 从同一组已校验输入构建，默认包含名单、目录和来源报告，`programs` 为空。见 [XAIP v1](../xaip.md)。单独刷新原始缓存不会修改已生成的快照。

- `<cache>/roster.json` 由 refresh 在本地生成，含版本、干员 ID、中文名称、技能组类型、说明与技能 ID。默认 `<cache>` 为用户级缓存目录，`--offline` 也可重建。技能组类型 0、1、2、3 在当前映射中分别对应普攻、战技、终结技、连携技。保留数值占位符，缺失说明留空。仅供筛选，不能证明具体轴成立。
- 冷却（秒）与消耗取自 SkillPatchTable，等级取刷新配置的 rank。按技能组 ID 列表顺序用斜线分隔，详细模式会列出每段 ID。零值只对应当前分支。例如当前等级 9 的洛茜连携为 15 秒和 0 秒，不能据此推断整组可无冷却重复。旧索引仍可读说明，缺失或不唯一的补丁显示未知。用 data refresh --offline 可从已有原表重建。

- `target/ake/generated/catalog.json` 按原始 ID 索引干员、指定等级技能参数、武器、装备和套装。保留原始枚举与黑板键。语言表 ID 可超出 JavaScript 安全整数范围，读取原表时保留整数精度。
- `target/ake/generated/report.json` 记录 TableCfg 版本、共享索引修订、实际使用文件及 MD5、配置、技能补丁与时序证据。TableCfg 固定版本不锁定共享资产。需要重放旧结果时一并保留 cache，使用 --offline。另一个版本应使用独立的 --cache 和 --out 目录。
- 仅在使用 `--profile tools/ake/perlica.toml` 时生成 `target/ake/generated/packs/perlica-r9.toml`。使用[实验版](../lab.md)加载。须指定 --pack-dir，省略时仍使用仓库旧参考包。两者保留同一 pack_id 以复用相同轴，勿放在同一目录。
- 上游快照中 38 条成长记录关联 391 个不同技能 ID，均找到等级 9 补丁和 SkillData 索引项。另有 88 条武器记录、291 条装备记录、24 个套装。数量包含变体等原始记录，不推断可玩数量。旧佩丽卡配置额外拉取映射用到的 7 个 SkillData 和 1 个 BuffData 正文。

## 旧实验程序的映射

本节仅供复现实验。新增图鉴干员无需执行本节操作。标准版不依赖程序表，也不会执行这些映射。

优先复制[单文件配置](../../tools/ake/physical.toml)，用 `--profile` 指定。新增一个只验证战技直接命中的秋栗，可在文件末尾追加以下内容。

```toml
[[operators]]
id = "karin"
source_id = "chr_0019_karin"
attack = 100.0
actions = [{ code = "C", single_hit = {} }]
```

`id` 供轴引用，`source_id` 对应 CharGrowthTable。这里的 100 是测试攻击力。每个动作默认匹配对应技能组的唯一技能。多个候选时，在动作内写 `skill_ids = ["具体技能ID"]`。刷新与导入共用这份映射。

`single_hit` 明确选择近似时序，仅用于已核对的 30 FPS 单次直接命中。导入器检查顶层 DamageAction、主控限制、投射物和倍率字段，按起始帧与 exclusiveFrame 估算命中与占用。可在表内补 `statuses` 或 `consume_enemy`。仍需人工核对目标、触发条件、能量和额外效果。多段或特殊时序改用 `segments`，按段填写 `skill_ids`。特殊倍率需要先核对计算规则，手填时序不会改变倍率公式。

### 兼容独立模板

复制 [perlica.toml](../../tools/ake/perlica.toml)，使用 --profile 指定新配置。template 路径相对于配置文件，提供经核对的基础面板、事件时序、动作分段、命中次数、触发条件与恢复规则。version 必须匹配上游清单，rank 指定技能等级。同步核对模板等级、包名与备注。

每个模板干员建立 [operators.模板ID]，id 填 CharGrowthTable 键。M、C、E、U 的数组按模板段顺序引用 skillIdList 的具体成员。绑定校验技能归属、组别、段数和等级。仅适用于同段每次命中使用同一 atk_scale 的模板。按段内每次命中写入 atk_scale 和可用的 poise。冷却按秒乘模板 fps，C 的 costType 1 映射技力，U 的 costType 0 映射能量。特殊倍率、不同命中系数、变体、资源机制及多段共享失衡值需要单独核实，不能直接套用。buffs 仅收集证据。

## 佩丽卡对照

版本 1.7.2@12641590-7，等级 9，使用 [旧参考轴](../../fixtures/axis/perlica-basic.xai)。旧包普攻第二段每击 0.54、第三段每击 0.67，与展示值相同。上游单击 atk_scale 分别约 0.27 和 0.22。沿用模板的两击与三击后，整轴预计伤害由 6599.34 变成 5454。第三段 0.22 × 3 与展示值 0.67 仍有差异，需查投射物命中与取整，不能当作客户端实测。

战技 durationFrame 为 155，exclusiveFrame 为 30，模板占用为 28 帧。保留三者各自的意义，暂不把任一原始字段直接当作输入锁。未执行共享技能动作图、Buff 条件或装备被动。后续先校对命中事件、时间单位和实际锁定边界，再开放其他干员的可模拟构筑。
