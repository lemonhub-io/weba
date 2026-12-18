---
name: weba
description: 在本地库里查找 HTML 幻灯片技能。用户要做网页 PPT、HTML 幻灯片、答辩、杂志风、发布会、小红书封面或咨询汇报时使用。库还没装时先安装并拉取全部技能文档。做好的 HTML 要直接出成视频时也用。Codex、Claude Code、AGY、Grok 都跑这个命令。
---

# weba

命令：`/www/home_lemon/envoku/weba/bin/weba`
库目录：`/www/home_lemon/envoku/weba`

## 步骤

1. 要装库或更新文档：`weba --json install --root /www/home_lemon/envoku/weba`。`failed` 为空才算拉完，`files` 是文档数。
2. 把用户的话收成技能名或简介里会写的词，再跑 `weba --json <词> [更多词]`。空格才分词，不要把一整句当成一个词。每个词都要出现。没命中就减少词，或加 `--body` 查正文。
3. 看 `hits` 前几条。`file` 是那个技能的绝对路径。
4. 只读最贴的那一个 `file`，按里面的技能做。
5. 用户已经给出技能名时，改跑 `weba --json show <名称>`。多条就只读最贴的一条。
6. 分类清单：`weba --json list`。数量：`weba --json stat`。
7. 做好的 HTML 出成视频：`weba --json video <文件> --out <mp4>`。看不出时长就加 `--sec`。页面里有 `<video>` 会走真实时间。只要逐页静帧时加 `--method slides`。结果里的 `file` 是成片路径。

查找没有匹配时退出码是 1。用法不对是 2。不要把库里的技能全部读进上下文。不要改库里的第三方技能，除非用户要改。
