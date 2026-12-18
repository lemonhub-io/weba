use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use fastembed::{AutoDevicePolicy, EmbeddingModel, TextEmbedding, TextInitOptions};

use crate::scan::{self, Skill};

const MODEL: &str = "bge-small-zh-v1.5";
const QUERY_PREFIX: &str = "为这个句子生成表示以用于检索相关文章：";
const TOP: usize = 12;

pub struct Scored {
    pub rel: String,
    pub score: f32,
}

struct Row {
    rel: String,
    hash: u64,
    vector: Vec<f32>,
}

pub fn search(
    root: &Path,
    skills: &[Skill],
    scope: &[&Skill],
    query: &str,
) -> Result<Vec<Scored>, String> {
    let rows = ensure_index(root, skills)?;
    let allowed: Vec<&str> = scope.iter().map(|skill| scan::display_rel(&skill.rel)).collect();
    let mut model = load_model()?;
    let embedded = model
        .embed(vec![format!("{QUERY_PREFIX}{query}")], Some(1))
        .map_err(|err| err.to_string())?;
    let query_vec = embedded
        .into_iter()
        .next()
        .ok_or_else(|| "嵌入结果为空".to_string())?;
    let mut scored = Vec::new();
    for row in &rows {
        if !allowed.iter().any(|rel| *rel == row.rel) {
            continue;
        }
        scored.push(Scored {
            rel: row.rel.clone(),
            score: cosine(&query_vec, &row.vector),
        });
    }
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(TOP);
    Ok(scored)
}

