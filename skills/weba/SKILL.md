---
name: weba
description: 在本地库里查找 HTML 幻灯片技能。用户要做网页 PPT、HTML 幻灯片、答辩、杂志风、发布会、小红书封面或咨询汇报时使用。库还没装时先安装并拉取全部技能文档。做好的 HTML 要直接出成视频时也用。Codex、Claude Code、AGY、Grok 都跑这个命令。
---

# weba

命令：`/www/home_lemon/envoku/weba/bin/weba`
库目录：`/www/home_lemon/envoku/weba`

## 步骤

1. 库不在或要更新文档时，先跑 `weba --json install`。它按登记表把 HTML 路线的技能文档全部拉下来。stdout 里 `files` 是拉到的文档数，`failed` 为空才算完成。
2. 跑 `weba --json <用户的说法>`。多个词都要出现。stdout 是一个 JSON 对象。
3. 看 `hits` 前 3 条。`file` 是那个技能的绝对路径。
4. 只读最贴的那一个 `file`，按里面的技能做。前几条都贴就再读后两条挑一条。
5. 用户已经给出技能名时，改跑 `weba --json show <名称>`。
6. 分类清单：`weba --json list`。数量：`weba --json stat`。
7. 做好的 HTML 出成视频：`weba --json video <文件> --out <mp4>`。看不出时长就加 `--sec`。页面里有 `<video>` 会走真实时间。只要逐页静帧时加 `--method slides`。结果里的 `file` 是成片路径。

`ok` 为 false 或退出码不是 0，就是没找到。不要把库里的技能全部读进上下文。不要改库里的第三方技能，除非用户要改。
