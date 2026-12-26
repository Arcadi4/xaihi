# xaihi 配装与战斗轴指南

## 先按证据选入口

- 已有可选适配器的 `loop.mjs` 报告或成功的 `search.mjs` 报告，用 `xaihi review endaxis --report 文件`，不需要数据包和外部代码。可编辑项目、配队单、试插对比表不能当作复跑报告。需要重新生成报告时，只在有权使用的可信环境中按仓库 `tools/endaxis/README.md` 运行。不要自动下载、打包或分发 Endaxis。
- 已有原生数据包和 `.xai` 时，用 `xaihi review native --axis 文件 --cycles 3` 连续验证。需要解释失败、实验规则、核对命中时的 Buff 或测试定帧偏移时，用下文原生命令。
- 两者均可按每轮要求加 `--min-combos 2 --max-inputs 15 --max-switches 0`，要求技力不下降再加 `--no-sp-loss`，逐轮详情用 `--rounds`。阈值由玩家目标决定。读 `origin` 确认证据，`executionOk` 是执行检查，`ok` 还要求满足约束。失败看 `firstProblem` 与 `violations`。旧报告缺失的切人次数是未知。不要把两边的伤害、帧号或包内特殊规则互相套用。

## 判断操作容错

- 先确认原轴可执行。选择玩家关心的动作。原生用 `xaihi tolerance native --axis plan.xai --steps combo_c --radius 20 --cycles 3`。已有逐帧样本用 `xaihi tolerance endaxis --report offsets.json`。两者加上与原轴相同的约束。外部样本由 `loop.mjs` 加 `--steps step-3,step-4 --radius 31` 生成。单次报告和 `search.mjs --vary` 的几个采样点不足以证明中间每一帧。
- 看 `baseline.ok`，失败先修原轴。报告 `limitingSteps`、各步 `early` 和 `late`，用 `baseline.fps` 换算秒数。遇到失败，指出移动了哪步、偏移多少、实际在哪轮哪步出错。若为 `ScheduleBoundary`，说明会改变顺序、拆开同帧或越界。顶层 `ok` 表示整个指定半径通过。
- 只取与零相连的通过区间。测到半径仍通过时说“至少”。每次只改一个动作，每轮重复相同偏移。不要推断多个动作同时偏移、每轮抖动或无限循环。

## 玩家还要求配装、排轴或模拟时

仅要求配装时检查装备库存与效果，给出取舍后结束。需要战斗轴时再走下列流程。玩家不需要写 CLI 参数。

1. **确认环境**。运行 `xaihi data packs`。若 CLI 不在 PATH，仓库内可用 `cargo build --release -p xaihi-cli` 后调用 `target/release/xaihi`。外部包用 `--pack-dir DIR`。用 `--pack ID data find 名字` 对齐 ID，检查来源和缺失机制。缺必要数据就列出缺口，不混包、不补造真实数值。不要把合成结果交给玩家当实战推荐。
2. **整理条件**。区分必带、禁用、可借、装备件数、初始资源、目标、时限、是否要求循环，以及玩家能否接受同帧操作、频繁切换或精确输入。只追问会改变方案的缺失条件。未知库存时标明假设，不能保证玩家拥有。等级、武器、潜能、敌方机制和关卡限制若无法表达，明确标记为未验证。
3. **构造候选**。用 `xaihi --pack ID data pool --roster op1,op2,op3,op4 --gear g1,g2` 查看全队动作、可能的触发者和装备。省略列表表示不限制，明确无装备传 `--gear -`。从必带或核心爆发倒推窗口来源、主控终结一击、回充与空位。`possible` 仅表示来源动作有对应命中。遇到 `enemy-stacks-reached` 时，核对叠层次数、过期和 `consume-enemy` 消耗。仅从低于门槛升至门槛或以上才开窗，满层刷新不会重开。互相等待的连携无法自行启动。核对 `data show operator` 的命中偏移和 `data show gear` 的触发者、持有者、内置冷却和持续时间。优先解决能量、冷却与断链，再比较增益。
4. **写少量有差异的候选轴**。条件允许时写至少两套，例如回充装备与自回能队员。用下文语法保存到独立 .xai 文件，保持相同目标、结束帧、初始资源和稳定的显式命令 ID。按命中而非起手对齐 Buff。不要强塞无收益动作。先用 when=ready 找合法时点，交付前把玩家需要手动按的动作落为 at 并重新运行。
5. **统一验收**。用 `evaluate` 逐行淘汰 FAIL。硬条件优先，先修首个失败再复测。退出码为零只表示完成计算。PASS 只覆盖已声明约束和已建模规则。核对是否有用空槽、漏写输出动作或虚设初始资源换来的表面通过。不同队伍或装备比较用 evaluate，同构筑改时机用 diff。
6. **按玩家目标选择**。日常偏好少切换、分散操作、宽容错和多轮稳定。极限偏好关键命中覆盖和更短完成时间，保留代价和备选。合约逐条列出限制与可验证性，缺少敌人或特殊规则时只能做条件推演。具体阈值来自玩家或注明为试算假设。不要把场景名称当成固定难度档。对候选复跑 cycles、effects、timing，不能把单变量余量相加当作全队容错。
7. **交付**。给出首选和替代方案、每槽职责与装备数量、初始条件、按秒和帧排列的玩家按键表、同帧顺序、循环入口和断轴补救。附可复跑 .xai 文件、验证轮数、关键增益覆盖、最窄已测余量、取舍及未验证项。使用包内 FPS 换算，避免把简化伤害宣布为实战最优。

