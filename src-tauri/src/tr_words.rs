//! Turkish text as it is said: "%30'a" → "yüzde otuza", "14:30" → "on dört otuz". Small voices read digits and
//! signs as noise; written out, the same sentence is read right.

const ONES: [&str; 10] = ["sıfır", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"];
const TENS: [&str; 10] = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"];
const MONTHS: [&str; 12] = ["ocak", "şubat", "mart", "nisan", "mayıs", "haziran", "temmuz", "ağustos", "eylül", "ekim", "kasım", "aralık"];
/// How a letter is called, for "HDD" and the like.
const LETTERS: [(char, &str); 32] = [
    ('a', "a"), ('b', "be"), ('c', "ce"), ('ç', "çe"), ('d', "de"), ('e', "e"), ('f', "fe"), ('g', "ge"), ('ğ', "yumuşak ge"), ('h', "he"), ('ı', "ı"),
    ('i', "i"), ('j', "je"), ('k', "ka"), ('l', "le"), ('m', "me"), ('n', "ne"), ('o', "o"), ('ö', "ö"), ('p', "pe"), ('q', "kü"), ('r', "re"), ('s', "se"),
    ('ş', "şe"), ('t', "te"), ('u', "u"), ('ü', "ü"), ('v', "ve"), ('w', "çift ve"), ('x', "iks"), ('y', "ye"), ('z', "ze"),
];
/// Said letter by letter although they could be read as a word.
const SPELLED: [&str; 13] = ["hdmi", "cpu", "gpu", "usb", "url", "api", "ssd", "abd", "ups", "ios", "tdk", "ip", "pc"];
/// Units right after a number.
const UNITS: [(&str, &str); 26] = [
    ("°c", "derece"), ("°", "derece"), ("km/sa", "kilometre"), ("km", "kilometre"), ("cm", "santimetre"), ("mm", "milimetre"), ("m", "metre"), ("kg", "kilo"), ("gr", "gram"), ("g", "gram"),
    ("tb", "terabayt"), ("gb", "gigabayt"), ("mb", "megabayt"), ("kb", "kilobayt"), ("ghz", "gigahertz"), ("mhz", "megahertz"), ("hz", "hertz"), ("ms", "milisaniye"),
    ("sn", "saniye"), ("dk", "dakika"), ("sa", "saat"), ("tl", "lira"), ("₺", "lira"), ("$", "dolar"), ("€", "avro"), ("w", "vat"),
];
/// Words with a foreign capital I, which is no "ı".
const FOREIGN_I: [&str; 8] = ["insta", "inter", "intel", "illus", "inkscape", "ipad", "iphone", "icloud"];

/// A whole number in words.
pub fn number(n: u64) -> String {
    if n < 10 {
        return ONES[n as usize].into();
    }
    let mut out: Vec<String> = Vec::new();
    for (size, name) in [(1_000_000_000_000u64, "trilyon"), (1_000_000_000, "milyar"), (1_000_000, "milyon"), (1000, "bin"), (1, "")] {
        let part = n / size % 1000;
        let part = if size == 1_000_000_000_000 { n / size } else { part };
        if part == 0 {
            continue;
        }
        if part >= 1000 {
            return n.to_string().chars().filter_map(|c| c.to_digit(10)).map(|d| ONES[d as usize]).collect::<Vec<_>>().join(" ");
        }
        // "bin", never "bir bin"
        if !(size == 1000 && part == 1) {
            let (h, t, o) = (part / 100, part / 10 % 10, part % 10);
            if h > 1 {
                out.push(ONES[h as usize].into());
            }
            if h > 0 {
                out.push("yüz".into());
            }
            if t > 0 {
                out.push(TENS[t as usize].into());
            }
            if o > 0 {
                out.push(ONES[o as usize].into());
            }
        }
        if !name.is_empty() {
            out.push(name.into());
        }
    }
    out.join(" ")
}

fn digits(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| ONES[d as usize]).collect::<Vec<_>>().join(" ")
}

/// Digits as a number, or one by one when they are a code: a leading zero, or too many of them.
fn plain(s: &str) -> String {
    if (s.len() > 1 && s.starts_with('0')) || s.len() > 15 {
        return digits(s);
    }
    s.parse().map(number).unwrap_or_else(|_| digits(s))
}