fn ensure_index(root: &Path, skills: &[Skill]) -> Result<Vec<Row>, String> {
    let path = index_path(root);
    let expected = expected_rows(skills);
    if let Some(rows) = load_index(&path) {
        if same(&rows, &expected) {
            return Ok(rows);
        }
    }
    eprintln!("正在建立语义索引 {}", expected.len());
    let mut model = load_model()?;
    let mut rows = Vec::with_capacity(expected.len());
    for chunk in expected.chunks(8) {
        let texts: Vec<&str> = chunk.iter().map(|(_, _, text)| text.as_str()).collect();
        let vectors = model.embed(texts, Some(8)).map_err(|err| err.to_string())?;
        if vectors.len() != chunk.len() {
            return Err("嵌入条数对不上".into());
        }
        for ((rel, hash, _), vector) in chunk.iter().zip(vectors) {
            rows.push(Row {
                rel: rel.clone(),
                hash: *hash,
                vector,
            });
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    save_index(&path, &rows)?;
    Ok(rows)
}

fn expected_rows(skills: &[Skill]) -> Vec<(String, u64, String)> {
    let mut rows: Vec<(String, u64, String)> = skills
        .iter()
        .map(|skill| {
            let rel = scan::display_rel(&skill.rel).to_string();
            let text = card(skill);
            let hash = fnv(&text);
            (rel, hash, text)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

fn same(rows: &[Row], expected: &[(String, u64, String)]) -> bool {
    rows.len() == expected.len()
        && rows.iter().zip(expected).all(|(row, (rel, hash, _))| {
            row.rel == *rel && row.hash == *hash && !row.vector.is_empty()
        })
}

pub fn card(skill: &Skill) -> String {
    let mut text = format!("{}\n{}\n{}", skill.name, skill.category, skill.description);
    let heads = headings(&skill.body);
    if !heads.is_empty() {
        text.push('\n');
        text.push_str(&heads.join(" "));
    }
    text.chars().take(700).collect()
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
        let title = trimmed.trim_start_matches('#').trim();
        if !title.is_empty() {
            out.push(title.to_string());
        }
        if out.len() == 6 {
            break;
        }
    }
    out
}

fn load_model() -> Result<TextEmbedding, String> {
    let cache = cache_dir();
    fs::create_dir_all(&cache).map_err(|err| err.to_string())?;
    TextEmbedding::try_new(
        TextInitOptions::new(EmbeddingModel::BGESmallZHV15)
            .with_cache_dir(cache)
            .with_show_download_progress(true)
            .with_intra_threads(2)
            .with_auto_device(AutoDevicePolicy::PreferCPU),
    )
    .map_err(|err| err.to_string())
}

fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("WEBA_CACHE") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".cache/weba")
}

fn index_path(root: &Path) -> PathBuf {
    root.join(".weba/sem-v1.bin")
}

fn save_index(path: &Path, rows: &[Row]) -> Result<(), String> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"WEBASEM1");
    write_str(&mut bytes, MODEL);
    let dim = rows.first().map(|row| row.vector.len()).unwrap_or(0) as u32;
    bytes.extend_from_slice(&dim.to_le_bytes());
    bytes.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for row in rows {
        if row.vector.len() != dim as usize {
            return Err("向量维度不一致".into());
        }
        write_str(&mut bytes, &row.rel);
        bytes.extend_from_slice(&row.hash.to_le_bytes());
        for value in &row.vector {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    let tmp = path.with_extension("bin.tmp");
    fs::write(&tmp, &bytes).map_err(|err| err.to_string())?;
    fs::rename(&tmp, path).map_err(|err| err.to_string())?;
    Ok(())
}

fn load_index(path: &Path) -> Option<Vec<Row>> {
    let mut file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let mut cursor = Cursor::new(&bytes);
    let mut magic = [0u8; 8];
    cursor.read_exact(&mut magic).ok()?;
    if &magic != b"WEBASEM1" || cursor.read_str().ok()? != MODEL {
        return None;
    }
    let dim = cursor.read_u32().ok()? as usize;
    let count = cursor.read_u32().ok()? as usize;
    if dim == 0 || count > 100_000 {
        return None;
    }
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let rel = cursor.read_str().ok()?;
        let hash = cursor.read_u64().ok()?;
        let mut vector = Vec::with_capacity(dim);
        for _ in 0..dim {
            vector.push(cursor.read_f32().ok()?);
        }
        rows.push(Row { rel, hash, vector });
    }
    if cursor.rest().is_empty() { Some(rows) } else { None }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn rest(&self) -> &[u8] {
        &self.bytes[self.at..]
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), ()> {
        let end = self.at.checked_add(buf.len()).ok_or(())?;
        if end > self.bytes.len() {
            return Err(());
        }
        buf.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(())
    }

    fn read_u32(&mut self) -> Result<u32, ()> {
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    fn read_u64(&mut self) -> Result<u64, ()> {
        let mut buf = [0u8; 8];
        self.read_exact(&mut buf)?;
        Ok(u64::from_le_bytes(buf))
    }

    fn read_f32(&mut self) -> Result<f32, ()> {
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(f32::from_le_bytes(buf))
    }

    fn read_str(&mut self) -> Result<String, ()> {
        let len = self.read_u32()? as usize;
        if len > 1_000_000 {
            return Err(());
        }
        let mut buf = vec![0u8; len];
        self.read_exact(&mut buf)?;
        String::from_utf8(buf).map_err(|_| ())
    }
}

fn write_str(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

pub fn cosine(left: &[f32], right: &[f32]) -> f32 {
    if left.len() != right.len() || left.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut left_norm = 0.0f32;
    let mut right_norm = 0.0f32;
    for (a, b) in left.iter().zip(right) {
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    if left_norm == 0.0 || right_norm == 0.0 {
        return 0.0;
    }
    dot / (left_norm.sqrt() * right_norm.sqrt())
}

pub fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, description: &str) -> Skill {
        Skill {
            category: "academic".into(),
            project: name.into(),
            name: name.into(),
            description: description.into(),
            body: "# 标题\n\n正文\n".into(),
            rel: format!("academic/{name}/SKILL.md"),
            file: PathBuf::from(name),
            chars: 1,
            han: 1,
        }
    }

    #[test]
    fn cosine_of_same_vector_is_one() {
        let vector = vec![1.0, 2.0, 2.0];
        let score = cosine(&vector, &vector);
        assert!((score - 1.0).abs() < 1e-6);
    }

    #[test]
    fn index_roundtrip_keeps_order() {
        let dir = std::env::temp_dir().join(format!("weba-sem-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let rows = vec![Row {
            rel: "academic/demo".into(),
            hash: 7,
            vector: vec![0.25, -0.5],
        }];
        let path = dir.join("index.bin");
        save_index(&path, &rows).unwrap();
        let loaded = load_index(&path).unwrap();
        assert_eq!(loaded[0].rel, "academic/demo");
        assert_eq!(loaded[0].hash, 7);
        assert_eq!(loaded[0].vector, vec![0.25, -0.5]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn card_uses_name_and_description() {
        let text = card(&skill("答辩", "论文组会"));
        assert!(text.contains("答辩"));
        assert!(text.contains("论文组会"));
        assert!(text.contains("标题"));
        assert_eq!(fnv(&text), fnv(&text));
    }
}
