# 将 xaihi 配队单导入 Endaxis

把转换后的项目 JSON 交给玩家，在 Endaxis 的项目导入界面选择该文件即可。原始 `xaihi.team.v1` 配队单、HTML 手册、`.xai` 模拟轴各自保留。转换单向进行。

## 转换

准备 Bun 和一个受信任的本地 [Endaxis 源码目录](https://github.com/Lieyuan621/Endaxis/tree/8da86c21f528c941fd6db22db1044ba19f884a18)。转换会在本机执行该目录中的 TypeScript，路径应由使用者指定。无需运行前端、上传队伍或安装 Endaxis 的 UI 依赖。下面的输入对应[米米诺示例](../../README.md#让-agent-记住名单导出配队单)，先将示例的输出名改为 `team.json`。

```sh
bun --no-install tools/endaxis/export.mjs team.json team.endaxis.json \
  --source /path/to/Endaxis --frames 0,24,105,166,-
```

- 四个固定动作分别在第 0、24、105、166 帧发出，这是供编辑的计划。第五步余烬需要受击，用 `-` 占位并跳过。择机动作与文字解析仍保留在原手册中。
- 有 `at_seconds` 时可省略 `--frames`，按每秒 30 帧取最近整数帧。显式传入时覆盖原时间。没有时间依据时，不从动作顺序自动推算秒数。拒绝同轨同帧冲突、时间倒序和超出默认战斗区间的输入。
- 每步对应一个原生技能段。默认选普攻首段或基础技能。用可重复的 `--skill 步骤号=技能ID` 指定分支。例如米米诺的第二次战技若要手动引爆，可在对应步骤使用 `--skill 2=chr_0039_mimino_normal_skillcombo`。步骤号从 1 开始。指定技能需属于该干员并与动作类型一致，实际替换条件仍需在战斗中满足。
- 通过干员来源 ID 和技能键对应轨道，通过装备 ID 映射武器、护甲、护手和两个配件。使用 Endaxis 默认养成、零精锻、零初始终结技能量和默认单敌场景。候选装备会随项目导入，缺失的装备槽留空。没有账号练度或库存校验。
- 只写入新文件。失败时检查版本、来源 ID、技能分支和武器类型。成功表示文件可被该版本的打开入口解析，未检查实战连携、伤害或完整循环。

## 核对兼容性

已对照 [v4 结构](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/src/core/project/schema.ts) 和[项目打开入口](https://github.com/Lieyuan621/Endaxis/blob/8da86c21f528c941fd6db22db1044ba19f884a18/src/application/openProject.ts)。转换器运行时调用独立检出的上游定义库、构筑工厂和项目读写接口。项目中不打包上游源码、渲染组件或游戏定义库。上游内部接口可能随版本改变，更新后运行：

```sh
bun --no-install tools/endaxis/check.mjs /path/to/Endaxis
```
