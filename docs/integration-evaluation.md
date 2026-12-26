# 图鉴、Endaxis 和 Agent 交叉验证

2026-12-26。以 xaihi `37f22b0` 为改动前基线，使用本地 AKEData `1.7.2@12641590-7`、技能等级 9、独立 Endaxis `8da86c2`、30 FPS。检查三件事，分别是标识和槽位能否对上、xaihi 有没有正确读出战斗事件、Agent 能否据此作答。本轮没有游戏客户端对照，不能评定实机伤害误差。

## 一条从 Agent 答复中修出来的轴

Agent 给出米米诺主控、管理员、陈千语、余烬。根据它的文字建议取六个动作，测试者补上帧数。默认养成，武器和装备留空，初始 200 技力、零终结能量，1000 万生命训练木桩。只安排这六次输入，未插入手动切人、普攻或受击。余烬留作备选，未测救场。下列结论仅限这些条件。

| 改动 | Endaxis 复跑结果 |
| --- | --- |
| 第 0、90 帧依次米米诺与陈千语战技，155、223、310 帧依次米米诺、管理员、陈千语连携，420 帧管理员战技 | 6 次起手，2 次消费连携窗口。第 155 帧报告 `releaseOrderMismatch`，当时的窗口属于陈千语 |
| 只交换第 3、5 步 | 第 223 帧轮到米米诺，管理员仍抢在前面 |
| 固定时点，按陈千语、米米诺、管理员发动连携 | 首轮 3 次消费，30 秒净亏 37.67 技力。连续复跑第 3 轮第 1890 帧缺技力 |
| 改成每 35 秒重来 | 17 轮基线通过。陈千语晚 30 帧且米米诺早 30 帧时，第 193 帧没有窗口 |
| 米米诺连携从第 223 帧移到第 240 帧 | 17 轮共 102 次起手、51 次连携、0 自动切人，技力净增 39.69，最后两轮轮末差约 +2.33 |

最终固定帧为 `0,90,155,240,310,420`。每轮其余时间留空。分别移动三次连携，每次只移动一个输入，−30 到 +30 帧逐帧通过。再将三个动作各取 −30、−15、0、15、30 帧的笛卡尔积。第 223 帧方案通过 120/125，第 240 帧方案通过 125/125。两次均按每个动作在各轮使用相同偏移复跑。组合间隔为半秒，没测所有逐帧组合、各轮随机抖动、换装或额外动作。不能据此保证无限循环。

## 可重复检查

仅在有权使用的本地 Endaxis 环境中运行，准备步骤见[本地适配器](../tools/endaxis/README.md)。图鉴对照无需战斗 Wasm，连续复跑需要。以下变量由维护者指向已准备的本地文件。导出文件使用新目录。

```sh
cargo build --release --locked -p xaihi-cli
X=target/release/xaihi
bun --no-install tools/endaxis/audit.mjs "$ENDAXIS" "$XAIP" "$X"
bun --no-install tools/endaxis/check.mjs "$ENDAXIS" --battle

work=$(mktemp -d)
"$X" --bundle "$XAIP" data roster --include 米米诺,管理员,陈千语,余烬 \
  --step 米米诺/战技 --step 陈千语/战技 --step 陈千语/连携 \
  --step 米米诺/连携 --step 管理员/连携 --step 管理员/战技 --export "$work/team.json"
bun --no-install tools/endaxis/export.mjs "$work/team.json" "$work/single.json" \
  --source "$ENDAXIS" --frames 0,90,155,240,310,420
for steps in step-3,step-4 step-5
do
  bun --no-install tools/endaxis/loop.mjs "$work/single.json" --source "$ENDAXIS" \
    --period 1050 --cycles 17 --hp 10000000 --steps "$steps" --radius 30 > "$work/$steps.json"
  "$X" tolerance endaxis --report "$work/$steps.json" --pretty --min-combos 3 \
    --max-inputs 6 --max-switches 0 --no-sp-loss --require-target-check
done
```

上面两批分开跑，以保持每批不超过 128 次战斗。原联合实验依次移动三个步骤，逐组复跑并验收。现在可以用下面的命令同时移动三步。`check.mjs --battle` 固定了前述错序、技力亏空和双键反例。

## 自动修正连携顺序与联合复测

沿用上面的环境，从错序版本开始，只允许调整三个连携的位置。保留原动作 ID，因此修正后的三个连携按时间顺序为 `step-5,step-3,step-4`。

