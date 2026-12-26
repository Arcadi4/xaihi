# xaihi

面向 Agent 的《明日方舟：终末地》战斗研究与决策工具。玩家提出目标，Agent 根据持有名单与机制选择队伍、装备和打法。xaihi 用可复跑的实验回答**哪一轮会断、哪一步最怕按早、改动后要多切几次人**。

当前支持用合成队伍验证配装、连携与多轮排轴，另提供[陈千语与大潘的破防连携案例](#破防连携)和佩丽卡单人参考包。[独立 Agent 盲测](fixtures/challenge/runs/1214-01/README.md)覆盖日常、极限和禁装三种合成场景。真实队伍的循环与伤害仍需客户端验证。

[分析命令与效果定义](docs/analysis.md) · [开发计划与验收](docs/plan.md) · [设计契约](docs/design.md) · [Agent 使用指南](skills/xaihi/SKILL.md) · [参考数据的来源与限制](docs/data/perlica-r9.md)

## 分配战斗结算与研究任务

常规队伍的技能分支、装备效果和失衡替换优先交给支持这些机制的独立战斗内核。已有 Endaxis 报告时，直接离线读取。需要隔离一个触发条件、改变活动规则或追踪命中时状态时，用原生 Rust 模拟器和对应规则包。两条路径都用 xaihi 的研究内核验收约束、测量操作余量。详见[内核分工、证据边界与许可核对](docs/backends.md)。

```sh
xaihi review native --axis fixtures/axis/chain-ok.xai --cycles 3 --min-combos 2
xaihi review endaxis --report report.json --min-combos 2 --max-switches 0 --no-sp-loss
xaihi tolerance native --axis fixtures/axis/chain-ok.xai --steps combo_c --radius 20 --cycles 3 --min-combos 2
xaihi tolerance endaxis --report offsets.json --min-combos 2 --max-switches 0 --no-sp-loss
```

`review` 检查原轴。`tolerance` 把选中的动作逐个向前、向后移动，找出与原时点相连的通过区间。上面的合成轴中，C 的连携可早 1 帧、晚 17 帧。外部路径分别需要[单次报告或逐帧样本](tools/endaxis/README.md#连续复跑与循环检查)。读取报告无需 Bun、Endaxis 或网络。

## 单文件离线包

已有原始缓存时，用 Python 3.11+ 构建。首次使用见[数据刷新说明](docs/data/akedata.md)。将 CLI 和生成的 `endfield.xaip` 一起复制即可离线查名单。使用已有轴时还需对应的 `.xai` 文件。

```sh
cargo build --release --locked
python3 -B tools/ake/import_ake.py --offline
bundle=target/ake/generated/endfield.xaip
target/release/xaihi --bundle "$bundle" data roster --include 佩丽卡,弧光 --compact
target/release/xaihi --bundle "$bundle" data packs
target/release/xaihi --bundle "$bundle" data evidence skill/chr_0004_pelica_combo_skill
target/release/xaihi --bundle "$bundle" simulate --axis fixtures/axis/perlica-basic.xai
```

`--bundle` 由 Rust 直接读取，运行时无需 Python 或网络。图鉴覆盖面大于可模拟范围，默认构建只提供佩丽卡参考模拟。旧版 TOML 目录和 `.xai` 仍可直接使用。详见 [XAIP 格式与性能测量](docs/xaip.md)。

### 破防连携

已有两名干员的 SkillData 缓存时，可单独构建[双人案例](fixtures/physical/chain.xai)。省略 `--offline` 可在刷新时补齐缓存。

```sh
python3 -B tools/ake/import_ake.py --offline --profile tools/ake/physical.toml --out target/ake/physical
bundle=target/ake/physical/endfield.xaip
target/release/xaihi --bundle "$bundle" data pool
target/release/xaihi --bundle "$bundle" analyze --axis fixtures/physical/chain.xai --compact
```

在这份轴里，陈千语第四次战技于第 388 帧叠满破防，大潘第 389 帧起手，第 412 帧命中并清空四层。删去 `lift4` 后，连携一直未就绪。

AKEData 提供技能等级 9 的倍率、失衡值、消耗和冷却。[单文件配置](tools/ake/physical.toml)以 DamageAction 起点和 exclusiveFrame 近似命中与占用，假设每次上挑叠一层、破防持续 450 帧、连携窗口 150 帧、猛击清空破防。攻击力统一设为 100，未计算额外猛击伤害或能量。此例仅验证触发顺序。

## 让 Agent 配队与排轴

只要配队建议时，直接用本地索引筛选。以下示例选择全部五星，加上点名的干员，要求必带小刻。首次使用或升级旧索引时参见[刷新说明](docs/data/akedata.md)。

```sh
xaihi data roster --rarity 5 --include 管理员,洛茜,祀,小刻,洁尔佩塔 --must 小刻 --overview
xaihi data roster --include 小刻,洁尔佩塔,噗切娜,赛希 --compact
```

查询本地缓存使用 Python 3.11+，XAIP 可直接读取。先按关键词和连携初筛，再读候选人的完整战技、连携和终结技。用 `--must`、`--exclude` 标明必带或禁用，不会扩大持有范围。只看连携用 `--combo-only`。星级和点名取并集。同名记录归组展示，差异保留。技能说明适合选人，实际时序仍需模拟包验证。

### 让 Agent 记住名单、导出配队单

在同一工作目录里，可以对 Agent 说「记住我有全部四五星，还有管理员、黎风和余烬」，以后只说「我抽到骏卫了」「按我的名单组队，导出一张配队单」。

```sh
xaihi data roster --rarity 4,5 --include 管理员,黎风,余烬 --save-owned
xaihi data roster --add 骏卫
xaihi data roster --owned --names
xaihi data roster --owned --include 米米诺,黎风,管理员,余烬 \
  --step '米米诺/战技 先给目标挂上守备单元。' \
  --step '黎风/战技 对同一目标放战技，等最后一击打出倒地。' \
  --step '米米诺/连携 在挂着单元的目标倒地后发动。' \
  --step '管理员/连携 队友连携造成伤害后接上。' \
  --step '余烬/连携@择机 主控受击后按需治疗。' \
  --loadout '米米诺/明日之星/点剑纤维护甲/点剑战术手套/点剑微型滤芯/点剑定位信标' \
  --export team.html
```

`.xaihi/owned.txt` 每行一个名字，Git 默认忽略。星级在建档时展开，刷新数据不会自动获得新干员。首次保存不覆盖，后续用 `--add` / `--remove` 修改。带 `--owned` 时只在持有名单内筛选。普通 `--include` 遇到错字会提示相近名字并保留其余匹配，写入、必带和禁用要求精确匹配。

导出时四人中首位为主控。每条 `--step` 写「队员名/动作 可选备注」，支持普攻、战技、连携、终结。HTML 中点技能节点即可查看解析，打印时自动展开，浏览器可另存 PDF。

- 时间轴按干员分行、事件等距排列。默认只显示先后顺序。若有计划秒数，所有常规步骤都加时间，如 `黎风/战技@2.5`，按时间升序写。受击、救场等非固定动作放在末尾，用 `@择机`。这些标注来自玩家或 Agent，未做逐帧验证。
- 用 `xaihi data roster --include 米米诺 --gear-options 点剑` 查看适配武器和名称含“点剑”的装备。用 `all` 列出全部装备。旧缓存缺索引时运行 `xaihi data refresh --offline`。XAIP 直接使用包内图鉴。
- 每人一条 `--loadout`，用斜线分隔干员、武器、护甲、护手和两件配件。支持装备名或 ID，空位用 `-`。工具核对武器类型和装备部位，标注最低穿戴等级。配装仅为候选，未验证持有件数、实际等级或套装效果。
- 换成 `--export team.json` 输出同一份结构化数据。格式 `xaihi.team.v1` 记录数据版本、模拟标记、主控位置、四人编队与来源 ID、逐步操作和补救。步骤的 `slot` 对应编队位置，从 1 开始。可选字段 `at_seconds` 和 `situational` 分别表示计划秒数与择机动作。成员的 `loadout` 数组沿用命令中的五个槽位顺序。两种导出都不会覆盖已有文件。


### 导入 Endaxis

用[可选转换器](tools/endaxis/README.md)把上述配队 JSON 转成 Endaxis v4 项目，保留四条干员轨道、原生技能和已选装备。玩家只需在 Endaxis 导入生成的项目 JSON。转换环境另需 Bun 与有权使用且受信任的 Endaxis 本地源码。xaihi 不附带上游源码、游戏定义或 Wasm。

已有独立构建的 Endaxis 战斗内核时，可用[循环检查](tools/endaxis/README.md#连续复跑与循环检查)在同一场战斗中复跑多轮，定位资源不足、连携未就绪和技能替换，并导出带循环标记的项目。

周期还没定时，可用[循环搜索](tools/endaxis/README.md#循环搜索)试算一段帧数范围。它能延后首轮按早的战技或连携，并检查指定动作提前或延后时，多轮循环能否照常运转。搜索保留原队伍、配装和动作顺序。

想多打一段时，可用[试插动作](tools/endaxis/README.md#试插动作)比较指定干员、技能和时间范围。逐项报告能否衔接、是否额外切人和木桩掉血变化。Agent 根据玩家偏好决定是否采用，指定一个动作和帧数后才能导出。

需要配装或排轴时，Agent 按需读取[详细指南](skills/xaihi/rotation.md)。只分发入口文件时，配套 CLI 的 `xaihi guide` 也能离线打印全文。

给 Agent [技能说明](skills/xaihi/SKILL.md)、可运行的 CLI、版本匹配的数据包，以及可用干员和装备件数。指定必带角色、初始资源、关卡限制和操作偏好。Agent 负责提出候选，工具复跑并报告不合条件的原因。数据不足时只给条件推演。

```sh
cargo build --release -p xaihi-cli
target/release/xaihi data packs
target/release/xaihi --pack chain-lab data pool --roster lead,link,follow,burst,steady --gear battery,plate
target/release/xaihi evaluate --axis fixtures/axis/build-fast.xai --axis fixtures/axis/build-spaced.xai --axis fixtures/axis/build-retimed.xai --axis fixtures/axis/build-steady.xai --gear battery,plate --must lead,follow --actions M,C,E,U --min-combos 2 --min-gap 6 --deadline 38
```

四份合成轴同为 60 帧。fast 有同帧起手，spaced 拉开间隔后终结技错过增益。[retimed](fixtures/axis/build-retimed.xai) 将战技前置，在保留最小间隔时恢复终结技覆盖。[steady](fixtures/axis/build-steady.xai) 换用自回能队员，适用于没有 battery 的候选池。用 `analyze --axis 文件 --effects --focus ult_d --compact` 核查。PASS 只覆盖指定条件，不证明真实手操余量。省略库存参数表示不限制，明确无装备传 `--gear -`，多件同名装备重复写 ID。

## 从构筑到改轴

```mermaid
flowchart LR
    P["TOML 或 XAIP 数据包"] --> L["xaihi-pack 加载规则"]
    L --> B["构筑与动作事实"]
    A[".xai 构筑与请求"] --> V["CLI 解析与校验"]
    B --> V
    B --> I["inspect / equip preview"]
    V --> K["原生规则实验"]
    K --> E["语义事件记录"]
    E --> S["simulate 轨道与摘要"]
    E --> Q["analyze 定位问题"]
    E --> X["explain 追查原因"]
    E --> N["原生观测"]
    T["独立 Endaxis 环境"] --> F["复跑报告或逐帧样本"]
    F --> O["外部观测"]
    O --> B2["xaihi-core 研究模块<br/>条件验收与操作余量"]
    N --> B2
    B2 --> R
    Q --> R["Agent 调整请求"]
    X --> R
    R --> A
    R --> T
```

| 想回答的问题 | 入口 | 判断依据 |
| --- | --- | --- |
| 这套构筑能用哪些动作？ | `data show`、`inspect`、`equip preview` | 触发条件、消耗、有效冷却、装备攻击变化与数据来源 |
| 轴写对了吗？ | `validate` | 静态校验通过后，仍需模拟检查运行时条件 |
| 哪一段接不上？ | `analyze` | 触发链、未消费窗口、失败命令、资源区间 |
| 为什么没接上？ | `explain`、`simulate --from … --to …` | 对照触发帧、窗口结束帧、冷却和动作占用 |
| 在指定轮数内能循环吗？ | `review`、原生 `analyze --cycles 5` | 逐轮核对执行结果与玩家条件，保留最早的失败证据 |
| 连携早按半秒会怎样？ | `tolerance` | 结合报告帧率检查连续余量与最近失败位置 |

反复改轴时用 `analyze --axis <文件> --compact`，保留全部指标，省略固定说明和重复失败详情。资源从初始值开始统计，每次变化都计入极值，包括同帧回充前的低点。轨道显示帧末状态，可能看不到这个低点。

## 按问题选命令

```sh
cargo build --release -p xaihi-cli
target/release/xaihi analyze --axis fixtures/axis/effects.xai --effects
target/release/xaihi diff --old fixtures/axis/perlica-early.xai --new fixtures/axis/perlica-aligned.xai
target/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --cycles 3
target/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --timing m2 --range 467..601 --goal e2=706 --complete
```

第一条分析可看到增益覆盖 2/4 段。佩丽卡调整后单轮连携完整，连续复跑时第二轮 e1 受阻。第一轮保持 e2 在 706 帧起手的已测 m2 区间是 [468,600]。详见[案例、触发器配置和参考命中对照](docs/analysis.md)。

## 一个可复现的改轴案例

目标是在 750 帧内让佩丽卡接两次连携。两份输入只改变第二段普攻 `m2` 的请求帧，保留相同的命令 ID、初始资源和结束帧。

```sh
cargo build -p xaihi-cli
for axis in fixtures/axis/perlica-{early,aligned}.xai; do
  target/debug/xaihi analyze --axis "$axis"
  for cmd in e1 m2 e2; do
    target/debug/xaihi explain --axis "$axis" --command "$cmd"
  done
done
```

| 输入 | m2 起手 | 第二个连携窗口 | e2 结果 | 结束能量 |
| --- | ---: | --- | --- | ---: |
| [提前触发](fixtures/axis/perlica-early.xai) | 400 | [489, 639) | 未能起手 | 0 |
| [对齐冷却](fixtures/axis/perlica-aligned.xai) | 580 | [669, 819) | 706 起手，731 结束 | 10 |

第一次连携在第 106 帧起手，冷却 600 帧，最早第 706 帧才能再用。提前触发时，窗口在冷却结束前 67 帧就已关闭。推迟普攻后，706 落在窗口内，两次连携均成功。

这里平均等待反而从 17 帧升至 27 帧，因为原来失败的第二次连携没有计入平均值。**先看目标动作是否完成，再比较等待时间。** 两组都从 65 能量起步，结束时均不足 65，连续复跑确认第二轮无法照搬。

## 核心能力与验收

- [合成验收轴](fixtures/axis/acceptance.xai) 对应设计 §2.5，覆盖逐角色队列、主控切换、跨槽并发、多段命中、持续效果、固定反应、装备冷却和无法满足的请求。木桩记录生命、失衡与破防。
- 数据包可声明主控终结一击（`main_final_strike`）、队友连携命中（`ally_combo_hit`）或直接命中使敌方状态达到指定层数（`enemy_stacks_reached`）开启窗口。`data show` 和 `inspect` 展示包内来源说明。
- `simulate` 默认输出逐帧轨道表，可选摘要、报告和帧范围。相同输入和随机条件下可重复运行，轨道、解释和分析共用语义事件。
- 装备有效攻击按 `(基础攻击 + Σ attack_flat) × (1 + Σ attack_percent)` 计算。`equip preview` 比较替换前后的攻击和冷却，暂不计算套装效果。

## 快速使用

安装 [just](https://just.systems/) 后，在仓库根目录运行 `just` 查看命令。`just check` 检查格式、运行 Clippy 和工作区测试。`just validate` 和 `just simulate` 默认使用合成验收轴，也可指定轴文件：

```sh
just simulate fixtures/axis/perlica-basic.xai
just run --help
```

不使用 just 时，可直接运行 Cargo：

```sh
cargo test --workspace

cargo run -p xaihi-cli -- --pack-dir fixtures/packs validate --axis fixtures/axis/acceptance.xai
cargo run -p xaihi-cli -- --pack-dir fixtures/packs inspect --axis fixtures/axis/acceptance.xai
cargo run -p xaihi-cli -- --pack-dir fixtures/packs equip preview --axis fixtures/axis/acceptance.xai --slot A= --slot B=g_cd
cargo run -p xaihi-cli -- --pack-dir fixtures/packs analyze --axis fixtures/axis/perlica-basic.xai

cargo run -p xaihi-cli -- --pack-dir fixtures/packs validate --axis fixtures/axis/perlica-basic.xai
cargo run -p xaihi-cli -- --pack-dir fixtures/packs inspect --axis fixtures/axis/perlica-basic.xai
cargo run -p xaihi-cli -- --pack-dir fixtures/packs simulate --axis fixtures/axis/perlica-basic.xai --summary
cargo run -p xaihi-cli -- --pack-dir fixtures/packs explain --axis fixtures/axis/perlica-basic.xai --frame 89

cargo run -p xaihi-cli -- --pack-dir fixtures/packs simulate --axis fixtures/axis/acceptance.xai --summary

cargo run -p xaihi-cli -- --pack-dir fixtures/packs simulate --axis fixtures/axis/acceptance.xai --from 54 --to 92

cargo run -p xaihi-cli -- --pack-dir fixtures/packs explain --axis fixtures/axis/acceptance.xai --frame 25
cargo run -p xaihi-cli -- --pack-dir fixtures/packs explain --axis fixtures/axis/acceptance.xai --command m_b_before_switch

cargo run -p xaihi-cli -- --pack-dir fixtures/packs --pack synthetic-core data list operators
cargo run -p xaihi-cli -- --pack-dir fixtures/packs --pack synthetic-core data show operator alpha
cargo run -p xaihi-cli -- --pack-dir fixtures/packs --pack synthetic-core data show gear g_cd
cargo run -p xaihi-cli -- --pack-dir fixtures/packs --pack perlica-r9 data show operator perlica
```

省略 `--from/--to` 时轨道表输出 `[0, end)` 的全部帧。`--summary` 打印摘要；`--report <file>` 把摘要写入文件而不替换默认的轨道输出。随机模式默认 `expected`；`--mode seeded --seed <N>` 可复现带随机暴击的路径。

开发数据查找：`--pack-dir <DIR>`（或环境变量 `XAIHI_PACK_DIR`，默认 `fixtures/packs`）；目录中有多个包时，`data` 命令用 `--pack <ID>` 选择。轴命令使用轴里的 `pack` 声明。

## 退出码与诊断

- `0`：成功；运行期的非法命令会在命令结果和 explain 中报告，不让整个模拟失败。
- `1`：轴/数据包解析、加载或校验错误，以及无效的输出范围、随机标志等输入错误。
- `2`：内部模拟错误或 report 写入失败。

解析和校验错误带文件、行、列；`validate` 和 `inspect` 不运行模拟，后者只输出静态构筑与动作事实。

## 原生模拟器的开发夹具与边界

- **方法与输入分离**：`crates/` 只实现通用方法（帧模拟、触发原语、数据加载、校验、输出投影），不包含干员/队伍/装备数值或推荐；`fixtures/packs`、`fixtures/axis`、`fixtures/expected`、`docs/data` 都是输入。新增数据优先只加输入文件；只有缺少通用机制时才改代码，并用合成输入补测试。
- `fixtures/packs/synthetic-core.toml` 是**开发夹具**，不是最终数据包格式，也不是游戏真值。数值全部是合成玩具数据。
- `fixtures/packs/perlica-r9.toml` 是手工参考切片，来源为社区 wiki/时序资料，未做客户端验证；已近似接入 `E` 的 Final Strike 条件/5 秒窗口、SP 上限和固定周期回复、C/E 的终结技能量回充，但 `C` 的异常效果、充能效率/特殊充能、SP 暂停/修正、武器/装备/天赋等未建模，不能据此声称真实最优轴或最终伤害。
- 现有 TOML 与 `.xaip` 通过 `xaihi-pack` 加载。图鉴的更新与战斗机制验证独立进行。
- 内核只实现 `timeline` 时钟域；其他时钟域在加载时报不支持。伤害使用攻击 × 系数 × 可选暴击的玩具管线，不实现完整乘区。
- 非主控 AI 普攻不建模；`M` 在本切片作为完整连段一次执行完，不建模输入缓冲、连招取消或原生 `X` 取消规则。
- 当前装备支持静态攻击、冷却和按命中触发的持有者状态与回充。完整条件 DSL、套装、取消、角色独立时钟和完整伤害乘区尚未实现。循环目前采用整轴或指定命令开始的有限重放。

## 目录

- `crates/xaihi-core` 包含独立的 `research` 研究模块、原生规则模拟器与事件类型，均无 I/O。
- `crates/xaihi-pack`：开发夹具加载与 `PackSource` 边界。
- `crates/xaihi-cli`：参数解析、`.xai` 解析、校验、输出投影。
- `skills/xaihi/SKILL.md`：agent 的基础使用与读表说明。
- `fixtures/packs`、`fixtures/axis`、`fixtures/expected`：输入层的数据包、轴和 golden（含合成与参考切片示例）。
- `docs/data/perlica-r9.md`：佩丽卡参考切片的来源、换算假设和未建模项。


## 配队与排轴验收

[Agent 使用说明](skills/xaihi/SKILL.md) · [数据接入与时间段](docs/pack-guide.md) · [合成题面](fixtures/challenge/input/tasks.md)

`evaluate` 的筛选条件也可直接用于 `analyze --timing` 和 `analyze --cycles`。前者在求余量前逐帧筛选，后者检查跨轮间隔与每轮完成情况。任一筛选条件都会启用完整性检查。无筛选条件时保留原行为。

```sh
cargo build --release --locked
bash fixtures/challenge/check.sh
bash fixtures/challenge/check.sh --stage
```

第一条脚本命令检查合成参考轴。第二条把二进制、Skill 和题面数据复制到新的临时目录，输出目录路径。盲测时仅向独立 Agent 提供该目录，在其中使用 `./xaihi --pack-dir input`。从仓库根目录运行 `bash fixtures/challenge/check.sh /绝对路径/答案目录` 复测提交。脚本只核对可模拟条件，人工另查等级、玩家解释、备选对比、冲突识别，记录调用数、改轴次数和误报。

## 数据来源与致谢

感谢 [AKEData](https://github.com/NagiYume/AKEDatabase) 提供公开的[数据接口](https://github.com/NagiYume/AKEDatabase/blob/main/DATA_API.md)。xaihi 是独立的非官方项目，模拟规则和结果由本项目负责。

本项目的 [MIT 许可](LICENSE) 适用于 xaihi 自有代码。游戏配置、运行数据与图片的权利归鹰角网络及相关权利方所有，详见 [AKEData 免责声明](https://github.com/NagiYume/AKEDatabase#免责声明)。仓库不随附 AKEData 原始缓存或生成的数据包。

### 刷新本地数据

刷新需要 Python 3.11+ 和 curl。已有数据包的离线模拟只需要 xaihi。

运行 `xaihi data refresh` 按上游目录将当前所需的原始 JSON 缓存在 `.xaihi/ake/`。同步生成本地配队索引 `.xaihi/ake/roster.json`。用 `xaihi data refresh --offline` 离线校验并重建索引。刷新不修改 TOML 或 .xai。运行 `python3 -B tools/ake/import_ake.py --offline` 生成本地目录和佩丽卡混合参考包。用 `--pack-dir target/ake/generated/packs` 选择生成包。目录收录范围大于当前可模拟范围，详见[导入步骤、字段映射与实测缺口](docs/data/akedata.md)。
