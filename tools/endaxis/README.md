# 将 xaihi 配队单导入 Endaxis

有 `.axis` 源文件时，执行 `target/release/xaihi run plan.axis --source "$ENDAXIS" --cycles 3`。调用 JSON 接口加 `--json`。也可直接调用 `bun --no-install tools/endaxis/run.mjs plan.axis --source "$ENDAXIS" --cli target/release/xaihi --cycles 3`，默认输出 JSON，加 `--human` 看简报。两个入口共享同一套正式验收，逐人核对五槽。`gear 干员 auto` 允许补齐装备，`--lock 新文件.axis` 只在通过后保存具体配装和事件延迟。详见[正式验收与自动配装](../../docs/rotation-compiler.md#正式验收与自动配装)。下文单独转换、复跑和复审历史报告的低层命令仍可用，未提供构筑证据的报告不能证明配装完整。

事件轴先用首轮的开窗、命中回执定帧，再按固定周期逐轮验证。自动普攻衔接受阻时会核对上一段的可操作回执，调整记录见 `adjustments`。用 `--report 新文件.json` 保留各次尝试的摘要与所选方案的逐轮核对，用 `--sheet 新配队.json --project 新项目.json` 保存已定帧的配队单和单轮项目。验收失败也可能导出候选，交付前请确认运行摘要的 `ok`。

新版完整报告在 `axis.timeline` 中保留干员、潜能和按 cast ID 归属的输入、起手、逐次伤害。时间为全场绝对帧，`inputFrame` 是本轮计划帧，`input` 来自输入处理回执。TUI 按轮显示相对帧，并用 `axis.observations.windows` 中的消耗时间、轨道与技能关联开窗。未命中、拒绝输入、旧窗被清除等情况不会补造事件。只需要看回放时，运行 `xaihi` 后按 3，直接读取当前目录或 `.xaihi/exports/` 中的报告。

普攻的 `basicStage` 来自实际起手技能在 Endaxis 普攻序列中的位置，无法唯一确定时省略。`heavyHits` 只记录 `DamageApplied` 中带有 `normalAttackLastCombo` 标签的普攻命中帧，仍保留在 `hits` 中。缺少标签时不按段数推断重击。

TUI 主轴只预览按键、关键命中和连携。相同轨道和技能的旧窗口通过 `clearedBy` 明确指向同一帧消费的新窗口时，主轴用一段紫线、首次亮起 ○ 和再次亮起 ↻ 表示，动作详情保留各次亮起。竖线仅对齐同帧命中和开窗。只有 `axis.trace` 回执一致且成功调用与开窗的序号、帧、干员轨道和技能全部匹配时，详情才标注触发关系。状态、伤害明细等原始报告数据仍可供 Agent 分析。

当 `SkillEnded` 或 `SkillInterrupted` 与起手的施放 ID、轨道、技能匹配时，`axis.timeline.casts[].end` 记录结束回执帧。被打断时另记 `interrupted: true`。时长条只使用起手到结束的区间。缺少结束回执时不推算。

`run --sheet` 在队员记录中附带本次模拟的 `simulated_potential` 和有武器时的 `weapon_potential`，保留原方案指定的 `potential`。这些额外字段仅供展示。

各次施放的 `boundary` 保存 `SkillOperableBoundaryReached` 的全场回执帧。该帧的输入阶段已结束，Enter 详情显示下一帧。`followups` 仅保留能唯一对应直接 `reachSkillOperableBoundary` 动作的成对开始、结束回执，按轨道、施放、技能和局部起点区分。输入区间 `first..last` 含两端，从开启回执的下一帧到结束回执帧。技能跳帧、停顿、中断和跨轮都会改变它。区间表示动作衔接许可，不能推断冷却或资源已满足，也不能推断区间外必然禁止输入。

完整报告的 `axis.endaxisProject` 保存本次连续回放实际打开的 Endaxis v4 项目原文。排轴页按 `e` 可直接取出所有轮次，另存为同目录的 `.endaxis.json`，不会执行报告中的代码或加载报告指定的程序。老报告没有项目原文时需从原轴重跑。原有 `--project` 仍导出单轮计划，适合继续作为 `loop.mjs` 的输入。多轮项目已经展开，不能再作为单轮输入展开。

把转换后的项目 JSON 交给玩家，在 Endaxis 的项目导入界面选择该文件即可。原始 `xaihi.team.v1` 配队单、HTML 手册、`.xai` 模拟轴各自保留。转换单向进行。

这些脚本是 xaihi 的可选本地适配器，会执行 `--source` 指定目录中的代码。仅在有权使用的可信环境中运行。上游公开仓库未见明确的第三方再分发许可，详见[核对记录](../../docs/backends.md#endaxis-许可与集成边界)。已有战斗报告时，直接用 `xaihi review endaxis --report report.json`，无需准备上游环境。

## 转换

准备 Bun 和一个受信任的本地 [Endaxis 源码目录](https://github.com/Lieyuan621/Endaxis/tree/8da86c21f528c941fd6db22db1044ba19f884a18)。转换会在本机执行该目录中的 TypeScript，路径应由使用者指定。无需运行前端、上传队伍或安装 Endaxis 的 UI 依赖。下面的输入对应[米米诺示例](../../README.md#让-agent-记住名单导出配队单)，先将示例的输出名改为 `team.json`。

```sh
bun --no-install tools/endaxis/export.mjs team.json team.endaxis.json \
  --source /path/to/Endaxis --frames 0,24,105,166,-
```

- 四个固定动作分别在第 0、24、105、166 帧发出，这是供编辑的计划。第五步余烬需要受击，用 `-` 占位并跳过。择机动作与文字解析仍保留在原手册中。
- 有 `at_seconds` 时可省略 `--frames`，按每秒 30 帧取最近整数帧。显式传入时覆盖原时间。没有时间依据时，不从动作顺序自动推算秒数。拒绝同轨同帧冲突、时间倒序和超出默认战斗区间的输入。
- 每步对应一个原生技能段。默认选普攻首段或基础技能。用可重复的 `--skill 步骤号=技能ID` 指定分支。例如米米诺的第二次战技若要手动引爆，可在对应步骤使用 `--skill 2=chr_0039_mimino_normal_skillcombo`。步骤号从 1 开始。指定技能需属于该干员并与动作类型一致，实际替换条件仍需在战斗中满足。
- 通过干员来源 ID 和技能键对应轨道，通过装备 ID 映射武器、护甲、护手和两个配件。配队单的 `members[].potential` 可指定 0 至 5 潜，缺省时沿用 Endaxis 默认值。其余使用默认养成、零精锻、零初始终结技能量和默认单敌场景。候选装备会随项目导入，缺失的装备槽留空。没有账号练度或库存校验。
- 只写入新文件。失败时检查版本、来源 ID、技能分支和武器类型。成功表示文件可被该版本的打开入口解析，未检查实战连携、伤害或完整循环。
- 图鉴提供技能 ID 时，新配队单的固定动作会用 `source_skill_ids` 复核最终选中的技能段，错换槽位或动作会被拒绝。旧配队单省略此字段时仍按干员和动作映射。`situational` 只接受布尔值，择机动作不能同时填固定秒数。

要检查整份图鉴，运行 `bun --no-install tools/endaxis/audit.mjs /path/to/Endaxis endfield.xaip target/release/xaihi`。它以只读方式打开数据包，实际调用指定的 CLI 导出分组配队单并用 Endaxis 打开。另列没有直接匹配的记录与技能，见[检查口径](../../docs/integration-evaluation.md)。

## 核对兼容性

第一次保存校验结果，之后每次更新都用新文件名和上次通过的结果比较。

```sh
bun --no-install tools/endaxis/audit.mjs "$ENDAXIS" "$XAIP" target/release/xaihi > before.json
bun --no-install tools/endaxis/audit.mjs "$ENDAXIS" "$XAIP" target/release/xaihi \
  --baseline before.json > current.json
```

无改变退出 0。发现改变退出 2，查看 `changed` 里的版本、技能等级、共享数据修订、变更表名和 `endaxisData`。结构不兼容或执行失败退出 1。图鉴按表对内容计算摘要，Endaxis 对当前载入的干员、装备、共用定义、敌人、消耗品和全局效果等计算摘要。摘要变化提示需要复核，不代表一定改变实战效果。它不包含 Wasm 或代码版本，内核升级也须复跑。

转换时可给 `export.mjs` 加 `--audit current.json`。它核对配队单声明的图鉴版本和当前 Endaxis 定义。单份配队单不包含整库内容，同版本内的数据变化仍需上面的基线比较。战斗报告中的 `endaxisData` 可与该记录比对。旧战斗报告缺少此字段时仅能标记为未知。

已对照 [v4 结构](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/src/core/project/schema.ts) 和[项目打开入口](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/src/application/openProject.ts)。转换器运行时调用独立检出的上游定义库、构筑工厂和项目读写接口。项目中不打包上游源码、渲染组件或游戏定义库。上游内部接口可能随版本改变，更新后运行：

```sh
bun --no-install tools/endaxis/check.mjs /path/to/Endaxis
```

## 连续复跑与循环检查

可选的 `loop.mjs` 使用同一份 Endaxis 源码中的战斗内核。除前述转换依赖外，需要在独立的受信任 Endaxis 工作区按其 [battle-kernel 构建说明](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/packages/battle-kernel/README.md) 生成 Wasm 与配套协议文件。xaihi 不附带上游内核、资源或生成物。单独转换项目仍然无需构建内核。

```sh
bun --no-install tools/endaxis/check.mjs /path/to/Endaxis --battle
bun --no-install tools/endaxis/loop.mjs single.endaxis.json --source /path/to/Endaxis \
  --period 930 --cycles 3 --hp 10000000 --out rehearsal.endaxis.json > report.json
```

输入用转换器生成的单轮项目。周期按帧指定，30 帧为 1 秒。只接受单个自定义训练目标、四条干员轨道、周期内的固定起手帧，暂不处理输入录像、人工连线、标记或自定义技能。总时间不超过 600 秒。省略 `--hp` 会保留原始木桩生命，设置时只改变测试项目，不改输入。

1. 在一个场景中按周期复制技能，分配独立动作 ID 并插入轮次标记。全程只创建一次战斗，技力、能量、冷却、敌方状态和失衡进度自然延续。
2. 逐个核对输入、技能身份、实际起手帧和连携窗口消费。强制起手仍可能有技能替换、资源不足或没有窗口等错误。读取目标的死亡回执，另行标记不死木桩血量耗尽。正常后摇取消不单独判错。
3. 报告每轮计划数、实际起手数、窗口消费次数、带伤害回执的动作数及技力。伤害动作数仅用于观察，不能证明所有段数都命中。轮末技力取下一轮首帧之前的最后一个采样点，最终技力含结束帧。
4. 退出码 0 表示指定样本内未发现上述错误，2 表示复跑发现问题，1 表示执行错误。只有通过时才会写入新的项目文件。正负技力差和循环末尾是否恢复到相同状态需要另外判断，成功不代表无限循环成立。

将第 2 步检查产生的报告交给 `xaihi review endaxis --report report.json --min-combos 2 --max-switches 0 --no-sp-loss` 可另外核对操作条件。新报告格式为 `xaihi.endaxis.loop.v1`，含帧率、初始技力和逐轮自动切人次数。新报告另带 `targetCheck` 与 `finalEnemyHp`。实际死亡报告 `EnemyLifecycleChanged`，训练木桩归零报告 `TargetHpDepleted`。两者都不用于整段比较。老报告未记录这项检查时标记为未知。旧报告缺少切人数据时，零切人约束无法通过。复跑失败的报告同样可以分析。

## 逐帧偏移实验

新版样本的 `samples[].input` 从原项目读取干员、动作类型和技能 ID。若发生技能替换，回执保留计划技能、实际技能和上游可识别的动作类别。例子见[交叉验证记录](../../docs/integration-evaluation.md)。需要目标有效性证据时，给 `review` 和 `tolerance` 加 `--require-target-check`。

对于文末的米米诺单轮项目，用独立战斗环境生成一次完整样本，再在离线 CLI 里验收。下例分别移动余烬战技和米米诺连携，其他动作固定。

```sh
bun --no-install tools/endaxis/loop.mjs single.endaxis.json --source /path/to/Endaxis \
  --period 915 --cycles 18 --hp 10000000 --steps step-3,step-4 --radius 31 > offsets.json
xaihi tolerance endaxis --report offsets.json --min-combos 2 --max-inputs 15 --max-switches 0 --no-sp-loss
```

`--steps` 与 `--radius` 成对使用，不能同时指定 `--out`。含原轴最多 128 个位置。每个动作按偏移从负到正逐帧复跑，跳过 0。所有轮次给该动作相同偏移。报告 `xaihi.offsets.v1` 保留原轴 `base` 和 `samples[].runs[]` 的 `delta`、`report`。会改变动作顺序、拆开同帧输入或越出周期时该点的报告为 null。生成完整样本退出 0，即使其中有失败。检查原轴和容错须读取[验收结果](../../docs/backends.md#逐帧测操作余量)。改验收阈值可以重复使用样本，改构筑、周期、轮数或动作需要重新跑。

## 多个动作一起偏移

以下沿用[六步日常队](../../docs/integration-evaluation.md)的第 240 帧方案。用 `--grid` 代替 `--radius`，按所列步骤顺序生成所有组合。

```sh
bun --no-install tools/endaxis/loop.mjs daily.json --source "$ENDAXIS" \
  --period 1050 --cycles 17 --hp 10000000 --steps step-3,step-4,step-5 --grid 15,30 > grid.json
xaihi tolerance endaxis --report grid.json --pretty --min-combos 3 --max-inputs 6 \
  --max-switches 0 --no-sp-loss --require-target-check
```

偏移幅度填递增正整数帧，自动加入反方向和零。每个动作跨轮保持同一偏移。三步各取五个偏移共 125 组，含原轴最多 128 组。按全部动作移动后的时序判断是否越界、交叉或拆并同帧动作。超出时序范围的组合计入总数并标记为边界，不跑战斗。输出 `xaihi.grid.v1`，仍由 xaihi 验收。该实验只验证指定离散点。

## 循环搜索

已有能导入的单轮项目、还没定循环长度时，用 `search.mjs` 复用上面的战斗检查。以下示例对应文末的 15 动作轴，原始四动作导入示例缺少触发条件，单靠调整时间无法补齐。

```sh
bun --no-install tools/endaxis/search.mjs single.endaxis.json --source /path/to/Endaxis \
  --period 900..930 --cycles 18 --hp 10000000 --vary step-3,step-4=15,30 \
  --out checked.endaxis.json > search.json
```

- `--period` 两端均包含在允许范围内，最短周期必须能容纳所有输入。`--stride` 默认 1 帧，按步长从下限向上试，遇到第一个通过的周期即停。失衡会改变技能分支，更长的周期也可能失败。至少连续两轮，最长 600 秒。
- 默认只改周期。可加 `--delay 60`，允许每个被阻塞的动作最多延后 60 帧。用最短周期试首轮，仅处理最早报技力不足或连携窗口不可用的起手。按同一步长逐次延后，每次从头试，成功后才处理下一处。保持原有先后关系，同帧动作锁定。逐套修正方案检查周期，整段或偏移样本失败时会回退尝试其他时点。不会添加触发动作、更换技能或调整初始技力。
- 可选的 `--reorder-combos step-3,step-4,step-5` 指定允许交换时点的连续连携。首轮出现 `releaseOrderMismatch` 时，按回执中的预期轨道和技能在后续找到唯一匹配者，交换后从头复跑，再处理下一处。不会跨过未授权动作或拆开同帧动作。保留原轨道、技能和动作 ID，因此交换后 ID 数字不再代表时间顺序。查 `edits` 中的 `id`、`swapWith`、`from` 和 `to`，核对每次交换。找不到可交换动作时不会猜测。通过首轮后仍须跑完指定轮数，后续轮次的错误保留在 `attempts`。
- 可选的 `--vary` 按单轮项目中的动作 ID 指定检查对象。示例将第 3、4 步各自偏移 ±15、±30 帧，共 8 个样本。每个样本仅移动一个动作，每轮都保持相同偏移，并独立完整复跑。遇到失败提前淘汰。未测中间帧、多个动作同时偏移或每轮随机误差。
- 除战斗检查外，全程首尾技力差 `spDelta` 和最后两轮轮末技力差 `lastDelta` 都要求非负，容许 0.000001 的浮点误差。任一下降标记为 `SpDecline`。这是保守筛选，可能排除有意消耗初始储备的方案。精确检查指定时长仍可用 `loop.mjs`。
- 查看 `attempts` 的首个失败原因和 `checks` 偏移结果，成功时 `edits` 记录实际调整，`winner` 含完整逐轮报告。只写通过的项目，默认展开所有轮次，搭配 `--single` 可改为导出仅更新起手帧的单轮模板。单轮模板保留原始木桩与场景长度，复测时用报告中的周期、轮数和生命值。
- 上限 128 次复跑，含试排、整段与偏移检查。`OpeningBlocked` 表示首轮未修好，`NoMatch` 表示已试方案未通过，`ProbeLimit` 表示达到上限，可缩小范围或增大步长。未通过退出 2，参数和执行错误退出 1。命中只表示该方案通过有限测试，未求全局最优或证明稳态。

## 试插动作

当 Agent 已有可用的单轮轴和周期，想知道某个空档能否加一次动作时，用 `variants.mjs`。它仅在指定范围内比较，各候选独立从原轴出发。原有动作、帧数、队伍、装备和周期全部保持不变。每轮都在同一帧试插相同动作。

```sh
bun --no-install tools/endaxis/variants.mjs single.endaxis.json --source /path/to/Endaxis \
  --period 915 --cycles 18 --hp 10000000 --stride 30 \
  --insert 1/普攻@125..245 --insert 1/普攻@725..845 --insert 1/终结@785 > compare.json

# 查看结果后明确选择一个动作和一个帧数，重新验证再导出
bun --no-install tools/endaxis/variants.mjs single.endaxis.json --source /path/to/Endaxis \
  --period 915 --cycles 18 --hp 10000000 --insert 1/普攻@185 --out plus.endaxis.json
```

- `--insert` 格式为 `槽位/动作[/技能ID]@起帧..末帧` 或单帧。槽位从 1 开始，动作、默认技能和分支校验沿用转换器。例如 `1/普攻/chr_0039_mimino_attack2@160` 会要求战斗中确实打出指定段。`--stride` 默认 1 帧。每批最多 127 个候选，加上原轴合计最多 128 次复跑。
- 先看 `baseline.failure`。原轴没通过循环检查时停止。再看每个 `samples[].failure`，为空表示该点通过。已有输入的帧跳过。默认保持自动切人的时间与目标一致，仅当策略允许改变切人时启用 `--allow-switch`。不会改变战斗中的自动切人设置。
- 原有任一动作的伤害回执数减少会标记 `OriginalHitsReduced`。新加的普攻须每轮都有伤害回执。`rawHitRounds` 仅记录有伤害回执的轮数，强制起手也可能造成伤害，先看失败原因。辅助技能的效果需要另行判断。
- `hpLossDelta` 仅对通过的候选给出，表示同条件下整场木桩掉血相对原轴的差值。它包含后续动作、增益和失衡的影响，不能单独归因给插入技能。工具不按收益排序。退出码 0 表示至少一个候选通过，2 表示全未通过或原轴失败，1 表示调用错误。
- 范围和多动作比较只给报告。单点通过后用 `--out` 写入新项目，加 `--single` 则保留可继续编辑的单轮模板。新动作 ID 见 `insertId`，可用于 `search.mjs --vary`。要叠加两次插入时，用第一次导出的单轮模板继续试排。

## 米米诺日常轴回归样例

在上游 8da86c2、默认养成、使用四人候选配装、初始 200 技力、1000 万生命值训练目标的条件下，固定动作如下。技能键按 `--skill` 指定段数，米米诺普攻为 `chr_0039_mimino_attack1` 到 `chr_0039_mimino_attack5`，两套均从第一段开始。

| 帧 | 操作 |
| --- | --- |
| 0 | 黎风战技，先施加破防 |
| 100 | 米米诺战技，挂守备单元 |
| 265 | 余烬战技，打出倒地 |
| 340 | 米米诺连携 |
| 414 | 管理员连携 |
| 480、492、512、534、566 | 米米诺第一套普攻 |
| 630、642、662、684、716 | 米米诺第二套普攻 |

930 帧周期连续 18 轮通过。900 帧周期在第 14 轮第 11965 帧首次报告技力不足。旧四动作起手在第 105 帧缺少米米诺连携窗口，即使显示起手也不能当作有效。改变配装或目标会改变失衡与技能替换时点，需重新验证。

在上述配装和测试时限下，901 至 903 帧能完成 18 轮，但技力持续下降。904 帧和 915 帧都通过了上面的 8 个偏移样本，18 轮技力分别净增约 1.13 和 53.93。930 帧若把米米诺连携固定提前 30 帧，第 7 轮第一段普攻会被替换为处决（`finisher`）。对日常轴可优先保留技力和操作余量。

按上面的逐帧偏移实验复核了 915 和 930 帧两种周期。原轴均通过。915 帧时两个动作各自的 −31 至 +31 帧全部通过。930 帧时余烬战技仍通过全部偏移，米米诺连携只在 −21 至 +31 帧连续通过。提前 22 帧时，第 7 轮第 6060 帧的普攻变为 `chr_0039_mimino_power_attack`。只看前三轮会漏掉这个问题。
