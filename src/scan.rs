use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::front;

const KNOWN: &[&str] = &[
    "academic",
    "consulting",
    "editorial",
    "engines",
    "media",
    "motion",
    "theme-studio",
];

const TEXT_EXT: &[&str] = &[
    "md", "html", "css", "js", "mjs", "ts", "tsx", "py", "txt", "json", "yml", "yaml",
];

#[derive(Debug)]
pub struct Skill {
    pub category: String,
    pub project: String,
    pub name: String,
    pub description: String,
    pub body: String,
    pub rel: String,
    pub file: PathBuf,
    pub chars: usize,
    pub han: usize,
}

pub struct TextStat {
    pub files: usize,
    pub chars: usize,
    pub han: usize,
    pub by_cat: Vec<(String, usize, usize, usize)>,
}

pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start.to_path_buf());
    while let Some(dir) = cur {
        let hits = KNOWN.iter().filter(|name| dir.join(name).is_dir()).count();
        if hits >= 2 {
            return Some(dir);
        }
        cur = dir.parent().map(Path::to_path_buf);
    }
    None
}

pub fn load(root: &Path) -> Result<Vec<Skill>, String> {
    if !root.is_dir() {
        return Err(format!("目录不存在 {}", root.display()));
    }
    let mut cats = Vec::new();
    let entries = fs::read_dir(root).map_err(|err| format!("读不了 {} {err}", root.display()))?;
    for ent in entries.flatten() {
        let Some(name) = ent.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if skipped(&name) {
            continue;
        }
        let Ok(ft) = ent.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        cats.push((name, ent.path()));
    }
    cats.sort_by(|a, b| a.0.cmp(&b.0));

    let mut skills = Vec::new();
    for (cat, cat_path) in cats {
        let mut projects = Vec::new();
        let Ok(entries) = fs::read_dir(&cat_path) else {
            continue;
        };
        for ent in entries.flatten() {
            let Some(name) = ent.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if skipped(&name) {
                continue;
            }
            let Ok(ft) = ent.file_type() else {
                continue;
            };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            projects.push((name, ent.path()));
        }
        projects.sort_by(|a, b| a.0.cmp(&b.0));

        for (project, project_path) in projects {
            let mut files = Vec::new();
            walk_skills(&project_path, &mut files);
            files.sort();
            if files.is_empty() {
                skills.push(Skill {
                    category: cat.clone(),
                    project: project.clone(),
                    name: project.clone(),
                    description: String::new(),
                    body: String::new(),
                    rel: format!("{cat}/{project}"),
                    file: project_path,
                    chars: 0,
                    han: 0,
                });
                continue;
            }
            for file in files {
                let Some(text) = read_lossy(&file) else {
                    continue;
                };
                let chars = text.chars().count();
                let han = hanzi(&text);
                let parsed = front::parse(&text);
                let rel = file
                    .strip_prefix(root)
                    .unwrap_or(file.as_path())
                    .to_string_lossy()
                    .replace('\\', "/");
                let name = if parsed.name.is_empty() {
                    project.clone()
                } else {
                    parsed.name
                };
                skills.push(Skill {
                    category: cat.clone(),
                    project: project.clone(),
                    name,
                    description: parsed.description,
                    body: parsed.body,
                    rel,
                    file,
                    chars,
                    han,
                });
            }
        }
    }
    skills.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(skills)
}

pub fn query<'a>(skills: &[&'a Skill], words: &[String], body: bool) -> Vec<&'a Skill> {
    let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let mut hits: Vec<&Skill> = skills
        .iter()
        .copied()
        .filter(|skill| matches(skill, &words, body))
        .collect();
    hits.sort_by(|a, b| {
        score(b, &words)
            .cmp(&score(a, &words))
            .then(a.rel.cmp(&b.rel))
    });
    hits
}

pub fn display_rel(rel: &str) -> &str {
    rel.strip_suffix("/SKILL.md").unwrap_or(rel)
}

pub fn hanzi(text: &str) -> usize {
    text.chars()
        .filter(|ch| ('\u{4e00}'..='\u{9fff}').contains(ch))
        .count()
}

