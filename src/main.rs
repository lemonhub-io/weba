mod catalog;
mod front;
mod install;
mod scan;

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

use scan::Skill;

const HELP: &str = "\
weba 查询本地 HTML 幻灯片技能

用法
  weba install
  weba <关键词> [更多关键词]
  weba find <关键词>...
  weba list [分类]
  weba show <名称>
  weba stat
  weba video <文件或网址>
  weba help

选项
  --root 路径
  --cat 分类
  --body
  --json
  --all
  --out 输出
  --sec 秒
  --fps 帧率
  --size 宽x高
  --method auto virtual realtime slides
  --hold 每页秒数

说明
  install 按登记表把 HTML 路线的技能文档全部拉到库里 新目录加 --root
  查找是子串 空格才分词 每个词都要出现 --body 才查正文
  --json 输出一行 JSON 给 Codex Claude Code AGY Grok 读 终端里不加这个参数仍是原文
  在含 theme-studio 和 academic 等分类的目录下运行 或用 --root
  环境变量 WEBA_ROOT 也是根目录
  --all 让 stat 统计全部文本
  video 把做好的 HTML 动画出成 mp4
  virtual 按帧快进 realtime 按真实时间录 页面里有视频时自动走 realtime
  slides 逐页截图 每页停留 --hold 秒
  看不出时长就加 --sec
  find list show stat video install help 是命令 要搜这些词请写 weba find list
";

#[derive(Debug, PartialEq, Eq)]
struct Opt {
    root: Option<PathBuf>,
    cat: Option<String>,
    body: bool,
    json: bool,
    all: bool,
    cmd: Cmd,
}

#[derive(Debug, PartialEq, Eq)]
enum Cmd {
    Find { words: Vec<String> },
    List,
    Show { query: String },
    Stat,
    Video {
        input: String,
        out: Option<PathBuf>,
        sec_ms: Option<u32>,
        fps: u32,
        width: u32,
        height: u32,
        method: String,
        hold_ms: u32,
    },
    Install,
    Help,
}

fn main() {
    exit(run());
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    let json = args.iter().any(|arg| arg == "--json");
    let opt = match parse_args(args) {
        Ok(opt) => opt,
        Err(err) => return fail(json, &err, 2),
    };
    if matches!(opt.cmd, Cmd::Help) {
        return if opt.json {
            write_stdout(&format!(
                "{{\"ok\":true,\"cmd\":\"help\",\"text\":\"{}\"}}",
                json_escape(HELP)
            ))
        } else {
            write_stdout(HELP)
        };
    }
    if matches!(opt.cmd, Cmd::Install) {
        let root = match resolve_install_root(&opt) {
            Ok(root) => root,
            Err(err) => return fail(opt.json, &err, 2),
        };
        return cmd_install(&root, opt.json);
    }
    if let Cmd::Video {
        input,
        out,
        sec_ms,
        fps,
        width,
        height,
        method,
        hold_ms,
    } = &opt.cmd
    {
        return cmd_video(
            opt.json,
            input,
            out.as_deref(),
            *sec_ms,
            *fps,
            *width,
            *height,
            method,
            *hold_ms,
        );
    }
    let root = match resolve_root(&opt) {
        Ok(root) => root,
        Err(err) => return fail(opt.json, &err, 2),
    };
    let skills = match scan::load(&root) {
        Ok(skills) => skills,
        Err(err) => return fail(opt.json, &err, 2),
    };
    if let Some(cat) = &opt.cat {
        if let Err(err) = ensure_cat(&skills, cat) {
            return fail(opt.json, &err, 2);
        }
    }
    let filtered: Vec<&Skill> = skills
        .iter()
        .filter(|skill| opt.cat.as_ref().is_none_or(|cat| &skill.category == cat))
        .collect();
    match &opt.cmd {
        Cmd::Help => 0,
        Cmd::Find { words } => cmd_find(&filtered, words, opt.body, opt.json),
        Cmd::List => cmd_list(&filtered, opt.json),
        Cmd::Show { query } => cmd_show(&filtered, query, opt.json),
        Cmd::Stat => cmd_stat(&filtered, opt.all, &root, opt.cat.as_deref(), opt.json),
        Cmd::Video { .. } | Cmd::Install => 0,
    }
}

