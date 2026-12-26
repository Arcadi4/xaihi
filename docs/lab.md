# 可选的规则实验版

这里保留原有的 `.xai`、TOML、XAIP 实验程序和合成回归。它们只验证规则包内部的假设。日常配队、外部战斗复核和容错研究使用[标准版](../README.md)。

在仓库根目录单独构建，避免覆盖标准版。

```sh
cargo build --release -p xaihi-cli --features lab --target-dir target/lab
target/lab/release/xaihi lab-guide
target/lab/release/xaihi review native --axis fixtures/axis/chain-ok.xai --cycles 3 --min-combos 2
target/lab/release/xaihi tolerance native --axis fixtures/axis/chain-ok.xai --steps combo_c --radius 20 --cycles 3 --min-combos 2
```

要生成旧参考程序，刷新和导入时均指定 `--profile tools/ake/perlica.toml`。未指定配置时只构建图鉴。下文的 `xaihi` 均指实验版。命令说明见[实验指南](../skills/xaihi/lab.md)。

## 破防连携

已有两名干员的 SkillData 缓存时，可单独构建[双人案例](../fixtures/physical/chain.xai)。若缺少缓存，先用 `xaihi data refresh --profile tools/ake/physical.toml` 补齐。

```sh
python3 -B tools/ake/import_ake.py --offline --profile tools/ake/physical.toml --out target/ake/physical
bundle=target/ake/physical/endfield.xaip
target/lab/release/xaihi --bundle "$bundle" data pool
target/lab/release/xaihi --bundle "$bundle" analyze --axis fixtures/physical/chain.xai --compact
```

在这份轴里，陈千语第四次战技于第 388 帧叠满破防，大潘第 389 帧起手，第 412 帧命中并清空四层。删去 `lift4` 后，连携一直未就绪。

AKEData 提供技能等级 9 的倍率、失衡值、消耗和冷却。[单文件配置](../tools/ake/physical.toml)以 DamageAction 起点和 exclusiveFrame 近似命中与占用，假设每次上挑叠一层、破防持续 450 帧、连携窗口 150 帧、猛击清空破防。攻击力统一设为 100，未计算额外猛击伤害或能量。此例仅验证触发顺序。

## 合成案例

给 Agent [技能说明](../skills/xaihi/lab.md)、可运行的 CLI、版本匹配的数据包，以及可用干员和装备件数。指定必带角色、初始资源、关卡限制和操作偏好。Agent 负责提出候选，工具复跑并报告不合条件的原因。数据不足时只给条件推演。

```sh
target/lab/release/xaihi data packs
target/lab/release/xaihi --pack chain-lab data pool --roster lead,link,follow,burst,steady --gear battery,plate
target/lab/release/xaihi evaluate --axis fixtures/axis/build-fast.xai --axis fixtures/axis/build-spaced.xai --axis fixtures/axis/build-retimed.xai --axis fixtures/axis/build-steady.xai --gear battery,plate --must lead,follow --actions M,C,E,U --min-combos 2 --min-gap 6 --deadline 38
```

四份合成轴同为 60 帧。fast 有同帧起手，spaced 拉开间隔后终结技错过增益。[retimed](../fixtures/axis/build-retimed.xai) 将战技前置，在保留最小间隔时恢复终结技覆盖。[steady](../fixtures/axis/build-steady.xai) 换用自回能队员，适用于没有 battery 的候选池。用 `analyze --axis 文件 --effects --focus ult_d --compact` 核查。PASS 只覆盖指定条件，不证明真实手操余量。省略库存参数表示不限制，明确无装备传 `--gear -`，多件同名装备重复写 ID。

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
target/lab/release/xaihi analyze --axis fixtures/axis/effects.xai --effects
target/lab/release/xaihi diff --old fixtures/axis/perlica-early.xai --new fixtures/axis/perlica-aligned.xai
target/lab/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --cycles 3
target/lab/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --timing m2 --range 467..601 --goal e2=706 --complete
```

第一条分析可看到增益覆盖 2/4 段。佩丽卡调整后单轮连携完整，连续复跑时第二轮 e1 受阻。第一轮保持 e2 在 706 帧起手的已测 m2 区间是 [468,600]。详见[案例、触发器配置和参考命中对照](analysis.md)。

## 一个可复现的改轴案例

目标是在 750 帧内让佩丽卡接两次连携。两份输入只改变第二段普攻 `m2` 的请求帧，保留相同的命令 ID、初始资源和结束帧。

```sh
cargo build -p xaihi-cli --features lab
for axis in fixtures/axis/perlica-{early,aligned}.xai; do
  target/debug/xaihi analyze --axis "$axis"
  for cmd in e1 m2 e2; do
    target/debug/xaihi explain --axis "$axis" --command "$cmd"
  done
