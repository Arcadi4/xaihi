# 用源文件编译和验证战斗轴

以 [mimino.axis](../fixtures/rotation/mimino.axis) 为例，Agent 维护一份单轮计划。标准版读取本地图鉴，检查名称、部位、技能分支、时间和前置来源，生成既有的 `xaihi.team.v1`。可选的本地适配器执行 Endaxis，再把结果交给 xaihi-core 验收。标准版编译不执行源文件里的任何命令。

## 第一次运行

在仓库根目录构建 CLI。已有新版离线包时，给编译或回放命令加 `--bundle 文件.xaip`。使用已有的原表缓存时，先运行 `target/release/xaihi data refresh --offline`。首次准备数据见[导入说明](data/akedata.md)。

```sh
cargo build --locked --release -p xaihi-cli
axis=fixtures/rotation/mimino.axis
target/release/xaihi compile "$axis"
target/release/xaihi compile "$axis" --emit plan.json
target/release/xaihi compile "$axis" --emit plan.html
```

`compile -` 从标准输入读取。用 `--owned` 检查本地干员名单并将已设置的潜能写入配队 JSON。可用 `--cache 目录` 指定其他缓存。写文件只新建，已有文件会报错。用 `--emit -` 把配队单放进编译结果的 sheet 字段。JSON 和 HTML 都是静态计划。旧实验版的 `.xai` 保持原有语法和后端。

<a id="attack-data"></a>
## 给普攻连段补充时间轴

首次 `data refresh` 只取基础表格，可以直接编译 [mimino.axis](../fixtures/rotation/mimino.axis)。[auto.axis](../fixtures/rotation/auto.axis) 和 [tactics.axis](../fixtures/rotation/tactics.axis) 使用了 `米米诺/普攻 x5`，还需要对应的 SkillData。遇到 `E_CHAIN` 且提示缺段时，可以用[示例配置](../fixtures/rotation/attacks.toml)联网补齐这五段并重建索引。下面命令适用于便携版，在源码目录请把 `./xaihi` 换成 `target/release/xaihi`。

```sh
./xaihi data refresh --profile fixtures/rotation/attacks.toml
./xaihi compile fixtures/rotation/auto.axis
```

用其他干员时，先通过 `data roster --include 名字 --full` 查看技能 ID，复制该配置并替换干员及技能 ID。需要全图鉴时可选择 [--all-assets](xaip.md)，请求量明显更大。已有匹配版本的完整 XAIP 可直接用 `--bundle 文件.xaip`，无需再刷新。

## 正式验收与自动配装

在仓库内构建后使用 `xaihi run`。本机须有 Bun、仓库内的 `tools/endaxis` 和已构建的可信 Endaxis。单独复制 CLI 时，把 `tools/endaxis` 目录一起放到可执行文件旁。用 `--source` 指定后端源码目录，或显式配置环境变量 `XAIHI_ENDAXIS`。轴文件不会指定可执行程序或后端路径。没有这些条件时仍可离线编译、查询图鉴和复审已有回执。

```sh
target/release/xaihi run fixtures/rotation/auto.axis --source "$ENDAXIS" \
  --cycles 18 --hp 10000000 --candidates 8 \
  --lock chosen.axis --report battle.json --sheet resolved.json --project single.endaxis.json
target/release/xaihi run chosen.axis --source "$ENDAXIS" --cycles 18 --hp 10000000 --json
```

[自动配装示例](../fixtures/rotation/auto.axis)锁定米米诺的武器，其余 19 个槽位交给工具选择。

```text
gear 米米诺
  明日之星
  auto
gear 黎风 auto
gear 管理员 auto
gear 余烬 auto
optimize damage
```

