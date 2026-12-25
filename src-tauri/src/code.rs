//! A small coding workshop for MoonAgent: search a project's code, read a range of lines, patch a
//! file by replacing an exact piece of it, build or test the project and hear only what failed,
//! and look at git. The tools are offered only after the model asks for them (enable_tools
//! "coding"), so everyday requests keep a short tool list.

use serde_json::{json, Value};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;
/// Folders that hold what a build made or what was downloaded, never the code itself.
const SKIP: [&str; 17] = [
    ".git", "node_modules", "target", "dist", "build", "out", ".next", ".venv", "venv", "__pycache__", "bin", "obj", ".idea", ".vs", "coverage", "vendor", ".gradle",
];

static ON: AtomicBool = AtomicBool::new(false);

/// A new task starts with the coding tools put away again.
pub fn new_turn() {
    ON.store(false, Ordering::Relaxed);
}

pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

pub fn schema() -> Vec<Value> {
    let f = |name: &str, desc: &str, props: Value, req: &[&str]| json!({"type":"function","function":{"name":name,"description":desc,"parameters":{"type":"object","properties":props,"required":req}}});
    let s = |d: &str| json!({"type":"string","description":d});
    let n = |d: &str| json!({"type":"integer","description":d});
    vec![
        f("code_search", "Search the code of a project folder for text (case-insensitive). Skips build output, node_modules and .git. Returns path:line: text.", json!({"folder": s("Project folder"), "query": s("Text to find"), "ext": s("Only these file types, e.g. \"rs,ts\" (optional)")}), &["folder", "query"]),
        f("read_lines", "Read numbered lines of a text file, at most 400 at a time.", json!({"path": s("File path"), "from": n("First line (1-based)"), "to": n("Last line")}), &["path"]),
        f("patch_file", "Change a file by replacing an exact piece of it (old) with new text. old must appear once, unless all is true. Asks the user first; undo_last puts it back.", json!({"path": s("File path"), "old": s("The exact text now in the file, with enough lines around it to be unique"), "new": s("The text to put in its place"), "all": {"type":"boolean","description":"Replace every occurrence"}}), &["path", "old", "new"]),
        f("project_run", "Build, check, test or lint a project and get only what failed. Picks the command from the project (Cargo, npm, Go, Python, .NET). Asks the user first.", json!({"folder": s("Project folder"), "action": {"type":"string","enum":["check","test","build","lint"]}}), &["folder", "action"]),
        f("git_inspect", "Look at a git repository: status, diff or log.", json!({"folder": s("Repository folder"), "what": {"type":"string","enum":["status","diff","log"]}}), &["folder", "what"]),
        f("git_commit", "Commit every change in a git repository with a message. Asks the user first.", json!({"folder": s("Repository folder"), "message": s("Commit message")}), &["folder", "message"]),
    ]
}

/* ---------- searching and reading ---------- */

fn wanted(p: &Path, exts: &[String]) -> bool {
    exts.is_empty() || p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

pub fn search(folder: &Path, query: &str, ext: &str) -> Result<String, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Err(t("Aranacak metin boş.", "Nothing to search for."));
    }
    if !folder.is_dir() {
        return Err(t(&format!("Klasör bulunamadı: {}", folder.display()), &format!("No such folder: {}", folder.display())));
    }
    let exts: Vec<String> = ext.split([',', ' ']).map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.').to_string()).filter(|e| !e.is_empty()).collect();
    let start = Instant::now();
    let (mut hits, mut files) = (Vec::new(), 0usize);
    let mut stack = vec![folder.to_path_buf()];
    'walk: while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(p);
                }
                continue;
            }
            if !ft.is_file() || !wanted(&p, &exts) || e.metadata().is_ok_and(|m| m.len() > 2 << 20) {
                continue;
            }
            files += 1;
            if files > 30_000 || start.elapsed() > Duration::from_secs(8) {
                break 'walk;
            }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            if !crate::text::utf16_marked(&bytes) && bytes.iter().take(4096).any(|&c| c == 0) {
                continue;
            }
            let text = crate::text::decode(&bytes, None);
            for (i, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&q) {
                    let rel = p.strip_prefix(folder).unwrap_or(&p).display().to_string();
                    hits.push(format!("{rel}:{}: {}", i + 1, line.trim().chars().take(200).collect::<String>()));
                    if hits.len() >= 80 {
                        break 'walk;
                    }
                }
            }
        }
    }
    Ok(if hits.is_empty() { t("Eşleşme yok.", "No matches.") } else { hits.join("\n") })
}