done
```

| 输入 | m2 起手 | 第二个连携窗口 | e2 结果 | 结束能量 |
| --- | ---: | --- | --- | ---: |
| [提前触发](../fixtures/axis/perlica-early.xai) | 400 | [489, 639) | 未能起手 | 0 |
| [对齐冷却](../fixtures/axis/perlica-aligned.xai) | 580 | [669, 819) | 706 起手，731 结束 | 10 |

第一次连携在第 106 帧起手，冷却 600 帧，最早第 706 帧才能再用。提前触发时，窗口在冷却结束前 67 帧就已关闭。推迟普攻后，706 落在窗口内，两次连携均成功。

这里平均等待反而从 17 帧升至 27 帧，因为原来失败的第二次连携没有计入平均值。**先看目标动作是否完成，再比较等待时间。** 两组都从 65 能量起步，结束时均不足 65，连续复跑确认第二轮无法照搬。

## 核心能力与验收

- [合成验收轴](../fixtures/axis/acceptance.xai) 对应设计 §2.5，覆盖逐角色队列、主控切换、跨槽并发、多段命中、持续效果、固定反应、装备冷却和无法满足的请求。木桩记录生命、失衡与破防。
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
cargo test --workspace --all-features

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs validate --axis fixtures/axis/acceptance.xai
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs inspect --axis fixtures/axis/acceptance.xai
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs equip preview --axis fixtures/axis/acceptance.xai --slot A= --slot B=g_cd
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs analyze --axis fixtures/axis/perlica-basic.xai

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs validate --axis fixtures/axis/perlica-basic.xai
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs inspect --axis fixtures/axis/perlica-basic.xai
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs simulate --axis fixtures/axis/perlica-basic.xai --summary
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs explain --axis fixtures/axis/perlica-basic.xai --frame 89

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs simulate --axis fixtures/axis/acceptance.xai --summary

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs simulate --axis fixtures/axis/acceptance.xai --from 54 --to 92

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs explain --axis fixtures/axis/acceptance.xai --frame 25
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs explain --axis fixtures/axis/acceptance.xai --command m_b_before_switch

cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs --pack synthetic-core data list operators
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs --pack synthetic-core data show operator alpha
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs --pack synthetic-core data show gear g_cd
cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs --pack perlica-r9 data show operator perlica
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

## 配队与排轴验收

[Agent 使用说明](../skills/xaihi/lab.md) · [数据接入与时间段](pack-guide.md) · [合成题面](../fixtures/challenge/input/tasks.md)

`evaluate` 的筛选条件也可直接用于 `analyze --timing` 和 `analyze --cycles`。前者在求余量前逐帧筛选，后者检查跨轮间隔与每轮完成情况。任一筛选条件都会启用完整性检查。无筛选条件时保留原行为。

```sh
bash fixtures/challenge/check.sh
bash fixtures/challenge/check.sh --stage
```

第一条脚本命令检查合成参考轴。第二条把二进制、Skill 和题面数据复制到新的临时目录，输出目录路径。盲测时仅向独立 Agent 提供该目录，在其中使用 `./xaihi --pack-dir input`。从仓库根目录运行 `bash fixtures/challenge/check.sh /绝对路径/答案目录` 复测提交。脚本只核对可模拟条件，人工另查等级、玩家解释、备选对比、冲突识别，记录调用数、改轴次数和误报。