fn parse_args(args: Vec<String>) -> Result<Opt, String> {
    let mut root = None;
    let mut cat = None;
    let mut body = false;
    let mut json = false;
    let mut all = false;
    let mut out_path = None;
    let mut sec_ms = None;
    let mut fps = None;
    let mut size = None;
    let mut method = None;
    let mut hold_ms = None;
    let mut positionals = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            positionals.extend(args[i + 1..].iter().cloned());
            break;
        } else if arg == "--help" || arg == "-h" {
            return Ok(Opt {
                root,
                cat,
                body,
                json,
                all,
                cmd: Cmd::Help,
            });
        } else if arg == "--root" || arg == "-r" {
            i += 1;
            let value = args
                .get(i)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "--root 缺少路径".to_string())?;
            root = Some(PathBuf::from(value));
        } else if let Some(value) = arg.strip_prefix("--root=") {
            if value.is_empty() {
                return Err("--root 缺少路径".into());
            }
            root = Some(PathBuf::from(value));
        } else if arg == "--cat" || arg == "-c" {
            i += 1;
            let value = args
                .get(i)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "--cat 缺少分类".to_string())?;
            cat = Some(value.clone());
        } else if let Some(value) = arg.strip_prefix("--cat=") {
            if value.is_empty() {
                return Err("--cat 缺少分类".into());
            }
            cat = Some(value.to_string());
        } else if arg == "--body" || arg == "-b" {
            body = true;
        } else if arg == "--json" {
            json = true;
        } else if arg == "--all" || arg == "-a" {
            all = true;
        } else if arg == "--out" || arg == "-o" {
            i += 1;
            let value = args
                .get(i)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "--out 缺少路径".to_string())?;
            out_path = Some(PathBuf::from(value));
        } else if arg == "--sec" {
            i += 1;
            let value = args.get(i).ok_or_else(|| "--sec 缺少秒数".to_string())?;
            sec_ms = Some(parse_ms("--sec", value, 600_000)?);
        } else if arg == "--fps" {
            i += 1;
            let value = args.get(i).ok_or_else(|| "--fps 缺少帧率".to_string())?;
            fps = Some(parse_fps(value)?);
        } else if arg == "--size" {
            i += 1;
            let value = args.get(i).ok_or_else(|| "--size 缺少尺寸".to_string())?;
            size = Some(parse_size(value)?);
        } else if arg == "--method" {
            i += 1;
            let value = args.get(i).ok_or_else(|| "--method 缺少方式".to_string())?;
            if !matches!(value.as_str(), "auto" | "virtual" | "realtime" | "slides") {
                return Err("method 只能是 auto virtual realtime slides".into());
            }
            method = Some(value.clone());
        } else if arg == "--hold" {
            i += 1;
            let value = args.get(i).ok_or_else(|| "--hold 缺少秒数".to_string())?;
            hold_ms = Some(parse_ms("--hold", value, 60_000)?);
        } else if arg.starts_with('-') {
            return Err(format!("未知选项 {arg}"));
        } else {
            positionals.push(arg.clone());
        }
        i += 1;
    }

    let video_flags = out_path.is_some()
        || sec_ms.is_some()
        || fps.is_some()
        || size.is_some()
        || method.is_some()
        || hold_ms.is_some();
    let cmd = if positionals.is_empty() {
        if all { Cmd::Stat } else { Cmd::Help }
    } else {
        match positionals[0].as_str() {
            "find" => {
                let words = positionals[1..].to_vec();
                if words.is_empty() {
                    return Err("find 需要关键词".into());
                }
                Cmd::Find { words }
            }
            "list" => {
                match positionals.len() {
                    1 => {}
                    2 => {
                        if let Some(existing) = &cat {
                            if existing != &positionals[1] {
                                return Err("分类写了两次".into());
                            }
                        }
                        cat = Some(positionals[1].clone());
                    }
                    _ => return Err("list 只接受一个分类".into()),
                }
                Cmd::List
            }
            "show" => {
                if positionals.len() != 2 {
                    return Err("show 需要一个名称".into());
                }
                Cmd::Show {
                    query: positionals[1].clone(),
                }
            }
            "stat" => {
                if positionals.len() != 1 {
                    return Err("stat 不接受关键词".into());
                }
                Cmd::Stat
            }
            "install" => {
                if positionals.len() != 1 {
                    return Err("install 不接受参数".into());
                }
                Cmd::Install
            }
            "help" => Cmd::Help,
            "video" => {
                if positionals.len() != 2 {
                    return Err("video 需要一个 HTML 文件或网址".into());
                }
                let (width, height) = size.unwrap_or((1920, 1080));
                Cmd::Video {
                    input: positionals[1].clone(),
                    out: out_path,
                    sec_ms,
                    fps: fps.unwrap_or(30),
                    width,
                    height,
                    method: method.clone().unwrap_or_else(|| "auto".into()),
                    hold_ms: hold_ms.unwrap_or(2000),
                }
            }
            _ => Cmd::Find {
                words: positionals,
            },
        }
    };

    if video_flags && !matches!(cmd, Cmd::Video { .. }) {
        return Err("--out --sec --fps --size --method --hold 只用于 video".into());
    }
    if matches!(cmd, Cmd::Video { .. }) && (body || all || cat.is_some()) {
        return Err("video 不用 --body --all --cat".into());
    }
    if matches!(cmd, Cmd::Install) && (body || all || cat.is_some()) {
        return Err("install 不用 --body --all --cat".into());
    }
    if body && !matches!(cmd, Cmd::Find { .. }) {
        return Err("--body 只用于查找".into());
    }
    if all && !matches!(cmd, Cmd::Stat) {
        return Err("--all 只用于 stat".into());
    }
    Ok(Opt {
        root,
        cat,
        body,
        json,
        all,
        cmd,
    })
}

