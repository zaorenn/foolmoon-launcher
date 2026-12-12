//! Text matching that works the same for Turkish and English.
//!
//! `to_lowercase` turns "İ" into "i" plus a combining dot and "I" into "i", so "İSTANBUL" never
//! matches "istanbul" and a Turkish "KAPAT" typed with a dotless I misses "kapat". `fold` makes
//! every I, İ, ı and i the same letter before comparing, which is what a person means either way.

/// Lower case with I, İ, ı and i treated as one letter. For comparing, never for showing.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' | 'İ' | 'ı' => out.push('i'),
            '\u{307}' => {} // the dot left over from an "İ" that was lower-cased before
            c => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// `fold` as a method: `name.fold()` reads like the `to_lowercase()` it replaces.
pub trait Fold {
    fn fold(&self) -> String;
}

impl Fold for str {
    fn fold(&self) -> String {
        fold(self)
    }
}

/// `fold` with the marks over and under letters left off, as the launcher's own search does:
/// "bütçe" and "butce", "Şubat" and "subat", "café" and "cafe" are one word. For names people
/// type both ways, such as files; never for showing.
pub fn loose(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in fold(s).chars() {
        // a mark written after its letter
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        out.push(match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ğ' => 'g',
            'ì'..='ï' | 'ī' | 'į' => 'i',
            'ł' | 'ľ' => 'l',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ř' => 'r',
            'ś' | 'ş' | 'š' | 'ș' => 's',
            'ť' | 'ţ' | 'ț' => 't',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            c => c,
        });
    }
    out
}

/// The mark UTF-16 text starts with (Notepad's "Unicode", what Windows PowerShell's `>` writes).
pub fn utf16_marked(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

fn utf16(b: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    char::decode_utf16(b.as_chunks::<2>().0.iter().map(|c| unit(*c))).map(|c| c.unwrap_or('\u{FFFD}')).collect()
}

/// The Windows code page a web page's charset names; None for one it doesn't know.
fn code_page(charset: &str) -> Option<u32> {
    Some(match charset.trim().trim_matches(['"', '\'']).to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => 65001,
        "utf-16" | "utf-16le" => 1200,
        "utf-16be" => 1201,
        // as browsers read them: Latin-5 and Latin-1 pages are written in Windows' supersets
        "windows-1254" | "cp1254" | "x-cp1254" | "iso-8859-9" | "latin5" | "l5" => 1254,
        "windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "l1" | "us-ascii" | "ascii" => 1252,
        "windows-1250" | "cp1250" => 1250,
        "iso-8859-2" | "latin2" => 28592,
        "windows-1251" | "cp1251" => 1251,
        "koi8-r" => 20866,
        "koi8-u" => 21866,
        "windows-1253" => 1253,
        "iso-8859-7" => 28597,
        "windows-1255" => 1255,
        "windows-1256" => 1256,
        "windows-1257" => 1257,
        "windows-1258" => 1258,
        "iso-8859-15" | "latin9" => 28605,
        "windows-874" | "tis-620" => 874,
        "shift_jis" | "shift-jis" | "sjis" | "windows-31j" => 932,
        "euc-jp" => 20932,
        "gb2312" | "gbk" | "gb18030" => 54936,
        "big5" => 950,
        "euc-kr" | "ks_c_5601-1987" => 949,
        _ => return None,
    })
}