## 比较命令示例（仅合成教学）

```sh
xaihi evaluate --axis fixtures/axis/build-fast.xai --axis fixtures/axis/build-spaced.xai --axis fixtures/axis/build-steady.xai --axis fixtures/axis/build-retimed.xai --roster lead,link,follow,burst,steady --gear battery,plate --must lead,follow --actions M,C,E,U --require ult_d --min-combos 2 --min-gap 6 --max-inputs 5 --max-switches 0 --deadline 38
```

装备列表按件数扣减，多个副本重复写 ID。不同方案独立使用同一份库存。每个候选内干员 ID 不可重复。actions 要求各动作至少一次成功，require 检查命令 ID，min-combos 统计被消耗的条件窗口。min-gap 是所有受理起手间最小帧差，含切人、自动等待与并发；同帧为 0。它不能证明手动操作容错。deadline 允许动作恰好在该边界结束。比较时保持同包、同敌人、同轴长及每槽初始能量一致。

这个例子中，fast 有同帧操作。spaced 符合间隔但大招命中时增益已过期。retimed 把 D 的战技前置，保留 6 帧间隔，大招重新获得增益。若没有 battery，steady 通过自身战技回能，配 plate 仍能完成。遇到间隔冲突时尝试重排独立动作，并重新验证后续命中。

## 快速决策

- 先 `analyze --axis run.xai --compact`。窗口过期先看有没有对应请求。用 `explain --axis run.xai --command ID` 查询等待区间。每段只记录首个阻塞。
- 关键伤害查 `analyze --axis run.xai --effects`，加 `--focus ID --compact` 聚焦一次施法，按事件序号读增益来源与命中覆盖。不要把状态存在等同于增伤。
- 修改后用 `diff --old before.xai --new after.xai`。用 `--details` 查看逐事件差异。保持显式 ID 与构筑、初始资源、结束帧一致。
- 循环用 `analyze --axis run.xai --cycles 5`。可用 `--repeat-from ID` 指定重复起点。核对跨轮冷却、溢出和首次偏离，禁止以有限成功证明无限可持续。
- 帧余量用 `analyze --axis run.xai --timing m2 --range 467..601 --goal e2=706 --complete`。替换 ID 和目标，范围含两端，至多 4096 点。加 `--buff STATUS` 要求目标每段命中读取该修正。加 `--robust` 求已测范围内最大对称余量，只报告已测区间。
- 把 evaluate 的库存、动作和操作条件原样传给 timing 与 cycles。有任一筛选条件时也检查全部指令完成。例 `xaihi analyze --axis run.xai --timing combo_c --range 17..19 --goal ult_d=24 --buff pulse --min-gap 6 --min-combos 2 --robust`。只报告连续通过区间。未传条件的扫描不能替代筛选。
- cycles 每轮单独核对动作、指令 ID、连携数、输入次数、切换数及相对截止帧。间隔跨轮计算。带准备段时先查 preparation FAIL，准备段只检查完成，重复段用原 ID。例 `xaihi analyze --axis run.xai --cycles 3 --min-gap 6 --deadline 32`。确认最后一轮 constraints PASS，再看首次偏离。单轴增益覆盖仍需 effects 验证。
- data pool 列出的 absolute 区间按全局帧生效，不随循环或移轴平移。锁定期间 at 请求会被拒绝，when=ready 继续等候。查看 effects 的 consumer、consumed、remaining 区分消耗和施加。
- 对照本地记录用 `analyze --axis run.xai --verify-hits reference.hits`。要求同包、同帧率、完整顺序和期望值口径。详细示例见仓库 docs/analysis.md。

