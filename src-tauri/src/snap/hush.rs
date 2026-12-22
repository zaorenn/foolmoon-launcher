//! What on a picture had better not be shared: passwords, keys, card and account numbers, identity
//! numbers, phone numbers and e-mail addresses. Worked out from the words read off it, on this PC.
//! It helps the eye and does not take its place: what recognition misread is not found.

use super::read::Page;
use foolmoon_core::paint::Rect;

/// Words that say a secret follows them, as they are written once marks and case are gone.
const NAMES: [&str; 24] = [
    "password", "passwort", "passcode", "passwd", "pwd", "pass", "parola", "parolaniz", "sifre", "sifreniz", "sifresi", "pin", "cvv", "cvc", "cvv2", "secret", "token", "apikey", "api_key",
    "api-key", "client_secret", "access_token", "private_key", "authorization",
];
/// Words that say a number to keep follows them.
const NUMBERS: [&str; 16] = ["kart", "card", "iban", "hesap", "account", "telefon", "tel", "gsm", "cep", "phone", "mobile", "tc", "tckn", "kimlik", "ssn", "passport"];
/// How the keys of well-known services begin.
const KEYS: [&str; 14] = ["sk-", "sk_live_", "sk_test_", "rk_live_", "ghp_", "gho_", "ghs_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "AKIA", "AIza", "eyJ"];

/// The boxes to cover, a little larger than the words in them.
pub fn find(page: &Page) -> Vec<Rect> {
    let mut hit = vec![false; page.words.len()];
    let mut i = 0;
    while i < page.words.len() {
        let line = page.line_of(i);
        let words: Vec<&str> = line.iter().map(|&w| page.words[w].text.as_str()).collect();
        for k in in_line(&words) {
            hit[line[k]] = true;
        }
        if let Some(k) = named(&words).filter(|&k| k + 1 == words.len()) {
            // the name stands alone: what it names is beside it, in a column or a box of its own
            let at = page.words[line[k]].at;
            let level = |r: &Rect| r.bottom().min(at.bottom()) - r.y.max(at.y) > 0.4 * at.h.min(r.h);
            let mut end = at.right();
            let mut beside: Vec<usize> = (0..page.words.len()).filter(|&w| page.words[w].at.x >= at.right() && level(&page.words[w].at)).collect();
            beside.sort_by(|&a, &b| page.words[a].at.x.total_cmp(&page.words[b].at.x));
            for w in beside {
                let r = page.words[w].at;
                if r.x - end > at.h * 16. {
                    break;
                }
                hit[w] = true;
                end = r.right();
            }
        }
        i = line.last().map_or(i, |l| *l) + 1;
    }
    let picked: Vec<usize> = (0..hit.len()).filter(|&i| hit[i]).collect();
    // words apart on a line keep what is between them
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for i in picked {
        match runs.last_mut() {
            Some(r) if r.last() == Some(&(i - 1)) => r.push(i),
            _ => runs.push(vec![i]),
        }
    }
    runs.iter().flat_map(|r| page.boxes(r)).map(|r| { let p = (r.h * 0.22).max(3.); Rect::new(r.x - p, r.y - p, r.w + p * 2., r.h + p * 2.) }).collect()
}

/// Which words of one line are private. Pure.
fn in_line(words: &[&str]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..words.len()).filter(|&i| mail(words[i]) || key(words[i])).collect();
    if let Some(k) = named(words) {
        out.extend(k + 1..words.len());
        // "password:hunter2" in one word
        if words[k].split_once([':', '=']).is_some_and(|(_, v)| !v.is_empty()) {
            out.push(k);
        }
    }
    // a number with its name before it is covered even when it was not read whole: from the first
    // group that is one to the last
    if let Some(k) = (0..words.len()).find(|&i| NUMBERS.contains(&plain(words[i]).trim_matches(|c: char| !c.is_alphanumeric()))) {
        let end = (k + 1..words.len()).take_while(|&i| i <= k + 2 || digits(words[i]).is_some()).last().unwrap_or(k);
        let of: Vec<usize> = (k + 1..=end).filter(|&i| digits(words[i]).is_some()).collect();
        if of.iter().filter_map(|&i| digits(words[i])).map(|d| d.chars().filter(char::is_ascii_digit).count()).sum::<usize>() >= 9 {
            out.extend(of);
        }
    }
    // numbers are written in groups: the longest run of words that makes one
    let mut from = 0;
    while from < words.len() {
        let to = (from + 1..=words.len().min(from + 9)).rev().find(|&to| number(&words[from..to]));
        match to {
            Some(to) => {
                out.extend(from..to);
                from = to;
            }
            None => from += 1,
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter(|c| *c != '\u{307}').map(|c| match c { 'ş' => 's', 'ı' => 'i', 'ç' => 'c', 'ğ' => 'g', 'ö' => 'o', 'ü' => 'u', c => c }).collect()
}

/// The word after which the rest of a line is a secret: a name with ':' or '=' after it.
fn named(words: &[&str]) -> Option<usize> {
    (0..words.len()).find(|&i| {
        let w = plain(words[i]);
        let (name, own) = match w.split_once([':', '=']) {
            Some((n, _)) => (n, true),
            None => (w.as_str(), false),
        };
        let name = name.trim_matches(|c: char| !c.is_alphanumeric());
        let is = NAMES.contains(&name) || name.rsplit(['_', '-', '.']).next().is_some_and(|n| n != name && NAMES.contains(&n)) || (name == "key" && i > 0 && plain(words[i - 1]) == "api");
        is && (own || words.get(i + 1).is_some_and(|n| n.starts_with([':', '='])))
    })
}

fn mail(w: &str) -> bool {
    let Some((a, b)) = w.split_once('@') else { return false };
    let b = b.trim_end_matches(|c: char| !c.is_alphanumeric());
    a.chars().any(char::is_alphanumeric) && b.rsplit_once('.').is_some_and(|(h, end)| !h.is_empty() && end.len() >= 2 && end.chars().all(char::is_alphabetic))
}

fn key(w: &str) -> bool {
    let w = w.trim_matches(|c: char| "\"'`,;()[]{}<>".contains(c));
    let w = w.rsplit(['=', '"']).find(|p| !p.is_empty()).unwrap_or(w);
    if KEYS.iter().any(|k| w.starts_with(k) && w.len() >= k.len() + 12) {
        return true;
    }
    // long, letters and digits mixed, and neither a path nor an address
    let (l, d) = (w.chars().filter(|c| c.is_ascii_alphabetic()).count(), w.chars().filter(|c| c.is_ascii_digit()).count());
    w.len() >= 28 && l >= 6 && d >= 4 && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_+/=".contains(c)) && w.matches('/').count() < 3
}

/// A group of a number as it was meant: recognition takes some digits for letters that look like
/// them. Nothing when it is a word.
fn digits(w: &str) -> Option<String> {
    let s: String = w.chars().map(|c| match c { 'O' | 'o' | 'Q' => '0', 'I' | 'l' | '|' | 'i' | '!' => '1', 'S' => '5', 'B' => '8', 'Z' => '2', c => c }).collect();
    let s = s.trim_matches(|c: char| ",;:.\"'".contains(c));
    let n = s.chars().filter(char::is_ascii_digit).count();
    (n > 0 && s.chars().all(|c| c.is_ascii_digit() || "+-()".contains(c)) && (w.chars().any(|c| c.is_ascii_digit()) || n >= 2)).then(|| s.to_string())
}

/// Whether these words together are one card, account, identity or phone number.
fn number(words: &[&str]) -> bool {
    let read: Vec<String> = words.iter().map(|w| digits(w).unwrap_or_else(|| w.to_string())).collect();
    // four groups of four are a card, also when a digit of it was misread
    if read.len() == 4 && read.iter().all(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit())) {
        return true;
    }
    let s = read.concat();
    let s = s.trim_matches(|c: char| ",;:.\"'".contains(c));
    // an account: two letters, two digits, and long
    let bare: String = s.chars().filter(|c| c.is_alphanumeric()).collect();
    let b = bare.as_bytes();
    if b.len() >= 15 && b.len() <= 34 && b[..2].iter().all(u8::is_ascii_uppercase) && b[2..4].iter().all(u8::is_ascii_digit) && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-') {
        return b[4..].iter().filter(|c| c.is_ascii_digit()).count() * 10 >= (b.len() - 4) * 6;
    }
    if !s.chars().all(|c| c.is_ascii_digit() || "+-()".contains(c)) || !read.iter().all(|w| w.chars().any(|c| c.is_ascii_digit())) {
        return false;
    }
    let d: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    match d.len() {
        13..=19 if luhn(&d) => true,
        11 if identity(&d) => true,
        // a phone number: with its country, or the way it is dialled here
        10..=15 if s.starts_with('+') || s.starts_with("(+") => true,
        11 if d[0] == 0 && (2..=5).contains(&d[1]) => true,
        _ => false,
    }
}

