# xaihi

面向 Agent 的《明日方舟：终末地》战斗研究与决策工具。玩家提出目标，Agent 根据持有名单与机制选择队伍、装备和打法。xaihi 用可复跑的实验回答**哪一轮会断、哪一步最怕按早、改动后要多切几次人**。

**xaihi 负责研究，战斗交给独立后端。** 当前接入 Endaxis 的本地回执。标准版不编译战斗模拟器，不下载或加载 Endaxis，也不上传玩家数据。没有回执时仍可配队、查装备、解释技能和导出计划轴。真实表现需要客户端验证。

[0.1.0 更新与迁移](CHANGELOG.md) · [Agent 使用指南](skills/xaihi/SKILL.md) · [职责与证据边界](docs/backends.md) · [开发计划](docs/plan.md) · [可选规则实验版](docs/lab.md)

## 从玩家需求到战斗证据

```mermaid
flowchart LR
    A["玩家条件"] --> B["Agent 选择队伍与打法"]
    C["本地图鉴与持有名单"] --> B
    B --> D["可编辑计划与实验条件"]
    D --> E["独立 Endaxis 环境"]
    E --> F["战斗回执"]
    F --> G["xaihi-core 验收与容错研究"]
    G --> B
```

```sh
cargo build --release --locked -p xaihi-cli
target/release/xaihi guide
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
xaihi data roster --include 小刻,洁尔佩塔,噗切娜,赛希 --compact
```

查询本地缓存使用 Python 3.11+，XAIP 可直接读取。先按关键词和连携初筛，再读候选人的完整战技、连携和终结技。用 `--must`、`--exclude` 标明必带或禁用，不会扩大持有范围。只看连携用 `--combo-only`。星级和点名取并集。同名记录归组展示，差异保留。技能说明适合选人，实际时序需要战斗回执。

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

`.xaihi/owned.txt` 每行一个名字，Git 默认忽略。星级在建档时展开，刷新数据不会自动获得新干员。首次保存不覆盖，后续用 `--add` / `--remove` 修改。带 `--owned` 时只在持有名单内筛选。普通 `--include` 遇到错字会提示相近名字并保留其余匹配，写入、必带和禁用要求精确匹配。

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
