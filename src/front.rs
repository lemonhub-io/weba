#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub name: String,
    pub description: String,
    pub body: String,
}

pub fn parse(text: &str) -> Parsed {
    let (frontmatter, body) = split(text);
    let (mut name, description) = match frontmatter {
        Some(block) => fields(block),
        None => (String::new(), String::new()),
    };
    if name.trim().is_empty() {
        name = h1(body);
    }
    Parsed {
        name: collapse(&name),
        description: collapse(&description),
        body: body.trim_start_matches(['\r', '\n']).to_string(),
    }
}

fn split(text: &str) -> (Option<&str>, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let after = if let Some(rest) = text.strip_prefix("---\r\n") {
        rest
    } else if let Some(rest) = text.strip_prefix("---\n") {
        rest
    } else {
        return (None, text);
    };
    let mut offset = 0;
    for line in after.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']).trim() == "---" {
            return (Some(&after[..offset]), &after[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, text)
}

fn fields(block: &str) -> (String, String) {
    let mut name = String::new();
    let mut description = String::new();
    let mut lines = block.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((key, value)) = top_key(line) else {
            continue;
        };
        if key != "name" && key != "description" {
            continue;
        }
        let parsed = if is_block(value) {
            let mut parts = Vec::new();
            while let Some(next) = lines.peek().copied() {
                if top_key(next).is_some() {
                    break;
                }
                lines.next();
                let trimmed = next.trim();
                if !trimmed.is_empty() {
                    parts.push(trimmed);
                }
            }
            parts.join(" ")
        } else {
            unquote(value)
        };
        if key == "name" {
            name = parsed;
        } else {
            description = parsed;
        }
    }
    (name, description)
}

fn top_key(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let line = line.trim_end_matches('\r');
    let (key, value) = line.split_once(':')?;
    if key.is_empty()
        || !key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    Some((key, value.trim()))
}

fn is_block(value: &str) -> bool {
    matches!(
        value.split_whitespace().next().unwrap_or(""),
        ">" | "|" | ">-" | "|-" | ">+" | "|+"
    )
}

fn unquote(value: &str) -> String {
    if let Some(inner) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.to_string();
    }
    if let Some(inner) = value.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner.to_string();
    }
    value.to_string()
}

fn h1(body: &str) -> String {
    for line in body.lines() {
        if let Some(rest) = line.trim().strip_prefix("# ") {
            return rest.trim().to_string();
        }
    }
    String::new()
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_description_stops_at_next_key() {
        let text = "\
---
name: beamer-academic
description: >
  Generate slides.
  Use when: 答辩PPT
argument-hint: create
---

# Beamer Academic

pipeline
";
        let parsed = parse(text);
        assert_eq!(parsed.name, "beamer-academic");
        assert_eq!(parsed.description, "Generate slides. Use when: 答辩PPT");
        assert!(parsed.body.starts_with("# Beamer Academic"));
        assert!(!parsed.body.contains("argument-hint"));
    }

    #[test]
    fn one_line_and_chomp() {
        let text = "\
---
name: 课程 HTML Slides 构建器
description: 批量生成课件
---

# 标题
";
        let parsed = parse(text);
        assert_eq!(parsed.name, "课程 HTML Slides 构建器");
        assert_eq!(parsed.description, "批量生成课件");

        let folded = "\
---
description: >-
  hello
  world
argument-hint: x
---
";
        let parsed = parse(folded);
        assert_eq!(parsed.description, "hello world");
    }

    #[test]
    fn heading_when_frontmatter_missing() {
        let parsed = parse("# Hello\n\nbody\n");
        assert_eq!(parsed.name, "Hello");
        assert_eq!(parsed.description, "");
        assert!(parsed.body.contains("body"));
    }
}
