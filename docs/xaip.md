# XAIP v1 离线快照

XAIP 将某次构建的图鉴、来源记录和可选实验程序放在一个 SQLite 文件里。CLI 只读打开并检查文件标识和模式版本。模拟开始前读取指定程序，沿用 TOML 的结构校验和语义校验。逐帧计算不访问数据库。

## 两种构建方式

从 AKEData 构建时，用 [刷新流程](data/akedata.md) 准备原始缓存，再从项目根目录运行以下命令。

```sh
python3 -B tools/ake/import_ake.py --offline
bundle=target/ake/generated/endfield.xaip
target/release/xaihi --bundle "$bundle" data roster --include 小刻,噗切娜 --compact
target/release/xaihi --bundle "$bundle" data evidence summary
```

每次更新先刷新原表，再重新构建。导入器从同一批已核对的文件生成名单与来源证据，不依赖旧 roster.json。临时文件通过 SQLite 结构检查后，原子替换目标 .xaip。旧进程可以继续使用已打开的快照。单独运行 data refresh 不改变快照。产物在本地生成，公开再分发前仍需核对数据授权。

[实验版](lab.md)可将已有开发包单独打包，无需下载 AKEData。这种包只有模拟程序，没有配队图鉴。打包时检查 TOML 语法和重复 ID，载入时验证程序语义。

```sh
python3 -B tools/ake/xaip.py fixtures/packs/*.toml --out target/dev.xaip
target/lab/release/xaihi --bundle target/dev.xaip validate --axis fixtures/axis/chain-ok.xai
target/lab/release/xaihi --bundle target/dev.xaip diff --old fixtures/axis/chain-ok.xai --new fixtures/axis/chain-miss.xai
```

使用 --bundle 时不能同时指定 --pack-dir 或名单的 --cache。未传 --bundle 时保留旧的目录与 Python 查询入口。原始 .xai 文法及错误定位保持不变。diff 的两条轴必须选择同一 pack_id，共享一次载入。

读队伍关联时，CLI 只在当前筛选范围内匹配 `catalog` 中 `roster` 的技能事实。预生成的五种卡片与表结构不变。旧包仍可查文字，缺少事实时显式 `--links` 会说明需要重建。见[新增干员和补充规则](team-links.md)。

## 文件约定

SQLite application_id 为 0x58414950，user_version 为 1。未知版本直接报错。文件标识和结构检查不能证明来源可信。

| 表 | 用途 |
|---|---|
| manifest | TableCfg 版本、技能等级、共享资产修订号、导入报告。纯 TOML 包标记 local |
| catalog | 按 kind 和 id 保存结构化 JSON，包括干员、等级对应的技能、装备、武器、套装和名单原始字段 |
| roster | 预生成五种显示内容，按原表顺序读取，Rust 在运行时应用库存约束并合并同名记录 |
| programs | 按 pack_id 保存模拟定义的 JSON，和 TOML 共用 schema 1 的解析后校验 |

图鉴仅表示有可查询资料。默认 AKEData 快照的程序表为空。旧模板可用 `--profile tools/ake/perlica.toml` 显式构建。当前未将全部技能脚本、Buff、装备效果或活动词条转换为可执行机制。使用实验版的 `data packs` 查看实际可运行的程序。

## 验证和测量

```sh
cargo test --workspace --locked
cargo build --release --locked
python3 -B -m unittest discover -s tools/ake
# 保留改动前的 release CLI，先按上文构建默认快照
python3 tools/bench_formats.py /path/to/previous/xaihi --runs 61
```

测量脚本先检查两端标准输出是否一致，再交替启动进程，取热缓存下的端到端中位数。名单对照要求两端使用相同原表版本和等级。长轴由 2 万条指令构成，只测试读取、解析与校验。短轴和 TOML diff 使用开发夹具，佩丽卡模拟比较同一次导入的 TOML 和 XAIP。结果包含进程启动、动态链接和输出的成本，不能单独代表内核吞吐。

本机首次实现的发布版对照（每项 61 次，单位毫秒）。不同机器及负载会影响结果。

| 场景 | 旧版 | 新版 |
|---|---:|---:|
| 短轴校验 | 1.155 | 1.322 |
| 2 万指令校验 | 23.162 | 10.796 |
| TOML 双轴比较 | 3.424 | 3.708 |
| 佩丽卡单轴模拟，TOML 对 XAIP | 3.357 | 3.827 |
| 名单查询，Python 对 XAIP | 75.588 | 3.147 |

主要收益来自省去 Python 启动及减少长轴分配。小包单次模拟和短轴命令未提速。内置 SQLite 的 Linux 发布版约 3.5 MiB，旧版约 2.9 MiB。

## 技能时间轴与 Buff 证据