- `compile` 允许未完成的草稿。`equipment` 给出已填、总计、待选槽位数和是否完整。`unassigned` 列出未声明配装的干员。`gear[].empty` 是空槽，`build.missing` 表示缺少装备词条证据。待选装备和待求解事件可用 `--emit -` 查看，不能直接导出文件。
- `run` 要求四人各有一把武器、一件护甲、一件护手、两件配件。未写 `auto` 的空槽会报 `E_GEAR`。指定的装备按槽锁定，后端返回的 20 个 ID 须与选中方案相同。复审轴报告时检查实际构筑，缺件会出现 `incomplete equipment`。独立 loop 报告没有配装证据时标为 unknown，仍可复审历史动作，不能证明满装。
- 自动候选取本地图鉴与后端的交集，筛选武器类型、部位和默认养成可穿戴等级。候选优先考虑武器稀有度、装备等级、主副属性、已有套装与干员元素，并分别改变武器、单人或整队的搭配。排序只用于选取有限样本。默认允许多人使用同款装备，不核实账号库存和精锻。`--owned` 会应用名单中明确设置的潜能，未设沿用 Endaxis 默认值。锁定的轴文件不含名单，复跑时使用同一名单与选项。库存有限时请逐人手选。
- 用一行 `optimize combo_rate skill_rate dps` 从左到右比较通过者。可用目标为连携/分钟、战技/分钟、秒伤、总掉血 `damage` 和周期帧数 `period`，仅周期取小。不同周期建议比较秒伤。相同得分保留首个候选。
- `--periods 840..960:30` 枚举起点加步长、不超过上限的周期，`--compare b.axis` 可重复指定同条件的其他动作方案。两者任一启用且没有显式目标时默认 `period dps`。所有候选共用 128 次预算。每个方案独立解析并连续回放，`--lock` 固定胜出周期。参见[指标口径](../skills/xaihi/rotation.md#比较循环)。
- 单轴固定周期时，只要有待补槽就默认启用 `optimize damage`。手选满装也可显式启用。先要求动作、事件和 `expect` 全部通过，再按同场景整场木桩掉血最大值选择，同分保留先试的组合。无目标且手选满装时仍取首个通过者。每次换装都重求事件、复跑指定轮数。更换条件后需复测。
- 默认最多 8 套，偏移组合较多时自动收窄。用 `--candidates N` 控制整队样本上限，实际套数乘偏移组合数至多 128。只报告已测候选中的最佳值。全部失败时没有赢家，错误摘要和可选回执保留诊断证据，不能把失败方案用于交付。
- 默认显示逐人装备、事件行号、首轮观测与输入帧、全程匹配次数、代表性尝试和首次错误。`--json` 的 `events` 汇总各条规则，`equipment` 列出装备名和 ID，`search` 包括通过数、选中的配装编号与偏移。完整报告 `axis.search.teams` 按队伍顺序保存槽位 ID，各次尝试的 `loadout` 从 1 开始。
- `--lock` 仅在通过后生成可复跑的轴，固定每个装备 ID、普攻输入和事件延迟，保留 `when`、`after` 与验收条件。回放相同结果需要使用相同后端、图鉴、木桩和轮数。`--sheet` 与 `--project` 是已定帧的单轮快照。所有文件路径都必须是新文件。


## 用事件安排动作

[完整事件轴](../fixtures/rotation/tactics.axis)和[固定帧轴](../fixtures/rotation/mimino.axis)使用同一套编译器。固定帧便于精确复现。已知某个动作要等开窗或命中时，可以把条件直接写下来。以下节选省略了部分配装。

```text
team 米米诺 黎风 管理员 余烬
gear 米米诺
  明日之星
  点剑微型滤芯
  点剑纤维护甲
  点剑战术手套
  点剑定位信标

expect
  combos >= 2
  inputs <= 15
  switches <= 1
  sp_delta >= 0
  require-target-check

rotation 905f
  0f 黎风/战技
  标记: 100f 米米诺/战技
  标记+120f 余烬/战技
  when 米米诺/连携.ready +30f..33f
    米米诺/连携
  after 米米诺/连携.hit +15f
    管理员/连携
  16s 米米诺/普攻 x5
  21s 米米诺/普攻 x5
  ? 余烬/连携 受击时择机发动
```

- 每个块按层级缩进，同级对齐。`rotation` 包含单轮所有动作，也可以沿用下文的 `period` 和顶层动作。两种布局二选一。每人只写一份 `gear`，块内每行一件，按装备数据分槽，配件按书写顺序入槽。
- `expect` 的前三项按轮检查，连携按窗口消费计数，输入按展开后参与回放的动作计数。`sp_delta >= N` 检查全程技力净变化，可用负数或小数。另可写 `no-sp-loss`，要求净值和可取得的最后两次轮末差均非负。`require-target-check` 要求后端提供目标检查证据。`W_EXPECT` 提示输入数量已与要求冲突。
- 锚点名称可用文字、数字和下划线，先定义再引用。`标记+120f` 相对于命名行的首个输入，中间插入其他动作也不会改变参照。`+12f` 始终跟随上一行最后一段，跨干员时提示 `W_RELATIVE`。尚未求出时点的事件行不能作固定时间参照。
- `普攻 x5` 从第一段展开五次输入，只能用于有固定时点且没指定分支的普攻。图鉴按技能时间轴中唯一的下一段和允许窗口生成候选间隔，取交集的中点向下取整。缺数据、歧义、超过段数会报 `E_CHAIN`。旧包可逐段写帧与分支，重建图鉴或 XAIP 后才能用新数据。其他干员可穿插在各段之间。同名档案只有在各段的 ID 或去掉档案前缀后的技能名、时点与窗口均一致时才能共用，导出时按后端实际干员核对每一段。
- `when 干员/连携.ready` 取从前一输入帧开始这个干员该技能新开的第一个窗口，块内只能写这次连携。`after 干员/动作.hit` 取指定输入第一次对当前目标造成伤害的回执。多次使用同一动作时，命名后写 `after 标记.hit`。命名一组普攻时指第一段。
- 每个事件只跟一个缩进动作，前面必须有固定输入。省略偏移表示同帧，回执顺序仍须先发生事件。时点不能越过相邻输入或落到下一轮。条件未发生会报 `E_EVENT`。只有末尾 `?` 是择机动作。备注不具备条件、循环或脚本语义。

```sh
axis=fixtures/rotation/tactics.axis
target/release/xaihi compile "$axis"
target/release/xaihi run "$axis" --source "$ENDAXIS" \
  --json --cycles 18 --hp 10000000 \
  --report events.json --project events.endaxis.json --sheet resolved.json
```

编译阶段 `pendingEvents` 标出待定数量，`steps[].wait` 保留事件与延迟，`frame` 为 null。此时可用 `--emit -` 读结构，直接输出 JSON 配队文件或 HTML 会报 `E_PENDING`。本地适配器逐段回放已确定的输入，用首轮回执求出一组固定时点，再整场连续复跑。每轮复核开窗与消费的窗口序号、来源动作、目标、延迟和起手顺序。任何一轮不符都会记录 `EventTimingMismatch`。导出的 `--sheet` 和 `--project` 只有固定时间，不会在实战中临时等事件。

`+30f..33f` 允许尝试 30 至 33 帧，含两端。多个范围按出现顺序从小到大组合，最多 128 组。只搜索显式声明的范围，按要求的全部轮数验收，本例手选满装且未指定优化目标，首个通过即停。摘要看 `search.winner`（事件行号对应帧数）和 `bindings`，完整报告看 `axis.search.attempts` 和 `axis.checks`。均未通过时保留首个可执行的失败结果，退出 2。全部无法排入单轮时退出 1。改动队伍、配装、轮数或验收条件后要重新求解。

### 自动普攻衔接

图鉴中的局部帧不一定等于战斗中经过的帧。首轮如有 `SkillInputCannotInterruptCurrentSkill`，且阻挡者恰为同组上一段，适配器回放到上一段，读取该次施放的 `SkillOperableBoundaryReached`。若空间足够，自动续段延后到可操作回执的下一帧，摘要和报告分别用 `adjustments` 和 `axis.adjustments` 记录调整。后续依赖该时点的相对输入同步延后。不会跨越其他输入、越过周期或移动显式绝对帧。无可用证据或没有空间时保留失败，手写分段不会自动延后。后续轮次也不会临时调整。

在下述版本的训练场中逐一让 36 个不同名字的干员主控，单轮 300 帧，首帧起手，无额外装备，每人仅打一次图鉴可确认的最长连续普攻。36 组均通过，共 160 段起手。其中 6 组共需要 7 次上述调整。此测试未覆盖多轮、配装或多干员穿插。

## 固定帧写法

```text
team 米米诺 黎风 管理员 余烬
period 905f
expect min-combos=2 max-inputs=15
gear 米米诺/明日之星/-/-/-/-

0f   黎风/战技
100f 米米诺/战技 给目标挂守备单元
+4s  余烬/战技
295f 米米诺/连携
414f 管理员/连携
16s  米米诺/普攻:attack1
+12f 米米诺/普攻:attack2
?    余烬/连携 受击时再决定
tip  连携条件未满足时先检查目标身上的状态
```

这是语法节选。可复跑的完整轴另有三条配装和八次普攻。UTF-8 文本每行一条语句，空行和从 `#` 起的注释忽略。行号从 1 开始，包含空行和注释。

| 写法 | 含义 |
| --- | --- |
| `team 甲 乙 丙 丁` | 恰好四个不同名字，首位主控。同名档案保留多个来源 ID |
| `combo-priority 乙 甲 丙 丁` | 可选。四人各一次，顺序仅用于同一优先段内的同帧连携。保留主控和轨道顺序，省略时沿用后端默认值 |
| `period 905f` | 单轮长度 1 至 18000 帧。输入在左闭右开区间 [0, period) 内 |
| `expect min-combos=2 max-inputs=15 max-switches=0 no-sp-loss require-target-check` | 可选一行。只填需要的约束。编译检查参数，复跑按原有 review 规则验收。连携指消费窗口的次数。技力检查包含全程净值与可用的最后两次轮末差 |
| `gear 人/武器/护甲/护手/配件/配件` | 每人一份，名称或完整 ID，草稿空位用 `-`。检查类型和部位，按穿戴者分别计件。没有核实账号持有件数或练度 |
| `0f`、`1.25s`、`+12f` | 帧数或秒数，正号相对上一个固定输入。每秒 30 帧，秒数最多三位小数，每次分别按最近帧取整，半帧向上。首步必须用绝对时间 |
| `甲/普攻:attack2` | 普攻、战技、连携、终结。可指定完整技能 ID，或在当前技能组中唯一的下划线后缀。省略时按后端默认分支。除普攻的 `xN` 外，动作后的文字作为备注 |
| `? 甲/连携` | 放在固定输入之后。仅写入手册，不参与固定回放。至少保留一个固定输入 |
| `tip 说明` | 可选的手册补救说明 |

编译成功返回 `xaihi.compile.v1`。同一干员同帧重复输入、时间倒序、装备不适配、分支不明确等问题会退出 1，标准错误带路径、行号和错误代码。程序接口用 `steps[].line` 定位源文件。遇到 `E_BRANCH` 可用 `data roster --include 名字 --full` 查原始技能 ID。

连携的 `triggerLines` 表示本轮较早的候选触发动作，`stateLines` 表示候选状态来源。已知时间按输入帧筛选，未定事件按前后顺序筛选，未解析普攻重击、命中帧、原有状态、层数、互斥分支或同帧先后。`missingInTeam` 和 `missingEarlier` 分别检查整个队伍与此前的固定输入。没有识别到完整候选路径时，`W_COMBO` 提醒检查原文、外部事件和跨轮状态。仅要求外部事件时，空来源列表是正常情况。编译成功不保证任何动作可实际发动。

## 装备证据

```sh
target/release/xaihi data roster --include 米米诺 --gear-options 点剑
target/release/xaihi data gear 明日之星 望乡 点剑战术手套 --rank 1
```

`data gear` 接受一项或多项精确名称或 ID。武器参考词条等级默认 1，统一用 `--rank` 调整，套装使用其指定技能等级。数值来自 SkillPatchTable 的 blackboard。只替换唯一、有限且格式明确的常量、乘积及 `1-系数`，不执行表达式。缺等级时效果为空，未解析时标记 `resolved=false`。属性字段保留上游单位与修饰类型。不要直接相加或将参考等级视为回放养成。

编译结果 `gear[].build.sets[].thresholdMet` 表示穿戴件数满足门槛。套装条件可能仍未触发。旧缓存与快照缺少被动证据时需重建。新增装备沿用表结构和已支持格式时只需刷新数据。

## 带行号的回放

此命令需要独立、可信且已构建的 [Endaxis 环境](../tools/endaxis/README.md)。只有显式给出的路径用于加载本地代码。回放不下载依赖。默认单轮，跨轮保留战斗状态，总时长最多 18000 帧。先测一轮，修首错后再加轮数。

```sh
target/release/xaihi run fixtures/rotation/mimino.axis \
  --json --source "$ENDAXIS" --cycles 18 --hp 10000000 \
  --report battle.json --project single.endaxis.json
```

- 退出 0 表示验收通过，2 表示战斗失败或未达 expect 条件，1 表示编译、后端或文件错误。前两种情况默认输出简报，指定 `--json` 时均输出 `xaihi.run.v1`。可加 `--owned`、`--cache` 或 `--bundle`。
- 看 `review.firstProblem` 的事件、全局帧与 `source.line`。输入 ID 可定位时，同时给出轮次和单轮输入帧。目标死亡等全局事件可能没有行号。若有 `nextObservedOpen`，它只表示同轮同技能之后观测到的窗口。改动输入可能改变后续事件。
- 看 `failedExpectationLine` 和 `review.violations` 区分动作失败与验收失败。检查 `skippedLines`。确认 `review.origin`、目标生命、`minSp`、`spDelta`、`lastDelta` 和自动切人。有限轮次不能证明无限循环。
- 可选的 `--project` 是单轮可编辑项目，供已有搜索和偏移工具使用。`--report` 为完整 loop 报告，额外附 `axis`。其中 `axis.endaxisProject` 是已展开全部轮次的项目 JSON 文本，可在 TUI 排轴页按 `e` 导出。该报告的顶层 ok 只表示执行检查，重审时需将 `axis.expect` 中的要求传给 `xaihi review endaxis`。命令摘要的顶层 ok 包含验收要求。
- `axis.builds` 记录后端实际构筑。默认采用该版本 Endaxis 的养成、零精锻、零初始终结能量和单敌训练场景。核对 `axis.observations.windows` 的 opened 与 consumed，按干员和窗口序号配对，技能阶段改变时另记实际消费的技能。`expired` 表示到期，`clearedBy` 指向使用时清除该窗口的同干员窗口。未见结局时保持未知。
- `axis.observations.buffs` 只收录有装备来源的 BuffApplied。`damage` 只保留后端注明装备来源或装备修正的伤害事件，使用 `source.line` 追溯动作。摘要 `gearDamageEvents` 是这些事件的数量。同一事件可能涉及多个修正，不据此分摊伤害。缺记录也不能证明被动无效。

## 追查触发和消耗

给 `run` 加 `--trace 轮次:动作行号[:段数]`。轮次、行号和展开的普攻段数从 1 开始。事件块请指定内部动作行，锁定后以新文件为准。若有多个候选，只诊断最终展示的那一场。没有任何一组通过时会取第一场有回执的回放，结论仅用于排错。

摘要的 `trace` 包括图鉴与回放等级、起手、连携调用、状态替换、消耗及逐击倍率。`lineage.history` 可追溯先前施放和层数，`hits[].entity.source` 可定位跨轮实体。完整报告 `axis.trace` 另含动作自身的条件、逐击修正和来源图。记录截断或事件流不一致时，命令报错且不写报告。已保存的普通报告无法还原未记录的条件调用。详见[战斗因果分析](combat-causality.md)。

[优先级示例](../fixtures/rotation/priority.axis)使用 `combo-priority` 改变同帧开窗次序。配队单的 `combo_priority` 使用名字，导入 Endaxis 时转换为 `battle.comboSkillPriority.operatorOrder` 的轨道 ID。`--lock`、`--sheet` 和 `--project` 均保留设置。单轮项目会使用本次 `--hp` 的木桩生命。

## 事件轴实测

在下面相同的图鉴、后端和训练条件下，米米诺两组普攻的相对帧为 0、14、35、59、94。固定开窗后 10 帧输入，前三轮通过，第 7 轮全局 6060 帧的第二组首段普攻变为处决。改成允许 30 至 33 帧后，30 帧未通过，31 帧通过，后两组未尝试。首轮从 263 帧开窗到 294 帧连携，313 帧首次命中后管理员在 328 帧连携。18 轮共 36 次事件核对，270 次起手，36 次连携消费，零切人，技力净增约 5.93。时点与下方固定帧轴有多处不同，不能用它们推算单项收益。

## 本地对照

使用 AKEData 1.7.2@12641590-7 与 Endaxis 8da86c21，单轮 905 帧，18 轮，木桩生命 1000 万。参照 [完整源文件](../fixtures/rotation/mimino.axis)，以下为本次离线后端结果。

| 仅变动一项 | 固定起手 | 连携消费 | 技力净变化 | 木桩掉血 | 验收 |
| --- | ---: | ---: | ---: | ---: | --- |
| 原轴 | 270 | 36 | +5.93 | 1,536,649 | 通过 |
| 米米诺连携从 295f 改为 221f | 270 | 18 | +3.45 | 1,441,663 | 第 1 轮第 14 行未开窗 |
| 米米诺从明日之星换为望乡 | 270 | 36 | +5.93 | 1,447,662 | 通过 |

原轴首轮米米诺的窗口在第 263 帧打开，于 295 帧消费。第 344 帧，明日之星的效果施加给四名角色。第 442 帧管理员的伤害记录引用了该武器的修正。换装差值包括两把武器的各项差异。未在客户端测量，也未验证其余装备或队伍优劣。

运行回归时可显式指定 `XAIHI_ENDAXIS` 和 `XAIHI_TEST_BUNDLE`，执行 `python3 -B -m unittest discover -s tools/ake -p test_compiler.py`。未提供这两个环境变量时，跳过实际后端用例。

本次全库兼容性检查覆盖 36 个名字、144 个默认动作、87 把可选武器和 291 件装备。另有两份管理员别名档案没有独立的后端角色，`chr_0027_tangtang_passive_0`、`chr_0040_sweetpie_passive_talent2` 两条技能 ID 未直接匹配。不能由此断言全部被动已结算。更新数据或后端后按[适配检查](../tools/endaxis/README.md)重新核对。
