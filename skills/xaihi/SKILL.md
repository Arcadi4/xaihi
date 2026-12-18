---
name: xaihi
description: 使用 xaihi CLI 读取本地数据包、校验 .xai 排轴、模拟并解释帧级结果（当前为 v1 core 基础版）。
---

# xaihi 基础使用说明

## 快速决策

- 先 `analyze --axis run.xai --compact`。窗口过期先看有没有对应请求。用 `explain --axis run.xai --command ID` 查询等待区间。每段只记录首个阻塞。
- 关键伤害查 `analyze --axis run.xai --effects`，加 `--focus ID --compact` 聚焦一次施法，按事件序号读增益来源与命中覆盖。不要把状态存在等同于增伤。
- 修改后用 `diff --old before.xai --new after.xai`。用 `--details` 查看逐事件差异。保持显式 ID 与构筑、初始资源、结束帧一致。
- 循环用 `analyze --axis run.xai --cycles 5`。可用 `--repeat-from ID` 指定重复起点。核对跨轮冷却、溢出和首次偏离，禁止以有限成功证明无限可持续。
- 帧余量用 `analyze --axis run.xai --timing m2 --range 467..601 --goal e2=706 --complete`。替换 ID 和目标，范围含两端，至多 4096 点。加 `--buff STATUS` 要求目标每段命中读取该修正。加 `--robust` 求已测范围内最大对称余量，只报告已测区间。
- 对照本地记录用 `analyze --axis run.xai --verify-hits reference.hits`。要求同包、同帧率、完整顺序和期望值口径。详细示例见仓库 docs/analysis.md。

## 先看边界

- 当前仓库带三个开发包，包括 `effect-lab`（合成装备与命中测试）、`synthetic-core`（纯合成夹具）和 `perlica-r9`（佩丽卡单干员参考切片）。数据和示例都只是输入，不是方法；也不是最终数据包或游戏真值。
- 核心代码只保留通用方法（帧模拟、触发原语、数据加载、校验和输出投影）；干员/装备/队伍数值和推荐、示例轴、golden、来源说明都在输入层。新增数据优先只加输入文件，只有缺通用机制才改代码并补合成测试。
- `perlica-r9` 目前用于动作时限、冷却、原始伤害、SP 上限/固定周期回复、连携窗口和基础终结技能量回充的参考；异常附着、充能效率/特殊充能、SP 暂停/修正、武器装备和天赋潜能未建模，详见 `docs/data/perlica-r9.md`。动作的 `note`/`requires` 会显示限制和触发条件，看到未建模警告时不要把它当成已生效规则。
- 干员/装备/敌人/技能的具体事实必须从数据包和 CLI 输出读取，不要用模型记忆补数值。
- 当前只支持单木桩、单主目标；敌人不行动，不支持多目标、范围或站位。
- 非主控 AI 自动普攻不建模；其伤害、资源、附着和触发都不计入。
- 主控限制：只有当前主控可写 `M/H/P/F/D`；所有干员都可写 `C/E/U`；`X` 是队级切主控。
- 当前 `X` 只改变主控身份，不取消已进行的动作；这不代表原生游戏规则。
- 输入不模拟缓冲/取消；`at=N` 只在该帧尝试，`when=ready` 在最早合法帧接受。
- 当前 `M` 按完整普通攻击连段执行，不中断；不要把游戏里的取消窗口当成已支持。
- 如果数据包声明，内核支持团队 SP 上限和固定周期自然回复（`perlica-r9` 的近似口径是每 15 帧 +4）；也支持 pack 声明的 `main_final_strike` 和 `ally_combo_hit` 连携窗口。其他连携触发、窗口/冷却交互、SP 回复暂停/修正仍未支持。
- 终结技能量由命中定义里的 `energy-gain`（自身）和 `team-energy-gain`（全队）驱动，并受干员 `energy_max` 限制；`perlica-r9` 中 C 命中给全队 +6.5、E 命中给自身 +10，上限/消耗为 80。充能效率、特殊充能、回复暂停尚未支持。
- 装备可提供 `attack_flat`（加法）与 `attack_percent`（小数比例，如 0.1 表示 +10%），聚合进伤害攻击值：`(基础攻击 + flat 之和) × (1 + percent 之和)`；持有者的攻击状态在命中时按层加入相同加法池。
- 时序：整数帧，0 基，帧 `f` 覆盖 `[f, f+1)`；持续时间 `d` 的区间是 `[s, s+d)`；`end` 是排他结束帧（默认 30 FPS，来自数据包）。
- 消耗和冷却在动作起手时结算；冷却 = 基础值 + 该槽位装备修正，最低为 0；起手后的动态减冷却未支持。
- 伤害是合成管线：攻击 × 系数 × 可选暴击；不是完整游戏乘区/公式计算器。
- 随机模式：`expected`（默认）或 `seeded --seed N`；当前随机只覆盖命中暴击，状态改变型随机未支持。
- 数据包目前只支持 `timeline` 时钟域；其他时钟域加载时报错。

