# xaihi 战斗轴指南

已有回执可直接[离线复审](#读回执)。拿到 `.axis` 时，先保留玩家的配装、时点和初始条件。回放需要 Bun 和可信的本地 Endaxis，已配置 `XAIHI_ENDAXIS` 可省略 `--source`。缺环境时用 `xaihi compile plan.axis` 静态检查，标明未验证项。不要自动下载或改用合成模拟。旧 `.xai` 见实验版 `xaihi lab-guide`。

## 追查一次动作

断轴或看利用率直接用 `run`。已知要查的动作就加 `--trace`，无需先跑整套统计。轮数须覆盖要查的动作，木桩血量按场景设置。

```sh
xaihi run plan.axis --source "$ENDAXIS" --cycles 2 --hp 100000000 --trace 2:19
```

`2:19` 指第 2 轮源文件第 19 行。事件块选 `when` 或 `after` 里面的动作行，展开的普攻加段号，如 `2:19:5`，均从 1 开始。工具只诊断选中的回放，自动复查相关来源动作并逐条比对回执。

| 问题 | 从哪一步查 | 如何判断 |
| --- | --- | --- |
| 断轴 | 简报首错的轮次和行号 | 看资源缺口或阻塞动作。上次扣费不等于根因，核对期间实际到账。 |
| 连携没放出 | 本应触发连携的动作 | 分清整次条件判定、开窗、使用或清除。单个分支判假不能否定其他入口，没记录调用时原因未知。 |
| 状态被覆盖 | 读取或消耗状态的动作 | 在同一目标上按实例号回看施加、叠层、替换，再核对写入值和读取值。同帧先后或显示数字不足以证明因果。 |
| 伤害变化 | 实际结算伤害的动作 | 核对回放等级、每击倍率、实际伤害和实体来源。本轮发动的攻击可能用了上轮生成的实体。 |

简报能回答就停。需要核对原始字段时，`--json` 的 `review.firstProblem` 给出首错，`spRecovery.reconciled` 为真时可按来源解释技力恢复。`trace` 下查连携 `combos`、状态 `lineage.history`、写入与读取 `lineage.copies` 和 `buffReads`、逐击 `hits`。更细的来源图见 `--report` 文件的 `axis.trace.lineage.graphs`，`gaps` 标出缺口。查静态条件用 `data roster --include 名字 --mechanics=json`，`timing.stateOpsById` 仅表示可能的路径。

## 比较循环

有具体假设时固定其余输入，改一处，先核对两边是否都能执行。改动导致断轴就报告阻塞，不比较失败回放的伤害。片段结果仅用于解释机制。交付前完整复跑，按 `efficiency.actors` 给战技、连携每分钟次数、冷却占时和窗口去向。技能频率、窗口消费比例、秒伤各回答不同问题。

只有玩家要求比较时才按需用 `--compare 另一份.axis` 或 `--periods 起帧..末帧:步长`。保持队伍顺序、配装约束、验收条件和目标一致。可用 `optimize combo_rate skill_rate dps` 依次比较通过者的每分钟连携、战技和秒伤。每场最长 18000 帧。

## 写轴和改轴

新轴用 UTF-8 的 `.axis`，首位主控，30 帧一秒。指定玩家要求的装备，剩余槽位只有写了 `auto` 才会自动补齐。完整例子见 [auto.axis](https://github.com/Arcadi4/xaihi/blob/main/fixtures/rotation/auto.axis)。

```text
team 米米诺 黎风 管理员 余烬
gear 米米诺
  明日之星
  auto
gear 黎风 auto
gear 管理员 auto
gear 余烬 auto
optimize damage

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
  when 米米诺/连携.ready +31f
    米米诺/连携
  after 米米诺/连携.hit +15f
    管理员/连携
  16s 米米诺/普攻 x5
  21s 米米诺/普攻 x5
  ? 余烬/连携 受击后择机发动
```

- 正式回放每人必须有武器、护甲、护手、两件配件。每行一件，自动分槽。只要有待补槽就默认比较伤害。指定库存时手选允许的装备，核对数量与练度。`auto` 使用图鉴，可能重复使用同件装备。`--owned` 限制持有干员并应用名单中已设的潜能，未设沿用 Endaxis 默认值。复跑时保留同一名单和选项。
- 同帧开窗的连携顺序可在顶层写 `combo-priority 乙 甲 丙 丁`，用队伍中四人的真实名字，各写一次，主控仍由 `team` 首位决定。留空沿用后端默认顺序。先核对 `releaseOrderMismatch`，调序后要求整场通过。交付时注明优先级，不能用它跳过更早的窗口或连携锁。
- 跨干员优先用锚点。`+12f` 跟随上行最后一段。普攻 `x5` 按图鉴展开前五段。只有基础表格时可[补充技能时间轴](https://github.com/Arcadi4/xaihi/blob/main/docs/rotation-compiler.md#attack-data)或逐段指定，如 `普攻:attack2`。回放可能按可操作回执延后自动续段，详见 adjustments。
- `when` 等该干员新开连携窗口，`after` 等来源动作首次对敌造成伤害。重名用 `after 标记.hit`。每个事件只带一个动作。偏移写定值或允许的闭区间。择机动作写 `?` 放在最后，固定回放跳过。注释用 `#`。
- 连携消费、输入和切人逐轮检查。`sp_delta` 看整场净变化，`no-sp-loss` 还检查可用的末两轮差值。`require-target-check` 要求目标检查证据。

## 一条命令验证

默认回放一轮。连续多轮保留技力和冷却，每轮核对首轮定下的事件时点。调试后按目标轮数复跑。按需保存文件，路径须互不相同且尚不存在。

```sh
xaihi run plan.axis --source "$ENDAXIS" --cycles 18 --hp 10000000 --lock chosen.axis --report battle.json
```

- 退出 0 通过，2 回放或验收失败，1 输入、求解或环境错误。先修首错再查验收条件。检查技能替换、跳过和切人。首错以后的结果只供排错。
- 不加 `--trace` 看全队配装、事件匹配和逐人效率。追踪时简报只列相关或失败的事件，`--json` 仍含完整摘要。明细按需查报告的 `axis.checks`、`axis.observations` 和 `axis.search.attempts`。
- `auto` 默认最多采样 8 套，`--candidates N` 改上限，配装和偏移合计至多 128 组。用自动配装排错时可加 `--candidates 1`，注明配装假设。伤害目标取通过者中木桩掉血最高者，只称“已测候选最佳”。
- `--lock` 仅通过后写固定配装和事件延迟，复跑用新文件行号。另可用 `--sheet resolved.json` 保存配队单、`--project single.endaxis.json` 保存可编辑单轮项目。`compile` 和 `run` 均可用 `--owned` 或 `--bundle 文件.xaip`。时点确定且无待补槽时 `compile` 可加 `--emit plan.html`。

## 配装与导出

`--include 四人名单 --gear-options 点剑` 同时列出所有适配武器和名称含“点剑”的装备。只传一个片段或 `all`。用 `xaihi data gear 明日之星 点剑战术手套 --rank 1` 查指定武器词条等级、套装件数与被动原文。默认参考等级 1，实测养成见回放报告的 axis.builds。按库存与穿戴等级分配，未知时只给候选。

`xaihi data roster --include 主控,甲,乙,丙 --step '主控/战技 起手' --step '甲/连携@择机 受击后' --tip '补救' --export team.html`

用真实姓名，动作选普攻、战技、连携或终结。常规步骤全部标秒（如 `战技@2.5`）或都不标，择机放最后。配装逐人加 `--loadout 干员/武器/护甲/护手/配件/配件`，空位用 `-`。交付 HTML 链接，结构化或转 Endaxis 用 JSON。

## 读回执

已有战斗或成功的搜索报告用 `xaihi review endaxis --report report.json --pretty`，标准输入用 `--report -`。按需加 `--min-combos N --max-inputs N --max-switches N --no-sp-loss --require-target-check`。退出 0 只表示分析完成。

- 核对 `origin`、周期和轮数。`targetCheck` 为 `unknown` 时目标证据不足，`dummy-hp` 只检查木桩血量。
- 先看 `executionOk`、`firstProblem`，技能替换对照 `plannedOperation` 和 `actualOperation`。再看 `ok`、`violations`。连携按消费窗口计，切人含自动切换，`damageCasts` 统计产生伤害的动作数，不能推出命中率。
- 用 `--rounds` 查看逐轮记录，检查技力净变化和最后两轮轮末差。交付注明初始条件、轮数、代价及未验证项，有限轮次不能证明无限续航。

只有配队单或项目时见 [Endaxis 适配说明](https://github.com/Arcadi4/xaihi/blob/main/tools/endaxis/README.md)。`export.mjs` 按已有时点或 `--frames` 转项目，核对技能分支和择机跳过。`loop.mjs` 用 `--period 帧数 --cycles 1` 验起手，再连续复跑。遇到 `releaseOrderMismatch` 比较 `plannedSkill` 与 `expectedSkill`。图鉴或引擎更新后用 `audit.mjs --baseline` 比较并复测相关轴。

## 测容错

仅在玩家关心操作余量时，围绕指定动作测量。已有偏移样本用 `xaihi tolerance endaxis --report offsets.json --pretty`。先看 `baseline.ok`，按 `steps[].input` 查移动动作，缺映射只报 ID。首错动作可能不同。只报告与零相连的已测区间，达到测试边界称“至少”。联合偏移各步独立取值，整组逐轮重复，结论仅对实测点成立。改轴、换装或变更战斗条件后需重测。
