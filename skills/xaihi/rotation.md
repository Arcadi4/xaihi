# xaihi 配装与战斗轴指南

## 先判断证据

- 只问配队时按 SKILL.md 查本地持有名单与技能。检查装备库存、武器类型与穿戴条件。仅有文字依据时给候选配装和计划轴，注明未复跑。不要用图鉴推断最终伤害。
- 战斗结算由外部环境提供。已有复跑报告就直接读，无需准备 Endaxis。只有项目文件时，先确认能否用有权使用的可信本地环境复跑。不要自动下载上游。缺少环境、回执或活动机制时，标清哪些结论待验证。禁止退回合成模拟补算。
- 只有明确要求旧 `.xai` 或合成实验时才使用独立实验版的 `xaihi lab-guide`。包内计算只对声明的假设有效。

## 验收一条轴

```sh
xaihi review endaxis --report report.json --min-combos 2 --max-inputs 15 --max-switches 0 --no-sp-loss
```

只加与玩家要求相符的条件。输入是 `loop.mjs` 报告或成功的 `search.mjs` 报告。用 `--report -` 从标准输入读取。用 `--rounds` 追查逐轮明细。命令退出 0 只代表完成分析。

1. 先看 `origin`、`period`、`fps` 和 `cycles`。要求目标持续有效时，验收和容错命令都加 `--require-target-check`。若 `origin.targetCheck=unknown`，即使动作都能执行也缺少目标证据，须带目标检查重新复跑。
2. 读 `executionOk` 和 `firstProblem`。目标死亡使后续动作失去对象。不死木桩生命归零会截断掉血比较，出现 `TargetHpDepleted` 时可提高训练目标生命重新测，并说明条件变化。
3. 读 `ok` 和 `violations`。连携按实际消费窗口计数。切人统计自动切换。技力要求检查整场净变化和最后两个轮末差值。起手成功不保证全部命中。有限轮次不证明无限循环。

遇到 `releaseOrderMismatch`，对照 `plannedSkill` 和 `expectedSkill` 查当前应该先放谁。它只说明当前窗口。改变顺序后复跑，检查下一个窗口和后续轮次。只有旧回执时把修改标为待验证。`--rounds` 只展开已有记录，增加轮数须由战斗环境复跑。

允许调整连续几次连携的顺序时，给 `search.mjs` 加 `--reorder-combos step-3,step-4,step-5`，只列可调整的连携。它按首轮回执交换时点并复跑，保留原动作 ID。验收 `winner`，再按需要测联合偏移。版本更新后先用 `audit.mjs --baseline` 对比原记录，图鉴或 Endaxis 数据变更时重测相关轴。

## 测量操作容错

用 `loop.mjs` 加 `--steps step-3,step-4 --radius 31` 在独立环境生成完整逐帧样本。用 `xaihi tolerance endaxis --report offsets.json` 加同一组约束验收。改变验收阈值可以重用原样本，改变队伍、周期或配装需要重跑。

先看 `baseline.ok`。失败先修原轴。再看 `limitingSteps` 和各步 `early`、`late`，按 `baseline.fps` 换算成秒。说明移动哪一步、最早在哪里出错。`ScheduleBoundary` 表示改变顺序、拆开同帧或越界。顶层 `ok` 表示整个指定半径通过。测到半径仍通过时说“至少”。

只取与零相连的通过区间。每次只移动一个动作，每轮重复相同偏移。不要推断多个动作同时偏移或每轮抖动。稀疏采样无法证明中间每一帧。

多步一起偏移时，改用 `loop.mjs` 的 `--steps step-3,step-4,step-5 --grid 15,30`，再用同一个 `tolerance endaxis` 命令验收。每步取 −30、−15、0、15、30 帧，共 125 组。报告 `passedPoints/points`，用 `steps` 顺序读 `firstFailure.deltas`。若基线失败先修基线。不能把通过组数当作成功概率。

用 `--pretty` 分行显示。先看 `steps[].input` 确认移动的是谁的哪一招，旧样本没有映射就保留步骤号。再看失败回执的 `firstProblem.id`，首个出错动作可能在后几轮。技能替换时对照 `plannedOperation` 和 `actualOperation`，不要用技能 ID 的字面含义推断动作。补测时保留全部 `cycles` 轮，单轮帧数是 `period`，整段帧数是 `durationFrames`。

## Endaxis 循环轴

玩家期望循环时，保留可编辑的单轮轴。已准备好 Endaxis 源码和战斗内核时，按仓库 `tools/endaxis/README.md` 用 `loop.mjs` 连续复跑，先看三轮，再拉长到目标时限。不要重置技力或冷却。检查 `problems`、每轮技能和窗口消费、技力趋势，定位最早失败的帧后修改单轮并复测。注明配装、木桩、初始资源、实测轮数、预留时间和未验证条件。没有战斗回执时只能称为计划轴，不能用导入成功代替复跑通过。

周期待定时用同目录 `search.mjs`。固定队伍、配装和动作顺序，指定 `--period 下限..上限 --cycles 轮数`。首轮缺技力或连携按早时可加 `--delay 帧数`。日常轴选关键操作，用 `--vary step-3,step-4=15,30` 分别测试每轮早按或晚按半秒、一秒。比较 `attempts` 中的失败、技力余量和偏移结果，再按玩家需求交付 `winner` 对应项目。缺触发条件时回到技能链，别反复拉长周期。写清搜索范围、改动步骤和实际通过的采样点，不承诺全局最短、连续容错区间或无限循环。

需要加动作时，先根据玩家偏好决定允许试哪些技能、时段和切人方式。用同目录 `variants.mjs` 固定周期，按 `--insert 1/普攻@125..245 --stride 30` 逐点比较。每个候选只加一个动作，多个候选不会叠加。只有策略允许切人时才加 `--allow-switch`。逐项看 `samples[].failure`、技力、切人和收益，收益小且操作更复杂时可保留原轴。选定后用单点 `--insert 1/普攻@185 --out plus.json --single` 导出，按需用 `search.mjs` 复测偏移。每次追加都要基于新轴重算。