## 命令

所有命令可带全局 `--pack-dir <DIR>`；目录只有一个包时可省略 `--pack`，多个包时用 `--pack <ID>` 选包。

```sh
xaihi data list operators|gear|sets
xaihi data show operator|gear|set <id>
xaihi data find <text>

xaihi validate --axis run.xai
xaihi inspect --axis run.xai
xaihi equip preview --axis run.xai [--slot A=GEAR[,GEAR...]]...
xaihi analyze --axis run.xai --compact
xaihi simulate --axis run.xai [--summary] [--report FILE] [--from F --to F]
xaihi explain --axis run.xai --frame N | --command ID
```

- `data` 和 `inspect` 的 `_` 之后的事实是静态事实；`inspect` 不运行模拟，命令是否被接受由 `simulate`/`explain` 决定。
- `equip preview` 只做静态装备替换预览：`--slot A=g_cd,other` 替换槽位 A 的装备，`--slot A=` 清空，可以多次 `--slot`；输出 gear 变化、攻击聚合前后值和受影响动作的有效冷却前后差值。当前**只计算 `attack_flat`/`attack_percent` 攻击聚合与装备冷却修正**，其他属性、套装效果、消耗、能量和触发条件不会重算，也不会运行模拟。
- 反复改轴时先用 `analyze --compact`，每个失败只在 issues 列一次，省略固定说明。根据命令 ID 用 `explain --command` 查起手和冷却，必要时看局部轨道。最后一次阻塞原因不一定能解释整个等待区间。
- 资源 start 取第 0 帧动作前的初值，min/max 包括初值和每次资源变化后的值，同帧消耗后又回充也会记录低点。
- `analyze` 跑一次 expected 模拟并输出排轴指标：每条带 `requires` 动作的连携窗口 `opened/refreshed/consumed/expired/still-open/avg-consume-delay`、`触发源 → 目标` 窗口计数、命令失败点、SP/能量 start/end/min/max/gained/spent、各槽位 started/busy/idle，以及 `issues` 摩擦点列表（例如窗口过期）。它是指标报告，不是自动最优轴或单一难度评分。
- `data show operator` 会列出数据包提供的基础标签（稀有度/元素/职业/武器类型）、动作消耗、冷却、时长和每个命中的偏移、系数、状态效果，以及动作 `note` 和 `requires`（`main-final-strike` 或 `ally-combo-hit` 连携触发条件）；动作偏移从起手帧算 0 基帧。
- `inspect` 在动作事实外，加上当前槽位装备修正后的冷却、初始主控/资源、敌人基础和 `limitations` 列表。
- `data show`/`inspect` 末尾如果有 `provenance:`，那是数据包声明的来源与证据状态；优先按里面的链接和验证状态判断可信度，不要把它当成已客户端验证。
- `simulate` 默认打印逐帧轨道表；`--summary` 打印摘要；`--report` 把摘要写入文件但保留默认轨道输出；`--from/--to` 只裁输出区间，模拟仍从帧 0 开始。
- `explain --frame` 展开该帧按执行顺序发生的事件；`--command` 展开该命令的声明位置、队列位置、结果和关联事件。
- 退出码：`0` 成功；`1` 轴/数据包解析、加载、校验或输入错误；`2` 内部错误或写文件失败。

## 轴文件

当前语法是行式文本；`#` 开始注释，空行忽略：

```text
xaihi 1
pack synthetic-core
end 150
init sp=4 B.energy=30
main A
slot A alpha level=90 gear=g_cd
slot B beta level=90
enemy E1 dummy level=90

M A at=0 id=m_a
C A when=ready id=c_a1
U B when=ready id=u_b
X B at=55 id=x_b
```