fn resolve_install_root(opt: &Opt) -> Result<PathBuf, String> {
    if let Some(path) = &opt.root {
        fs::create_dir_all(path).map_err(|err| format!("建不了目录 {} {err}", path.display()))?;
        return Ok(path.clone());
    }
    if let Some(path) = env::var_os("WEBA_ROOT") {
        let path = PathBuf::from(path);
        fs::create_dir_all(&path)
            .map_err(|err| format!("建不了目录 {} {err}", path.display()))?;
        return Ok(path);
    }
    let cwd = env::current_dir().map_err(|err| err.to_string())?;
    scan::find_root(&cwd).ok_or_else(|| "找不到技能库 用 --root 指定安装位置".to_string())
}

fn cmd_install(root: &Path, json: bool) -> i32 {
    match install::pull(root) {
        Ok(report) => {
            let ok = report.failed.is_empty();
            if json {
                let mut failed = String::from("[");
                for (index, (id, err)) in report.failed.iter().enumerate() {
                    if index > 0 {
                        failed.push(',');
                    }
                    failed.push_str(&format!(
                        "{{\"id\":\"{}\",\"error\":\"{}\"}}",
                        json_escape(id),
                        json_escape(err)
                    ));
                }
                failed.push(']');
                let code = if ok { 0 } else { 1 };
                let _ = write_stdout(&format!(
                    "{{\"ok\":{ok},\"cmd\":\"install\",\"root\":\"{}\",\"repos\":{},\"files\":{},\"failed\":{failed}}}",
                    json_escape(&root.display().to_string()),
                    report.repos,
                    report.files,
                ));
                return code;
            }
            let mut lines = vec![format!(
                "{} 仓库  {} 文档",
                report.repos, report.files
            )];
            if !ok {
                lines.push(format!("失败 {}", report.failed.len()));
                for (id, err) in &report.failed {
                    lines.push(format!("{id}  {err}"));
                }
                let _ = write_lines(&lines);
                return 1;
            }
            write_lines(&lines)
        }
        Err(err) => fail(json, &err, 2),
    }
}