## 先看边界

- 当前仓库带四个开发包，包括 `chain-lab`（四槽连携与配装）、 `effect-lab`（合成装备与命中测试）、`synthetic-core`（纯合成夹具）和 `perlica-r9`（佩丽卡单干员参考切片）。数据和示例都只是输入，不是方法；也不是最终数据包或游戏真值。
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

- 技能变体/强化形态、任意条件表达式、非命中类装备触发、事件触发的冷却变速或重置。
- 其他连携触发条件、客户端连携队列顺序和局部时停、窗口刷新与冷却交互、SP 回复暂停/修正和返还、充能效率/特殊充能，以及能量获取的客户端触发点差异。
- 输入缓冲、取消窗口、连招取消、重击/闪避 offset、原生 `X` 的受理/打断规则。
- 完整属性/伤害公式、完整乘区、攻击/防御/元素抗性等真实公式。
- 非主控 AI 普攻及其资源/附着/触发；多目标、范围、站位、敌人主动行为。
- 当前参考切片未包含主控重击、下落攻击、处决、闪避动作，也没有真实敌人/异常/反应数据。
- 非 `timeline` 时钟域、等级/属性成长、完整装备词条。
- 循环语法、自动求解全局最优轴、自动读取玩家账号库存。
- 完整可模拟的真实队伍与正式 `.xpk` 数据包尚未接入；数据包加载失败时不要伪造数据。

## 使用 AKEData 生成包时

配队查询使用本地缓存，不要逐人联网查询。说明缺失或仍有数值占位符时标注未知，只有已建模的队伍才能声称模拟通过。

更新数据用 `xaihi data refresh`，默认跟随最新版本，缓存原始 JSON 到工作目录的 .xaihi/ake。仅核验缓存用 `xaihi data refresh --offline`。刷新不会替换模拟包。需要重建时，在项目根目录执行 `python3 -B tools/ake/import_ake.py --offline`，再用 `--pack-dir target/ake/generated/packs` 指定生成包。刷新与导入须使用相同版本和配置。

若提供 catalog.json，可以按名称、技能组与装备 ID 筛候选。先用指定 --pack-dir 的 data pool 核对可模拟对象。目录收录不保证动作、天赋或装备效果已实现。用 report.json 标注版本、技能等级与模板假设。durationFrame 和 exclusiveFrame 不可直接替代实际起手占用，展示倍率不能直接当作每击倍率。


## Endaxis 循环轴

玩家期望循环时，保留可编辑的单轮轴。已准备好 Endaxis 源码和战斗内核时，按仓库 `tools/endaxis/README.md` 用 `loop.mjs` 连续复跑，先看三轮，再拉长到目标时限。不要重置技力或冷却。检查 `problems`、每轮技能和窗口消费、技力趋势，定位最早失败的帧后修改单轮并复测。注明配装、木桩、初始资源、实测轮数、预留时间和未验证条件。没有战斗回执时只能称为计划轴，不能用导入成功代替复跑通过。

周期待定时用同目录 `search.mjs`。固定队伍、配装和动作顺序，指定 `--period 下限..上限 --cycles 轮数`。首轮缺技力或连携按早时可加 `--delay 帧数`。日常轴选关键操作，用 `--vary step-3,step-4=15,30` 分别测试每轮早按或晚按半秒、一秒。比较 `attempts` 中的失败、技力余量和偏移结果，再按玩家需求交付 `winner` 对应项目。缺触发条件时回到技能链，别反复拉长周期。写清搜索范围、改动步骤和实际通过的采样点，不承诺全局最短、连续容错区间或无限循环。

需要加动作时，先根据玩家偏好决定允许试哪些技能、时段和切人方式。用同目录 `variants.mjs` 固定周期，按 `--insert 1/普攻@125..245 --stride 30` 逐点比较。每个候选只加一个动作，多个候选不会叠加。只有策略允许切人时才加 `--allow-switch`。逐项看 `samples[].failure`、技力、切人和收益，收益小且操作更复杂时可保留原轴。选定后用单点 `--insert 1/普攻@185 --out plus.json --single` 导出，按需用 `search.mjs` 复测偏移。每次追加都要基于新轴重算。
