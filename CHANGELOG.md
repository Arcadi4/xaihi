# 更新记录

## 0.4.1 · 2026-12-31

- **首次使用**　直接运行 `xaihi`，按 `i` 下载图鉴，失败后可原地重试。网络异常、缓存损坏和权限问题会显示处理建议。
- **终端界面（半成品）**　沿用终端前景、背景和 ANSI 配色。支持 `NO_COLOR`，选中项反显。
- **Skill 安装**　新增五种内置 CLI 的分平台 Skill 包。通过 npx 安装时由启动器下载并校验对应平台的 CLI。可按需注册用户命令。

## 0.4.0 · 2026-12-31

- **终端界面（半成品）**　运行 `xaihi` 即可录入持有干员和潜能。按空格切换持有，`p` 调整潜能，`s` 保存。Agent 可以通过 `data roster` 查询和更新同一份名单。见 [#1](https://github.com/Arcadi4/xaihi/issues/1)。
- **干员和配队**　用同一比例尺比较各段动作时长与衔接区间。四列查看装备、套装件数及方案与个人潜能差异。
- **排轴预览**　查看定时输入和待定步骤。Endaxis 回放可缩放查看动作、命中及连携窗口。按 `e` 导出 Endaxis 项目。配队和排轴暂不支持在终端编辑。

已有纯名字名单仍可使用，未设潜能与 P0 分开保存。已有原始数据时可用 `xaihi data refresh --offline` 重建动作索引。旧报告缺少动作结束回执或内嵌项目时，用新版 `run --report` 另存新报告。回放需要 Bun 和可信的本地 Endaxis。

## 0.3.0 · 2026-12-31

- **跨动作复盘**　用 `run --trace 轮次:动作行号[:普攻段数]` 核对连携判定、状态替换和逐击伤害，追到不同动作甚至上一轮生成的实体。诊断回执须与正常回放逐条一致。见[庄方宜队的模拟对照](docs/combat-causality.md)。
- **循环效率**　简报先列首错和技力缺口，再列每分钟战技与连携次数、冷却占时和窗口去向。用 `combo-priority` 指定同帧开窗的顺序，用 `--compare` 对照两份轴。
- **图鉴与 Skill**　图鉴保留技能条件分支中的状态读写，供核对可能的触发路径。新版 Skill 按问题引导复盘，可用 `xaihi doctor` 检查本地环境。五个平台的便携版均内置 Skill，也可单独下载。

升级请完整解压新版并保留个人轴文件。已有图鉴和名单可继续使用。新增静态证据需要相应的 SkillData，已有完整缓存可用 `xaihi data refresh --offline` 重建索引。回放另需 Bun 和可信的本地 Endaxis。

## 0.2.1 · 2026-12-30

- **用户级图鉴与名单**　按 XDG 目录约定共享配置和缓存。首次 `xaihi init` 会保留旧工作区数据并复制到用户级位置，其他项目开箱可查。

## 0.2.0 · 2026-12-26

- **便携版**　[下载](https://github.com/Arcadi4/xaihi/releases/tag/v0.2.0)后完整解压，启动脚本用 `xaihi init` 准备本地图鉴。内置项目级 Codex Skill 和数据运行环境。已有图鉴时保持离线，保留玩家名单。
- **排轴与验收**　用 `compile` 检查 [.axis 文件](docs/rotation-compiler.md)，用 `run` 在受信任的本地 Endaxis 下选择配装，逐轮核对 `when` 和 `after`。正式验收要求四名干员共二十个装备槽齐全。
- **图鉴**　配队查询能指出连携来源和前提缺口。用 `xaihi data refresh --profile fixtures/rotation/attacks.toml` 按需补齐进阶示例所用的五段普攻数据。游戏数据、Bun 和 Endaxis 均需另行准备。

## 0.1.0 · 2026-12-26

首个公开里程碑。Agent 可以从玩家持有名单出发，选择队伍与配装，导出技能时间轴，再用战斗回执检查连携顺序、循环资源和操作余量。

### 新功能

- **离线配队**　用 `data roster` 保存和更新本地持有名单，核对技能与装备槽位，导出 HTML 手册或 JSON 配队单。使用 [XAIP 图鉴](docs/xaip.md) 时可以离线查询技能和效果来源。
- **战斗验收**　`review endaxis` 读取已有报告，区分起手、连携窗口消费、目标死亡和木桩血量耗尽。用 `--require-target-check` 拒绝缺少目标证据的报告。
- **操作容错**　`tolerance endaxis` 测量单步早按、晚按的连续区间，或检查多步同时偏移的指定组合。更改验收条件可复用同一批样本。
- **可选 Endaxis 适配器**　可在独立环境中转换项目、搜索周期、按回执重排指定连携、连续复跑，并检查数据版本变化。详见[运行方法](tools/endaxis/README.md)和[可复现实验](docs/integration-evaluation.md)。

### 从 0.0.1 升级

标准版现在专注于配队和战斗研究。旧的 `simulate`、`validate`、`analyze`、`evaluate` 及原生规则包相关命令移至[实验版](docs/lab.md)。已有脚本可保留原来的 `.xai` 和 TOML 文件，把执行路径改为 `target/lab/release/xaihi`。直接使用原模拟 API 的 Rust 项目需将对应依赖和导入改为 `xaihi-lab` 与 `xaihi_lab`。

```sh
cargo build --release --locked -p xaihi-cli
cargo build --release --locked -p xaihi-cli --features lab --target-dir target/lab
```

建议同步更新 [Agent Skill](skills/xaihi/SKILL.md) 和 CLI。已有完整原始缓存时可用 `xaihi data refresh --offline` 重建索引。首次使用按[数据准备说明](docs/data/akedata.md)操作。

仓库不附带玩家名单、AKEData 缓存或 Endaxis 内核。离线验收报告无需安装 Endaxis。重新模拟需要独立准备有权使用的环境，结论仅覆盖实际测试的条件和轮次。