fn resolve_root(opt: &Opt) -> Result<PathBuf, String> {
    if let Some(path) = &opt.root {
        return if path.is_dir() {
            Ok(path.clone())
        } else {
            Err(format!("目录不存在 {}", path.display()))
        };
    }
    if let Some(path) = env::var_os("WEBA_ROOT") {
        let path = PathBuf::from(path);
        return if path.is_dir() {
            Ok(path)
        } else {
            Err(format!("WEBA_ROOT 不是目录 {}", path.display()))
        };
    }
    let cwd = env::current_dir().map_err(|err| err.to_string())?;
    scan::find_root(&cwd).ok_or_else(|| "找不到技能库 在库目录下运行或加 --root".to_string())
}

fn ensure_cat(skills: &[Skill], cat: &str) -> Result<(), String> {
    let mut names: Vec<&str> = skills.iter().map(|skill| skill.category.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    if names.contains(&cat) {
        Ok(())
    } else {
        Err(format!("没有这个分类 {cat}\n{}", names.join(" ")))
    }
}

fn cmd_find(shown: &[&Skill], words: &[String], body: bool, json: bool) -> i32 {
    let query = words.join(" ");
    let hits = scan::query(shown, words, body);
    if hits.is_empty() {
        return miss(json, "find");
    }
    if json {
        return write_stdout(&find_json(&query, &hits));
    }
    write_lines(&hits.iter().map(|skill| line(skill)).collect::<Vec<_>>())
}

fn cmd_list(skills: &[&Skill], json: bool) -> i32 {
    if skills.is_empty() {
        return miss(json, "list");
    }
    if json {
        return write_stdout(&format!(
            "{{\"ok\":true,\"cmd\":\"list\",\"skills\":{}}}",
            skills_json(skills, false)
        ));
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for skill in skills {
        if skill.category != current {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            current = skill.category.clone();
            lines.push(current.clone());
        }
        lines.push(format!("  {}", line(skill)));
    }
    write_lines(&lines)
}

fn cmd_show(skills: &[&Skill], query: &str, json: bool) -> i32 {
    let hits = pick(skills, query);
    if hits.is_empty() {
        return miss(json, "show");
    }
    if json {
        return write_stdout(&format!(
            "{{\"ok\":true,\"cmd\":\"show\",\"matches\":{}}}",
            skills_json(&hits, true)
        ));
    }
    if hits.len() == 1 {
        return write_stdout(&detail(hits[0]));
    }
    let mut lines = vec!["多个匹配".to_string()];
    lines.extend(hits.iter().map(|skill| line(skill)));
    write_lines(&lines)
}

fn cmd_stat(shown: &[&Skill], all: bool, root: &Path, cat: Option<&str>, json: bool) -> i32 {
    let projects = shown
        .iter()
        .map(|skill| format!("{}/{}", skill.category, skill.project))
        .collect::<BTreeSet<_>>();
    let chars: usize = shown.iter().map(|skill| skill.chars).sum();
    let han: usize = shown.iter().map(|skill| skill.han).sum();
    if json {
        return write_stdout(&stat_json(shown, all, root, cat, projects.len(), chars, han));
    }
    let mut lines = vec![
        format!("skills {}", shown.len()),
        format!("projects {}", projects.len()),
        format!("han {han}"),
        format!("chars {chars}"),
    ];
    let mut current = String::new();
    let mut count = 0usize;
    let mut group_han = 0usize;
    for skill in shown {
        if skill.category != current {
            if !current.is_empty() {
                lines.push(format!("{current}  {count}  {group_han}"));
            }
            current = skill.category.clone();
            count = 0;
            group_han = 0;
        }
        count += 1;
        group_han += skill.han;
    }
    if !current.is_empty() {
        lines.push(format!("{current}  {count}  {group_han}"));
    }
    if all {
        let text = scan::stat_text(root);
        lines.push(String::new());
        lines.push("text".to_string());
        if let Some(cat) = cat {
            if let Some(row) = text.by_cat.iter().find(|row| row.0 == cat) {
                lines.push(format!("files {}", row.1));
                lines.push(format!("han {}", row.2));
                lines.push(format!("chars {}", row.3));
            }
        } else {
            lines.push(format!("files {}", text.files));
            lines.push(format!("han {}", text.han));
            lines.push(format!("chars {}", text.chars));
            for (name, files, han, chars) in &text.by_cat {
                lines.push(format!("{name}  {files}  {han}  {chars}"));
            }
        }
    }
    write_lines(&lines)
}

fn find_json(query: &str, hits: &[&Skill]) -> String {
    format!(
        "{{\"ok\":true,\"cmd\":\"find\",\"query\":\"{}\",\"hits\":{}}}",
        json_escape(query),
        skills_json(hits, false)
    )
}

fn skills_json(skills: &[&Skill], with_headings: bool) -> String {
    let mut out = String::from("[");
    for (index, skill) in skills.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&skill_json(skill, with_headings));
    }
    out.push(']');
    out
}

