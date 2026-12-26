# 战斗内核分工与统一验收

xaihi 让 Agent 决定队伍、装备、允许改变的动作和玩家能接受的代价。标准版只接收外部战斗证据。一次实验只由一个内核结算。共同接口接收已经发生的事件或逐轮记录，按玩家的条件验收，并保留来源。

| 问题 | 交给谁 | 可得到的证据 |
| --- | --- | --- |
| 谁能触发谁，玩家持有什么 | xaihi 图鉴、持有名单、数据证据 | 技能描述、装备、条件和数据缺口 |
| 自定义时间段、合约假设、排队等待、命中时读取的状态 | 可选实验版，仅限已实现的包规则 | 可定位到命令与帧的语义事件、`explain`、`analyze`、`diff` |
| 实际项目中的技能分支、失衡替换、装备效果和编辑 | 独立 Endaxis 环境，在其支持范围内 | 项目与战斗回执，仍需和游戏实测区分 |
| 在给定范围内改周期、试插动作 | xaihi 实验工具 | 指定内核复跑后的候选、失败原因和偏移样本 |
| 每轮连携和操作量达标吗，技力是否下降 | xaihi 的 `review` | 同一组约束与带来源的 JSON 结论 |
| 固定其他请求时，哪个输入最容易断轴 | xaihi 的 `tolerance` | 单步连续余量、离散通过区间、两侧最近反例 |
| 需要多按一次换输出吗 | Agent 与玩家 | 原轴、可选变体与代价 |

## 标准版与可选实验版

```sh
# 以下两条只适用于独立构建的实验版
target/lab/release/xaihi review native --axis fixtures/axis/chain-ok.xai --cycles 3 --min-combos 2 --max-inputs 4
target/lab/release/xaihi review native --axis fixtures/axis/chain-miss.xai --min-combos 2

# 读取本地报告或标准输入，无需安装或执行 Endaxis
xaihi review endaxis --report report.json --min-combos 2 --max-switches 0 --no-sp-loss
xaihi review endaxis --report report.json --require-target-check --pretty
xaihi review endaxis --report - --rounds < search.json
```

- [实验版](lab.md)通过 `--features lab` 单独构建。`native` 使用原有包加载与 expected 模式。默认一轮，最多 100 轮。整轴以 `end` 为周期，跨轮保留资源、冷却、状态与请求队列。带一次性准备段时用 `analyze --cycles N --repeat-from ID`。原生模拟能力取决于包内动作和规则，查到图鉴条目不保证可模拟。
- `endaxis` 只读[本地适配器](../tools/endaxis/README.md)的 `loop.mjs` 输出，或成功的 `search.mjs` 中的 `winner`。单次复跑失败仍有战斗证据。未命中的搜索、试插摘要、编辑器存档和配队单都没有可验收的完整单次回执。需要查偏移试验时保留原始搜索报告。输入数据只做结构与一致性检查，无法认证来源或验证用户是否改写过报告。
- 不会因缺包、缺动作、格式错误或目标不支持而自动转用另一套内核。需要换环境时重新准备输入、确认假设并复跑。原生规则不会自动影响外部战斗。

## 读懂 xaihi.review.v1

命令完成验收时退出 0，包括发现战斗失败或条件不满足的情况。输入无效时退出非零。Agent 读取 `ok` 决定是否可用。

