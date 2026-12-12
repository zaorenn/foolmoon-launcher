//! Which PowerShell a step may run without asking: only commands that read, never ones that change
//! something.

use super::*;

/// Does this PowerShell only look (files, processes, settings, services)? Such a script runs
/// without a question, so the agent can use the terminal freely; anything that may change
/// something asks. When unsure it says no: a needless question beats a silent change.
pub fn ps_read_only(script: &str) -> bool {
    const VERBS: &[&str] = &["get", "test", "measure", "select", "where", "sort", "format", "convertto", "convertfrom", "resolve", "compare", "group", "join", "split", "foreach"];
    const WORDS: &[&str] = &["ls", "dir", "gci", "cat", "gc", "type", "echo", "select", "where", "sort", "measure", "ft", "fl", "gps", "ps", "gsv", "gi", "gp", "gm", "pwd", "%", "?", "foreach", "if", "else", "elseif", "in", "sls"];
    const METHODS: &[&str] = &["tostring", "trim", "split", "replace", "contains", "startswith", "endswith", "tolower", "toupper", "substring", "indexof", "round"];
    let low = script.fold();
    // redirection, the call operator, .NET calls, escapes, running more code; network shares and
    // addresses (a \\server path hands out the user's Windows sign-in), other computers, the web
    if [
        "`", ">", "&", "::", "iex", "invoke", "encodedcommand", "-command", "add-type", "scriptblock", "\\\\", "//", "-computername", "-cimsession", "-session", "-online", "resolve-dnsname",
    ]
    .iter()
    .any(|p| low.contains(p))
    {
        return false;
    }
    let b = low.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        match c {
            // a method call on an object can do anything (.Kill(), .Delete(), .$name(), .'Delete'())
            b'(' => {
                let j = (0..i).rev().find(|&j| !(b[j].is_ascii_alphanumeric() || b[j] == b'_')).map_or(0, |j| j + 1);
                if j < i && j > 0 && b[j - 1] == b'.' && !METHODS.contains(&&low[j..i]) {
                    return false;
                }
                if j < i && j > 1 && b[j - 1] == b'$' && b[j - 2] == b'.' {
                    return false;
                }
                if i > 0 && matches!(b[i - 1], b'.' | b')') {
                    return false;
                }
                if i > 0 && matches!(b[i - 1], b'\'' | b'"') {
                    let q = b[i - 1];
                    if (0..i - 1).rev().find(|&k| b[k] == q).is_some_and(|k| k > 0 && b[k - 1] == b'.') {
                        return false;
                    }
                }
            }
            // only plain variables may be assigned: a property of a live object can be a setting,
            // and $env:PATH or $global:… change how everything after runs
            b'=' => {
                let left = low[..i].trim_end_matches(['+', '-', '*', '/', ' ']);
                let start = left.rfind(['\n', ';', '|', '{', '(']).map_or(0, |k| k + 1);
                let lhs = left[start..].trim();
                if !(lhs.starts_with('$') && lhs.len() > 1 && lhs[1..].chars().all(|c| c.is_alphanumeric() || c == '_')) {
                    return false;
                }
            }
            _ => {}
        }
    }
    // "ForEach-Object Kill" and "% ('Delete')" call a method by name: only script blocks are fine,
    // and the foreach ($x in $list) statement
    for w in ["foreach-object", "%", "foreach"] {
        let mut from = 0;
        while let Some(k) = low[from..].find(w) {
            let at = from + k;
            let after = low[at + w.len()..].trim_start();
            let ok = after.starts_with('{') || (w == "foreach" && after.starts_with("-object")) || (w == "foreach" && after.starts_with('(') && after[1..].trim_start().starts_with('$') && after.contains(" in "));
            if !ok {
                return false;
            }
            from = at + w.len();
        }
    }
    let safe_cmdlet = |w: &str| match w.split_once('-') {
        Some(("out", n)) => matches!(n, "string" | "null" | "host"),
        Some(("write", n)) => matches!(n, "output" | "host"),
        // Test-Connection and Test-NetConnection reach other computers
        Some(("test", n)) => matches!(n, "path" | "json"),
        Some(("resolve", n)) => n == "path",
        Some((v, n)) => !n.is_empty() && VERBS.contains(&v),
        None => false,
    };
    for seg in low.split(['\n', '\r', ';', '|', '{', '}', '(', ')', '=']) {
        let mut words = seg.split_whitespace();
        if let Some(first) = words.next() {
            // ".Count" after a bracket reads a property; ".\x", "./x" and "..\x" run a file
            let prop = first.starts_with('.') && first[1..].starts_with(|c: char| c.is_ascii_alphabetic());
            let ok = prop || first.starts_with(['$', '\'', '"', '[', '-', '@']) || first.chars().next().is_some_and(|c| c.is_ascii_digit()) || WORDS.contains(&first) || safe_cmdlet(first);
            if !ok {
                return false;
            }
        }
        // a cmdlet anywhere else in the line ("… -Name x Remove-Item") is checked too
        if words.any(|w| w.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && w.contains('-') && w.split_once('-').is_some_and(|(v, _)| v.chars().all(|c| c.is_ascii_alphabetic())) && !safe_cmdlet(w.trim_matches(['\'', '"', ',']))) {
            return false;
        }
    }
    true
}

/// Files that run code when opened: programs, scripts, shortcuts, registry files.
pub(crate) fn executable(p: &Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "exe" | "com" | "bat" | "cmd" | "ps1" | "psm1" | "psd1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "hta" | "lnk" | "url" | "scr" | "pif" | "msi" | "msp" | "reg" | "cpl" | "dll" | "jar" | "appref-ms" | "settingcontent-ms" | "library-ms" | "inf" | "application" | "gadget"
    )
}

/// A file Windows or another program will run or read as settings without anyone opening it:
/// anything in Startup, FoolMoon's own settings, SSH keys, PowerShell profiles, a network share,
/// or a program or script anywhere. Writing one asks even when it is new.
pub(crate) fn runs_on_its_own(p: &Path) -> bool {
    let low = p.to_string_lossy().fold().replace('/', "\\");
    if low.starts_with("\\\\") {
        return true;
    }
    let inside = ["\\start menu\\programs\\startup", "\\app.foolmoon", "\\.ssh", "\\windowspowershell", "\\documents\\powershell", "\\system32", "\\syswow64"];
    inside.iter().any(|d| low.contains(d)) || executable(p) || p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// A script that prints what is inside files, the clipboard or the web: what it shows was written
/// by someone else. Compared word by word, so "gc\tx" and "gc'x'" count as much as "gc x".
pub fn ps_reads_text(script: &str) -> bool {
    const READS: &[&str] = &[
        "get-content", "gc", "cat", "type", "select-string", "sls", "get-clipboard", "import-csv", "import-clixml", "readalltext", "readalllines", "readallbytes", "opentext", "readtoend", "get-winevent", "get-eventlog", "invoke-webrequest", "iwr", "invoke-restmethod", "irm", "curl", "wget", "downloadstring",
    ];
    let low = script.fold();
    low.split(|c: char| !(c.is_alphanumeric() || c == '-')).any(|w| READS.contains(&w))
}
