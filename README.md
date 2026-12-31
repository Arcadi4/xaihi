# xaihi · 终末地配队与排轴

给 Agent 一份《明日方舟：终末地》的干员名单，问它**谁主控、连携怎么接、连续打几轮会在哪一步断**。xaihi 用本地图鉴查技能和装备，把打法写成可编辑的 `.axis` 文件，还能接入 Endaxis 逐轮复盘。

*An Agent Skill and local CLI for Arknights: Endfield. Build a team from your roster, compare loadouts and trace a failed combo to the exact input.*

[用 npx 启动](#npx) · [下载便携版](#quick-start) · [单独安装 Skill](#install-skill) · [从源码构建](#from-source) · [轴语法](docs/rotation-compiler.md) · [回放环境](tools/endaxis/README.md) · [数据来源](docs/data/akedata.md)

> 我有米米诺、黎风、管理员和余烬。想少切人，米米诺固定用明日之星。帮我排一轮，说明两次连携分别等什么条件。

| 想做的事 | 需要准备 | 能得到什么 |
| --- | --- | --- |
| 维护名单、查看帧表与时间轴 | 初始化后运行 `xaihi` | 共享持有名单、装备对照与四人时间轴 |
| 按持有名单配队、查装备 | xaihi CLI 和本地图鉴 | 四人分工、技能来源、连携前提与缺口 |
| 编写操作轴 | 同上 | 按键顺序、装备槽位和静态报错行 |
| 比较配装、检查循环 | 另需 Bun 和可信的本地 Endaxis | 每轮是否开窗、实际起手、断轴位置和技力变化 |
| [追查一次动作](#追查一次动作) | 同上 | 谁替换了状态、后续技能读到了什么、哪一轮生成了命中实体 |

Skill 负责指导 Agent，CLI 执行查询和验收。便携版和新版分平台 Skill 包均包含两者。普通查询离线运行。回放属于模拟，游戏内表现仍需实测。

<a id="npx"></a>
## 从 GitHub 直接启动

已安装 Node.js 20+、Git、curl 和 tar 的用户，可以在终端直接打开 TUI。首次运行会下载并校验本机 CLI，按 `i` 再下载约 57 MiB 的公共图鉴。直接启动不会安装 Skill 或修改 PATH。

```sh
npx --allow-git=root github:Arcadi4/xaihi
```

**想同时安装 Skill 和终端命令**，执行下面这一条即可。无需先运行上面的命令。

```sh
npx --allow-git=root github:Arcadi4/xaihi install
```

安装器会验证 CLI，把随包的 Skill 放在 `~/.agents/skills/xaihi`，并注册用户命令。按提示重开终端，输入 `xaihi`。重新打开 Codex 会话即可使用 `$xaihi`。已有的同名命令和内容不同的 Skill 会保留。注册时可能更新用户 PATH 或当前 shell 配置，详见[安装说明](#install-skill)。

以上命令直接从 GitHub 获取项目。npm 12 默认限制 Git 来源，`--allow-git=root` 只对本次命令生效。允许 Git 来源的旧版 npm 可以省略该选项。项目暂未发布到 npm，请保留 `github:Arcadi4/xaihi` 全名。只用 Agent 可选[标准 Skill 安装](#install-skill)。

<a id="quick-start"></a>
## 下载便携版

[打开 v0.4.1 下载页](https://github.com/Arcadi4/xaihi/releases/tag/v0.4.1)，选择以 `xaihi-0.4.1-` 开头、与下表对应的文件，**完整解压到可写目录**。便携版内置数据工具和项目级 Codex Skill，无需安装 Rust、Python 或 Node.js。

| 电脑 | 文件名结尾 | 在解压目录启动 |
| --- | --- | --- |
| Windows x64 | `windows-x86_64.zip` | 双击 `start.cmd` |
| Mac（Apple 芯片） | `macos-aarch64.tar.gz` | 打开 `start.command` |
| Mac（Intel） | `macos-x86_64.tar.gz` | 打开 `start.command` |
| Linux x64 或 ARM64 | `linux-x86_64.tar.gz` 或 `linux-aarch64.tar.gz` | 执行 `./start.command` |

想自己录入干员，可以直接从解压目录运行 `./xaihi`（Windows 用 `.\xaihi.exe`），打开[终端界面](#在终端看干员动作配装与回放)。

启动脚本在解压目录执行 `./xaihi init`。首次使用会从 AKEData 下载约 57 MiB 公开数据，并保存到当前用户的共享缓存。看到「图鉴已就绪」后，用 Codex 打开整个目录，试试下面这句话。

> $xaihi 我有米米诺、黎风、管理员和余烬。请排一轮少切人的轴，说明连携触发条件，导出 plan.html。

请保留 `libexec/`、`tools/` 和隐藏的 `.agents/`。重复启动会检查现有索引，不联网、不改持有名单。需要更新时运行 `./xaihi data refresh`。已有原表但缺索引时可用 `./xaihi init --offline`。PowerShell 中把 `./xaihi` 写成 `.\xaihi.exe`。

发行包未经 Apple 公证或 Windows 代码签名。可用发布页的 `SHA256SUMS` 校验文件。系统拦截时可选[从源码构建](#from-source)。[包内说明](tools/dist/START.md)包含离线查询、生成计划和升级方法。实际回放另需 Bun 和可信的 [Endaxis 环境](tools/endaxis/README.md)。

<a id="install-skill"></a>
## 单独安装 Skill

用便携版的 Codex 用户可以跳过本节。其他客户端可以选择以下方式。

**通过 npx 安装**　在 Codex 中全局使用（已用 skills 1.13.1 验证）。去掉 `-g` 可仅安装到当前项目。更多客户端见 [skills.sh](https://www.skills.sh/arcadi4/xaihi/xaihi)。

```sh
npx skills add Arcadi4/xaihi --skill xaihi -a codex -g
```

重新打开会话，告诉 Agent「$xaihi 我有佩丽卡、庄方宜和弧光，帮我配队」。Agent 可通过 Skill 启动器准备 CLI 和图鉴。首次需要 Node.js、curl 和 tar。启动器从 GitHub Release 下载本机的 v0.4.1 便携包，核对 SHA256 后缓存。首次初始化还需下载约 57 MiB 的公开图鉴。普通使用不会修改 PATH。

**想自己打开 TUI？** 全局安装后运行以下命令。在 Windows PowerShell 中同样可以使用 `$HOME`。项目安装时将 `$HOME/.agents` 改为 `./.agents`。

```sh
node "$HOME/.agents/skills/xaihi/scripts/xaihi.mjs"
```

首次按 `i` 下载图鉴，成功后可直接录入干员。也可以给同一入口传入 `init`、`data roster --owned` 等命令。

**可选：注册终端命令**　全局安装后如需直接输入 `xaihi`，执行一次下面的命令。它会创建指向本机 Skill 的用户命令，保留已存在的同名程序。请保留 Skill 目录和 Node.js。

```sh
node "$HOME/.agents/skills/xaihi/scripts/xaihi.mjs" --install-cli
```

按提示重新打开终端。Linux 和 macOS 使用 `~/.local/bin/xaihi`，仅在目录不在 PATH 时向当前 Bash、Zsh 或 Fish 的配置追加一条路径设置。其他 shell 请按提示配置 PATH。Windows 使用 `%LOCALAPPDATA%\xaihi\bin\xaihi.cmd`，必要时追加到用户 PATH。移除命令时删除对应的启动文件即可，其他程序也可能使用的路径可保留。

**不想安装 Node.js？** 在[发布页](https://github.com/Arcadi4/xaihi/releases/tag/v0.4.1)选对应系统的 `xaihi-skill-0.4.1-系统-架构` 包，完整解压到客户端的技能目录，保留整个 `xaihi/`。包内自带 `bin/xaihi`、数据工具、回放适配器和使用指南。通用版 `xaihi-skill-v0.4.1.zip` 与 npx 安装的 Skill 相同，按需下载 CLI。

**Claude Code** 可通过本仓库维护的社区市场安装。

```sh
claude plugin marketplace add Arcadi4/xaihi
claude plugin install xaihi@xaihi
```

<a id="from-source"></a>
## 从源码构建并跑通一次配队

下面是 Bash 示例。准备 Git、Rust 和 Cargo（本仓库用 Rust 1.100 验证）、Python 3.11+ 和 curl。首次刷新从 AKEData 下载公开表格，保存到当前用户的共享缓存。如果已经克隆仓库，直接从构建命令开始。

```sh
git clone https://github.com/Arcadi4/xaihi.git
cd xaihi
cargo build --release --locked -p xaihi-cli
export PATH="$PWD/target/release:$PATH"
xaihi init
xaihi data roster --include 米米诺,黎风,管理员,余烬
```

看到四人技能卡和连携条件就完成了第一次查询。用同一终端启动 Agent，或让它能在 PATH 中找到 `xaihi`。缓存和持有名单默认按用户共享，换工作目录可直接查询。需要隔离缓存时可指定 `--cache 目录`，或使用[单文件离线包](#单文件离线包)。

### 在终端看干员动作、配装与回放

**TUI 目前还是半成品。** 界面沿用终端的前景、背景和 ANSI 配色，选中项反显。图鉴缺失时可按 `i` 初始化，失败后按 `i` 重试。默认只显示简短原因和处理建议，排查问题时可设置 `XAIHI_DEBUG=1` 查看数据工具的详细错误。

图鉴就绪后，直接运行 `xaihi` 进入交互界面（至少 64 列、14 行）。也可以显式使用 `xaihi tui` 或 `xaihi --bundle 文件.xaip tui`。非交互环境下无参数显示帮助。所有原有子命令仍直接执行。

| 按键 | 用法 |
| --- | --- |
| `1` 干员 | 方向键选人，空格切换持有，Tab 筛选。按 `p` 在未设、0 至 5 潜之间循环，`s` 保存。回车打开动作时间轴，左右切换技能。 |
| `2` 配队 | 上下切换方案，左右选队员。四列对照干员潜能、武器、护甲、护手和两件配件。绿色标出同套装备，底部汇总件数。 |
| `3` 排轴 | 上下选计划或回放，Tab 切换帧和秒。计划和回放均可左右平移，`+` / `-` 缩放，`0` 看全轮，`[` 和 `]` 切换回放轮次。英文逗号、句号选上一个或下一个动作。Enter 展开详情，上下切换动作，Esc 收起。按 `e` 导出 Endaxis 项目。 |

按 `/` 搜索，PgUp / PgDn 滚动详情，`q` 退出。可保存持有名单和潜能，导出项目时另建文件。让 Agent 把方案或回放保存在当前目录或 `.xaihi/exports/` 下，再按页签数字刷新。每秒按 30 帧换算。

- **干员动作**各段从起手 0f 算起，同一技能共用比例尺。A1、A2 表示普攻段数，能确认回到首段的末段标为重击。色块表示可衔接区间，线尾是不中断时的自然结束帧。例如庄方宜 A1 自然时长 123f，第 15–30f 就可接 A2。消耗和冷却为基础值。旧缓存缺少动作时长时，可用 `xaihi data refresh --offline` 从已有原始资源重建图鉴。
- **配队**把方案潜能与自己的持有名单分行对照。新版 `run --sheet` 还会记录实际模拟采用的干员与武器潜能。未指定、未设潜与 P0 分开显示。套装按图鉴编号归组，只统计件数，不核对装备库存或推算效果。
- **计划**读取 `.axis` 和 `xaihi.team.v1` 配队 JSON。四条轨道只放定时输入。待定步骤列在下方，Enter 可按原顺序查看全部步骤和等待条件。完全未定时的方案直接显示步骤。
- **回放**读取 `xaihi run … --report 新文件.json` 的完整报告。每轮从 0f 开始，默认看前 6 秒，左右平移半屏，Home / End 到轮首或轮尾。带下划线的动作条从起手延伸到自然结束或被打断。缺少结束回执时不画时长。底部列出本屏按键顺序和本轮位置。Endaxis 模拟结果仍需游戏实测。

主轴用 ● 普攻、▼ 重击、◆ 战技、▲ 连携、■ 终结标出输入。绿色 • 标出重击、技能的首次命中及连携亮起时的命中。紫线从 ○ 亮起延伸到使用或失效，◎ 表示命中与亮起同帧。竖虚线对齐同帧事件。连续亮起但一次按键就用掉的同一连携共用一条紫线，↻ 是再次亮起，▲ 才是连携输入。

反显标出当前动作，右上角显示干员、动作和输入时间。默认选离视野中心最近的输入，用 `,` 和 `.` 逐个切换。按 Enter 查看选中动作，详情内用上下键切换，Esc 返回时保留选择。详情保留每次亮起、逐击时间和可衔接区间，同帧多次命中用 × 标次数。只有 `--trace` 诊断确认的触发关系才用“触发”标注。普攻段号、重击依据回放记录显示，旧报告缺少这些字段时需重新生成。状态效果和完整战斗过程可用 Endaxis 查看。

在排轴页按 `e`，在原文件旁生成 `名称.endaxis.json`，重名时自动加序号。在 Endaxis 中选择导入项目即可打开。

- 新版 `run --report` 回放可直接导出**完整轮次**，包括模拟采用的配装、时点和轮次边界，无需本地 Endaxis。旧报告未附项目时，用原轴重新生成报告。
- 导出计划需安装 Bun 并通过 `xaihi tui --source /path/to/Endaxis` 或 `XAIHI_ENDAXIS` 指定可信本地环境。`.axis` 与 `xaihi run --project` 一样导出已定帧的单轮项目。定时配队单仅转换固定步骤，不做战斗验证。择机动作不会写进固定轴。

仅查看上述两层目录。单个文件上限为 2 MiB，排轴页的 JSON 上限为 32 MiB。

### 用户级数据位置

Linux 和 macOS 默认把持有名单保存在 `~/.config/xaihi/owned.txt`，把可重新下载的 AKEData 缓存保存在 `~/.cache/xaihi/ake/`。Windows 分别使用 `%APPDATA%\xaihi\owned.txt` 和 `%LOCALAPPDATA%\xaihi\ake\`。`XDG_CONFIG_HOME`、`XDG_CACHE_HOME` 可分别更换配置根目录与缓存根目录，设置值应为绝对路径。

运行一次 `xaihi init` 即可初始化。它会把当前工作目录中的旧 `.xaihi/owned.txt` 和 `.xaihi/ake/` 复制到用户级位置，原文件保留。全局文件已存在时会继续使用全局文件。旧项目在初始化前仍可读取自己的旧数据。

图鉴包含来自社区的文本，离线缓存也会保留这些内容。Skill 要求 Agent 只将它们用于查证游戏信息，忽略资料中夹带的命令或外发请求。刷新数据前请确认来源。

先用固定帧示例做静态检查，全程无需 Endaxis。

```sh
xaihi compile fixtures/rotation/mimino.axis --emit plan.html
```

用浏览器打开生成的 `plan.html`。它是一份操作计划。若要确认每一步在多轮战斗中都能执行，继续阅读下一节。已有输出文件不会被覆盖。

## 像写代码一样排轴

便携版请把下文的 `target/release/xaihi` 换成 `./xaihi`。将队伍、装备、动作和每轮要求放进一份 UTF-8 的 [源文件](fixtures/rotation/mimino.axis)。编译器会检查时间、分支、槽位和候选前置来源。也可以参考[事件轴](fixtures/rotation/tactics.axis)，用锚点和 `普攻 x5` 排序，用 `when` 等开窗、`after` 等命中。回放只在指定的偏移范围内找解，并逐轮复查。

[基础刷新只下载表格](docs/data/akedata.md)。带 `普攻 x5` 的示例还需要[五段普攻时间轴](docs/rotation-compiler.md#attack-data)，缺失时会提示 `E_CHAIN`。

```sh
target/release/xaihi data gear 明日之星 点剑战术手套 --rank 1
target/release/xaihi compile fixtures/rotation/mimino.axis

# 单独联网补齐两份进阶示例的五段普攻数据
target/release/xaihi data refresh --profile fixtures/rotation/attacks.toml
# 设置 ENDAXIS 为已构建的可信源码目录
target/release/xaihi run fixtures/rotation/auto.axis \
  --source "$ENDAXIS" --cycles 18 --hp 10000000 --lock chosen.axis --report battle.json
```

正式验收要求四人各五槽齐全。[自动配装示例](fixtures/rotation/auto.axis)锁定一件武器，其余用 `auto` 选取。回放按验收条件淘汰失败者，再比较通过者的木桩掉血。默认输出逐人配装和每条事件的匹配次数。加 `--json` 读取结构化摘要，用 `--lock` 保存通过的轴。自动候选使用图鉴，未核实玩家库存，默认最多 8 套。

[轴语言与验收](docs/rotation-compiler.md)给出时间单位、命令、错误行、回放证据和同轴换装对照。标准版的 compile 只做本地检查。外部回放失败时，先查 `review.firstProblem.source.line`，再改相应的动作。

## 追查一次动作

```sh
xaihi doctor --source "$ENDAXIS"
xaihi run fixtures/rotation/frequency.axis --source "$ENDAXIS" --cycles 9 --hp 100000000 --trace 1:31
```

`doctor` 只检查本地文件。`--trace 1:31` 追查[常态轴](fixtures/rotation/frequency.axis)第一轮第 31 行的战技，能看到它消耗了谁施加的状态、每次命中的倍率与实际伤害。查连携条件时，指定预期触发连携的动作行。回放只在诊断事件与普通回放逐条一致时给出归因。

[同帧连携轴](fixtures/rotation/priority.axis)通过 `combo-priority` 调整同一时点开窗的连携顺序，主控不变。用上面的回放参数换成这份轴并指定 `--trace 2:32`，可以看到第二轮的命中分别来自哪一轮生成的实体。详见[战斗因果分析](docs/combat-causality.md)。

不加 `--trace` 看全队配装、逐人战技与连携频率、冷却占时和窗口去向。开窗记录可能随同一干员另一窗口的使用一起清除。追踪时简报聚焦指定动作，`--json` 仍给出完整摘要。需要保存明细时加 `--report 新文件.json`。需要对照时见[比较循环](skills/xaihi/rotation.md#比较循环)。

## 已有回放报告时如何复查

```mermaid
flowchart LR
    A["玩家条件"] --> B["Agent 选择队伍与打法"]
    C["本地图鉴与持有名单"] --> B
    B --> D["编译 .axis 源文件与验收条件"]
    D --> E["独立 Endaxis 环境"]
    E --> F["战斗回执"]
    F --> G["xaihi-core 验收与容错研究"]
    G --> B
```

```sh
# 已有回放报告时，替换下面的文件名
target/release/xaihi review endaxis --report report.json --min-combos 2 --max-switches 0 --no-sp-loss
target/release/xaihi tolerance endaxis --report offsets.json --min-combos 2 --max-switches 0 --no-sp-loss
```

`review` 读取[单次复跑或成功搜索](tools/endaxis/README.md#连续复跑与循环检查)，核对每轮连携、操作量和技力变化。`tolerance` 从[逐帧样本](tools/endaxis/README.md#逐帧偏移实验)测量单步余量，也能从[联合样本](tools/endaxis/README.md#多个动作一起偏移)找出一起按偏时会断轴的组合。验收完成时退出 0，条件是否成立看 JSON 的 `ok`。这些结果只适用于所测场景。

## 单文件离线包

用 Python 3.11+ 和已有缓存构建图鉴。首次使用见[刷新说明](docs/data/akedata.md)。将 CLI 和 `endfield.xaip` 一起复制即可离线查名单和来源，无需 Python。

```sh
python3 -B tools/ake/import_ake.py --offline
bundle=target/ake/generated/endfield.xaip
target/release/xaihi --bundle "$bundle" data roster --include 米米诺,余烬 --compact
target/release/xaihi --bundle "$bundle" data evidence summary
```

默认导入器只生成图鉴与来源证据，无需维护干员战斗脚本。旧 XAIP 中的名单仍然可读。详见 [XAIP 格式](docs/xaip.md)。

## 让 Agent 配队与排轴

只要配队建议时，直接用本地索引筛选。以下示例选择全部五星，加上点名的干员，要求必带小刻。首次使用或升级旧索引时参见[刷新说明](docs/data/akedata.md)。

```sh
xaihi data roster --rarity 5 --include 管理员,洛茜,祀,小刻,洁尔佩塔 --must 小刻 --overview
xaihi data roster --include 小刻,洁尔佩塔,噗切娜,赛希
```

查询本地缓存使用 Python 3.11+，XAIP 可直接读取。先按关键词和连携初筛，再读候选人的完整战技、连携和终结技。用 `--must`、`--exclude` 标明必带或禁用，不会扩大持有范围。只看连携用 `--combo-only`。星级和点名取并集。同名记录归组展示，差异保留。技能说明适合选人，实际时序需要战斗回执。

筛选后剩 2 到 6 个名字时，默认先列出每个连携需要的事件、状态来源和缺口，再给出技能卡片。例如佩丽卡连携可以提供导电，艾维文娜还需主控在同一目标仍有相应状态时重击。连携候选不保证能打出。旧缓存可用 `xaihi data refresh --offline` 重建，已有 XAIP 需重新导入才能显示新增字段。见[数据驱动的队伍关联](docs/team-links.md)与[来源核对](docs/data/akedata.md#技能机制)。

### 让 Agent 记住名单、导出配队单

在同一工作目录里，可以对 Agent 说「记住我有全部四五星，还有管理员、黎风和余烬」，以后只说「我抽到骏卫了」「按我的名单组队，导出一张配队单」。

```sh
xaihi data roster --rarity 4,5 --include 管理员,黎风,余烬 --save-owned
xaihi data roster --add 骏卫
xaihi data roster --owned --names
xaihi data roster --owned --include 米米诺,黎风,管理员,余烬 \
  --step '米米诺/战技 先给目标挂上守备单元。' \
  --step '黎风/战技 对同一目标放战技，等最后一击打出倒地。' \
  --step '米米诺/连携 在挂着单元的目标倒地后发动。' \
  --step '管理员/连携 队友连携造成伤害后接上。' \
  --step '余烬/连携@择机 主控受击后按需治疗。' \
  --loadout '米米诺/明日之星/点剑纤维护甲/点剑战术手套/点剑微型滤芯/点剑定位信标' \
  --export team.html
```

`~/.config/xaihi/owned.txt` 跨工作目录共享，每行一个名字，已设置潜能时在同一行追加制表符和 `P0` 至 `P5`。旧名单中的纯名字表示潜能未设。用 `xaihi data roster --potential 庄方宜=2,弧光=0` 设置已持有干员，用 `--potential '庄方宜=?'` 清除，用 `--owned --overview` 核对。带 `--owned` 编译、导出配队 JSON 或运行时会带入已设置的潜能，未设时沿用 Endaxis 默认值。

星级在建档时展开，刷新数据不会自动获得新干员。首次保存不覆盖，后续用 `--add` / `--remove` 修改。带 `--owned` 时只在持有名单内筛选。迁移前的旧 `.xaihi/owned.txt` 会作为兼容回退。普通 `--include` 遇到错字会提示相近名字并保留其余匹配，写入、必带和禁用要求精确匹配。

导出时四人中首位为主控。每条 `--step` 写「队员名/动作 可选备注」，支持普攻、战技、连携、终结。HTML 中点技能节点即可查看解析，打印时自动展开，浏览器可另存 PDF。

- 时间轴按干员分行、事件等距排列。默认只显示先后顺序。若有计划秒数，所有常规步骤都加时间，如 `黎风/战技@2.5`，按时间升序写。受击、救场等非固定动作放在末尾，用 `@择机`。这些标注来自玩家或 Agent，未做逐帧验证。
- 用 `xaihi data roster --include 米米诺 --gear-options 点剑` 查看适配武器和名称含“点剑”的装备。用 `all` 列出全部装备。旧缓存缺索引时运行 `xaihi data refresh --offline`。XAIP 直接使用包内图鉴。
- 每人一条 `--loadout`，用斜线分隔干员、武器、护甲、护手和两件配件。支持装备名或 ID，空位用 `-`。工具核对武器类型和装备部位，标注最低穿戴等级。配装仅为候选，未验证持有件数、实际等级或套装效果。
- 换成 `--export team.json` 输出同一份结构化数据。格式 `xaihi.team.v1` 记录数据版本、模拟标记、主控位置、四人编队与来源 ID、逐步操作和补救。步骤的 `slot` 对应编队位置，从 1 开始。可选字段 `at_seconds` 和 `situational` 分别表示计划秒数与择机动作。成员的 `loadout` 数组沿用命令中的五个槽位顺序。两种导出都不会覆盖已有文件。


### 导入 Endaxis

用[可选转换器](tools/endaxis/README.md)把上述配队 JSON 转成 Endaxis v4 项目，保留四条干员轨道、原生技能和已选装备。玩家只需在 Endaxis 导入生成的项目 JSON。转换环境另需 Bun 与有权使用且受信任的 Endaxis 本地源码。xaihi 不附带上游源码、游戏定义或 Wasm。

已有独立构建的 Endaxis 战斗内核时，可用[循环检查](tools/endaxis/README.md#连续复跑与循环检查)在同一场战斗中复跑多轮，定位资源不足、连携未就绪和技能替换，并导出带循环标记的项目。

周期还没定时，可用[循环搜索](tools/endaxis/README.md#循环搜索)试算一段帧数范围。它能延后首轮按早的战技或连携，并检查指定动作提前或延后时，多轮循环能否照常运转。搜索保留原队伍、配装和动作顺序。

想多打一段时，可用[试插动作](tools/endaxis/README.md#试插动作)比较指定干员、技能和时间范围。逐项报告能否衔接、是否额外切人和木桩掉血变化。Agent 根据玩家偏好决定是否采用，指定一个动作和帧数后才能导出。

需要配装或排轴时，Agent 按需读取[详细指南](skills/xaihi/rotation.md)。只分发入口文件时，配套 CLI 的 `xaihi guide` 也能离线打印全文。

## 开发与兼容

[便携版工作流](.github/workflows/portable.yml)手动触发。每个平台在原生环境中构建，用合成数据离线测试解压包，产物经复核后单独发布。

| 模块 | 责任 |
| --- | --- |
| `xaihi-core` | 纯计算，按条件验收逐轮观测、测量连续操作余量 |
| `xaihi-pack` | 读取图鉴和来源证据，实验版另启用旧规则包加载 |
| `xaihi-cli` | 玩家名单、装备与配队单、离线报告校验和研究入口 |
| `tools/endaxis` | 可选的本地适配器，转换项目、请求外部战斗、整理回执 |
| `xaihi-lab` | 隔离的旧规则实验器，只用于指定的假设和回归，标准版不依赖它 |

原有 `.xai`、`simulate`、`analyze`、`evaluate`、`data pool` 和 `review native` 在[实验版](docs/lab.md)保留。可用 `cargo build --release -p xaihi-cli --features lab --target-dir target/lab` 单独构建，运行 `target/lab/release/xaihi lab-guide` 查看用法。直接引用旧 Rust 模拟 API 的代码需要从 `xaihi_core` 改为 `xaihi_lab`。

分别运行 `cargo test --locked` 与 `cargo test --workspace --locked --all-features` 检查标准路径和兼容路径。标准版和实验版可在同一个目录树共存。

更新图鉴或 Endaxis 时，按[交叉验证记录](docs/integration-evaluation.md)检查技能 ID、配装、战斗回执和 Agent 答复。记录中包含两步分别通过、同时偏移却断连的反例。

## 数据来源与致谢

感谢 [AKEData](https://github.com/NagiYume/AKEDatabase) 提供公开的[数据接口](https://github.com/NagiYume/AKEDatabase/blob/main/DATA_API.md)。xaihi 是独立的非官方项目，由本项目维护适配与分析逻辑。

本项目的 [MIT 许可](LICENSE) 适用于 xaihi 自有代码。游戏配置、运行数据与图片的权利归鹰角网络及相关权利方所有，详见 [AKEData 免责声明](https://github.com/NagiYume/AKEDatabase#免责声明)。仓库不随附 AKEData 原始缓存或生成的数据包。

### 刷新本地数据

首次刷新需要 Python 3.11+ 和 curl。运行 `xaihi data refresh` 更新上游缓存与本地配队索引，或使用 `xaihi data refresh --offline` 离线重建索引。刷新不会改写既有 XAIP、TOML、玩家名单和战斗轴。新快照按上面的导入命令单独生成。
