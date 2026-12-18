# xaihi

面向 Agent 的《明日方舟：终末地》排轴模拟器。给定构筑、初始资源和动作请求，xaihi 逐帧验证**动作能否执行、谁触发了连携、哪里错过了窗口**。玩家和 Agent 决定配队与策略，CLI 提供可复查的证据。

当前为 Rust v1 core 基础版。可用合成数据验证通用机制，用佩丽卡单人参考输入研究时序。真实队伍的循环与伤害仍需客户端证据。

[分析命令与效果定义](docs/analysis.md) · [开发计划与验收](docs/plan.md) · [设计契约](docs/design.md) · [Agent 使用指南](skills/xaihi/SKILL.md) · [参考数据的来源与限制](docs/data/perlica-r9.md)

## 从构筑到改轴

```mermaid
flowchart LR
    P["TOML 数据包"] --> L["xaihi-pack 加载规则"]
    L --> B["构筑与动作事实"]
    A[".xai 构筑与请求"] --> V["CLI 解析与校验"]
    B --> V
    B --> I["inspect / equip preview"]
    V --> K["xaihi-core 逐帧模拟"]
    K --> E["语义事件记录"]
    E --> S["simulate 轨道与摘要"]
    E --> Q["analyze 定位问题"]
    E --> X["explain 追查原因"]
    Q --> R["Agent 调整请求"]
    X --> R
    R --> A
```

| 想回答的问题 | 入口 | 判断依据 |
| --- | --- | --- |
| 这套构筑能用哪些动作？ | `data show`、`inspect`、`equip preview` | 触发条件、消耗、有效冷却、装备攻击变化与数据来源 |
| 轴写对了吗？ | `validate` | 静态校验通过后，仍需模拟检查运行时条件 |
| 哪一段接不上？ | `analyze` | 触发链、未消费窗口、失败命令、资源区间 |
| 为什么没接上？ | `explain`、`simulate --from … --to …` | 对照触发帧、窗口结束帧、冷却和动作占用 |
| 能稳定循环吗？ | `analyze --cycles 5` | 逐轮核对资源、冷却和窗口；单次成功不足以证明稳定 |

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
- 数据包可声明主控终结一击（`main_final_strike`）或队友连携命中（`ally_combo_hit`）开启窗口。`data show` 和 `inspect` 展示包内来源说明。
- `simulate` 默认输出逐帧轨道表，可选摘要、报告和帧范围。相同输入和随机条件下可重复运行，轨道、解释和分析共用语义事件。
- 装备有效攻击按 `(基础攻击 + Σ attack_flat) × (1 + Σ attack_percent)` 计算。`equip preview` 比较替换前后的攻击和冷却，暂不计算套装效果。

## 快速使用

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

## 开发夹具与边界

- **方法与输入分离**：`crates/` 只实现通用方法（帧模拟、触发原语、数据加载、校验、输出投影），不包含干员/队伍/装备数值或推荐；`fixtures/packs`、`fixtures/axis`、`fixtures/expected`、`docs/data` 都是输入。新增数据优先只加输入文件；只有缺少通用机制时才改代码，并用合成输入补测试。
- `fixtures/packs/synthetic-core.toml` 是**开发夹具**，不是最终数据包格式，也不是游戏真值。数值全部是合成玩具数据。
- `fixtures/packs/perlica-r9.toml` 是手工参考切片，来源为社区 wiki/时序资料，未做客户端验证；已近似接入 `E` 的 Final Strike 条件/5 秒窗口、SP 上限和固定周期回复、C/E 的终结技能量回充，但 `C` 的异常效果、充能效率/特殊充能、SP 暂停/修正、武器/装备/天赋等未建模，不能据此声称真实最优轴或最终伤害。
- 最终 `.xpk` 数据包、真实数据导出/许可、Gate 0 仍未解决；`xaihi-pack` 的 `PackSource` 是后续替换的边界。
- 内核只实现 `timeline` 时钟域；其他时钟域在加载时报不支持。伤害使用攻击 × 系数 × 可选暴击的玩具管线，不实现完整乘区。
- 非主控 AI 普攻不建模；`M` 在本切片作为完整连段一次执行完，不建模输入缓冲、连招取消或原生 `X` 取消规则。
- 当前装备支持静态攻击、冷却和按命中触发的持有者状态与回充。完整条件 DSL、套装、取消、时钟变化和完整伤害乘区尚未实现。循环目前采用整轴或指定命令开始的有限重放。

## 目录

- `crates/xaihi-core`：无 I/O 的纯模拟内核与事件类型。
- `crates/xaihi-pack`：开发夹具加载与 `PackSource` 边界。
- `crates/xaihi-cli`：参数解析、`.xai` 解析、校验、输出投影。
- `skills/xaihi/SKILL.md`：agent 的基础使用与读表说明。
- `fixtures/packs`、`fixtures/axis`、`fixtures/expected`：输入层的数据包、轴和 golden（含合成与参考切片示例）。
- `docs/data/perlica-r9.md`：佩丽卡参考切片的来源、换算假设和未建模项。