| 输出 | 含义 |
| --- | --- |
| `origin` | 后端与证据类型。原生带包 ID、契约与来源声明，导入带报告类型、旧版标记和木桩初始生命 |
| `origin.targetCheck` | `lifecycle` 启用了目标死亡，`dummy-hp` 检查训练目标血量，`unknown` 表示老报告不能证明目标全程有效 |
| `requireTargetCheck` | `--require-target-check` 要求存在上述目标证据。未知时保留执行结果，追加 `target check unavailable` 并令验收失败。已知死亡和血量耗尽始终失败 |
| `durationFrames` | 本次全部 `cycles` 轮的帧数，等于单轮 `period` 乘以轮数 |
| `executionOk`、`firstProblem`、`problemCount` | 该路径的执行检查。优先报告有明确帧号的最早问题。没有帧证据时保留空值 |
| `limits`、`violations`、`ok` | 按每轮独立检查最低连携消费、最多请求、最多切人，按原因合并失败轮次。执行和要求都通过才为真 |
| `planned`、`started`、`combos`、`damageCasts` | 整场请求、已起手、已消费连携和有伤害回执的动作数。起手可能被强制执行，有伤害回执也不能证明段数完整 |
| `switches` | 原生沿用 `evaluate` 的显式切人请求数。Endaxis 记录自动切人的回执数，自动切人不重复计入计划输入。旧报告缺失该值时返回 null，指定上限会报告证据不足 |
| `spDelta`、`lastDelta` | 整场技力净变化及最后两个轮末采样点的差值。单轮后者为 null。Endaxis 最终技力含结束帧，轮末采样在下一轮首帧之前 |
| `spDecline`、`noSpLoss` | 任一可用差值低于 −0.000001 时提示下降。仅显式指定 `--no-sp-loss` 时据此淘汰 |
| `period`、`fps`、`cycles`、`rounds` | 周期帧数、帧率和轮数。加 `--rounds` 可见明细。有限复跑不证明无限稳态 |

原生检查命令受理与动作能否在所属轮次结束前完成。Endaxis 适配器检查真实起手、技能身份、连携消费和资源等回执。两套规则有各自的观察边界。统一结果不做跨内核的伤害排名或事件拼接。

若收到死亡回执，`EnemyLifecycleChanged` 的 `reason` 为 `death`。不死木桩归零则标记 `TargetHpDepleted`，此时木桩仍可能接收动作，但生命差已不能衡量额外伤害。两者均无法通过固定目标的整段验收。旧报告保留原有检查结果，依赖目标有效性的结论须先重跑。不会把零次伤害当作死亡证据，纯辅助动作也可能没有伤害。

## 逐帧测操作余量

```sh
target/lab/release/xaihi tolerance native --axis fixtures/axis/chain-ok.xai --cycles 3 \
  --steps combo_c --radius 20 --min-combos 2
xaihi tolerance endaxis --report offsets.json --min-combos 2 --max-switches 0 --no-sp-loss
```

每次只移动一个动作，每一轮都给它相同偏移。其他定帧请求不动，战斗状态连续演进。禁止跨过或重合其他定帧请求、拆开同帧请求或越出周期，遇到这些边界记为 `ScheduleBoundary`。它表示实验限制，没有战斗判负证据。

