//! Which PowerShell a step may run without asking: only commands that read, never ones that change
//! something.

use super::*;

/// Does this PowerShell only look (files, processes, settings, services)? Such a script runs
/// without a question, so the agent can use the terminal freely; anything that may change
/// something asks. When unsure it says no: a needless question beats a silent change.
pub fn ps_read_only(script: &str) -> bool {
    const WORDS: &[&str] = &["ls", "dir", "gci", "cat", "gc", "type", "echo", "select", "where", "sort", "measure", "ft", "fl", "gps", "ps", "gsv", "gi", "gp", "gm", "pwd", "%", "?", "foreach", "if", "else", "elseif", "in", "sls"];
    const METHODS: &[&str] = &["tostring", "trim", "split", "replace", "contains", "startswith", "endswith", "tolower", "toupper", "substring", "indexof", "round"];
    let low = script.fold();
    // redirection, the call operator, .NET calls, escapes, running more code; network shares and
    // addresses (a \\server path hands out the user's Windows sign-in), other computers, the web
    if [
        "[char]", "`", ">", "&", "::", "iex", "invoke", "encodedcommand", "-command", "add-type", "scriptblock", "\\\\", "//", "-computername", "-cimsession", "-session", "-online", "resolve-dnsname",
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
    let safe_cmdlet = |w: &str| LOOKS.contains(&w);
    // (what follows "in" is run too: foreach ($x in Get-Process))
    for seg in low.replace(" in ", "\n").split(['\n', '\r', ';', '|', '{', '}', '(', ')', '=']) {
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

/// The commands that only look, by name. (A verb is no promise: Format-Table shows, Format-Volume empties a drive.)
const LOOKS: &[&str] = &[
    "get-childitem", "get-content", "get-item", "get-itemproperty", "get-itempropertyvalue", "get-process", "get-service", "get-date", "get-location", "get-command", "get-alias", "get-member", "get-help", "get-host",
    "get-hotfix", "get-computerinfo", "get-ciminstance", "get-volume", "get-disk", "get-partition", "get-physicaldisk", "get-psdrive", "get-netadapter", "get-netipaddress", "get-netipconfiguration", "get-nettcpconnection",
    "get-netroute", "get-printer", "get-scheduledtask", "get-scheduledtaskinfo", "get-winevent", "get-eventlog", "get-filehash", "get-acl", "get-appxpackage", "get-package", "get-timezone", "get-culture", "get-uiculture",
    "get-unique", "get-variable", "get-random", "get-clipboard", "get-pnpdevice", "get-localuser", "get-startapps", "get-counter", "get-mpcomputerstatus", "get-module", "get-authenticodesignature", "test-path", "measure-object",
    "select-object", "select-string", "where-object", "sort-object", "group-object", "compare-object", "foreach-object", "format-table", "format-list", "format-wide", "format-custom", "format-hex", "convertto-json",
    "convertto-csv", "convertto-html", "convertto-xml", "convertfrom-json", "convertfrom-csv", "convertfrom-stringdata", "convert-path", "resolve-path", "join-path", "split-path", "out-string", "out-null", "out-host",
    "write-output", "write-host",
];

/// The same question put to PowerShell's own reader, which cannot be fooled about where a command begins: every command by its plain
/// name and on the lists above, no part of a program, nothing written to a file. It reads the script and runs none of it. Anything
/// that goes wrong is a no.
pub(super) fn ps_reader_agrees(script: &str) -> bool {
    let b64 = |b: &[u8]| crate::icons::data_url_as("a", b).split_once(',').map(|x| x.1.to_string()).unwrap_or_default();
    use std::os::windows::process::CommandExt;
    const SHORT: &str = "ls dir gci cat gc type echo select where sort measure ft fl gps ps gsv gi gp gm pwd % ? foreach sls";
    // -ComputerName and its like may be written short ("-comp"), so each beginning of them counts
    let reader = r#"
$e=$null;$t=$null
$s=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($env:FM_SCRIPT))
$a=[Management.Automation.Language.Parser]::ParseInput($s,[ref]$t,[ref]$e)
if($e.Count){'no';exit}
$ok=$env:FM_LOOKS -split ' '
$far='computername','cimsession','session','online','cn','credential','stream','wait'
$kinds='FileRedirectionAst','FunctionDefinitionAst','TypeDefinitionAst','UsingStatementAst','DataStatementAst','TrapStatementAst','ParamBlockAst','ConfigurationDefinitionAst','DynamicKeywordStatementAst','TypeExpressionAst'
$bad=$a.FindAll({param($n)
 $k=$n.GetType().Name
 if($kinds -contains $k){return $true}
 if($k -eq 'CommandAst'){ $c=$n.GetCommandName(); return ($n.InvocationOperator -ne 'Unknown') -or (-not $c) -or ($ok -notcontains $c) }
 if($k -eq 'CommandParameterAst'){ $p=$n.ParameterName; return [bool]($far | Where-Object {$_.StartsWith($p,'OrdinalIgnoreCase')}) }
 if($k -eq 'AssignmentStatementAst'){ return ($n.Left.GetType().Name -ne 'VariableExpressionAst') -or ($n.Left.VariablePath.UserPath -match ':') }
 if($k -eq 'UnaryExpressionAst'){ return ("$($n.TokenKind)" -match 'PlusPlus|MinusMinus') }
 if($k -eq 'VariableExpressionAst'){ return ($n.VariablePath.IsDriveQualified -and $n.VariablePath.DriveName -ne 'env') }
 if($k -eq 'StringConstantExpressionAst'){ return ($n.Value -match '^[\\/]+$') }
 $false},$true)
if(@($bad).Count){'no'}else{'yes'}"#;
    let enc: Vec<u8> = reader.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &b64(&enc)])
        .env("FM_SCRIPT", b64(script.as_bytes()))
        .env("FM_LOOKS", format!("{SHORT} {}", LOOKS.join(" ")))
        .creation_flags(0x0800_0000);
    c.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "yes")
}

