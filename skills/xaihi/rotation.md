# xaihi 战斗轴指南

已有战斗回执可直接离线验收。只有配队单或项目时，先核对队伍、配装、初始资源和时点。无可信本地 Endaxis 环境或活动机制缺失时，说明待验证条件，不自动下载或改用合成模拟。旧 `.xai` 见实验版 `xaihi lab-guide`。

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
  when 米米诺/连携.ready +30f..33f
    米米诺/连携
  after 米米诺/连携.hit +15f
    管理员/连携
  16s 米米诺/普攻 x5
  21s 米米诺/普攻 x5
  ? 余烬/连携 受击后择机发动
```

- 正式回放每人必须有武器、护甲、护手、两件配件。每行一件，自动分槽。只要有待补槽就默认比较伤害。指定库存时手选允许的装备，核对数量与练度。`auto` 使用图鉴，可能重复使用同件装备。`--owned` 只查干员。
- 跨干员优先用锚点。`+12f` 跟随上行最后一段。普攻 `x5` 按图鉴展开前五段。只有基础表格时可[补充技能时间轴](https://github.com/Arcadi4/xaihi/blob/main/docs/rotation-compiler.md#attack-data)或逐段指定，如 `普攻:attack2`。回放可能按可操作回执延后自动续段，详见 adjustments。
- `when` 等该干员新开连携窗口，`after` 等来源动作首次对敌造成伤害。重名用 `after 标记.hit`。每个事件只带一个动作。偏移写定值或允许的闭区间。择机动作写 `?` 放在最后，固定回放跳过。注释用 `#`。
- 连携消费、输入和切人逐轮检查。`sp_delta` 看整场净变化，`no-sp-loss` 还检查可用的末两轮差值。`require-target-check` 要求目标检查证据。

## 一条命令验证

已有可信本地 Endaxis 和 Bun 时直接运行。已配置 `XAIHI_ENDAXIS` 可省略 `--source`。先测一轮调试，再用目标轮数完整复跑，默认仅一轮。

```sh
xaihi run plan.axis --source "$ENDAXIS" --cycles 18 --hp 10000000 \
  --lock chosen.axis --report battle.json --project single.endaxis.json
```

1. 默认摘要直接给四人装备和每条事件的首轮时点、全程匹配数。先修首错及源文件行号，再查验收条件。检查实际技能替换、跳过动作、技力与切人。退出 0 通过，2 回放或条件失败，1 输入、求解或环境错误。
2. `--json` 给出 equipment、events、search、review。按需读完整报告的 axis.search.attempts、axis.checks、axis.observations。每轮复核首轮求出的固定时点。事件全匹配仍须整轴通过。
3. 默认最多采样 8 套，`--candidates N` 改上限，配装和偏移合计至多 128 组。伤害目标取通过者中木桩掉血最高者，只称“已测候选最佳”。`--lock` 仅通过后写固定装备与偏移，可直接复跑。可选 `--sheet resolved.json`。文件须为新路径。
4. 没有可信回放环境时用 `xaihi compile plan.axis` 静态检查，说明空槽、待求解事件和未验证项。缺装备时不得声称验收通过。确定时点且无待补槽的草稿可导出 `--emit plan.html`。两个命令均可加 `--owned` 或 `--bundle 文件.xaip`。

## 配装与导出

`--include 四人名单 --gear-options 点剑` 同时列出所有适配武器和名称含“点剑”的装备。只传一个片段或 `all`。用 `xaihi data gear 明日之星 点剑战术手套 --rank 1` 查指定武器词条等级、套装件数与被动原文。默认参考等级 1，实测养成见回放报告的 axis.builds。按库存与穿戴等级分配，未知时只给候选。

`xaihi data roster --include 主控,甲,乙,丙 --step '主控/战技 起手' --step '甲/连携@择机 受击后' --tip '补救' --export team.html`

