// HTML 路线里已经归进库的技能。folder 为空就用 id 当目录名。
// 登记表仍标成 html、但库里已拿掉的，放在 SKIP，安装时不再拉回来。

const ROWS: &[(&str, &str, &str)] = &[
    ("3d-html-slide-skill", "motion", ""),
    ("ai-draw-skill", "theme-studio", ""),
    ("apple-bento-grid", "motion", ""),
    ("avatar-ppt-master", "theme-studio", ""),
    ("aws-html-slides", "motion", ""),
    ("beautiful-hackathon-slides", "motion", ""),
    ("beamer-academic", "academic", ""),
    ("beamer-skill", "academic", ""),
    ("beamer-skill-jaxonjp", "academic", ""),
    ("better-ppt-html-deck", "theme-studio", ""),
    ("blcaptain-ppt-skill", "editorial", ""),
    ("claude-html-slide-builder", "engines", ""),
    ("claude-ppt-skills", "theme-studio", ""),
    ("consulting-diagnosis-ppt-skill", "consulting", ""),
    ("course-html-slides-skill", "academic", ""),
    ("create-html-deck", "theme-studio", ""),
    ("cyberbin-ppt-skill", "editorial", ""),
    ("deck-factory", "editorial", ""),
    ("deckset-claude-skill", "engines", ""),
    ("frontend-slides", "motion", ""),
    ("frontend-slides-dreamid27", "motion", ""),
    ("guizang-ppt-skill", "editorial", ""),
    ("guizang-ppt-skill-alingowangxr", "editorial", ""),
    ("high-quality-slides", "theme-studio", ""),
    ("html-ppt-academic-skill", "academic", ""),
    ("html-ppt-designer", "theme-studio", ""),
    ("html-ppt-skill", "theme-studio", "html-ppt"),
    ("html-ppt-video-skill", "media", ""),
    ("html-presentation-skill", "theme-studio", ""),
    ("html-report-generator", "theme-studio", ""),
    ("html-slides-bluedusk", "theme-studio", ""),
    ("huawei-style-ppt-skill", "consulting", ""),
    ("humanize-ppt", "theme-studio", ""),
    ("interactive-slides", "theme-studio", ""),
    ("jingge-sense-deck", "theme-studio", ""),
    ("kai-presentation", "consulting", ""),
    ("keynot", "theme-studio", ""),
    ("keynote-slides-skill", "motion", ""),
    ("kingdee-ppt-skill", "consulting", ""),
    ("lieflat-html-design", "media", ""),
    ("magic-slide", "motion", ""),
    ("make-slide", "theme-studio", ""),
    ("marp-slides", "engines", ""),
    ("mck-html-design-skill", "consulting", ""),
    ("modern-ppt", "theme-studio", ""),
    ("narrative-engine", "theme-studio", ""),
    ("neon-slides", "motion", ""),
    ("next-slide", "theme-studio", ""),
    ("paper-to-latex-ppt", "academic", ""),
    ("paper2slides-skill", "academic", ""),
    ("ppt-agent-skill", "theme-studio", ""),
    ("ppt-agent-skills", "theme-studio", ""),
    ("ppt-agent-workflow-san", "theme-studio", ""),
    ("ppt-design-dna", "theme-studio", ""),
    ("ppt-report-skills", "consulting", ""),
    ("presentation-chef", "motion", ""),
    ("presentation-forge", "theme-studio", ""),
    ("presentation-skill-orangeviolin", "theme-studio", ""),
    ("presentation-skills-pamelafox", "academic", ""),
    ("research-group-ppt-skill", "academic", ""),
    ("revealjs-skill", "engines", ""),
    ("sjtu-beamer-ppt", "academic", ""),
    ("skills-slides", "theme-studio", ""),
    ("slide-deck-generator", "engines", ""),
    ("slide-deck-skill", "theme-studio", ""),
    ("slide-design-skill", "theme-studio", ""),
    ("slide-wright", "engines", ""),
    ("slide-writer", "theme-studio", ""),
    ("slidestage-pack", "media", ""),
    ("special-achievement-report", "consulting", ""),
    ("taohtml", "theme-studio", ""),
    ("vela-slides", "engines", ""),
    ("visual-cognition-slides", "academic", ""),
    ("visual-explainer", "media", ""),
    ("web-ppt", "theme-studio", ""),
    ("xidian-slides-skill", "academic", ""),
];

const SKIP: &[&str] = &[
    "baoyu-design",
    "claude-code-codex-slide",
    "claude-design-skill",
    "oh-my-ppt",
    "power-design",
    "ppt-master-categorytyy",
    "ppt-skill",
];

pub fn skipped(id: &str) -> bool {
    SKIP.contains(&id)
}

pub fn place(id: &str) -> (&'static str, String) {
    if let Some(row) = ROWS.iter().find(|row| row.0 == id) {
        let folder = if row.2.is_empty() {
            id.to_string()
        } else {
            row.2.to_string()
        };
        return (row.1, folder);
    }
    ("html", id.to_string())
}