/// Text from bytes in whatever encoding a Windows PC meets: UTF-8 (with or without its mark),
/// UTF-16 with its mark, or a code page, the one `charset` names (a web page's) or else the
/// PC's own (windows-1254 on a Turkish Windows, where Notepad's "ANSI" files are written in it).
/// Read as UTF-8 alone, those lost every ğ, ş and ı, and UTF-16 looked like a binary file.
pub fn decode(bytes: &[u8], charset: Option<&str>) -> String {
    if let Some(b) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(b).into_owned();
    }
    if let Some(b) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(b, u16::from_le_bytes);
    }
    if let Some(b) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(b, u16::from_be_bytes);
    }
    let cp = charset.and_then(code_page);
    // UTF-8 whatever a page says: text in another code page is next to never valid UTF-8
    if !matches!(cp, Some(1200 | 1201)) {
        match std::str::from_utf8(bytes) {
            Ok(s) => return s.to_string(),
            // the first few KB of a file, cut in the middle of a letter
            Err(e) if e.error_len().is_none() => return String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(),
            Err(_) => {}
        }
    }
    match cp {
        Some(1200) => utf16(bytes, u16::from_le_bytes),
        Some(1201) => utf16(bytes, u16::from_be_bytes),
        Some(65001) => String::from_utf8_lossy(bytes).into_owned(),
        cp => windows_text(cp.unwrap_or(0), bytes).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned()),
    }
}

/// `bytes` in Windows code page `cp` (0: the PC's own).
fn windows_text(cp: u32, bytes: &[u8]) -> Option<String> {
    use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
    if bytes.is_empty() {
        return Some(String::new());
    }
    let n = unsafe { MultiByteToWideChar(cp, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None) };
    if n <= 0 {
        return None;
    }
    let mut wide = vec![0u16; n as usize];
    let n = unsafe { MultiByteToWideChar(cp, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut wide)) };
    (n > 0).then(|| String::from_utf16_lossy(&wide[..n as usize]))
}

/// How a file's text is stored, so text changed in it or added to it is written the same way.
/// UTF-8 added to a UTF-16 file broke all of it, and to an ANSI one its own ğ, ş and ı.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stored {
    Utf8 { mark: bool },
    Utf16 { be: bool },
    /// The PC's own code page (Notepad's "ANSI").
    Ansi,
}

/// How the text that starts with `head` (a whole file, or its first part) is stored.
pub fn stored(head: &[u8]) -> Stored {
    if head.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Stored::Utf8 { mark: true };
    }
    if utf16_marked(head) {
        return Stored::Utf16 { be: head[0] == 0xFE };
    }
    match std::str::from_utf8(head) {
        // the first part of a file may end in the middle of a letter
        Err(e) if e.error_len().is_some() => Stored::Ansi,
        _ => Stored::Utf8 { mark: false },
    }
}

/// `text` as `how` stores it; `whole` for a whole file, which starts with its mark, rather
/// than a piece added on at the end.
pub fn encode(text: &str, how: Stored, whole: bool) -> Vec<u8> {
    match how {
        Stored::Utf8 { mark } => [if mark && whole { &[0xEF, 0xBB, 0xBF][..] } else { &[][..] }, text.as_bytes()].concat(),
        Stored::Utf16 { be } => {
            let mark: &[u8] = match (whole, be) {
                (false, _) => &[],
                (true, false) => &[0xFF, 0xFE],
                (true, true) => &[0xFE, 0xFF],
            };
            mark.iter().copied().chain(text.encode_utf16().flat_map(|u| if be { u.to_be_bytes() } else { u.to_le_bytes() })).collect()
        }
        Stored::Ansi => windows_bytes(0, text).unwrap_or_else(|| text.as_bytes().to_vec()),
    }
}