普攻组的可选字段 `basicSequence` 保存共享资源版本、各段技能 ID、累计帧偏移和可用的下一段窗口。构建时只追踪组内唯一的 Attack 缓存映射，并与同一目标的 AllowNextSkillAction 求交。缺失资源、分叉、附带主控或护卫条件、空交集或循环都会停止扩展。旧包可继续使用显式分段写法。候选帧仍需[回放验收](rotation-compiler.md#用事件安排动作)。

新版 AKEData 导入器在 catalog 中增加可选的 mechanics 记录。旧快照仍可模拟，缺少证据时查询会报错。默认只核对本地已经存在的额外资产，不为审计下载文件。原有参考包的必需输入仍须齐全。

```sh
# 需要联网首次补取指定技能与递归引用的静态 Buff。以后可加 --offline 重建
python3 -B tools/ake/import_ake.py \
  --asset skill/chr_0004_pelica_combo_skill_projhit \
  --asset skill/passive_equipsuit_agi_01 --asset skill/sk_wpn_claym_0003 \
  --asset skill/chr_0004_pelica_normal_skill --asset skill/chr_0004_pelica_ultimate_skill
bundle=target/ake/generated/endfield.xaip
target/release/xaihi --bundle "$bundle" data evidence
target/release/xaihi --bundle "$bundle" data evidence skill/chr_0004_pelica_combo_skill
target/release/xaihi --bundle "$bundle" data evidence buff/buff_common_obtain_ultimate_sp
```

- 起点为干员技能组、武器技能与潜能技能、套装技能及导入配置列出的 Buff。额外起点用 --asset 指定，重建时也要保留同一组参数。--all-assets 要求读取上述范围内所有有索引的技能和递归的静态 buffId 引用，可能产生数百次请求。它不扫描所有敌人、关卡、动态引用或未关联的弹体。
- inspected 表示文件通过大小、摘要和内部 ID 检查，且已提取部分字段。notCachedOrStale 表示本地没有通过校验的副本，notIndexed 表示当前上游索引没有对应条目。Buff 总数只统计已发现的引用。遇到未收录的引用时保留缺口。
- events 只列时间轴顶层明确启用的八类动作。start 和 end 是上游原始帧，不能直接推断命中或持续时间。otherActions 汇总未列入 events 的顶层启用动作，条件分支另见 branches。buffReferences 取静态引用，包含可能不生效的分支，不能用来证明触发。listeners 仅列监听事件和内含类型，没有执行条件分支。
- evidenceOnly 始终为 true。这些记录不写入可执行 programs，也不会自动改变旧轴结果。佩丽卡连携的第 24 帧只看到发射弹体。另查弹体效果文件时，其第 0 帧使用独立时间轴，不能据此推断飞行时间。

## 覆盖统计和单条件预览

[首轮完整扫描](mechanics-coverage.md)记录了输入版本、范围、缺口和解释器边界。以下示例沿用已下载的缓存。

```sh
python3 -B tools/ake/import_ake.py --offline --all-assets --asset skill/chr_0004_pelica_combo_skill_projhit
bundle=target/ake/generated/endfield.xaip
target/release/xaihi --bundle "$bundle" data evidence coverage
target/release/xaihi --bundle "$bundle" data evidence skill/chr_0002_endminm_attack1 --facts '{"Owner":true}'
target/release/xaihi --bundle "$bundle" data evidence skill/chr_0002_endminm_attack5 --facts '{"counts":{"6:3":1},"values":{"isHitbyMain":1}}'
python3 -B tools/ake/check_branches.py "$bundle"
```

先用不带 --facts 的查询确认该版本的分支编号和输入名。编号是时间轴数组下标和动作下标，用冒号分隔。Owner、Source 分别表示所属者、动作来源是否主控，不会自动互推。counts 使用当前分支筛选后的实体数，不能直接套用场上总人数。values 提供本次假设的黑板变量。浮点比较使用 f64，Equals 按数值精确相等处理，尚未校准客户端精度。

预览只判断当前分支。输入对整个查询有效，不随时间变化。结果中的 true 或 false 对应成功臂或失败臂，actions 列出该臂直接启用的动作类型。空列表表示该臂没有直接启用的动作。null 表示缺输入或未支持，不选任一臂。预览不会执行子动作、模拟状态变化或保证该分支实际可达。

## 装备词条

新版包在 catalog 增加 gear 记录，来源与缓存相同，包含显示属性、按等级解析的武器被动、套装 ID 和件数条件。只在配装或编译时加载。旧包继续支持已有槽位查询，缺少被动证据时需重建。导出的配队单只保存装备引用，实际养成以战斗后端为准。详见[编译和回放](rotation-compiler.md)。