pub fn stat_text(root: &Path) -> TextStat {
    let mut map = BTreeMap::new();
    walk_text(root, "", &mut map, true);
    let mut stat = TextStat {
        files: 0,
        chars: 0,
        han: 0,
        by_cat: Vec::new(),
    };
    for (name, acc) in map {
        stat.files += acc.files;
        stat.chars += acc.chars;
        stat.han += acc.han;
        stat.by_cat.push((name, acc.files, acc.han, acc.chars));
    }
    stat
}

fn matches(skill: &Skill, words: &[String], body: bool) -> bool {
    let base = format!(
        "{} {} {} {} {}",
        skill.category,
        skill.project,
        skill.name,
        skill.description,
        display_rel(&skill.rel)
    )
    .to_lowercase();
    if words.iter().all(|word| base.contains(word)) {
        return true;
    }
    if !body {
        return false;
    }
    let lowered = skill.body.to_lowercase();
    words
        .iter()
        .all(|word| base.contains(word) || lowered.contains(word))
}

fn score(skill: &Skill, words: &[String]) -> i32 {
    let name = format!("{} {}", skill.name, skill.project).to_lowercase();
    let category = skill.category.to_lowercase();
    words
        .iter()
        .map(|word| {
            if name.contains(word) {
                3
            } else if category.contains(word) {
                2
            } else {
                1
            }
        })
        .sum()
}

fn walk_skills(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let Some(name) = ent.file_name().into_string().ok() else {
            continue;
        };
        if skipped(&name) {
            continue;
        }
        let Ok(ft) = ent.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = ent.path();
        if ft.is_dir() {
            walk_skills(&path, out);
        } else if ft.is_file() && name == "SKILL.md" {
            out.push(path);
        }
    }
}

#[derive(Default)]
struct Acc {
    files: usize,
    chars: usize,
    han: usize,
}

fn walk_text(dir: &Path, cat: &str, map: &mut BTreeMap<String, Acc>, top: bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let Some(name) = ent.file_name().into_string().ok() else {
            continue;
        };
        if skipped(&name) {
            continue;
        }
        let Ok(ft) = ent.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = ent.path();
        if ft.is_dir() {
            if top {
                walk_text(&path, &name, map, false);
            } else {
                walk_text(&path, cat, map, false);
            }
        } else if !top && ft.is_file() && is_text(&path) {
            let Some(text) = read_lossy(&path) else {
                continue;
            };
            let acc = map.entry(cat.to_string()).or_default();
            acc.files += 1;
            acc.chars += text.chars().count();
            acc.han += hanzi(&text);
        }
    }
}

fn is_text(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| TEXT_EXT.iter().any(|name| ext.eq_ignore_ascii_case(name)))
        .unwrap_or(false)
}

fn skipped(name: &str) -> bool {
    name.starts_with('.')
        || name == "cli"
        || name == "target"
        || name == "node_modules"
        || name == "dist"
        || name == "__pycache__"
}

fn read_lossy(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!(
                "weba-scan-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(dir.join("academic/demo")).unwrap();
            fs::create_dir_all(dir.join("motion/fancy")).unwrap();
            fs::write(
                dir.join("academic/demo/SKILL.md"),
                "---\nname: demo-skill\ndescription: 论文答辩幻灯片\n---\n\n# Demo\n\n正文里的冷门词xyz\n",
            )
            .unwrap();
            fs::write(
                dir.join("motion/fancy/SKILL.md"),
                "---\nname: fancy\ndescription: neon motion\n---\n\n# Fancy\n",
            )
            .unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_root_and_ranks_name_matches() {
        let scratch = Scratch::new();
        let root = find_root(&scratch.0.join("academic/demo")).unwrap();
        assert_eq!(root, scratch.0);
        let skills = load(&scratch.0).unwrap();
        assert_eq!(skills.len(), 2);
        let refs: Vec<&Skill> = skills.iter().collect();
        let hits = query(&refs, &["答辩".into()], false);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "demo-skill");
        assert!(query(&refs, &["xyz".into()], false).is_empty());
        assert_eq!(query(&refs, &["xyz".into()], true).len(), 1);
    }
}
