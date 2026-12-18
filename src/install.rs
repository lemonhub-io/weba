use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use serde::Deserialize;

use crate::catalog;

const REGISTRY: &str =
    "https://raw.githubusercontent.com/brycewang-stanford/many-ppt-skills/HEAD/data/skills.json";

#[derive(Debug, Deserialize)]
struct Entry {
    id: String,
    repo: String,
    route: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Planned {
    pub id: String,
    pub repo: String,
    pub category: String,
    pub folder: String,
}

#[derive(Debug, Deserialize)]
struct TreeFile {
    tree: Vec<TreeNode>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Debug, Deserialize)]
struct TreeNode {
    path: String,
    #[serde(rename = "type")]
    kind: String,
}

pub struct Report {
    pub repos: usize,
    pub files: usize,
    pub failed: Vec<(String, String)>,
}

pub fn select(entries: &[Entry]) -> Vec<Planned> {
    let mut planned = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries {
        if entry.route != "html" || catalog::skipped(&entry.id) || entry.repo.is_empty() {
            continue;
        }
        if !seen.insert(entry.repo.clone()) {
            continue;
        }
        let (category, folder) = catalog::place(&entry.id);
        planned.push(Planned {
            id: entry.id.clone(),
            repo: entry.repo.clone(),
            category: category.to_string(),
            folder,
        });
    }
    planned
}

pub fn pull(root: &Path) -> Result<Report, String> {
    let token = github_token();
    let body = http_get(REGISTRY, None)?;
    let text = String::from_utf8(body).map_err(|_| "登记表不是 UTF-8".to_string())?;
    let file: Registry = serde_json::from_str(&text).map_err(|err| format!("登记表解析失败 {err}"))?;
    let planned = select(&file.skills);
    if planned.is_empty() {
        return Err("登记表里没有要拉的技能".into());
    }
    let mut report = Report {
        repos: 0,
        files: 0,
        failed: Vec::new(),
    };
    for chunk in planned.chunks(4) {
        let batch: Vec<Result<usize, String>> = thread::scope(|scope| {
            let mut handles = Vec::new();
            for job in chunk {
                handles.push(scope.spawn(|| pull_one(root, job, token.as_deref())));
            }
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or_else(|_| Err("拉取线程中断".into())))
                .collect()
        });
        for (job, result) in chunk.iter().zip(batch) {
            match result {
                Ok(count) => {
                    report.repos += 1;
                    report.files += count;
                    let _ = writeln!(
                        io::stderr(),
                        "{}/{}  {count}",
                        job.category, job.folder
                    );
                }
                Err(err) => {
                    let _ = writeln!(io::stderr(), "{}  {err}", job.id);
                    report.failed.push((job.id.clone(), err));
                }
            }
        }
    }
    Ok(report)
}

#[derive(Deserialize)]
struct Registry {
    skills: Vec<Entry>,
}

fn pull_one(root: &Path, job: &Planned, token: Option<&str>) -> Result<usize, String> {
    let url = format!(
        "https://api.github.com/repos/{}/git/trees/HEAD?recursive=1",
        job.repo
    );
    let body = http_get(&url, token)?;
    let text = String::from_utf8(body).map_err(|_| format!("{} 目录不是 UTF-8", job.repo))?;
    let tree: TreeFile = serde_json::from_str(&text)
        .map_err(|_| format!("{} 读不到目录", job.repo))?;
    if tree.truncated {
        return Err(format!("{} 目录太长", job.repo));
    }
    let docs: Vec<&str> = tree
        .tree
        .iter()
        .filter(|node| node.kind == "blob" && is_skill(&node.path))
        .map(|node| node.path.as_str())
        .collect();
    if docs.is_empty() {
        return Err(format!("{} 没有 SKILL.md", job.repo));
    }
    let dest = root.join(&job.category).join(&job.folder);
    let mut wrote = 0usize;
    for rel in docs {
        let raw = format!(
            "https://raw.githubusercontent.com/{}/HEAD/{}",
            job.repo,
            encode_path(rel)
        );
        let bytes = http_get(&raw, None)?;
        let path = safe_join(&dest, rel).ok_or_else(|| format!("{} 路径不对 {rel}", job.repo))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("建目录失败 {err}"))?;
        }
        let tmp = path.with_extension("md.part");
        fs::write(&tmp, &bytes).map_err(|err| format!("写不了 {} {err}", path.display()))?;
        fs::rename(&tmp, &path).map_err(|err| format!("写不了 {} {err}", path.display()))?;
        wrote += 1;
    }
    Ok(wrote)
}

fn is_skill(path: &str) -> bool {
    path == "SKILL.md" || path.ends_with("/SKILL.md")
}

fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') {
        return None;
    }
    let mut out = root.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

fn encode_path(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            let mut out = String::new();
            for byte in seg.bytes() {
                match byte {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        out.push(byte as char);
                    }
                    _ => out.push_str(&format!("%{byte:02X}")),
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn github_token() -> Option<String> {
    for key in ["GH_TOKEN", "GITHUB_TOKEN"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    let output = Command::new("gh").args(["auth", "token"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let token = String::from_utf8(output.stdout).ok()?;
    let token = token.trim().to_string();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn http_get(url: &str, token: Option<&str>) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-fsSL", "--retry", "2", "--max-time", "40", "-A", "weba"]);
    if token.is_some() {
        cmd.args(["-H", "Accept: application/vnd.github+json"]);
    }
    if let Some(token) = token {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    cmd.arg(url);
    let output = cmd.output().map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            "找不到 curl".to_string()
        } else {
            err.to_string()
        }
    })?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let err = String::from_utf8_lossy(&output.stderr);
    let err = err.trim();
    if err.is_empty() {
        Err(format!("下载失败 {url}"))
    } else {
        Err(format!("下载失败 {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_route_keeps_known_folder_and_drops_removed() {
        let entries = vec![
            Entry {
                id: "html-ppt-skill".into(),
                repo: "lewislulu/html-ppt-skill".into(),
                route: "html".into(),
            },
            Entry {
                id: "baoyu-design".into(),
                repo: "JimLiu/baoyu-design".into(),
                route: "html".into(),
            },
            Entry {
                id: "ppt-master".into(),
                repo: "hugohe3/ppt-master".into(),
                route: "pptx".into(),
            },
            Entry {
                id: "brand-new".into(),
                repo: "someone/brand-new".into(),
                route: "html".into(),
            },
        ];
        let planned = select(&entries);
        assert_eq!(
            planned,
            vec![
                Planned {
                    id: "html-ppt-skill".into(),
                    repo: "lewislulu/html-ppt-skill".into(),
                    category: "theme-studio".into(),
                    folder: "html-ppt".into(),
                },
                Planned {
                    id: "brand-new".into(),
                    repo: "someone/brand-new".into(),
                    category: "html".into(),
                    folder: "brand-new".into(),
                },
            ]
        );
    }

    #[test]
    fn skill_path_rejects_parent_segments() {
        let root = Path::new("/lib");
        assert_eq!(
            safe_join(root, "skill/SKILL.md"),
            Some(PathBuf::from("/lib/skill/SKILL.md"))
        );
        assert_eq!(safe_join(root, "../SKILL.md"), None);
    }
}