- 原生要求显式 ID，移动目标必须是 `at=`，`when=ready` 会重新求值。含原轴共 `1 + 2 × 半径 × 动作数` 个位置，最多 4096，另受原生复跑工作量限制。
- 外部读取[逐帧样本](../tools/endaxis/README.md#逐帧偏移实验)或标准输入 `-`。单步样本使用 `xaihi.offsets.v1`，核对动作 ID 唯一、偏移连续、周期、轮数、计划数、初始技力和木桩生命等。同批报告的 `origin.endaxisData` 必须一致，旧报告全部缺失时保留兼容。无法认证样本来源或排除人为替换同条件报告。普通复跑和稀疏搜索结果无法推导连续区间。

两者复用 `review` 的约束和退出码。可加 `--pretty` 分行输出同一份 JSON。新版偏移报告的 `steps[].input` 标明移动的干员、动作类型和技能 ID。旧报告或实验版缺此信息时为 null。技能替换看 `firstProblem` 中的计划与实际动作，首个报错步骤可能和移动的步骤不同。读取 `xaihi.tolerance.v1` 时按下列顺序判断。

1. `baseline` 是原轴的完整验收结果。若原轴未通过，`ok=false`、`testedMargin=null`、`steps=[]`。先处理原轴问题。
2. 各步的 `early`、`late` 为从零偏移开始连续通过的帧数。`earlyFailure`、`lateFailure` 给出最近失败偏移与原因。为空只代表测到半径仍通过。`passingOffsets` 保留所有通过区间，端点均包含。更远处重新通过不能填平中间的失败帧。
3. `testedMargin` 是所有选中动作、两个方向的最小连续余量。`limitingSteps` 列出最先遇到边界的动作。原轴和指定半径内每个偏移均通过时，`ok=true`，此时没有观测到限制动作。
4. 按 `baseline.fps` 折算时间。结论仅限所测条件与轮数，不能推广到两步同时偏移、每轮随机误差、所有命中效果或实机表现。

上面的合成轴将第 10 帧的 C 连携移到第 9 至 27 帧都能完成三轮。移到第 8 帧时同帧命中还未开窗，第 28 帧窗口已过期。得到早 1 帧、晚 17 帧，对称余量 1 帧。

## 联合偏移验收

同一条 `tolerance endaxis` 命令也接受[联合样本](../tools/endaxis/README.md#多个动作一起偏移) `xaihi.grid.v1`。检查偏移向量均落在所声明的采样点、完整且不重复。返回 `xaihi.grid-review.v1`。先看 `baseline.ok`，失败时 `passedPoints` 为 null。通过时，`points` 含原轴，`passedPoints` 为通过的组合数，`scheduleBoundaries` 为无战斗回执的时序边界数。按 `steps` 顺序读取 `failedOffsets`。第一个失败组合的 `firstFailure` 按样本顺序给出，不表示离基线最近。此模式不提供连续余量或概率。

## Endaxis 许可与集成边界

本次核对的 [Endaxis 版本 8da86c2](https://github.com/Lieyuan621/Endaxis/tree/8da86c21f528c941fd6db22db1044ba19f884a18) 与当时的 main 相同。其 [README](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/README.md)、[贡献指南](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/CONTRIBUTING.md)和[战斗内核说明](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/packages/battle-kernel/README.md)说明了本地开发、独立会话和构建方式。未找到明确覆盖本项目第三方调用、改编或再分发的许可证。依赖包与 xaihi 自身的许可不能代替上游授权。

[GitHub 许可说明](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository)和[平台条款 D.5](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service#5-license-grant-to-other-users)说明了公开仓库和平台内使用的范围。具体使用还取决于权利人授权和适用法律。下面是 xaihi 的集成选择。

- Rust CLI 和原生模拟不依赖、不下载、不动态加载 Endaxis。仅验收报告时直接传 JSON。
- 独立适配器保留在 `tools/endaxis`。仅在有权使用的可信本地环境中按需运行。传入 `--source` 会执行上游内部模块，接口可能变化。进程隔离和署名本身不授予许可。
- xaihi 不随包提供上游源码、Wasm、生成定义、素材或渲染组件。导出的是玩家项目。公开分享示例时另核对其中数据、素材和玩家内容的权利。
- 在把该适配方式作为正式集成推广、托管服务或随包分发前，建议先向维护者确认本地调用范围、可用接口、项目与报告分享、署名方式和再分发范围。优先采用对方认可的独立接口。上游变动时按新版本重新核对许可和回归用例。

## 维护边界

- [研究模块](../crates/xaihi-core/src/research.rs)维护逐轮条件和技力趋势，[容错算法](../crates/xaihi-core/src/research/tolerance.rs)接收单次实验的成功或失败。两者均不依赖战斗实现、文件系统和 CLI。
- [观测转换](../crates/xaihi-cli/src/review/)负责验证报告、保留来源和执行错误。接入新后端时增加对应转换与回归样例。共同判定只能使用有证据的事实，缺失观测不补零。
- 新战斗机制只由外部战斗后端结算。原生规则实验要注明假设、适用范围和可复现的失败样例。