用真实姓名，动作选普攻、战技、连携或终结。常规步骤全部标秒（如 `战技@2.5`）或都不标，择机放最后。配装逐人加 `--loadout 干员/武器/护甲/护手/配件/配件`，空位用 `-`。交付 HTML 链接，结构化或转 Endaxis 用 JSON。

## 验证

已有回执直接查摘要，按需加 `--min-combos N --max-inputs N --max-switches N --no-sp-loss --require-target-check`。看 `ok` 判定，目标证据未知时无法保证全程有效。

- 战斗或搜索结果用 `xaihi review endaxis --report 文件 --pretty`。`damageCasts` 按产生伤害的动作计数。
- 偏移样本用 `xaihi tolerance endaxis --report 文件 --pretty`。先看基线，用 `steps[].input` 确认动作。联合偏移每步独立取值，整组偏移逐轮重复，只对实测点下结论。

## 从起手到循环

仓库 [Endaxis 适配说明](https://github.com/Arcadi4/xaihi/blob/main/tools/endaxis/README.md) 给出环境和完整参数。保存可编辑单轮项目，先验起手，再连续复跑，轮间不重置技力或冷却。

1. `export.mjs` 将配队 JSON 转为项目。按已有秒数或明确的 `--frames` 排程，核对技能分支和跳过的择机动作。缺时点时说明假设。导入成功只证明项目能打开。
2. `loop.mjs` 按 `--period 帧数 --cycles 1` 验证起手，看首错帧、技力和连携窗口。`releaseOrderMismatch` 时比较 `plannedSkill` 和 `expectedSkill`。修改后重新跑到目标轮数。
3. 允许调整时用 `search.mjs --period 下限..上限 --cycles 轮数`。用 `--stride` 选步长，`--delay` 限制首轮延后，`--reorder-combos ID,ID,ID` 只交换获准的连携时点。缺触发条件先修技能链。检查 `attempts` 并验收 `winner`。`--out 文件 --single` 导出可编辑单轮。
4. 加动作时用 `variants.mjs --insert 1/普攻@125..245 --stride 30` 每次试一个候选。允许切人才加 `--allow-switch`。比较失败、命中、技力和收益。单点导出后重新测容错。

## 读回执

`xaihi review endaxis --report report.json --pretty` 接收 loop 报告或成功的搜索报告。`--report -` 从标准输入读。按实际要求加 `--min-combos N --max-inputs N --max-switches N --no-sp-loss --require-target-check`。退出 0 表示完成分析。

- 核对 `origin`、周期和轮数。`targetCheck` 为 `unknown` 时证据不足，`dummy-hp` 只检查木桩血量。图鉴或引擎数据更新后，用 `audit.mjs --baseline` 比较并复测相关轴。
- 看 `executionOk`、`firstProblem`，技能替换比较 `plannedOperation` 与 `actualOperation`。再看 `ok`、`violations`。连携按消费窗口计，切人含自动切换，`damageCasts` 按出现伤害的动作去重，不能推出命中率。
- 技力检查整场净变化和最后两轮轮末差。`--rounds` 展开已有记录。交付注明初始条件、轮数、代价及未验证项，有限轮次不能证明无限续航。

## 测容错

用 `loop.mjs` 加以下参数采样，再用 `xaihi tolerance endaxis --report offsets.json --pretty` 加同一组约束验收。只改阈值可复用报告，改轴或条件需重测。

- `--steps A,B --radius 31` 逐帧单独移动一步。看 `limitingSteps`、`early`、`late`，用 `baseline.fps` 换算秒。只取与零相连的区间，达到测试边界称“至少”。`ScheduleBoundary` 表示越界、改变顺序或拆开同帧。
- `--steps A,B,C --grid 15,30` 每步独立取 −30、−15、0、15、30 帧，含基线共 125 种。按 `steps` 顺序将 `firstFailure.deltas` 加到基准帧。报告 `passedPoints/points`，不外推中间帧或成功率。

先看 `baseline.ok`。按 `steps[].input` 查移动动作，缺映射只报 ID。首错动作可能不同。每组偏移跨轮固定。补测保留全部轮次和基准条件。
