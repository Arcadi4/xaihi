# 从合成样包接入数据

本文仅用于[可选实验版](lab.md)。标准版更新图鉴无需新增模拟映射。

复制 [最小样包](../fixtures/packs/minimal-example.toml) 到独立目录。文件名取 pack_id 加 .toml。先只放一个包，运行 `xaihi --pack-dir DIR data pool`。带联动机制的完整例子见 [orbit](../fixtures/challenge/input/orbit.toml)。加载器定义在 [toml_fixture.rs](../crates/xaihi-pack/src/toml_fixture.rs)。

| 位置 | 字段和口径 |
| --- | --- |
| 根 | schema = 1，pack_id、fps 必填。provenance 为字符串数组，建议写版本、来源、测量条件、单位、未知项。缺来源的数值只供试算 |
| operators | id、name、attack。每个 actions 写 code 和 segments，cost_sp、cost_energy、cooldown_frames 默认 0 |
| segments | duration 为正帧数。hits 可省，at 从段首 0 开始且小于 duration，coeff 为倍率。final_strike 默认 false |
| 条件动作 | trigger 取 main_final_strike 或 ally_combo_hit，搭配正数 trigger_window_frames。命中结算后开窗，到期帧不可用 |
| statuses | id、name、duration_frames，max_stacks 默认 1。stack_policy 可选 refresh 或 stack。命中附加项用 status 引用 ID，stacks 为层数，默认目标为敌人 |
| reactions | id、trigger_tag、threshold、consume、result_status。result_stacks 默认 1。消费来源指触发反应的指令，不能由此推断所有旧层的施加者 |
| gear | id、name，静态攻击或 trigger。触发条件、状态引用和能量增量见 orbit。库存数量在 CLI 单独提供 |
| enemies | id、name、hp、poise。训练目标不能证明真实敌人行为 |

## 绝对时间段

```toml
[[timeline]]
start = 4
end = 8
lock_inputs = true
cooldown_percent = 50
window_percent = 0
```

时间段按起点排序，不重叠，包含起点、排除终点。以上设置让第 4 至 7 帧拒绝定帧请求，自动等待指令继续排队。第 8 帧恢复检查。动作和命中正常推进，连携窗口暂停，动作及装备冷却推进两帧。速率使用非负整数百分比，默认 100，锁定默认关闭。跨段保留小数进度，最终就绪帧向上取整。

时间段对全队生效，连续模拟中只在绝对帧触发一次。不会随循环复制，也不会随移动某条指令平移。状态时长、资源回复、动作持续时间仍走原时间轴。暂不支持命中动态生成暂停、单角色时钟和取消。不要用固定时间段冒充这些机制。

## 接入检查

1. 先跑 data pool，再用最短轴验证命中帧和来源。加载器拒绝未知字段、重名定义、无效引用、越界命中和重叠时间段。
2. 使用 analyze --effects 复查施加、反应消耗和剩余层数。用 --focus 查看关键指令各段覆盖。
3. 把录制条件与客户端版本放进 provenance，保留原始记录。先对齐单次命中，再验证连携边界和连续循环。缺失的机制单列，不能以默认零值代替已核验的数据。