fn luhn(d: &[u32]) -> bool {
    let sum: u32 = d.iter().rev().enumerate().map(|(i, &n)| if i % 2 == 1 { if n > 4 { n * 2 - 9 } else { n * 2 } } else { n }).sum();
    sum.is_multiple_of(10) && d.iter().any(|&n| n != d[0])
}

/// A Turkish identity number, by its two check digits.
fn identity(d: &[u32]) -> bool {
    let odd: u32 = d[..9].iter().step_by(2).sum();
    let even: u32 = d[1..8].iter().step_by(2).sum();
    d[0] != 0 && (odd * 7 + 90 - even) % 10 == d[9] && d[..10].iter().sum::<u32>() % 10 == d[10]
}

#[cfg(test)]
mod tests {
    use super::super::read::Word;
    use super::*;

    fn hidden(line: &str) -> String {
        let w: Vec<&str> = line.split(' ').collect();
        in_line(&w).iter().map(|&i| w[i]).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_is_private_is_found_and_the_rest_is_left() {
        for (line, want) in [
            ("Şifre: hunter2 abc", "hunter2 abc"),
            ("ŞİFRENİZ : 4821", ": 4821"),
            ("DB_PASSWORD=gizli", "DB_PASSWORD=gizli"),
            ("API key: 12ab", "12ab"),
            ("Kart 4111 1111 1111 1111 son", "4111 1111 1111 1111"),
            ("4111 llll 1111 1112 son", "4111 llll 1111 1112"),
            ("Tel 0532 OOO 00 oo", "0532 OOO 00 oo"),
            ("Telefon rehberi 12 kişi", ""),
            ("Kart limiti 12.500,00 TL", ""),
            ("no 4111111111111112", ""),
            ("IBAN TR33 0006 1005 1978 6457 8413 26", "TR33 0006 1005 1978 6457 8413 26"),
            ("TC 10000000146", "10000000146"),
            ("no 10000000147", ""),
            ("Ara: 0532 000 00 00", "0532 000 00 00"),
            ("+90 532 000 00 00", "+90 532 000 00 00"),
            ("yaz ali@example.com, sonra", "ali@example.com,"),
            ("export T=ghp_1a2b3c4d5e6f7g8h9i0j", "T=ghp_1a2b3c4d5e6f7g8h9i0j"),
            ("The password must be long", ""),
            ("22 12 2026 09:41 toplam 1250,00", ""),
            ("C:\\Users\\me\\report_2026_final_version_two.pdf", ""),
            ("@handle wrote v0.9.0", ""),
        ] {
            assert_eq!(hidden(line), want, "{line}");
        }
    }

    #[test]
    fn a_name_on_its_own_hides_what_stands_beside_it() {
        let word = |x: f32, y: f32, w: f32, t: &str| Word { text: t.into(), at: Rect::new(x, y, w, 16.) };
        let page = Page::new(vec![vec![word(10., 10., 60., "Parola:")], vec![word(200., 11., 80., "hunter2")], vec![word(10., 60., 60., "Ad:")], vec![word(200., 61., 40., "Ayşe")]]);
        let r = find(&page);
        assert_eq!(r.len(), 1);
        assert!(r[0].x < 200. && r[0].right() > 280. && r[0].y < 11. && r[0].bottom() < 60.);
    }

    /// What is read off a real picture and what of it is covered: HUSH_PICTURE=<file> cargo test … -- --ignored --nocapture
    #[test]
    #[ignore]
    fn on_a_picture() {
        let _com = crate::com::Com::mta();
        let pic = super::super::shots::load(std::path::Path::new(&std::env::var("HUSH_PICTURE").unwrap())).unwrap();
        let page = super::super::read::read(&pic, || true, |_| ()).unwrap();
        let mut i = 0;
        while i < page.words.len() {
            let line = page.line_of(i);
            let w: Vec<&str> = line.iter().map(|&w| page.words[w].text.as_str()).collect();
            println!("{w:?} -> {:?}", in_line(&w));
            i = line[line.len() - 1] + 1;
        }
        println!("{} covered", find(&page).len());
    }
}