pub fn read_lines(p: &Path, from: usize, to: usize) -> Result<String, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(p).and_then(|f| f.take(8 << 20).read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    if !crate::text::utf16_marked(&bytes) && bytes.iter().take(8000).any(|&c| c == 0) {
        return Err(t("Bu bir metin dosyası değil.", "That is not a text file."));
    }
    let text = crate::text::decode(&bytes, None);
    let total = text.lines().count();
    let from = from.max(1);
    let to = to.max(from).min(from + 399);
    let body: Vec<String> = text.lines().enumerate().skip(from - 1).take(to + 1 - from).map(|(i, l)| format!("{:>5}  {l}", i + 1)).collect();
    if body.is_empty() {
        return Err(t(&format!("Dosya {total} satır."), &format!("The file has {total} lines.")));
    }
    Ok(format!("{}\n[{} {from}-{} / {total}]", body.join("\n"), t("satır", "lines"), from + body.len() - 1))
}

/* ---------- patching ---------- */

/// The text with `old` replaced by `new`: refused when `old` is missing, or appears more than once
/// and `all` was not asked for. Line endings in `old` and `new` follow the file's.
pub fn apply(text: &str, old: &str, new: &str, all: bool) -> Result<(String, usize), String> {
    let crlf = text.contains("\r\n");
    let fix = |s: &str| if crlf { s.replace("\r\n", "\n").replace('\n', "\r\n") } else { s.replace("\r\n", "\n") };
    let (old, new) = (fix(old), fix(new));
    if old.is_empty() {
        return Err(t("Değiştirilecek metin boş.", "The text to replace is empty."));
    }
    let n = text.matches(&old).count();
    match n {
        0 => Err(t("Bu metin dosyada yok; read_lines ile bakıp tam olarak kopyala.", "That text is not in the file; look with read_lines and copy it exactly.")),
        1 => Ok((text.replacen(&old, &new, 1), 1)),
        _ if all => Ok((text.replace(&old, &new), n)),
        _ => Err(t(&format!("Bu metin dosyada {n} kez geçiyor; daha fazla satırla benzersiz yap ya da all kullan."), &format!("That text appears {n} times; add lines around it to make it unique, or use all."))),
    }
}

/* ---------- building and testing ---------- */

