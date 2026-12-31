//! What a file says, as plain text: the words its program shows, not its bytes.

pub mod office;
mod pdf;
#[cfg(windows)]
mod photo;

use std::io::Read;
use std::path::Path;

/// Files whose words are read, by extension. Anything else is found by its name alone (by the launcher's own search).
pub const KINDS: &[&str] = &[
    "txt", "md", "markdown", "rst", "org", "log", "csv", "tsv", "json", "yaml", "yml", "toml", "ini", "cfg", "conf", "xml", "html", "htm",
    "rtf", "tex", "srt", "vtt", "rs", "py", "js", "mjs", "ts", "tsx", "jsx", "c", "h", "cpp", "hpp", "cs", "java", "kt", "go", "rb", "php",
    "swift", "lua", "sql", "sh", "ps1", "bat", "css", "scss", "vue", "svelte", "pdf", "docx", "pptx", "xlsx", "odt", "ods", "odp", "epub",
    "eml",
];

/// Pictures: the words seen in them (a screenshot, a receipt, a sign) are read by the recogniser in Windows, on this PC.
pub const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "heic"];

pub fn wanted(ext: &str) -> bool {
    KINDS.contains(&ext) || picture(ext)
}

pub fn picture(ext: &str) -> bool {
    cfg!(windows) && PICTURES.contains(&ext)
}

/// Cuts a text at most `max` bytes long, at a letter's edge.
pub fn cut(s: &mut String, max: usize) {
    if s.len() > max {
        let mut at = max;
        while !s.is_char_boundary(at) {
            at -= 1;
        }
        s.truncate(at);
    }
}

/// The text of a file, at most `max` bytes of it; None when it says nothing that can be read.
pub fn text(path: &Path, ext: &str, max: usize) -> Option<String> {
    let t = match ext {
        "pdf" => pdf::text(path, max),
        "docx" => office::extract_docx(path, max),
        "pptx" => office::extract_pptx(path, max),
        "xlsx" => office::extract_xlsx(path, max),
        "odt" | "ods" | "odp" => office::extract_odt(path, max),
        "epub" => office::extract_epub(path, max),
        "eml" => mail(path, max),
        "html" | "htm" | "xml" => plain(path, max).map(|s| untag(&s)),
        "rtf" => plain(path, max).map(|s| unrtf(&s)),
        #[cfg(windows)]
        e if picture(e) => photo::text(path),
        _ => plain(path, max),
    }?;
    let mut t = t;
    cut(&mut t, max);
    (!t.trim().is_empty()).then_some(t)
}

/// A text file in UTF-8, UTF-16 (with its mark) or, failing both, a Windows code page read as Latin-1 would be. A file with NUL bytes
/// in its first few kilobytes is not text.
fn plain(path: &Path, max: usize) -> Option<String> {
    let mut b = Vec::new();
    std::fs::File::open(path).ok()?.take(max as u64).read_to_end(&mut b).ok()?;
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        return Some(String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
    }
    if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
        return Some(String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>()));
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).map(<[u8]>::to_vec).unwrap_or(b);
    if b[..b.len().min(8192)].contains(&0) {
        return None;
    }
    Some(match String::from_utf8(b) {
        Ok(s) => s,
        Err(e) => e.into_bytes().iter().map(|&c| win1254(c)).collect(),
    })
}

/// A byte of Windows-1254 (Turkish), the code page old Turkish text files are in; the rest of it is Latin-1.
fn win1254(c: u8) -> char {
    match c {
        0xD0 => 'Ğ',
        0xDD => 'İ',
        0xDE => 'Ş',
        0xF0 => 'ğ',
        0xFD => 'ı',
        0xFE => 'ş',
        c => c as char,
    }
}

/// The words of markup, without its tags, scripts and styles.
fn untag(s: &str) -> String {
    let mut out = String::with_capacity(s.len() / 2);
    let lower = s.to_ascii_lowercase();
    let (mut i, b) = (0, s.as_bytes());
    while i < b.len() {
        if b[i] == b'<' {
            for hidden in ["script", "style"] {
                if lower[i + 1..].starts_with(hidden) {
                    if let Some(end) = lower[i..].find(&format!("</{hidden}")) {
                        i += end;
                    }
                }
            }
            match s[i..].find('>') {
                Some(end) => i += end + 1,
                None => break,
            }
            out.push(' ');
        } else {
            let next = s[i..].find('<').map_or(s.len(), |n| i + n);
            out.push_str(&s[i..next].replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\""));
            i = next;
        }
    }
    out
}