/// The ending Windows goes by: "a.exe." and "a.exe " are programs too.
fn ending(p: &Path) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    n.trim_end_matches(['.', ' ']).rsplit_once('.').map(|x| x.1.to_string()).unwrap_or_default()
}

/// What may be opened without asking: folders, and kinds of files that are only looked at. Everything else asks, also a kind nobody here
/// has heard of: a program on this PC may run it.
pub(crate) fn only_shown(p: &Path) -> bool {
    p.is_dir()
        || matches!(
            ending(p).as_str(),
            "txt" | "md" | "log" | "csv" | "tsv" | "json" | "yaml" | "yml" | "toml" | "ini" | "srt" | "vtt" | "rtf" | "pdf" | "epub" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "html" | "htm" | "png" | "jpg" | "jpeg" | "jfif" | "gif"
                | "webp" | "avif" | "bmp" | "ico" | "tif" | "tiff" | "heic" | "heif" | "svg" | "psd" | "kra" | "raw" | "dng" | "cr2" | "nef" | "arw" | "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" | "mp4" | "mkv" | "mov" | "avi"
                | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "zip" | "7z" | "rar" | "gz" | "xz" | "tar" | "ics" | "vcf" | "eml" | "ttf" | "otf" | "glb" | "gltf" | "stl" | "obj"
        )
}

/// Files that run code when opened: programs, scripts, shortcuts, registry files, disks, Office files with macros.
pub(crate) fn executable(p: &Path) -> bool {
    // a second stream written behind a file's name ("a.txt:b.exe")
    if p.file_name().is_some_and(|n| n.to_string_lossy().contains(':')) {
        return true;
    }
    matches!(
        ending(p).as_str(),
        "py" | "pyw" | "pyz" | "pyc" | "ahk" | "au3" | "rb" | "pl" | "php" | "lua" | "sh" | "bash" | "mjs" | "cjs" | "msc" | "iso" | "img" | "vhd" | "vhdx" | "docm" | "dotm" | "xlsm" | "xltm" | "xlam" | "xll" | "pptm" | "potm" | "ppam" | "ppsm" | "chm" | "hlp"
            | "msix" | "msixbundle" | "appx" | "appxbundle" | "appinstaller" | "mst" | "sct" | "wsc" | "ws" | "ps1xml" | "psc1" | "cdxml" | "scf" | "search-ms" | "searchconnector-ms" | "website" | "theme" | "themepack" | "diagcab" | "xaml" | "sys" | "ocx" | "job"
            | "rdp" | "one" | "wsb" | "vsix" | "code-workspace" | "exe" | "com" | "bat" | "cmd" | "ps1" | "psm1" | "psd1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "hta" | "lnk" | "url" | "scr" | "pif" | "msi" | "msp" | "reg" | "cpl" | "dll" | "jar" | "appref-ms" | "settingcontent-ms" | "library-ms" | "inf" | "application" | "gadget"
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
