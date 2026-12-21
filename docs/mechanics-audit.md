# Endaxis 机制审计

## 上游复核 · Lieyuan621/Endaxis

固定 [main 提交 12dbe5c（2026-12-18）](https://github.com/Lieyuan621/Endaxis/commit/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e)。本节直接检查上游源码和测试定义，未运行上游，未导入外部数据。下方旧 Fork 的结论仅限旧版本。尤其不能继续以旧版编辑器行为推断上游没有冷却或连携判定。

### 影响排轴的差异

| 关注点 | 上游源码证据 | 对 xaihi 的影响 |
| --- | --- | --- |
| 帧率 | [战斗时钟](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/time/combatClock.ts#L1-L20) 固定每秒 30 帧，允许从非正整数帧准备 | 旧版显示帧率不能作为上游模拟换算依据。两边均用 30 Hz 也不证明命中时序一致 |
| 时停 | [帧管线](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/runtime/combatFramePipeline.ts#L64-L117) 推进基础帧和时间倍率，再更新资源、全局 Buff、敌人状态与连携，随后处理技能输入与技能推进 | 基础帧继续走。只给整条轴统一加延迟会改变错误的计时器 |
| 命中与冷却 | [时间增量](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/time/timeDilationRuntime.ts#L339-L363) 区分默认、全局、实体、组合和冷却时间。[技能推进](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/skills/skillExecution.ts#L94-L113) 分开累计技能时间和冷却。[共享冷却](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/abilities/abilitySystemRuntime.ts#L996-L1010) 在有实例刚起手时传零增量 | 冷却只在指定影响期内使用全局缩放。命中需按所属技能时间线核对，不能从一个暂停长度推算所有命中 |
| 连携 | [候选队列](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/skills/comboWindowRuntime.ts#L323-L356) 分开推进锁和候选，单角色暂停会跳过其候选。[队列测试](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/skills/comboWindowRuntime.test.ts#L17-L85) 覆盖锁、暂停和越序。[条件测试](https://github.com/Lieyuan621/Endaxis/blob/12dbe5c062ddbb15b3bd36d6ae4dfc624602d28e/src/core/combat/runtime/combatRuntimeAssembly.comboConditions.test.ts#L183-L254) 涵盖候选消费后重开 | 当前每个动作只有一个到期帧，不能表达多来源排队、越序消费与独立暂停 |

### 先验证的三个反例

1. **零边界**。帧管线注释称归零窗口不能消费，但候选移除条件为剩余帧数严格小于零。候选留存与输入受理是两个判断。需分别观察剩余 1、0、负值时的候选、受理和消费，再核对浮点误差。保留本仓库 [四人测试](../crates/xaihi-cli/tests/chain.rs) 的 28 帧拒绝基线。
2. **分离计时**。合成场景中让 4 个基础帧的全局倍率为零，施放者免疫，冷却只在前 2 帧受影响。若动作采用免疫后的实体时间、窗口采用全局时间，预期分别累计动作 4 帧、窗口 0 帧、冷却 2 帧。这是拟议测试，不是客户端实测。另测 0.5 倍速和恢复后首次命中，避免逐帧取整损失。
3. **候选与锁**。先登记 B，插入锁，再登记 C。暂停 B，观察锁与 C 是否继续消耗时间；解锁后检查候选归属与消费顺序。不要把队列阻塞报告为技能冷却。

### 建议顺序

先建立无缩放时逐事件等价的测试，再做可选时钟增量，最后接入候选队列。维持旧包默认行为。客户端证据到位前保留实验标识，不沿用旧 Fork 的固定时停秒数。

---

## 历史审计 · muri9/Endaxis Fork

- 日期：2026-12-20
- 审计对象：`github.com/muri9/Endaxis`，公开仓库，只读查询
- 固定版本：`main` @ `45fa4845f6bfacae18bc3f6edcfe356f6ce490e3`
  （提交时间 2026-02-24T14:45:42Z，提交说明「Chore : 用AI翻译了一下英文和俄文」）
- 仓库元数据：`fork: true`，父仓库 `Lieyuan621/Endaxis`；`license: null`；默认分支 `main`。
  父仓库 `pushed_at` 为 2026-12-18，但本审计只覆盖上述 fork 提交，未读取父仓库后续源码。
- 证据边界：只读取了该提交的公开源码与 `public/gamedata.json` 的结构、字段和仓库内测试源码；未运行 Endaxis，未安装依赖，未读取任何凭据或会话，未把外部数据或数据表复制进本仓库。下文的游戏机制结论均限于「该公开工具源码如何建模」，不等于客户端真值。
- 固定版本链接：
  - 仓库：<https://github.com/muri9/Endaxis>
  - 提交：<https://github.com/muri9/Endaxis/commit/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3>
  - 本审计引用的路径都可用 `https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/<路径>#L...` 复核。

## 1. 数据定义

| 文件 | 读到的内容 | 用途/限制 |
| --- | --- | --- |
| `public/gamedata.json`（[文件](https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/public/gamedata.json)） | 根对象含 `ICON_DATABASE`、`characterRoster`、`enemyDatabase`、`enemyCategories`、`weaponDatabase`、`equipmentDatabase`、`equipmentCategories`、`equipmentCategoryConfigs`、`misc`。干员条目含 `id/name/rarity/element/weapon/avatar/exclusive_buffs/accept_team_gauge`、`attack_segments`、`skill_*`、`link_*`、`ultimate_*`、`execution_*`、`variants`。`misc` 含 `modifierDefs`、`weaponCommonModifiers`、`equipmentTemplates`。 | 这是排轴器使用的角色/武器/装备/敌人数据集合。条目只保存时长（秒）、冷却、资源、伤害 tick、异常列表等字段，不定义连携触发条件。 |
| `src/views/DataEditor.vue`（[文件](https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/src/views/DataEditor.vue)） | `ATTACK_SEGMENT_COUNT = 5`（L89）；`ensureAttackSegments` 校验并补齐 5 段普攻（L89-L152）；新建干员的默认字段（L897-L925）包含 5 段 `attack_segments`、`skill_*`、`link_*`、`ultimate_*`、`execution_*`、`dodge_duration`、`variants`；保存前 `normalizeCharacterForSave`/`saveData` 清理旧版普攻字段并规范化（L1640-L1715）。 | 可从这里读出数据维护界面认可的字段集合与默认结构。`DataEditor.vue` 有大量 UI 逻辑，本次未逐项审计其导出后端。 |
| `src/simulation/compiler/types.ts`（[文件](https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/src/simulation/compiler/types.ts)） | `ActionType` 为 `execution / skill / link / ultimate / attack`（L145-L150）；`Action` 含 `duration`、`cooldown`、`spCost`、`spGain`、`gaugeCost`、`gaugeGain`、`teamGaugeGain`、`triggerWindow?`、`animationTime?`、`isDisabled?`、`damageTicks`、`physicalAnomaly` 等（L152-L182）；`DamageTick` 含 `offset/sp/stagger/boundEffects?`（L132-L137）；`ScenarioData` 含 `tracks`、`connections?`、`switchEvents?` 等（L8-L27）。 | 这是运行时 Scenario/Action 结构，而不是角色数据文件结构。`switchEvents` 在类型里标为 `TODO`（L31-L33），本次未在编译器/模拟器里读到主控切换判定。 |
| `src/utils/coreStats.js`（[文件](https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/src/utils/coreStats.js)） | 角色统计项列表包含攻击、生命、暴击、各元素/物理伤害、治疗效果、源石技艺强度、终结技充能效率、连携冷却缩减（`link_cd_reduction`，L25）。 | 说明工具承认这些属性名；结算公式是否完整使用需另行核对。 |

关键数据事实（只列结构，不复制数据）：

- `gamedata.json` 的干员条目中与连携有关的是 `link_duration`、`link_cooldown`、`link_gaugeGain`、`link_damage_ticks`、`link_allowed_types`、`link_anomalies`、`link_anomaly_delays`、`link_icon`；没有读到连携触发条件/表达式字段。对整份 JSON 检索字段名也未发现 `triggerWindow` 或 `trigger/condition/require` 命名的字段。
- `attack_segments` 每段字段为 `duration`、`gaugeGain`、`allowed_types`、`anomalies`、`damage_ticks`；`damage_ticks` 字段为 `offset`、`sp`、`stagger`、`boundEffects`。`allowed_types` 在编辑器中作为可用异常效果白名单使用（`DataEditor.vue` L1449-L1461），不是连携触发条件。
- 数据时间单位是秒，时间轴显示函数 `formatTimeLabel` 按 60 帧/秒换算（`src/stores/timelineStore.js` L1405-L1412），网格精度可在 `1/60` 秒与 `0.1` 秒间切换（同文件 L1816-L1821）。

## 2. 连携依赖

### 2.1 依赖连线 `connections`

- `Connection` 定义在 `src/simulation/compiler/types.ts` L35-L47：`from/to` 动作实例 ID，可选 `fromEffectId/fromEffectIndex/toEffectId/toEffectIndex`、`isConsumption`、`consumptionOffset`、`targetPort/sourcePort`。`ScenarioData.connections` 是可选数组（L10）。
- 连线的创建/校验在 `src/composables/useDragConnection.js`：`validateConnection` 只检查空 ID、自连、两端存在、同一动作/节点重复连线（L86-L150）；拖动结束调用 `store.createConnection`（L71-L84）。没有读到对连携类型、触发条件、时间窗口、冷却或主控权限的校验。
- 连线的数据用途在 `src/simulation/compiler/compileTimeline.ts` L207-L237：只有 `isConsumption === true` 且带 `fromEffectId` 的连线参与计算——把生产者特效的 `displayDuration` 截短到 `consumer.realStartTime - consumptionOffset - effect.realStartTime`，并标记 `isConsumed`。普通连线只作为绘图/语义标注；是否合法、是否实际触发，编译器不验证。`compileTimeline.test.ts` L294-L321 也只为「状态消耗」断言。
- UI 侧：`src/components/ActionConnector.vue`、`ConnectionPath.vue` 用 SVG 贝塞尔曲线绘制连线；`src/components/PropertiesPanel.vue` L750-L830 列出选中动作相关连线，并允许切换 `isConsumption` 与 `consumptionOffset`（L807-L826）。`scenario-1.ts` L956-L995、`scenario-2.ts` L827-L870 展示了带 `isConsumption` 与纯标注的连线样例。

### 2.2 触发窗口 `triggerWindow`

- `Action.triggerWindow` 是 Scenario 动作上的可选秒数（`types.ts` L170），不是 `gamedata.json` 字段。编辑器只在选中 `link` 动作时直接提供该输入框（`PropertiesPanel.vue` L530-L533），武器技能构建时也读取默认值（`timelineStore.js` L1746）。
- 语义一：显示在动作起手左侧的窗口条。`timelineStore.js` L2528-L2551 与 L2600-L2634 用 `max(0, realStartTime - triggerWindow)` 计算窗口起点与宽度；`ActionItem.vue` L257-L271、L542-L545 绘制该条。
- 语义二：对齐偏移。`timelineStore.js` L2456-L2497 的 `alignActionToTarget` 在 `LR`/`LL` 模式使用 `Math.abs(triggerWindow)` 作为对齐偏移。
- 语义三：负值幽灵动作。`triggerWindow < 0` 被定义为 ghost，不显示实体框（`ActionItem.vue` L56-L57），并被排除在时停/资源/失衡统计外（`timelineStore.js` L38、L2972、L3253、L3364、L3543；`compileTimeline.ts` L24-L30；`compileTimeline.test.ts` L139-L154）。
- 关键缺口：该字段没有被用作动作起手合法性判定。已读的编译器/模拟器代码中，`triggerWindow` 只用于确定时停源资格（`>=0`）和布局信息；`check`/事件队列中没有「窗口未开启则拒绝连携」的检查。连携是否可用、由谁触发、窗口是否过期，均不在这套公开源码的模拟器中判定。

### 2.3 冷却与连携触发条件

- `ActionItem.vue` L90-L103 计算连携显示冷却：`cooldown * (1 - link_cd_reduction / 100)`，缩减值限制在 0..100。
- 但 `src/simulation/` 内没有读到对 `cooldown` 的开始、推进、到期或拒绝逻辑；`compileScenario.ts` 只在创建 Actor 快照时初始化空 `cooldowns: new Map()`（L31）。`ActionStartHandler.ts` 只记录动作开始、处理 SP 暂停和 SP 消耗（L5-L45），不检查冷却或连携窗口。
- 因此，在这一提交里，连携依赖主要是「UI 手工连线 + 触发窗口条 + 显示用冷却」，不是由数据驱动并经过模拟器验证的触发系统。真实游戏的连携触发条件仍需客户端或其他证据。

## 3. 时间轴判定

| 环节 | 文件与位置 | 实际规则 |
| --- | --- | --- |
| 场景编译入口 | `src/simulation/compiler/compileScenario.ts` L60-L110 | 默认系统常量为 `maxSp=300`、`initialSp=200`、`spRegenRate=8`、`skillSpCostDefault=100`、`linkCdReduction=0`、`maxStagger=100`、`staggerNodeCount=0`、`staggerNodeDuration=2`、`staggerBreakDuration=10`、`executionRecovery=25`；合并 `scenario.systemConstants` 后调用 `compileTimeline(actions, scenario.connections)`。 |
| 动作排序与时间延长 | `src/simulation/compiler/compileTimeline.ts` L23-L81 | 按 `startTime` 稳定排序；时停源是未禁用且 `triggerWindow >= 0` 的 `link`/`ultimate`。`ultimate` 的时停量取 `animationTime || 1.5`；`link` 取与下一个时停源间隔的 `min(0.5, max(0.1, gap))`，没有下一个则 `0.5`。时停量累积为 `TimeExtension`。 |
| 动作/效果/命中换算 | `compileTimeline.ts` L84-L205；`timeContext.ts` L7-L69 | 动作落在时停期间的，起手延后至时停结束；跨时停的动作、特效和伤害 tick 通过 `getShiftedEndTime` 延长；计算自身持续时排除自身时停源（`excludeActionId`）。`TimeContext` 在游戏时间与真实时间之间做分段映射。 |
| 特效消耗截断 | `compileTimeline.ts` L207-L237 | 仅 `isConsumption` 连线按消费动作起手帧减去 `consumptionOffset` 截短 `displayDuration`，不检查消费动作是否合法或是否命中。 |
| 仓库内行为测试 | `src/simulation/compiler/compileTimeline.test.ts` L71-L291；`timeContext.test.ts` L8-L69 | 测试覆盖：时停期间开始的动作推迟、跨时停的动作/效果/伤害 tick 延长、禁用与幽灵动作忽略、连携时停可缩短、终结技时停不可缩短、多次时停累积。 |
| 模拟事件队列 | `src/simulation/engine/SimulationEngine.ts` L73-L101；`PriorityQueue.ts` L8-L11 | 事件按 `time` 进入优先队列，运行中按时间出队并在时间推进时调用 `state.advanceTime(dt)`；同时间事件没有显式阶段顺序，`sort((a,b) => a.time - b.time)` 依赖稳定排序的入队顺序。 |
| 事件生成与处理 | `src/simulation/simulator.ts` L15-L80；`events/ActionStartHandler.ts` L5-L55；`events/ActionEndHandler.ts` L5-L44；`events/DamageHandler.ts` L5-L51；`state/TeamState.ts` L17-L70 | 每个动作按真实起止和伤害 tick 入队 `ACTION_START`/`ACTION_END`/`DAMAGE_TICK`/`EFFECT_START`。动作开始暂停 SP 回复（`skill` 0.5 秒，`link/ultimate` 取 `freezeDuration` 或 1.5 秒），并扣除 SP；动作结束恢复 SP 或处决回 SP；伤害 tick 触发失衡和命中回 SP；SP 按速率连续回复。 |
| 其他时间/资源计算 | `timelineStore.js` L3236-L3590 | 失衡节点/破防、SP 时间线、终结技能量时间线在 store 中独立用秒计算；大招动画与强化期间不涨能（L3501-L3526）；连携/大招期间 SP 暂停（L3409-L3414）。这些是 UI 投影/辅助计算，不是带合法性的 `SimulationEngine` 事件校验。 |

## 4. 对照本仓库（xaihi）

### 4.1 本仓库已有能力

- 四槽 A-D、30 FPS 整数帧、`.xai` 轴解析与校验、`main`/`X` 主控切换、每角色声明顺序队列、`at=`/`when=ready`、初始 SP/能量、木桩。
- 固定阶段顺序 Clock → Boundary → Input → Resolution；动作受理检查顺序为主控、占用、冷却、连携窗口、SP、能量；成对使用 `main_final_strike` 与 `ally_combo_hit` 窗口；窗口为 `[命中帧, 命中帧+window)`，起手消耗。
- 共享语义事件记录投影到 `simulate` 轨道/摘要、`explain --frame/--command`、`analyze`（连携窗口、触发链、资源、空闲）与 `diff`（构筑/随机模式/轴长保护，显式命令 ID 对齐）。
- 多段命中、状态施加/刷新/层数/到期、阈值反应、装备命中触发器与内部冷却、攻击聚合、冷却 delta、SP 上限/周期回复、终结技能量上限/回充、循环重放、定帧局部搜索、命中参考核对。
- 本批新增合成验收（不涉及外部数据）：`fixtures/packs/chain-lab.toml`、`fixtures/axis/chain-ok.xai`、`fixtures/axis/chain-miss.xai`、`crates/xaihi-cli/tests/chain.rs`，覆盖 A 主控终结一击 → B 连携 → C 接队友连携、D 并发战技、仅改 C 一个 `at=` 请求后的窗口错过与 diff。

### 4.2 缺失原语（相对 Endaxis 已读源码）

| 缺口 | Endaxis 依据 | xaihi 现状 |
| --- | --- | --- |
| 时停/时间延长模型 | `compileTimeline.ts` L23-L205、`timeContext.ts` L7-L69：连携/终结技按秒产生全局冻结，推迟动作起手并延长动作、特效、命中 tick | 只实现 `Timeline` 时钟域；其他时钟域在加载时报不支持；没有时停量推导与跨动作/效果/命中延长 |
| 任意特效消费绑定 | `compileTimeline.ts` L207-L237：`isConsumption` + `consumptionOffset` 把目标起手帧映射到效果截断 | 状态只能由反应阈值消耗或到期，没有生产者特效到消费者动作的显式绑定与偏移截断 |
| 更丰富的异常/反应矩阵 | `reactions.ts` L18-L186：四种元素反应矩阵、物理破防/击倒/击飞/碎甲分支、`cancelIncoming/removeIds/spawnEffects` | 只有包内声明的通用 tag 阈值→消耗→结果状态规则，没有内置元素/物理异常矩阵 |
| 命中与异常绑定 `boundEffects` | `types.ts` L132-L137；`timelineStore.js` L3271-L3283 用绑定异常判断击飞/击倒加成 | `HitDef` 没有把命中与具体异常实例绑定的字段 |
| 失衡节点/破防时长/处决恢复 | `compileScenario.ts` 默认常量（L60-L71）；`timelineStore.js` L3236-L3350、L3385-L3391 | 只有单一 poise 归零触发 `EnemyBroken`，没有节点锁、破防持续、破防期间受伤/处决回 SP 规则 |
| 技能变体 | `DataEditor.vue` L1314-L1325、L2152+；干员条目 `variants` | 包内每个动作码只有一个定义，没有变体选择模型 |
| 连携冷却缩减属性 | `coreStats.js` L25；`ActionItem.vue` L90-L103 | 只有装备按动作的固定帧 delta，没有百分比冷却缩减统计项/聚合 |
| 秒制浮点与 60fps 显示 | `types.ts` 秒字段；`timelineStore.js` L1405-L1412 按 60fps 显示 | 内核只接受整数帧、数据包 `fps`（当前 30）；两者换算关系未验证 |

反过来，xaihi 比该 Endaxis 提交更严格的地方：xaihi 显式检查动作合法性、主控权限、每槽占用、冷却、连携窗口、资源与队列；Endaxis 的 `SimulationEngine` 没有读到这些拒绝/等待逻辑，其 `switchEvents` 也仍是 `TODO`。

### 4.3 未知项

- Endaxis 的 `triggerWindow` 与连携条件是否对应客户端真实机制：源码里它是可编辑的显示/对齐字段和时停源资格字段；`gamedata.json` 没有连携触发条件字段。不能据此声称 `main_final_strike`、`ally_combo_hit` 或 5 秒窗口是游戏真值。
- 时停量公式（连携按与下一时停源间隔钳制在 0.1–0.5 秒、最后一个 0.5 秒；终结技取 `animationTime`）只是该社区工具的实现，未由客户端帧数据验证。
- Endaxis 按 60fps 显示而 xaihi 按 30fps 建模；Perlica 参考切片里的 30fps 换算是本仓库假设，不是 Endaxis 数据字段给出的结论。
- `muri9/Endaxis` 是 fork 且冻结在 2026-02-24；父仓库 `Lieyuan621/Endaxis` 在 2026-12-18 仍有推送。本审计不包含父仓库后续变化。
- `gamedata.json` 无仓库许可证（GitHub API `license: null`）。本次只读取结构、字段名与源码行为，未复制任何角色/技能数值或 JSON 数据。
- 未读/未验证范围：Endaxis 的武器/装备修饰符公式、完整 UI 交互、i18n、`DataEditor` 保存后端、实际运行输出；这些不作推断。

## 5. 反例与最小验证点

1. **同名字段不同语义**：xaihi 的连携要求窗口是「动作能否起手」的运行时条件（`check.rs` 检查 `frame < until`，`chain-miss.xai` 在排他边界 `at=28` 被拒 `COMBO_NOT_READY`）；Endaxis 的 `triggerWindow` 是动作起手前的秒数条，只参与布局、对齐和时停资格。不能把 Endaxis 的 `triggerWindow` 数值直接当作 xaihi 的窗口长度。
2. **连线不等于触发验证**：Endaxis 的 `connections` 只限制自连/重复并在 `isConsumption` 时截短显示时长；没有验证源动作是否发生、是否命中、窗口是否有效。xaihi 若要做「消费增益/触发连携」必须新增显式触发器与合法性判定，不能只加绘图连线。
3. **时停会改变所有后续帧对齐**：`compileTimeline.test.ts` 的「时停期间开始的动作推迟」「跨时停动作延长」显示：在 30fps 整数帧内核里若忽略时停，后续命中/窗口/冷却全部偏移。最小反例是任何 link/ultimate 与主控终结一击或连携窗口重叠的时间轴；xaihi 当前只能把这些时钟域报为不支持。
4. **冷却显示与冷却判定分离**：Endaxis 在 `ActionItem.vue` 计算并展示连携冷却缩减，但模拟器没有冷却拒绝；xaihi 恰好相反，有冷却拒绝但没有 `link_cd_reduction` 百分比属性。两者都只能作为各自实现的边界，不能互相证明。
5. **数据不含连携条件**：`gamedata.json` 的 `link_*` 字段只有时长、冷却、充能、伤害 tick 与异常白名单；若需要「队友连携命中后开启窗口」等规则，必须来自额外规则/客户端证据，现有数据 schema 本身不足以证明。
6. **合成验收的边界**：`chain-lab` 只验证 xaihi 自身的 Simulation Contract（四槽顺序、并发、排他窗口、diff 归因），不验证 Endaxis 行为或客户端真值；规则缺口应继续用合成最小反例扩展，而不是按干员 ID 特判。

## 6. 复核入口

- 提交与仓库：<https://github.com/muri9/Endaxis/commit/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3>
- 数据：<https://github.com/muri9/Endaxis/blob/45fa4845f6bfacae18bc3f6edcfe356f6ce490e3/public/gamedata.json>；编辑器字段：`src/views/DataEditor.vue`；运行时类型：`src/simulation/compiler/types.ts`
- 依赖连线与窗口条：`src/composables/useDragConnection.js`、`src/components/PropertiesPanel.vue`、`src/components/ActionConnector.vue`、`src/stores/timelineStore.js`
- 时间轴：`src/simulation/compiler/compileTimeline.ts`、`src/simulation/compiler/timeContext.ts`、`src/simulation/engine/SimulationEngine.ts`、`src/simulation/engine/PriorityQueue.ts`、`src/simulation/simulator.ts`
- 静态测试：`src/simulation/compiler/compileTimeline.test.ts`、`src/simulation/compiler/timeContext.test.ts`
- 本仓库对照验收：`fixtures/axis/chain-ok.xai`、`fixtures/axis/chain-miss.xai`、`fixtures/packs/chain-lab.toml`、`crates/xaihi-cli/tests/chain.rs`
