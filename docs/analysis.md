# 排轴分析与复现实验

以下命令从仓库根目录运行。先执行 `cargo build --release -p xaihi-cli --features lab --target-dir target/lab`。这些分析使用 expected 模式。佩丽卡数据来自[社区参考切片](data/perlica-r9.md)，其余示例使用合成输入。

## 一次定位冷却冲突

```sh
target/lab/release/xaihi analyze --axis fixtures/axis/perlica-early.xai --compact
target/lab/release/xaihi explain --axis fixtures/axis/perlica-early.xai --command e2
```

第二个窗口由 m2 打开，有效区间为 [489,639)。e2 等待期间先遇到动作占用 [400,506)，再遇到冷却 [506,706)，最后在 [706,750) 无有效窗口。若冷却不变，窗口右端至少要到 707。移动请求后仍需重新验证占用与资源。

等待详情只记录队首每帧按检查顺序遇到的第一个阻塞。其他条件可能同时失败。定帧请求只检查一次。窗口未消费、没有更多请求、已受理但动作超出结束帧需要分别看待。

## 逐段核查增益

```sh
target/lab/release/xaihi analyze --axis fixtures/axis/effects.xai --effects
target/lab/release/xaihi --pack effect-lab data show gear relay
```

[合成包](../fixtures/packs/effect-lab.toml) 中，B 佩戴 relay。A 的 E 在 100 和 102 帧命中，按每次施法最多一次触发。B 的四次命中如下。

| 帧 | 当时状态 | 命中使用的攻击 |
| ---: | --- | ---: |
| 99 | 尚未施加 | 100 |
| 100 | A 先结算，B 已获增益 | 120 |
| 149 | 最后一个有效帧 | 120 |
| 150 | 输入前已到期 | 100 |

加 `--focus burst --compact` 可只看 burst 的命中与覆盖，仍读取完整状态历史。交换槽位后，同帧先结算接收者，覆盖变成 1/4。此处顺序来自模拟契约。效果报告按事件序号而非帧末快照归因。覆盖分母是持有者在模拟区间内实际命中的段数，分子是读取该攻击修正的段数。无命中显示 n/a。未完成动作的后续命中不在分母中。覆盖不代表等比例增伤。

### 新增装备的最小输入

以下片段分别属于已有的状态与装备定义。完整写法见合成包。

```toml
[[statuses]]
id = "boost"
name = "Boost"
max_stacks = 2
stack_policy = "stack"
duration_frames = 50
attack_percent = 0.2

[[gear]]
id = "relay"
name = "Relay"
trigger = { source="ally", action="E", status="boost", once_per_cast=true }
```

- 每件装备可定义一个命中触发器。source 取 self 或 ally，后者排除持有者。action 取已有动作码。操作作用于持有者，每次施加一层指定状态。
- 可选 requires_status 检查持有者已有状态，energy_gain 给持有者回充，cooldown 是该装备独立的冷却帧数。默认每次命中都可触发，内部冷却为零。once_per_cast 只限制成功触发次数。冷却和状态时长独立。
- 每次命中先取当前攻击并结算，再依次处理命中自带状态、装备触发、连携窗口和普通回充。同一持有者按装备列表顺序触发，后面的装备可以读取前面刚施加的状态。同一状态 ID 在同一目标上合并，last-source 只指最近更新，不能据此拆分各层贡献。
- 状态的 attack_flat 和 attack_percent 按层数加入与装备相同的加法池。基础攻击加固定值后乘以一加百分比之和，两项各自下限为零。静态预览不预测触发次数。伤害仍按攻击、系数和暴击因子相乘。效果报告中的 static 是静态装备生效后的值。
- 这些规则只覆盖有限命中触发与攻击修正。没有任意表达式、按技能筛选的伤害乘区或自定义施法快照。角色专属数据应放进包。

## 比较改动

```sh
target/lab/release/xaihi diff --old fixtures/axis/perlica-early.xai --new fixtures/axis/perlica-aligned.xai
```

在同一进程下重新解析并比较两份完整 Program，使用同一模拟器、契约与随机模式。构筑、主控、初始资源、目标、轴长不一致时拒绝直接比较。按显式 ID 对齐，自动 ID 会警告。默认列出首个变化的起手与汇总指标，加 `--details` 输出命令、资源变化、窗口、冷却、命中和状态等指标。不同的声明顺序也会标出。没有差异仅适用于已比较指标。没有跨版本存档比较。

## 连续复跑

```sh
target/lab/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --cycles 3
target/lab/release/xaihi analyze --axis fixtures/axis/effects.xai --cycles 5
```

同一世界连续执行 2–100 轮。默认周期为轴长。可加 `--repeat-from ID`，该命令须有 at，之前声明的请求只执行一次，周期是 end 减去该命令的起手请求帧。后续声明的定帧请求必须位于重复区间。每轮的 when=ready 最早在该轮起点参与检查。旧请求会继续阻塞队列。

逐轮检查 SP、能量、溢出、主控、剩余占用、计时器、状态、回复相位和木桩。边界快照取最后一帧结算后，剩余零帧的状态将在下一帧时钟阶段退出。跨界动作单列；first-failure 按轮次及声明顺序。只报告有限观察，不证明无限稳态。

佩丽卡第一轮结束剩余 556 帧 E 冷却，第二轮 e1 无法接入。合成轴五轮每轮消耗 5 SP，25 降至 0，第六轮 burst 失败。两者都能通过单轮校验。

## 指定目标的局部搜索

```sh
target/lab/release/xaihi analyze --axis fixtures/axis/perlica-aligned.xai --timing m2 --range 467..601 --goal e2=706 --complete
target/lab/release/xaihi analyze --axis fixtures/axis/effects.xai --timing relay --range 0..101 --goal burst=0 --buff boost --complete
```

仅移动一个 at 请求，要求轴上所有命令都有显式 ID。range 两端均包含，最多 4096 个候选。每次从初始状态重跑，保留所有成功区间。tested-slack 只适用于包含原始点的已测区间。目标要求移动命令成功且目标命令在指定帧起手。complete 另要求所有命令受理且动作不越界。buff 要求目标动作完整、至少命中一次、每次命中均读取该攻击修正。

第一例通过 [468,600] 共 133 个点。加 `--robust` 时，按左右余量中较小的一侧排序，534 帧两侧各有 66 帧已测余量。该值仅针对指定目标。第二例无解，50 帧的单次增益无法同时覆盖第 99 与 150 帧。预算按模拟帧数与指令数乘积估算，上限一亿，超限直接报错。局部区间无法证明全队最优，也无法估计玩家实际输入误差。

## 命中参考记录

```sh
target/lab/release/xaihi analyze --axis fixtures/axis/effects.xai --verify-hits fixtures/expected/effects.hits
```

读取[完整有序记录](../fixtures/expected/effects.hits)，首行指定包、帧率和 expected，随后每行给出帧、命令 ID、参考伤害、绝对误差。允许空行和 # 注释。首个缺失、多余、时序、顺序或数值偏差返回非零退出码。误差比较使用未格式化数值。

合成记录仅验证内部契约。单次随机暴击不能直接与期望值比较。真实实测需另存客户端版本、录制条件、时钟换算、构筑、暴击口径与误差理由。当前没有足够证据确认真实伤害公式、取消窗口或实战最优轴。