fn skill_json(skill: &Skill, with_headings: bool) -> String {
    let description = if with_headings {
        skill.description.clone()
    } else {
        brief(&skill.description, 400)
    };
    let mut out = format!(
        "{{\"rel\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"project\":\"{}\",\"description\":\"{}\",\"file\":\"{}\"",
        json_escape(scan::display_rel(&skill.rel)),
        json_escape(&skill.name),
        json_escape(&skill.category),
        json_escape(&skill.project),
        json_escape(&description),
        json_escape(&file_of(skill))
    );
    if with_headings {
        out.push_str(",\"headings\":[");
        for (index, heading) in headings(&skill.body).iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(&json_escape(heading));
            out.push('"');
        }
        out.push(']');
    }
    out.push('}');
    out
}

fn stat_json(
    shown: &[&Skill],
    all: bool,
    root: &Path,
    cat: Option<&str>,
    projects: usize,
    chars: usize,
    han: usize,
) -> String {
    let mut groups = Vec::new();
    let mut current = String::new();
    let mut count = 0usize;
    let mut group_han = 0usize;
    for skill in shown {
        if skill.category != current {
            if !current.is_empty() {
                groups.push((current.clone(), count, group_han));
            }
            current = skill.category.clone();
            count = 0;
            group_han = 0;
        }
        count += 1;
        group_han += skill.han;
    }
    if !current.is_empty() {
        groups.push((current, count, group_han));
    }
    let mut categories = String::from("[");
    for (index, (name, skills, han)) in groups.iter().enumerate() {
        if index > 0 {
            categories.push(',');
        }
        categories.push_str(&format!(
            "{{\"name\":\"{}\",\"skills\":{skills},\"han\":{han}}}",
            json_escape(name)
        ));
    }
    categories.push(']');
    let mut out = format!(
        "{{\"ok\":true,\"cmd\":\"stat\",\"skills\":{},\"projects\":{projects},\"han\":{han},\"chars\":{chars},\"categories\":{categories}",
        shown.len()
    );
    if all {
        let text = scan::stat_text(root);
        if let Some(cat) = cat {
            if let Some(row) = text.by_cat.iter().find(|row| row.0 == cat) {
                out.push_str(&format!(
                    ",\"text\":{{\"files\":{},\"han\":{},\"chars\":{}}}",
                    row.1, row.2, row.3
                ));
            }
        } else {
            out.push_str(&format!(
                ",\"text\":{{\"files\":{},\"han\":{},\"chars\":{},\"categories\":[",
                text.files, text.han, text.chars
            ));
            for (index, (name, files, han, chars)) in text.by_cat.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"name\":\"{}\",\"files\":{files},\"han\":{han},\"chars\":{chars}}}",
                    json_escape(name)
                ));
            }
            out.push_str("]}");
        }
    }
    out.push('}');
    out
}

fn file_of(skill: &Skill) -> String {
    fs_canonicalize(&skill.file)
}