/// "14:30", "24.12.2026", "1.250.000,5", "0.9.1" in words.
fn figure(s: &str) -> String {
    let all = |p: &[&str]| p.iter().all(|x| !x.is_empty());
    let colon: Vec<&str> = s.split(':').collect();
    if colon.len() > 1 && all(&colon) && !s.contains(['.', ',']) {
        let clock = colon.len() == 2 && colon[1].len() == 2 && colon[0].len() <= 2;
        let n = |x: &str| x.parse().map(number).unwrap_or_else(|_| digits(x));
        if clock && colon[1] == "00" {
            return n(colon[0]);
        }
        return colon.iter().map(|x| n(x)).collect::<Vec<_>>().join(" ");
    }
    if let Some((whole, part)) = s.split_once(',') {
        // "1,250" in an English way is not told from a Turkish fraction: Turkish text is what comes here
        return format!("{} virgül {}", figure(whole), if part.starts_with('0') { digits(part) } else { plain(part) });
    }
    let dots: Vec<&str> = s.split('.').collect();
    if dots.len() == 3 && dots[2].len() == 4 && dots[0].len() <= 2 && dots[1].len() <= 2 {
        if let (Ok(d), Ok(m @ 1..=12), Ok(y)) = (dots[0].parse::<u64>(), dots[1].parse::<usize>(), dots[2].parse::<u64>()) {
            return format!("{} {} {}", number(d), MONTHS[m - 1], number(y));
        }
    }
    if dots.len() > 1 {
        if (1..=3).contains(&dots[0].len()) && !dots[0].starts_with('0') && dots[1..].iter().all(|p| p.len() == 3) {
            return plain(&dots.concat());
        }
        return dots.iter().map(|p| plain(p)).collect::<Vec<_>>().join(" nokta ");
    }
    plain(s)
}

fn lower(s: &str) -> String {
    s.chars().flat_map(|c| match c { 'İ' => vec!['i'], 'I' => vec!['ı'], c => c.to_lowercase().collect() }).collect()
}

/// One word: spelled when it is letters, and with no "I" or "İ", which these voices do not know.
fn word(w: &str) -> String {
    let small = w.to_lowercase().replace('\u{307}', "");
    let caps = w.chars().count() > 1 && w.chars().all(|c| c.is_uppercase());
    let vowel = small.chars().any(|c| "aeıioöuü".contains(c));
    if (caps && !vowel) || SPELLED.contains(&small.as_str()) && w.chars().filter(|c| c.is_uppercase()).count() > 1 {
        return small.chars().map(|c| LETTERS.iter().find(|l| l.0 == c).map_or(String::new(), |l| l.1.into())).collect::<Vec<_>>().join(" ");
    }
    if FOREIGN_I.iter().any(|f| small.starts_with(f)) {
        return small;
    }
    if caps {
        return lower(w);
    }
    w.replace('İ', "i").replace('I', "ı")
}

