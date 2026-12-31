# xaihi · 终末地配队与排轴

请完整解压到一个可写的目录，保留 `libexec` 和隐藏的 `.agents` 文件夹。

1. Windows 双击 `start.cmd`。macOS 用 `start.command`，Linux 从终端执行 `./start.command`。也可以在当前目录运行 `./xaihi init`，Windows PowerShell 用 `.\xaihi.exe init`。
2. 首次联网使用系统 curl 从 data.akedata.wiki 取约 57 MiB 的图鉴，并保存到当前用户的共享缓存。看到「图鉴已就绪」后，用 Codex 打开这个目录。重复启动时复用已有图鉴。
3. 在新会话里问「$xaihi 我有米米诺、黎风、管理员和余烬。怎么排一轮少切人的轴？请说明连携条件，导出 plan.html。」

只在信任这个发行包时运行其中的程序。系统拦截未签名程序时也可以选择[从源码构建](https://github.com/Arcadi4/xaihi#quick-start)。其他客户端的安装方式见 [Skill 说明](https://github.com/Arcadi4/xaihi#install-skill)。

## 自己录入名单

也可以直接在解压目录的终端运行 `./xaihi`，Windows PowerShell 用 `.\xaihi.exe`。界面沿用终端配色。缺图鉴时按 `i` 初始化，失败后可重试。按空格切换持有，按 `p` 设置潜能，按 `s` 保存。Agent 可用 `xaihi data roster --owned` 查询同一份名单。

终端界面还是半成品。按 `2` 查看配队，按 `3` 查看排轴。请把方案或回放报告放在当前目录或 `.xaihi/exports/` 中。配队和排轴目前只供预览，编排仍交给 Agent。

## 可以自己验证

在解压目录执行。Windows PowerShell 可将 `./xaihi` 换成 `.\xaihi.exe`。

```sh
./xaihi data roster --include 米米诺,黎风,管理员,余烬
./xaihi compile fixtures/rotation/mimino.axis --emit plan.html
```

双击新生成的 plan.html 即可查看静态计划。已有同名文件时请换一个名字。需要自动配装示例里的五段普攻数据时，执行 `./xaihi data refresh --profile fixtures/rotation/attacks.toml`。真正回放另需 [Bun 和可信的本地 Endaxis](https://github.com/Arcadi4/xaihi/tree/main/tools/endaxis)。

更新图鉴用 `./xaihi data refresh`。Linux/macOS 的名单和图鉴缓存默认在 `~/.config/xaihi/` 与 `~/.cache/xaihi/`。Windows 默认在 `%APPDATA%\xaihi\` 与 `%LOCALAPPDATA%\xaihi\`。旧解压目录里的 `.xaihi/` 数据会在首次初始化时复制到共享位置，原件保留。个人轴文件仍放在项目目录，升级便携包时请保留自己的文件。
