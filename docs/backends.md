# 战斗内核分工与统一验收

xaihi 让 Agent 决定队伍、装备、允许改变的动作和玩家能接受的代价。一次实验只由一个内核结算。共同接口接收已经发生的事件或逐轮记录，按玩家的条件验收，并保留来源。

| 问题 | 交给谁 | 可得到的证据 |
| --- | --- | --- |
| 谁能触发谁，玩家持有什么 | xaihi 图鉴、持有名单、数据证据 | 技能描述、装备、条件和数据缺口 |
| 自定义时间段、合约假设、排队等待、命中时读取的状态 | 原生 Rust 内核，用已实现的包规则 | 可定位到命令与帧的语义事件、`explain`、`analyze`、`diff` |
| 实际项目中的技能分支、失衡替换、装备效果和编辑 | 独立 Endaxis 环境，在其支持范围内 | 项目与战斗回执，仍需和游戏实测区分 |
| 在给定范围内改周期、试插动作 | xaihi 实验工具 | 指定内核复跑后的候选、失败原因和偏移样本 |
| 每轮连携和操作量达标吗，技力是否下降 | xaihi 的 `review` | 同一组约束与带来源的 JSON 结论 |
| 需要多按一次换输出吗 | Agent 与玩家 | 原轴、可选变体与代价 |

## 两个入口

```sh
# 原生合成用例，在同一场战斗中重复整轴
xaihi review native --axis fixtures/axis/chain-ok.xai --cycles 3 --min-combos 2 --max-inputs 4
xaihi review native --axis fixtures/axis/chain-miss.xai --min-combos 2

# 读取本地报告或标准输入，无需安装或执行 Endaxis
xaihi review endaxis --report report.json --min-combos 2 --max-switches 0 --no-sp-loss
xaihi review endaxis --report - --rounds < search.json
```

- `native` 使用原有包加载与 expected 模式。默认一轮，最多 100 轮。整轴以 `end` 为周期，跨轮保留资源、冷却、状态与请求队列。带一次性准备段时用 `analyze --cycles N --repeat-from ID`。原生模拟能力取决于包内动作和规则，查到图鉴条目不保证可模拟。
- `endaxis` 只读[本地适配器](../tools/endaxis/README.md)的 `loop.mjs` 输出，或成功的 `search.mjs` 中的 `winner`。单次复跑失败仍有战斗证据。未命中的搜索、试插摘要、编辑器存档和配队单都没有可验收的完整单次回执。需要查偏移试验时保留原始搜索报告。输入数据只做结构与一致性检查，无法认证来源或验证用户是否改写过报告。
- 不会因缺包、缺动作、格式错误或目标不支持而自动转用另一套内核。需要换环境时重新准备输入、确认假设并复跑。原生规则不会自动影响外部战斗。

## 读懂 xaihi.review.v1

命令完成验收时退出 0，包括发现战斗失败或条件不满足的情况。输入无效时退出非零。Agent 读取 `ok` 决定是否可用。

| 输出 | 含义 |
| --- | --- |
| `origin` | 后端与证据类型。原生带包 ID、契约与来源声明，导入带报告类型、旧版标记和木桩初始生命 |
| `executionOk`、`firstProblem`、`problemCount` | 该路径的执行检查。优先报告有明确帧号的最早问题。没有帧证据时保留空值 |
| `limits`、`violations`、`ok` | 按每轮独立检查最低连携消费、最多请求、最多切人，按原因合并失败轮次。执行和要求都通过才为真 |
| `planned`、`started`、`combos`、`damageCasts` | 整场请求、已起手、已消费连携和有伤害回执的动作数。起手可能被强制执行，有伤害回执也不能证明段数完整 |
| `switches` | 原生沿用 `evaluate` 的显式切人请求数。Endaxis 记录自动切人的回执数，自动切人不重复计入计划输入。旧报告缺失该值时返回 null，指定上限会报告证据不足 |
| `spDelta`、`lastDelta` | 整场技力净变化及最后两个轮末采样点的差值。单轮后者为 null。Endaxis 最终技力含结束帧，轮末采样在下一轮首帧之前 |
| `spDecline`、`noSpLoss` | 任一可用差值低于 −0.000001 时提示下降。仅显式指定 `--no-sp-loss` 时据此淘汰 |
| `period`、`fps`、`cycles`、`rounds` | 周期帧数、帧率和轮数。加 `--rounds` 可见明细。有限复跑不证明无限稳态 |

原生检查命令受理与动作能否在所属轮次结束前完成。Endaxis 适配器检查真实起手、技能身份、连携消费和资源等回执。两套规则有各自的观察边界。统一结果不做跨内核的伤害排名或事件拼接。

## Endaxis 许可与集成边界

本次核对的 [Endaxis 版本 8da86c2](https://github.com/Lieyuan621/Endaxis/tree/8da86c21f528c941fd6db22db1044ba19f884a18) 与当时的 main 相同。其 [README](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/README.md)、[贡献指南](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/CONTRIBUTING.md)和[战斗内核说明](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/packages/battle-kernel/README.md)说明了本地开发、独立会话和构建方式。未找到明确覆盖本项目第三方调用、改编或再分发的许可证。依赖包与 xaihi 自身的许可不能代替上游授权。

[GitHub 许可说明](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository)和[平台条款 D.5](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service#5-license-grant-to-other-users)说明了公开仓库和平台内使用的范围。具体使用还取决于权利人授权和适用法律。下面是 xaihi 的集成选择。

- Rust CLI 和原生模拟不依赖、不下载、不动态加载 Endaxis。仅验收报告时直接传 JSON。
- 独立适配器保留在 `tools/endaxis`。仅在有权使用的可信本地环境中按需运行。传入 `--source` 会执行上游内部模块，接口可能变化。进程隔离和署名本身不授予许可。
- xaihi 不随包提供上游源码、Wasm、生成定义、素材或渲染组件。导出的是玩家项目。公开分享示例时另核对其中数据、素材和玩家内容的权利。
- 在把该适配方式作为正式集成推广、托管服务或随包分发前，建议先向维护者确认本地调用范围、可用接口、项目与报告分享、署名方式和再分发范围。优先采用对方认可的独立接口。上游变动时按新版本重新核对许可和回归用例。

## 维护边界

新增机制优先放到负责结算的后端，新增玩家验收条件放到共享约束。外部报告适配只转换有实际证据的字段。只有两个来源都能可靠表达的事实才适合加入共同判定。需要新的模拟来源时，在 `crates/xaihi-cli/src/review/` 增加观测转换和回归样例，保持 `xaihi-core` 纯计算。
