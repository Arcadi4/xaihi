# xaihi 战斗轴指南

已有战斗回执可直接离线验收。只有配队单或项目时，先核对队伍、配装、初始资源和时点。无可信本地 Endaxis 环境或活动机制缺失时，说明待验证条件，不自动下载或改用合成模拟。旧 `.xai` 见实验版 `xaihi lab-guide`。

## 从起手到循环

仓库 [Endaxis 适配说明](../../tools/endaxis/README.md) 给出环境和完整参数。保存可编辑单轮项目，先验起手，再连续复跑，轮间不重置技力或冷却。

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