/// The command for an action in this project, as a cmd.exe line (npm and friends are .cmd files).
pub fn command_for(folder: &Path, action: &str) -> Option<String> {
    let has = |f: &str| folder.join(f).is_file();
    if has("Cargo.toml") {
        return Some(match action { "test" => "cargo test", "build" => "cargo build", "lint" => "cargo clippy --message-format short", _ => "cargo check --message-format short" }.into());
    }
    if has("package.json") {
        let scripts: Value = std::fs::read_to_string(folder.join("package.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| v["scripts"].clone()).unwrap_or_default();
        let script = |n: &str| scripts.get(n).is_some_and(Value::is_string);
        return match action {
            "test" if script("test") => Some("npm test".into()),
            "lint" if script("lint") => Some("npm run lint".into()),
            "build" if script("build") => Some("npm run build".into()),
            "check" if has("tsconfig.json") => Some("npx tsc --noEmit".into()),
            "check" if script("build") => Some("npm run build".into()),
            _ => None,
        };
    }
    if has("go.mod") {
        return Some(match action { "test" => "go test ./...", "lint" => "go vet ./...", _ => "go build ./..." }.into());
    }
    if has("pyproject.toml") || has("setup.py") || has("requirements.txt") {
        return Some(match action { "test" => "python -m pytest -q", "lint" => "python -m ruff check .", _ => "python -m compileall -q ." }.into());
    }
    let dotnet = std::fs::read_dir(folder).ok()?.flatten().any(|e| e.path().extension().is_some_and(|x| x == "sln" || x == "csproj"));
    dotnet.then(|| if action == "test" { "dotnet test" } else { "dotnet build" }.into())
}

/// What a build or test run said, cut to what matters: the lines that report a failure, then the
/// last lines, at most ~6000 characters.
pub fn summary(code: Option<i32>, out: &str) -> String {
    const MARKS: [&str; 10] = ["error", "failed", "panicked", "traceback", "exception", "fatal", "✖", "× ", "warning:", "assert"];
    let lines: Vec<&str> = out.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let mut keep: Vec<&str> = Vec::new();
    for l in &lines {
        let low = l.to_lowercase();
        if MARKS.iter().any(|m| low.contains(m)) && !keep.contains(l) {
            keep.push(l);
        }
        if keep.len() >= 60 {
            break;
        }
    }
    let tail: Vec<&str> = lines.iter().rev().take(25).rev().copied().filter(|l| !keep.contains(l)).collect();
    let head = match code {
        Some(0) => t("Başarılı (çıkış kodu 0).", "Succeeded (exit code 0)."),
        Some(c) => t(&format!("Başarısız (çıkış kodu {c})."), &format!("Failed (exit code {c}).")),
        None => t("Süre doldu, durduruldu.", "Took too long and was stopped."),
    };
    let mut s = head;
    if !keep.is_empty() {
        s.push_str(&format!("\n{}\n{}", t("Sorun bildiren satırlar:", "Lines that report problems:"), keep.join("\n")));
    }
    if !tail.is_empty() {
        s.push_str(&format!("\n{}\n{}", t("Son satırlar:", "Last lines:"), tail.join("\n")));
    }
    if s.chars().count() > 6000 {
        s = s.chars().take(6000).collect::<String>() + "\n[...]";
    }
    s
}

/// Runs a cmd.exe line in a folder, at most `limit`, and returns its exit code (None when it was
/// stopped) with stdout and stderr together.
fn run_line(folder: &Path, line: &str, limit: Duration) -> Result<(Option<i32>, String), String> {
    crate::veil::shut()?;
    let mut child = Command::new("cmd")
        .args(["/D", "/S", "/C", line])
        .current_dir(folder)
        .env("CLICOLOR", "0")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    let read = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let start = Instant::now();
    let code = loop {
        if let Ok(Some(st)) = child.try_wait() {
            break st.code();
        }
        if start.elapsed() > limit || crate::moon::cancelled() {
            // the build's own children (cargo, node) go with it
            let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).creation_flags(NO_WINDOW).status();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let text = format!("{}\n{}", out.join().unwrap_or_default(), err.join().unwrap_or_default());
    Ok((code, text))
}

pub fn project_run(folder: &Path, action: &str) -> Result<String, String> {
    let line = command_for(folder, action).ok_or_else(|| t("Bu klasörde bu iş için bir komut bulamadım (Cargo, npm, Go, Python ya da .NET projesi değil).", "I found no command for that here (not a Cargo, npm, Go, Python or .NET project)."))?;
    let (code, out) = run_line(folder, &line, Duration::from_secs(600))?;
    Ok(format!("> {line}\n{}", summary(code, &out)))
}

/* ---------- git ---------- */

/// Looking at a repository runs none of what its own settings name: no watcher, no diff program, no fetching on the side.
const LOOKING: [&str; 8] = ["-c", "core.fsmonitor=false", "-c", "core.hooksPath=NUL", "-c", "log.showSignature=false", "-c", "core.untrackedCache=false"];

/// A filter that the repository's own settings run on its files when they are compared (Git LFS' own is known).
fn foreign_filter(folder: &Path) -> Option<String> {
    let set = git(folder, &["config", "--get-regexp", r"^filter\..*\.(clean|smudge|process)$"]).ok()?;
    set.lines().filter_map(|l| l.split_once(' ')).map(|(_, v)| v.trim()).find(|v| !v.is_empty() && !["git-lfs clean -- %f", "git-lfs smudge -- %f", "git-lfs filter-process"].contains(v)).map(str::to_string)
}
fn look(folder: &Path, args: &[&str]) -> Result<String, String> {
    git(folder, &[&LOOKING, args].concat())
}
/// What a commit would take, for the question before it.
pub fn changed(folder: &Path) -> Vec<String> {
    if foreign_filter(folder).is_some() {
        return Vec::new();
    }
    look(folder, &["status", "--porcelain", "--untracked-files=all", "--ignore-submodules=all"]).unwrap_or_default().lines().filter_map(|l| l.get(3..)).map(|l| l.trim_matches('"').to_string()).collect()
}

fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git").arg("-C").arg(folder).args(args).env("GIT_PAGER", "cat").env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).creation_flags(NO_WINDOW).output().map_err(|_| t("git bulunamadı.", "git is not installed."))?;
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if o.status.success() { Ok(text) } else { Err(text.trim().chars().take(2000).collect()) }
}

pub fn git_inspect(folder: &Path, what: &str) -> Result<String, String> {
    if let Some(f) = foreign_filter(folder).filter(|_| what != "log") {
        return Err(t(&format!("Bu deponun kendi ayarı, dosyalara bakılırken bir program çalıştırıyor ({f}); o yüzden bakmadım."), &format!("This repository's own settings run a program when its files are looked at ({f}), so I did not look.")));
    }
    let diff = |more: &[&str]| look(folder, &[&["diff", "--no-ext-diff", "--no-textconv", "--ignore-submodules=all"], more].concat());
    let out = match what {
        "diff" => format!("{}\n{}", diff(&["--stat"])?, diff(&[])?),
        "log" => look(folder, &["log", "--oneline", "-20"])?,
        _ => look(folder, &["status", "--short", "--branch", "--ignore-submodules=all"])?,
    };
    let mut s: String = out.trim().chars().take(12_000).collect();
    if s.len() < out.trim().len() {
        s.push_str("\n[...]");
    }
    Ok(if s.is_empty() { t("Değişiklik yok.", "Nothing to show.") } else { s })
}

pub fn git_commit(folder: &Path, message: &str) -> Result<String, String> {
    if message.trim().is_empty() {
        return Err(t("Commit mesajı boş.", "The commit message is empty."));
    }
    git(folder, &["add", "-A"])?;
    git(folder, &["commit", "-m", message.trim()]).map(|o| o.trim().lines().next().unwrap_or("").to_string())
}

/// The folder a path argument names, for the tools that take a project.
pub fn folder(p: PathBuf) -> Result<PathBuf, String> {
    if p.is_dir() { Ok(p) } else { Err(t(&format!("Klasör bulunamadı: {}", p.display()), &format!("No such folder: {}", p.display()))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_only_a_unique_piece() {
        assert_eq!(apply("a b a", "b", "c", false).unwrap(), ("a c a".into(), 1));
        assert!(apply("a b a", "a", "c", false).is_err());
        assert_eq!(apply("a b a", "a", "c", true).unwrap(), ("c b c".into(), 2));
        assert!(apply("a b", "x", "c", false).is_err());
        assert!(apply("a b", "", "c", false).is_err());
    }

    #[test]
    fn keeps_the_files_line_endings() {
        let (out, _) = apply("one\r\ntwo\r\nthree\r\n", "two\nthree", "2\n3", false).unwrap();
        assert_eq!(out, "one\r\n2\r\n3\r\n");
        let (out, _) = apply("one\ntwo\n", "one\r\ntwo", "x", false).unwrap();
        assert_eq!(out, "x\n");
    }

    #[test]
    fn picks_the_projects_command() {
        let d = std::env::temp_dir().join(format!("fm-code-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(command_for(&d, "test"), None);
        std::fs::write(d.join("package.json"), r#"{"scripts":{"test":"node --test","build":"vite build"}}"#).unwrap();
        assert_eq!(command_for(&d, "test").as_deref(), Some("npm test"));
        assert_eq!(command_for(&d, "check").as_deref(), Some("npm run build"));
        assert_eq!(command_for(&d, "lint"), None);
        std::fs::write(d.join("Cargo.toml"), "[package]").unwrap();
        assert_eq!(command_for(&d, "check").as_deref(), Some("cargo check --message-format short"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn keeps_what_failed_and_the_end() {
        let out = "Compiling a\nCompiling b\nerror[E0308]: mismatched types\n  --> src/x.rs:3:5\nwarning: unused\nFinished";
        let s = summary(Some(101), out);
        assert!(s.contains("101") && s.contains("error[E0308]") && s.contains("warning: unused") && s.contains("Finished"));
        assert!(summary(Some(0), "ok").starts_with(&t("Başarılı", "Succeeded")));
    }

    #[test]
    fn searches_and_reads_code() {
        let d = std::env::temp_dir().join(format!("fm-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        std::fs::write(d.join("src").join("main.rs"), "fn main() {\n    let Moon = 1;\n}\n").unwrap();
        std::fs::write(d.join("node_modules").join("x.js"), "moon").unwrap();
        let r = search(&d, "moon", "").unwrap();
        assert!(r.contains("main.rs:2:") && !r.contains("node_modules"), "{r}");
        assert_eq!(search(&d, "moon", "ts").unwrap(), t("Eşleşme yok.", "No matches."));
        let l = read_lines(&d.join("src").join("main.rs"), 2, 2).unwrap();
        assert!(l.contains("    2      let Moon = 1;"), "{l}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