```sh
"$X" --bundle "$XAIP" data roster --include 米米诺,管理员,陈千语,余烬 \
  --step 米米诺/战技 --step 陈千语/战技 --step 米米诺/连携 \
  --step 管理员/连携 --step 陈千语/连携 --step 管理员/战技 --export "$work/wrong.json"
bun --no-install tools/endaxis/export.mjs "$work/wrong.json" "$work/initial.json" \
  --source "$ENDAXIS" --frames 0,90,155,223,310,420
bun --no-install tools/endaxis/search.mjs "$work/initial.json" --source "$ENDAXIS" \
  --period 900..1050 --stride 150 --cycles 17 --hp 10000000 \
  --reorder-combos step-3,step-4,step-5 --out "$work/fixed.json" --single > "$work/search.json"
"$X" review endaxis --report "$work/search.json" --min-combos 3 --max-inputs 6 \
  --max-switches 0 --no-sp-loss --require-target-check
bun --no-install tools/endaxis/loop.mjs "$work/fixed.json" --source "$ENDAXIS" \
  --period 1050 --cycles 17 --hp 10000000 --steps step-5,step-3,step-4 --grid 15,30 > "$work/grid.json"
"$X" tolerance endaxis --report "$work/grid.json" --pretty --min-combos 3 \
  --max-inputs 6 --max-switches 0 --no-sp-loss --require-target-check
```

搜索共复跑 5 次，先按回执交换两次，确认首轮通过，再分别检查 900 和 1050 帧。修序后得到 120/125。把最后两条命令中的项目换成上一节的 `$work/single.json`，步骤改为 `step-3,step-4,step-5`，可验证 240 帧方案的 125/125。第 240 帧由测试者选定，搜索只处理允许调整的顺序和给定周期。

## 数据与回执

- 纯表快照和带附加技能证据的快照得到相同结果。38 个档案合并成 36 个名字。管理员有两份档案缺直接 ID 映射，同名组能唯一对应 Endaxis 的管理员。按 9 份四人配队单实测，普攻、战技、终结、连携的 144 个默认动作均能导出并用 Endaxis 打开，计划帧与来源技能组一致。
- 直接映射档案的 381 个技能 ID 有 379 个在对应干员下找到。`chr_0027_tangtang_passive_0` 和 `chr_0040_sweetpie_passive_talent2` 没有同 ID 条目。需按实际触发与效果另查，不能据此断定被动缺失。87 把具名非剧情武器的类型、291 件装备的槽位与穿戴等级一致。未比对全部数值、套装和被动效果。
- [15 步米米诺配装轴](../tools/endaxis/README.md)用图鉴重建 20 个配装槽和 15 个动作。915 和 930 帧各跑 18 轮。另从 Endaxis 原始事件按动作 ID、干员轨道、技能和帧数逐项核对，两条各 270 次起手、270 个有伤害回执的动作、36 次消费连携窗口、0 自动切人。最终技力净变化分别为 +53.93、+100，目标剩余生命与原始结算一致。动作有伤害回执不证明每段都命中。
- 上述两条轴各 125 次复跑，分别移动第 3、4 步。915 帧轴均通过 ±31 帧。930 帧轴提前米米诺连携 22 帧时，首错位于第 7 轮第 6 步，第 6060 帧，计划普攻被解析为处决。915 帧轴另测两个动作各 −30 至 +30 帧、间隔 6 帧的 121 组联合偏移，15 组失败。余烬晚 6 帧、米米诺早 30 帧会在首轮第 310 帧缺窗口。

## Agent 轨迹

无头 Tern，OMP 19.8.14，Vercel AI Gateway 的 `deepseek/deepseek-v4.1-flash-1214`，minimal。每次全新会话，只附当轮入口 Skill、CLI 和题目材料，开放 read 和 bash。按会话日志核对原题和 Skill 实际进入上下文。计数为工具返回次数，包含失败、截断后补读及一次 shell 执行多条命令的情形。共 17 次会话，132 次工具返回。以下按迭代顺序列出，样本、提示和报告字段有变化，不当作稳定性统计或严格的速度比较。

| 题目 | 各次工具调用数 | 观察 |
| --- | --- | --- |
| 持有原话中含“俊卫”的米米诺日常队 | 3、4、2、7 | 首答依赖预存终结能量。零能量下第 90 帧尝试终结确实失败。另一次将候选名当持有。后两次选择已确认队员，但末次连携顺序仍需战斗复核 |
| 相同旧样本比较 915 与 930 帧 | 15、12、26、8 | 能选 915 帧，缺步骤映射时容易翻查大 JSON。首次将处决误读为普攻 |
| 同题，逐步补齐输入信息、技能替换类别和术语 | 2、5、3 | 只给英文 ID 仍有误读。补齐术语后能报告普攻变处决，能区分偏移步骤与首次失败步骤 |
| 同一目标存活验收 | 13、2、1、8 | 首答误认无目标证据的旧报告可证明全程存活。加严格检查后，后三次均区分第 7 帧死亡、木桩血量耗尽、证据不足 |
| 给定配队单和单轮断连回执 | 15、6 | 有 `expectedSkill` 后能指出陈千语排在前面。两次都先建议交换两个动作，实测仍会在下一窗口失败。第二次明确要求再复跑，且给出了下一步调整条件 |

这些会话早于自动修序功能。后续复测应检查 Agent 能否主动选用受限修序和联合复验。旧回执缺映射时保留步骤号。换装、换队和条件动作都应单独取样，不能沿用另一队的容错数字。