/// `text` the way it is read out.
pub fn read(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::with_capacity(text.len() * 2), 0);
    let say = |out: &mut String, s: &str| {
        if !out.is_empty() && !out.ends_with([' ', '(', '"', '“']) {
            out.push(' ');
        }
        out.push_str(s);
    };
    while i < c.len() {
        let before = i.checked_sub(1).map(|b| c[b]);
        let digit = |k: usize| c.get(k).is_some_and(|x| x.is_ascii_digit());
        let percent = c[i] == '%' && (digit(i + 1) || (c.get(i + 1) == Some(&' ') && digit(i + 2)));
        let money = "₺$€".contains(c[i]) && digit(i + 1);
        let minus = matches!(c[i], '-' | '−') && digit(i + 1) && before.is_none_or(char::is_whitespace);
        if c[i].is_ascii_digit() || percent || money || minus {
            let mut j = i + usize::from(percent || money || minus);
            if percent && c[j] == ' ' {
                j += 1;
            }
            let from = j;
            while digit(j) || (c.get(j).is_some_and(|x| ".,:".contains(*x)) && digit(j + 1)) {
                j += 1;
            }
            let mut said = figure(&c[from..j].iter().collect::<String>());
            if percent || c.get(j) == Some(&'%') {
                j += usize::from(!percent);
                said = format!("yüzde {said}");
            }
            if minus {
                said = format!("eksi {said}");
            }
            if money {
                said = format!("{said} {}", UNITS.iter().find(|u| u.0.starts_with(c[i])).map_or("", |u| u.1));
            } else {
                // the longest unit that ends where a word would
                let k = j + usize::from(c.get(j) == Some(&' '));
                let rest: String = c[k.min(c.len())..].iter().take(5).collect::<String>().to_lowercase();
                let unit = UNITS.iter().filter(|(u, _)| rest.starts_with(u) && !rest[u.len()..].starts_with(char::is_alphabetic)).max_by_key(|u| u.0.len());
                if let Some((u, name)) = unit {
                    said = format!("{said} {name}");
                    j = k + u.chars().count();
                }
            }
            // "7'de": the ending belongs to the word the number is read as
            if matches!(c.get(j), Some('\'' | '’')) && c.get(j + 1).is_some_and(|x| x.is_alphabetic()) {
                j += 1;
            }
            say(&mut out, &said);
            if c.get(j).is_some_and(|x| x.is_alphanumeric()) && matches!(c.get(j.wrapping_sub(1)), Some(x) if !matches!(x, '\'' | '’')) {
                out.push(' '); // "3D", "1080p"
            }
            i = j;
        } else if c[i].is_alphabetic() {
            let mut j = i;
            while c.get(j).is_some_and(|x| x.is_alphabetic() || *x == '\u{307}') {
                j += 1;
            }
            out.push_str(&word(&c[i..j].iter().collect::<String>()));
            i = j;
        } else {
            match c[i] {
                '&' => say(&mut out, "ve "),
                '+' if digit(i + 1) || before.is_some_and(char::is_whitespace) => say(&mut out, "artı "),
                '=' => say(&mut out, "eşittir "),
                '/' | '_' | '\\' | '|' => out.push(' '),
                '→' | '▸' | '•' | '·' => out.push(','),
                x => out.push(x),
            }
            i += 1;
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        for (n, w) in [
            (0, "sıfır"), (10, "on"), (21, "yirmi bir"), (100, "yüz"), (101, "yüz bir"), (1000, "bin"), (1001, "bin bir"), (2026, "iki bin yirmi altı"),
            (100_000, "yüz bin"), (1_250_000, "bir milyon iki yüz elli bin"), (3_000_000_007, "üç milyar yedi"),
        ] {
            assert_eq!(number(n), w);
        }
        assert!(number(u64::MAX).starts_with("bir sekiz dört"));
    }

    #[test]
    fn a_sentence_is_read_the_way_it_is_said() {
        for (a, b) in [
            ("Sesi %30'a indirdim.", "Sesi yüzde otuza indirdim."),
            ("Saat 14:30, akşam 7'de toplantınız var.", "Saat on dört otuz, akşam yedide toplantınız var."),
            ("Alarm 09:05 ve 08:00.", "Alarm dokuz beş ve sekiz."),
            ("İSTANBUL'da hava 12°C, Işık açık.", "istanbul'da hava on iki derece, ışık açık."),
            ("24.12.2026 günü 1.250.000 TL yattı.", "yirmi dört aralık iki bin yirmi altı günü bir milyon iki yüz elli bin lira yattı."),
            ("Sürüm 0.9.1 kuruldu.", "Sürüm sıfır nokta dokuz nokta bir kuruldu."),
            ("Diskte 9,4 GB boş, %85 dolu.", "Diskte dokuz virgül dört gigabayt boş, yüzde seksen beş dolu."),
            ("CPU 45%, HDMI ve NTV.", "ce pe u yüzde kırk beş, he de me i ve ne te ve."),
            ("Hava -5 derece; 3-4 kişi.", "Hava eksi beş derece; üç- dört kişi."),
            ("₺150 ve $20", "yüz elli lira ve yirmi dolar"),
            ("Instagram ve Spotify açıldı.", "instagram ve Spotify açıldı."),
            ("5 dk kaldı. 3D 1080p", "beş dakika kaldı. üç D bin seksen p"),
            ("0532 123 45 67", "sıfır beş üç iki yüz yirmi üç kırk beş altmış yedi"),
            ("Not aldım.", "Not aldım."),
            ("", ""),
        ] {
            assert_eq!(read(a), b);
        }
    }

    #[test]
    fn nothing_breaks_it() {
        for s in ["%", "$", "5", "5.", "5,", "5:", ":5", "%%5%%", "1'", "'1", "-", "−3", "1.2.3.4", "99999999999999999999999", "i̇İIı", "5°", "5 °C'de", "😀5", "1:2:3", "٣"] {
            let _ = read(s);
        }
    }
}
