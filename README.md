# weba

在本地技能库里查 HTML 幻灯片技能。仓库只有这个命令，技能原文不入库。

```
weba 给研究生讲一篇论文
weba list academic
weba show guizang-ppt-skill
weba stat
weba stat --all
weba --json 给研究生讲一篇论文
weba video deck.html --sec 8
```

`--json` 给 Codex、Claude Code、AGY、Grok 读。技能说明在 `skills/weba/SKILL.md`。

`video` 把做好的 HTML 出成 mp4。`--method virtual` 按帧快进，`realtime` 按真实时间录，`slides` 逐页截图。看不出时长就加 `--sec`。

从当前目录向上找同时含有 `theme-studio` 和 `academic` 这类分类的目录。也可以 `weba --root <路径>`，或设置 `WEBA_ROOT`。

`find list show stat video help` 是命令。要搜这些词本身，写成 `weba find list`。

二进制由 GitHub Actions 编译，产物名 `weba-linux-x86_64`。