/// The words of an RTF file, without its control words and groups of settings.
fn unrtf(s: &str) -> String {
    let mut out = String::with_capacity(s.len() / 2);
    let mut chars = s.chars().peekable();
    let mut skip_depth: Option<usize> = None;
    let mut depth = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                depth += 1;
                if chars.peek() == Some(&'\\') && skip_depth.is_none() {
                    let rest: String = chars.clone().take(12).collect();
                    if ["\\fonttbl", "\\colortbl", "\\stylesheet", "\\info", "\\*", "\\pict"].iter().any(|k| rest.starts_with(k)) {
                        skip_depth = Some(depth);
                    }
                }
            }
            '}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
            }
            '\\' => {
                let mut word = String::new();
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_alphabetic() {
                        word.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if word.is_empty() {
                    if let Some(n) = chars.next() {
                        if n == '\'' {
                            let hex: String = chars.by_ref().take(2).collect();
                            if let (Ok(v), None) = (u8::from_str_radix(&hex, 16), skip_depth) {
                                out.push(win1254(v));
                            }
                        } else if skip_depth.is_none() && "{}\\".contains(n) {
                            out.push(n);
                        }
                    }
                    continue;
                }
                let mut num = String::new();
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_digit() || (n == '-' && num.is_empty()) {
                        num.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if chars.peek() == Some(&' ') {
                    chars.next();
                }
                if skip_depth.is_none() {
                    match word.as_str() {
                        "par" | "line" | "row" => out.push('\n'),
                        "tab" | "cell" => out.push(' '),
                        "u" => {
                            if let Some(ch) = num.parse::<i32>().ok().map(|v| if v < 0 { v + 65536 } else { v }).and_then(|v| char::from_u32(v as u32)) {
                                out.push(ch);
                            }
                            // the stand-in letter after \uN
                            if chars.peek().is_some_and(|c| *c != '\\' && *c != '{' && *c != '}') {
                                chars.next();
                            }
                        }
                        _ => {}
                    }
                }
            }
            '\r' | '\n' => {}
            c if skip_depth.is_none() => out.push(c),
            _ => {}
        }
    }
    out
}

/// A mail: who wrote it, to whom, about what, and what it says.
fn mail(path: &Path, max: usize) -> Option<String> {
    let mut raw = Vec::new();
    std::fs::File::open(path).ok()?.take((max as u64).saturating_mul(4)).read_to_end(&mut raw).ok()?;
    let m = mail_parser::MessageParser::default().parse(&raw)?;
    let who = |a: Option<&mail_parser::Address>| {
        a.map(|a| a.iter().map(|x| format!("{} {}", x.name().unwrap_or(""), x.address().unwrap_or(""))).collect::<Vec<_>>().join(", ")).unwrap_or_default()
    };
    let mut out = format!("{}\n{}\n{}\n", m.subject().unwrap_or(""), who(m.from()), who(m.to()));
    for i in 0..m.text_body_count() {
        if let Some(t) = m.body_text(i) {
            out.push_str(&t);
            out.push('\n');
        }
    }
    if m.text_body_count() == 0 {
        for i in 0..m.html_body_count() {
            if let Some(h) = m.body_html(i) {
                out.push_str(&untag(&h));
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_loses_its_tags_and_scripts() {
        assert_eq!(untag("<p>Bütçe &amp; <b>plan</b></p><script>var x = '<p>';</script><style>p{}</style>son").split_whitespace().collect::<Vec<_>>(), ["Bütçe", "&", "plan", "son"]);
    }

    #[test]
    fn rtf_keeps_its_words_and_turkish_letters() {
        let s = r"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\colortbl;\red0\green0\blue0;}\f0 B\'fct\'e7e raporu\par ikinci sat\'fdr \u351?ubat}";
        assert_eq!(unrtf(s).split_whitespace().collect::<Vec<_>>(), ["Bütçe", "raporu", "ikinci", "satır", "şubat"]);
    }

    #[test]
    fn old_turkish_text_files_are_read_in_their_code_page() {
        let p = std::env::temp_dir().join(format!("moonfind-1254-{}.txt", std::process::id()));
        std::fs::write(&p, [0x44, 0xFD, 0xFE, 0x20, 0x4B, 0x61, 0x70, 0xFD]).unwrap();
        assert_eq!(text(&p, "txt", 1000).as_deref(), Some("Dış Kapı"));
        std::fs::write(&p, [0xFF, 0xFE, 0x5F, 0x01, 0x61, 0x00]).unwrap();
        assert_eq!(text(&p, "txt", 1000).as_deref(), Some("şa"));
        std::fs::write(&p, [0x61, 0x00, 0x62]).unwrap();
        assert_eq!(text(&p, "txt", 1000), None);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn a_mail_says_who_what_and_about_what() {
        let p = std::env::temp_dir().join(format!("moonfind-mail-{}.eml", std::process::id()));
        std::fs::write(&p, "From: Ayşe <ayse@example.com>\r\nTo: Can <can@example.com>\r\nSubject: =?UTF-8?Q?B=C3=BCt=C3=A7e?=\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nToplant\u{131} yar\u{131}n.\r\n").unwrap();
        let t = text(&p, "eml", 10_000).unwrap();
        let _ = std::fs::remove_file(&p);
        for w in ["Bütçe", "Ayşe", "ayse@example.com", "can@example.com", "Toplantı yarın."] {
            assert!(t.contains(w), "{w} in {t:?}");
        }
    }

    #[test]
    fn a_long_text_is_cut_at_a_letter() {
        let mut s = "şşş".to_string();
        cut(&mut s, 3);
        assert_eq!(s, "ş");
    }
}