fn fs_canonicalize(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

fn miss(json: bool, cmd: &str) -> i32 {
    if json {
        let _ = write_stdout(&format!(
            "{{\"ok\":false,\"error\":\"没有匹配\",\"cmd\":\"{cmd}\"}}"
        ));
    } else {
        warn("没有匹配");
    }
    1
}

fn fail(json: bool, message: &str, code: i32) -> i32 {
    if json {
        let _ = write_stdout(&format!(
            "{{\"ok\":false,\"error\":\"{}\"}}",
            json_escape(message)
        ));
    } else {
        warn(message);
    }
    code
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn pick<'a>(skills: &[&'a Skill], query: &str) -> Vec<&'a Skill> {
    let query = query.trim().trim_matches('/');
    let query = query.strip_suffix("/SKILL.md").unwrap_or(query);
    let exact: Vec<&Skill> = skills
        .iter()
        .copied()
        .filter(|skill| {
            scan::display_rel(&skill.rel) == query
                || skill.name == query
                || skill.project == query
                || format!("{}/{}", skill.category, skill.project) == query
        })
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let lowered = query.to_lowercase();
    skills
        .iter()
        .copied()
        .filter(|skill| {
            skill.name.to_lowercase().contains(&lowered)
                || skill.project.to_lowercase().contains(&lowered)
                || scan::display_rel(&skill.rel)
                    .to_lowercase()
                    .contains(&lowered)
        })
        .collect()
}

fn line(skill: &Skill) -> String {
    let rel = scan::display_rel(&skill.rel);
    let description = brief(&skill.description, 72);
    if description.is_empty() {
        format!("{rel}  {}", skill.name)
    } else {
        format!("{rel}  {}  {description}", skill.name)
    }
}

fn detail(skill: &Skill) -> String {
    let mut out = String::new();
    out.push_str(scan::display_rel(&skill.rel));
    out.push('\n');
    out.push_str(&skill.name);
    out.push('\n');
    out.push_str(&skill.file.display().to_string());
    out.push('\n');
    if !skill.description.is_empty() {
        out.push('\n');
        out.push_str(&skill.description);
        out.push('\n');
    }
    let headings = headings(&skill.body);
    if !headings.is_empty() {
        out.push('\n');
        for heading in headings {
            out.push_str(&heading);
            out.push('\n');
        }
    }
    out
}

fn headings(body: &str) -> Vec<String> {
    let mut fenced = false;
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || !trimmed.starts_with('#') {
            continue;
        }
        out.push(trimmed.to_string());
        if out.len() == 24 {
            break;
        }
    }
    out
}

fn brief(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index == limit {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn write_lines(lines: &[String]) -> i32 {
    write_stdout(&lines.join("\n"))
}

fn write_stdout(text: &str) -> i32 {
    let mut out = io::stdout().lock();
    if out.write_all(text.as_bytes()).is_err() {
        return 0;
    }
    if !text.ends_with('\n') && out.write_all(b"\n").is_err() {
        return 0;
    }
    0
}

fn warn(message: &str) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{message}");
}

fn parse_ms(flag: &str, value: &str, max_ms: u32) -> Result<u32, String> {
    let number: f64 = value.parse().map_err(|_| format!("{flag} 不是数字"))?;
    if number <= 0.0 {
        return Err(format!("{flag} 要大于 0"));
    }
    let ms = (number * 1000.0).round();
    if ms > f64::from(max_ms) {
        return Err(format!("{flag} 太长"));
    }
    Ok(ms as u32)
}

fn parse_fps(value: &str) -> Result<u32, String> {
    let number: u32 = value.parse().map_err(|_| "--fps 不是整数".to_string())?;
    if (1..=60).contains(&number) {
        Ok(number)
    } else {
        Err("--fps 要在 1 到 60".into())
    }
}

fn parse_size(value: &str) -> Result<(u32, u32), String> {
    let mut parts = value.split(['x', 'X', '×', '*']);
    let width: u32 = parts
        .next()
        .unwrap_or("")
        .parse()
        .map_err(|_| "--size 写成 1920x1080".to_string())?;
    let height: u32 = parts
        .next()
        .unwrap_or("")
        .parse()
        .map_err(|_| "--size 写成 1920x1080".to_string())?;
    if parts.next().is_some() || !(16..=3840).contains(&width) || !(16..=2160).contains(&height) {
        return Err("--size 超出范围".into());
    }
    if width % 2 == 1 || height % 2 == 1 {
        return Err("--size 宽高都要是偶数".into());
    }
    Ok((width, height))
}

fn cmd_video(
    json: bool,
    input: &str,
    out: Option<&Path>,
    sec_ms: Option<u32>,
    fps: u32,
    width: u32,
    height: u32,
    method: &str,
    hold_ms: u32,
) -> i32 {
    let script = match recorder_script() {
        Ok(path) => path,
        Err(err) => return fail(json, &err, 2),
    };
    let mut command = Command::new("node");
    command.arg(&script).arg("--input").arg(input);
    command.arg("--fps").arg(fps.to_string());
    command.arg("--size").arg(format!("{width}x{height}"));
    command.arg("--method").arg(method);
    command
        .arg("--hold")
        .arg(format!("{:.3}", f64::from(hold_ms) / 1000.0));
    if let Some(out) = out {
        command.arg("--out").arg(out);
    }
    if let Some(sec_ms) = sec_ms {
        command
            .arg("--sec")
            .arg(format!("{:.3}", f64::from(sec_ms) / 1000.0));
    }
    if json {
        command.arg("--json");
    }
    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => fail(json, "找不到 node", 2),
        Err(err) => fail(json, &err.to_string(), 1),
    }
}

