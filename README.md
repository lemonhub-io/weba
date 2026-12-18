# weba

本地 HTML 幻灯片技能库的查询命令，也能把做好的 HTML 动画直接出成视频。技能原文不在这个仓库里，安装时按登记表拉取。

本机二进制：`/www/home_lemon/envoku/weba/bin/weba`

## 查找

在库目录里运行，或加上 `--root`。也可以设 `WEBA_ROOT`。库目录要同时能看到 `theme-studio`、`academic` 这类分类文件夹。

```
weba install
weba 论文
weba --cat academic 答辩
weba list
weba list academic
weba show guizang-ppt-skill
weba stat
weba stat --all
```

`weba install` 在现有库目录里拉文档。新目录写成 `weba install --root <目录>`。它读取 [many-ppt-skills](https://github.com/brycewang-stanford/many-ppt-skills) 的 HTML 路线，把每个仓库里的 `SKILL.md` 拉进来。已归类的放回原分类，登记表里新出现的放进 `html`。已经从库里拿掉的不会再拉回来。需要 `curl`。目录接口用本机 `gh` 登录，或 `GH_TOKEN` / `GITHUB_TOKEN`。

查找是子串匹配，大小写不敏感。空格才分词，一整句没有空格就是一个词，每个词都要出现在名称、项目、分类、简介或路径里。没命中就缩短用词。`--body` 才连正文查。`--cat` 只在该分类里找。名称和项目名排在前面。

`find`、`list`、`show`、`stat`、`video`、`install`、`help` 是命令。要搜这些词本身，写成 `weba find list`。

没找到时退出码是 1。用法不对是 2。

## 出视频

```
weba video deck.html
weba video deck.html --sec 8 --out deck.mp4
weba video https://example.com/anim.html --sec 12 --fps 30 --size 1920x1080
weba video deck.html --method slides --hold 2
```

| 方式 | 做什么 |
| --- | --- |
| `auto` | 默认。能看出有限时长就快进录。页面里有 `<video>` 就按真实时间录。只有一叠幻灯片、又看不出时长，就逐页截 |
| `virtual` | 按帧快进。改页面里的计时和 CSS 动画，不用等真实播放 |
| `realtime` | 按真实时间一帧一帧录。页面里的视频用这个 |
| `slides` | 找 `.slide` 或 `[data-slide]`，每页截一张，停留 `--hold` 秒，默认 2 秒 |

看不出时长就加 `--sec`。页面也可以自己声明：

```html
<meta name="weba-duration" content="8">
```

`--fps` 默认 30，范围 1 到 60。`--size` 默认 `1920x1080`，宽高都要是偶数。不写 `--out` 时，文件出在 HTML 旁边，同名 `.mp4`。网址则出在当前目录的 `weba-video.mp4`。

自动探测到的时长超过 120 秒会停下来，等你用 `--sec` 确认。`--sec` 最长 600 秒。

依赖本机的 `node`、Chrome、带 `libx264` 的 `ffmpeg`。Chrome 可用 `WEBA_CHROME` 指定。ffmpeg 可用 `WEBA_FFMPEG` 指定。没有 libx264 时改出 `.webm`。

`virtual` 管的是脚本计时和 CSS 动画。用真实时钟、WebGL 自己计时、或页面里嵌了视频时，改用 `--method realtime --sec 秒数`。

## 给 Codex、Claude Code、AGY、Grok

加 `--json`，stdout 只有一个 JSON 对象。不加则仍是给人看的原文。技能说明在 `skills/weba/SKILL.md`。

```
weba --json install
weba --json 给研究生讲一篇论文
weba --json show guizang-ppt-skill
weba --json video deck.html --sec 8 --out deck.mp4
```

查找成功时看 `hits` 前几条。`file` 是技能文件的绝对路径。整句搜不到就改成更短的词。

安装成功时看 `files` 和 `failed`。`failed` 为空才算全部拉完。

出视频成功时看 `file`，那是成片路径。`ok` 为 false 就是失败。

## 编译

推到 `main` 后，GitHub Actions 在 `ubuntu-24.04` 上编译。产物名 `weba-linux-x86_64`。