- `xaihi 1`、`pack`、`end`、至少一个 `slot`、一个 `enemy` 是必需的；`main` 缺省为首个非空槽位。
- `init` 的键：`sp=<n>`（共享技力）或 `<slot>.energy=<n>`（该槽初始终结技能量）。
- `slot <slot> <operator-id> [level=<n>] [gear=<id>[,<id>...]]`；`enemy <label> <enemy-id> [level=<n>]`。当前等级只被解析，不参与数值缩放。
- 动作命令：`<CODE> <slot> at=<frame>` 或 `<CODE> <slot> when=ready`；切主控：`X <target-slot> at=<frame>` 或 `when=ready`。可加 `id=<id>`；没有显式 ID 时按出现顺序分配 `c1`、`c2`…。
- 命令按角色各自成队列，队级 `X` 成队级队列；队列内按轴中声明顺序处理，只有队首会被考虑。
- 同一帧内按声明顺序扫描；前一条被接受或拒绝后，后一条可在同帧成为队首。需要等待就绪用 `when=ready`，不要用 `at=` 猜延迟。
- 轴内无循环语法、相对帧或自定义变量。CLI 支持有限重放。

## 读结果

### 默认轨道表

- 一行一帧；列包括 `F`、`MAIN`、`SP`、每个槽位的 `_ACT/_HIT/_EN`、敌人 `_HP/_PS`，以及实际出现过的效果轨道（例如 `E1_EL`）。
- `MAIN` 是帧末当前主控；`SP` 是队级技力；`_EN` 是干员终结技能量；`_HP` 生命；`_PS` 失衡。
- 动作轨道：新动作/新连段第一帧写码（`M1..Mn`、`H/P/F/D/C/E/U`），延续帧 `^`，空 `.`；`X` 看 `MAIN` 变化，不单独占动作码。
- 命中轨道：`*` 或 `*N`。
- 效果轨道：`+N` 施加、`N` 持续层数、`~N` 刷新/变化、`-N` 消失层数；值是该帧结束后的状态。
- `.` 是空/填充；所有轨道单元格固定宽度；默认无 ANSI 颜色。

### summary 与 explain

- summary 的命令结果：`accepted`、`rejected`、`never-ready`、`not-reached`；拒绝原因包含 `NOT_MAIN`、`ACTOR_BUSY`、`ON_COOLDOWN`、`COMBO_NOT_READY`、`INSUFFICIENT_SP`、`INSUFFICIENT_ENERGY`、`AT_MISSED` 等。
- `resources` 列出资源变化；`cooldowns` 列出生效冷却和就绪；`effects` 列出状态变化与反应；`final` 是帧末资源/敌人状态；`totals` 是命中/伤害/失衡汇总。
- `explain` 使用同一份事件记录，带全局事件序号和阶段；同帧顺序是 clock → boundary → input → resolution。`--command` 可以看某条命令为什么没发生、发生在哪帧、关联了哪些事件。
- 数据或机制不支持时，不要猜测；报告错误或 `limitations`，改用已支持的输入。

## 当前未支持或只是近似的机制

- 技能变体/强化形态、任意条件表达式、非命中类装备触发、起手后的冷却变化/重置。
- 其他连携触发条件、连携队列顺序/时停、窗口刷新与冷却交互、SP 回复暂停/修正和返还、充能效率/特殊充能，以及能量获取的客户端触发点差异。
- 输入缓冲、取消窗口、连招取消、重击/闪避 offset、原生 `X` 的受理/打断规则。
- 完整属性/伤害公式、完整乘区、攻击/防御/元素抗性等真实公式。
- 非主控 AI 普攻及其资源/附着/触发；多目标、范围、站位、敌人主动行为。
- 当前参考切片未包含主控重击、下落攻击、处决、闪避动作，也没有真实敌人/异常/反应数据。
- 非 `timeline` 时钟域、等级/属性成长、完整装备词条。
- 循环语法、自动求解/最优排轴、批量队伍/构筑比较、玩家库存校验。
- 真实游戏数据和正式 `.xpk` 数据包尚未接入；数据包加载失败时不要伪造数据。