fn recorder_script() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("WEBA_RECORDER") {
        let path = PathBuf::from(path);
        return if path.is_file() {
            Ok(path)
        } else {
            Err(format!("WEBA_RECORDER 不是文件 {}", path.display()))
        };
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../cli/record/video.ts"));
            candidates.push(dir.join("record/video.ts"));
        }
    }
    if let Ok(cwd) = env::current_dir() {
        let mut dir = cwd.as_path();
        for _ in 0..8 {
            candidates.push(dir.join("cli/record/video.ts"));
            candidates.push(dir.join("record/video.ts"));
            match dir.parent() {
                Some(parent) if parent != dir => dir = parent,
                _ => break,
            }
        }
    }
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "找不到录制脚本 cli/record/video.ts".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_words_search_in_a_category() {
        let opt = parse_args(vec![
            "答辩".into(),
            "--cat".into(),
            "academic".into(),
            "--body".into(),
        ])
        .unwrap();
        assert!(opt.body);
        assert_eq!(opt.cat.as_deref(), Some("academic"));
        assert_eq!(
            opt.cmd,
            Cmd::Find {
                words: vec!["答辩".into()]
            }
        );
    }

    #[test]
    fn list_and_root_flags() {
        let opt = parse_args(vec!["--root".into(), "/tmp".into(), "list".into(), "media".into()])
            .unwrap();
        assert_eq!(opt.root, Some(PathBuf::from("/tmp")));
        assert_eq!(opt.cat.as_deref(), Some("media"));
        assert_eq!(opt.cmd, Cmd::List);
    }

    #[test]
    fn rejects_unknown_flag() {
        assert!(parse_args(vec!["--nope".into()]).is_err());
        assert!(parse_args(vec!["--lex".into(), "杂志".into()]).is_err());
    }

    #[test]
    fn install_takes_root_and_nothing_else() {
        let opt = parse_args(vec!["install".into(), "--root".into(), "/tmp/weba-lib".into()]).unwrap();
        assert_eq!(opt.cmd, Cmd::Install);
        assert_eq!(opt.root, Some(PathBuf::from("/tmp/weba-lib")));
        assert!(parse_args(vec!["install".into(), "--body".into()]).is_err());
    }

    #[test]
    fn json_flag_escapes_quotes() {
        let opt = parse_args(vec!["--json".into(), "list".into()]).unwrap();
        assert!(opt.json);
        assert_eq!(opt.cmd, Cmd::List);
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }

    #[test]
    fn video_command_parses_capture_flags() {
        let opt = parse_args(vec![
            "video".into(),
            "deck.html".into(),
            "--sec".into(),
            "3.5".into(),
            "--size".into(),
            "1280x720".into(),
            "--method".into(),
            "realtime".into(),
            "--fps".into(),
            "24".into(),
            "--out".into(),
            "out.mp4".into(),
            "--hold".into(),
            "1.5".into(),
        ])
        .unwrap();
        assert_eq!(
            opt.cmd,
            Cmd::Video {
                input: "deck.html".into(),
                out: Some(PathBuf::from("out.mp4")),
                sec_ms: Some(3500),
                fps: 24,
                width: 1280,
                height: 720,
                method: "realtime".into(),
                hold_ms: 1500,
            }
        );
    }
}