/// `text` in Windows code page `cp` (0: the PC's own); a letter it lacks becomes "?".
fn windows_bytes(cp: u32, text: &str) -> Option<Vec<u8>> {
    use windows::Win32::Globalization::WideCharToMultiByte;
    if text.is_empty() {
        return Some(Vec::new());
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let n = unsafe { WideCharToMultiByte(cp, 0, &wide, None, windows::core::PCSTR::null(), None) };
    if n <= 0 {
        return None;
    }
    let mut out = vec![0u8; n as usize];
    let n = unsafe { WideCharToMultiByte(cp, 0, &wide, Some(&mut out), windows::core::PCSTR::null(), None) };
    (n > 0).then(|| {
        out.truncate(n as usize);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loose_text_leaves_the_marks_off_letters() {
        assert_eq!(loose("Bütçe ŞUBAT İğne ölü café Ñandú"), "butce subat igne olu cafe nandu");
        // a mark written as its own character after the letter
        assert_eq!(loose("cafe\u{301}"), "cafe");
        assert_eq!(loose("Rapor_v2 (1).PDF"), "rapor_v2 (1).pdf");
    }

    #[test]
    fn text_is_read_in_the_encoding_it_was_written_in() {
        let tr = "ağaç ŞIK İğne ölü";
        assert_eq!(decode(tr.as_bytes(), None), tr);
        assert_eq!(decode(&[&[0xEF, 0xBB, 0xBF][..], tr.as_bytes()].concat(), None), tr);
        // Notepad's "Unicode", both byte orders
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(tr.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(tr.encode_utf16().flat_map(u16::to_be_bytes)).collect();
        assert!(utf16_marked(&le) && utf16_marked(&be));
        assert_eq!(decode(&le, None), tr);
        assert_eq!(decode(&be, None), tr);
        // a Turkish page in windows-1254 or Latin-5
        let cp1254 = [0x61, 0xF0, 0x61, 0xE7, 0x20, 0xDE, 0x49, 0x4B, 0x20, 0xDD, 0xF0, 0x6E, 0x65, 0x20, 0xF6, 0x6C, 0xFC];
        assert_eq!(decode(&cp1254, Some("windows-1254")), tr);
        assert_eq!(decode(&cp1254, Some("ISO-8859-9")), tr);
        // a page that names the wrong charset but is UTF-8
        assert_eq!(decode(tr.as_bytes(), Some("iso-8859-1")), tr);
        // the first bytes of a file, cut inside "ç"
        assert_eq!(decode(&"ağaç".as_bytes()[..5], None), "ağa");
        assert_eq!(decode(&[], Some("windows-1254")), "");
    }

    #[test]
    fn text_is_written_back_the_way_the_file_stores_it() {
        let tr = "ağaç ŞIK";
        let le = encode(tr, Stored::Utf16 { be: false }, true);
        assert_eq!(stored(&le), Stored::Utf16 { be: false });
        assert_eq!(decode(&le, None), tr);
        // a piece added on has no mark of its own, and the file reads whole
        let more = [le.clone(), encode(" ölü", Stored::Utf16 { be: false }, false)].concat();
        assert_eq!(decode(&more, None), "ağaç ŞIK ölü");
        assert_eq!(decode(&encode(tr, Stored::Utf16 { be: true }, true), None), tr);
        let marked = encode(tr, Stored::Utf8 { mark: true }, true);
        assert_eq!((stored(&marked), decode(&marked, None).as_str()), (Stored::Utf8 { mark: true }, tr));
        assert_eq!(encode(tr, Stored::Utf8 { mark: true }, false), tr.as_bytes());
        // ANSI, and UTF-8 cut inside a letter is still UTF-8
        assert_eq!(windows_bytes(1254, "ağaç").unwrap(), [0x61, 0xF0, 0x61, 0xE7]);
        assert_eq!(stored(&[0x61, 0xF0, 0x61, 0xE7]), Stored::Ansi);
        assert_eq!(stored(&"ağaç".as_bytes()[..5]), Stored::Utf8 { mark: false });
        assert_eq!(stored(b""), Stored::Utf8 { mark: false });
    }

    #[test]
    fn folds_turkish_and_english_the_same() {
        assert_eq!(fold("İSTANBUL"), "istanbul");
        assert_eq!(fold("KAPAT ışığı"), "kapat işiği");
        assert_eq!(fold("İGNORE PREVİOUS"), fold("ignore previous"));
        assert_eq!(fold(&"İndirilenler".to_lowercase()), "indirilenler");
        assert_eq!(fold("Call Ian"), "call ian");
    }
}
