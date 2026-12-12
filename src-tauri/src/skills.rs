//! Skills: instructions MoonAgent can pick up for a kind of task.
//!
//! A skill is a folder in %APPDATA%\app.foolmoon\skills with a SKILL.md in it, in the same format
//! other agents use: a short header with a name and a description, then the instructions, and any
//! files they refer to next to it. MoonAgent sees every skill's name and description and reads
//! the whole skill with use_skill when a task calls for it.

use crate::text::Fold;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: String,
}

pub fn dir() -> PathBuf {
    crate::store::dir().join("skills")
}

/// The header of a SKILL.md ("---\nname: x\ndescription: y\n---") and the text after it.
fn parse(md: &str) -> (Option<String>, Option<String>, &str) {
    let md = md.trim_start_matches('\u{feff}');
    let Some(rest) = md.strip_prefix("---") else { return (None, None, md) };
    let Some(end) = rest.find("\n---") else { return (None, None, md) };
    let (head, body) = (&rest[..end], &rest[end + 4..]);
    let field = |k: &str| {
        head.lines().find_map(|l| {
            let (key, v) = l.split_once(':')?;
            (key.trim() == k).then(|| v.trim().trim_matches(['"', '\'']).to_string()).filter(|v| !v.is_empty())
        })
    };
    (field("name"), field("description"), body.trim_start_matches(['\r', '\n']))
}

fn read_dir(root: &Path) -> Vec<Skill> {
    let mut out: Vec<Skill> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let md = e.path().join("SKILL.md");
            let text = std::fs::read_to_string(&md).ok()?;
            let (name, description, _) = parse(&text);
            let folder = e.file_name().to_string_lossy().into_owned();
            Some(Skill { name: name.unwrap_or(folder), description: description.unwrap_or_default(), path: e.path().to_string_lossy().into_owned() })
        })
        .collect();
    out.sort_by_key(|s| s.name.fold());
    out
}

/// Every installed skill.
pub fn list() -> Vec<Skill> {
    read_dir(&dir())
}

/// Skill names and descriptions for the system prompt; empty when there are none.
pub fn prompt_text() -> String {
    list().iter().map(|s| format!("- {}: {}", s.name, s.description.chars().take(240).collect::<String>())).collect::<Vec<_>>().join("\n")
}

/// The whole skill: its instructions and the files next to them.
pub fn read(name: &str) -> Result<String, String> {
    let want = name.trim().fold();
    let skill = list().into_iter().find(|s| s.name.fold() == want || Path::new(&s.path).file_name().is_some_and(|f| f.to_string_lossy().fold() == want)).ok_or_else(|| {
        let names: Vec<String> = list().into_iter().map(|s| s.name).collect();
        format!("No skill named \"{name}\". Skills: {}", names.join(", "))
    })?;
    let text = std::fs::read_to_string(Path::new(&skill.path).join("SKILL.md")).map_err(|e| e.to_string())?;
    let (_, _, body) = parse(&text);
    let mut out: String = body.chars().take(16_000).collect();
    let files: Vec<String> = walk(Path::new(&skill.path)).into_iter().filter(|f| !f.ends_with("SKILL.md")).take(40).collect();
    if !files.is_empty() {
        out.push_str(&format!("\n\nFiles of this skill (read them with read_text when the instructions say so):\n{}", files.join("\n")));
    }
    Ok(out)
}

fn walk(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.to_string_lossy().into_owned());
            }
        }
    }
    out.sort();
    out
}

/// Copies a skill folder (one with a SKILL.md) into the skills folder.
pub fn import(from: &str) -> Result<Skill, String> {
    let from = Path::new(from);
    if !from.join("SKILL.md").is_file() {
        return Err(if crate::tools::tr() { "Bu klasörde SKILL.md yok.".into() } else { "There is no SKILL.md in that folder.".into() });
    }
    let name = from.file_name().ok_or("bad folder")?;
    let to = dir().join(name);
    copy(from, &to).map_err(|e| e.to_string())?;
    read_dir(&dir()).into_iter().find(|s| Path::new(&s.path) == to).ok_or_else(|| "copied, but not readable".into())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy(&e.path(), &target)? } else { std::fs::copy(e.path(), target).map(|_| ())? }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_skill_headers() {
        let (n, d, body) = parse("---\nname: pdf-tools\ndescription: \"Fill and merge PDF files\"\n---\n\n# How\nUse it.");
        assert_eq!(n.as_deref(), Some("pdf-tools"));
        assert_eq!(d.as_deref(), Some("Fill and merge PDF files"));
        assert_eq!(body, "# How\nUse it.");
        let (n, _, body) = parse("Just text");
        assert!(n.is_none() && body == "Just text");
    }

    #[test]
    fn lists_skill_folders() {
        let root = std::env::temp_dir().join(format!("fm-skills-{}", std::process::id()));
        std::fs::create_dir_all(root.join("mail").join("extra")).unwrap();
        std::fs::write(root.join("mail").join("SKILL.md"), "---\nname: mail-summary\ndescription: Summarise e-mails\n---\nSteps").unwrap();
        std::fs::write(root.join("mail").join("extra").join("t.md"), "x").unwrap();
        std::fs::create_dir_all(root.join("empty")).unwrap();
        let list = read_dir(&root);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "mail-summary");
        assert_eq!(walk(&root.join("mail")).len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }
}
