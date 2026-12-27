//! Websites MoonAgent makes, and changes while the user watches.
//!
//! A model gives only the words, as Markdown; which kind of section they make and how all of it looks is known here (../../site).
//! What comes out is one file that opens anywhere, with nothing fetched from anywhere. A preview on this PC shows the page while
//! it is still being written: the model's words arrive there as they come, with a pointer where the work is going on.

use super::*;
use sha2::Digest as _;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Condvar;

const BASE: &str = include_str!("../../site/base.css");
const MOVES: &str = include_str!("../../site/site.js");
const LIVE: &str = include_str!("../../site/live.js");
const BRICO: &[u8] = include_bytes!("../../site/fonts/BricolageGrotesque-Regular.otf");
const BRICO_BOLD: &[u8] = include_bytes!("../../site/fonts/BricolageGrotesque96pt-SemiBold.otf");

/// A design: its name, its style, the colour it has of itself, the canvas letters stand on, and the words of a text it suits.
struct Look {
    name: &'static str,
    css: &'static str,
    color: &'static str,
    paper: &'static str,
    for_words: &'static [&'static str],
    said: &'static [&'static str],
}
const LOOKS: &[Look] = &[
    Look { name: "noir", css: include_str!("../../site/noir.css"), color: "#ff5a36", paper: "#141110", for_words: &["uygulama", "app", "yazilim", "software", "oyun", "game", "startup", "teknoloji", "studio", "ajans", "agency", "produkt"], said: &["gece", "siyah", "koyu", "dark", "night", "black"] },
    Look { name: "paper", css: include_str!("../../site/paper.css"), color: "#a92a1c", paper: "#f1ede2", for_words: &["dergi", "magazine", "blog", "yazar", "author", "kitap", "book", "avukat", "hukuk", "lawyer", "tarih", "history", "muze", "museum", "gazete"], said: &["gazete", "kagit", "newspaper", "klasik", "classic", "editorial"] },
    Look { name: "poster", css: include_str!("../../site/poster.css"), color: "#e8402c", paper: "#f4efe4", for_words: &["festival", "konser", "concert", "etkinlik", "event", "muzik", "music", "tiyatro", "spor", "gym", "fitness", "kulup", "club", "okul", "school", "atolye", "workshop"], said: &["afis", "renkli", "colorful", "bold", "canli", "cesur"] },
    Look { name: "atelier", css: include_str!("../../site/atelier.css"), color: "#c25a36", paper: "#f3e9da", for_words: &["kafe", "cafe", "kahve", "coffee", "restoran", "restaurant", "lokanta", "firin", "bakery", "pastane", "cicek", "flower", "guzellik", "beauty", "kuafor", "berber", "salon", "butik", "seramik", "taki", "dugun", "wedding", "yemek", "meze", "ekmek"], said: &["sicak", "warm", "atolye", "el yapimi", "handmade", "dogal"] },
    Look { name: "plan", css: include_str!("../../site/plan.css"), color: "#3d8bff", paper: "#142235", for_words: &["mimar", "architect", "muhendis", "engineer", "insaat", "construction", "tesisat", "elektrik", "usta", "tamir", "repair", "makine", "atolyesi", "harita", "yapi", "3d", "kod", "developer", "gelistirici"], said: &["cizim", "teknik", "technical", "blueprint", "muhendislik"] },
    Look { name: "scene", css: include_str!("../../site/scene.css"), color: "#e8674a", paper: "#26405c", for_words: &["otel", "hotel", "pansiyon", "kamp", "camp", "tatil", "holiday", "tur", "travel", "gezi", "doga", "nature", "dag", "deniz", "koy", "bungalov", "yoga", "fotograf", "photographer", "tekne"], said: &["manzara", "landscape", "doga", "ferah", "gokyuzu", "sky"] },
];
pub(super) const DESIGNS: &[&str] = &["noir", "paper", "poster", "atelier", "plan", "scene"];

/// Colours by the names people give them.
const COLORS: &[(&str, &str)] = &[
    ("kirmizi", "#d8322c"), ("red", "#d8322c"), ("bordo", "#8c1f33"), ("burgundy", "#8c1f33"), ("turuncu", "#f0702a"), ("orange", "#f0702a"), ("sari", "#f2bd1d"), ("yellow", "#f2bd1d"), ("altin", "#c9992e"), ("gold", "#c9992e"),
    ("yesil", "#2f8a55"), ("green", "#2f8a55"), ("zeytin", "#77803a"), ("olive", "#77803a"), ("turkuaz", "#169e9a"), ("turquoise", "#169e9a"), ("teal", "#169e9a"), ("lacivert", "#24386f"), ("navy", "#24386f"), ("mavi", "#2b6be4"), ("blue", "#2b6be4"),
    ("mor", "#7b46c4"), ("purple", "#7b46c4"), ("violet", "#7b46c4"), ("lila", "#ab8ae0"), ("lilac", "#ab8ae0"), ("pembe", "#e4588f"), ("pink", "#e4588f"), ("kahverengi", "#7d5236"), ("kahve", "#7d5236"), ("brown", "#7d5236"), ("bej", "#c8ab80"), ("beige", "#c8ab80"),
    ("gri", "#7b828a"), ("gray", "#7b828a"), ("grey", "#7b828a"), ("siyah", "#26262a"), ("black", "#26262a"), ("beyaz", "#e9e6df"), ("white", "#e9e6df"),
];

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Site {
    name: String,
    design: String,
    color: String,
    /// The whole page in Markdown, as the model or the user wrote it.
    text: String,
}

struct Kept {
    site: Site,
    dir: PathBuf,
    task: u64,
    /// The page as it was left. Different now: somebody else worked on it.
    print: [u8; 32],
}
static LAST: Mutex<Option<Kept>> = Mutex::new(None);

/// There is a site being worked on: "başlığı büyüt" names none.
pub(super) fn at_hand() -> bool {
    !cfg!(test) && LAST.guard().as_ref().is_some_and(|k| k.dir.join("index.html").is_file())
}

// ---- colours ----

type Rgb = [f64; 3];
fn rgb(hex: &str) -> Option<Rgb> {
    let h = hex.trim().trim_start_matches('#');
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map(f64::from).unwrap_or(0.);
    Some([p(0), p(2), p(4)])
}
fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
}
fn light(c: Rgb) -> f64 {
    let f = |v: f64| if v / 255. <= 0.040_45 { v / 255. / 12.92 } else { ((v / 255. + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}
fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
fn mixed(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
/// `c` made lighter or darker until letters of it can be read on `on`.
fn ink_of(c: Rgb, on: Rgb) -> Rgb {
    let to = if light(on) < 0.2 { [255.; 3] } else { [0.; 3] };
    (0..=20).map(|i| mixed(c, to, f64::from(i) / 20.)).find(|x| contrast(*x, on) >= 4.6).unwrap_or(to)
}
/// A colour out of "#c33", "kırmızı", "koyu yeşil".
fn color_of(said: &str) -> Option<String> {
    let s = said.trim();
    if let Some(c) = rgb(s.split_whitespace().next().unwrap_or("")) {
        return Some(hex(c));
    }
    let l = crate::text::loose(s);
    let words: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let c = words.iter().rev().find_map(|w| COLORS.iter().find(|(n, _)| w == n)).or_else(|| words.iter().rev().find_map(|w| COLORS.iter().find(|(n, _)| n.len() > 3 && w.starts_with(n))))?;
    let c = rgb(c.1)?;
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    Some(hex(if has(&["koyu", "dark", "deep"]) { mixed(c, [0.; 3], 0.35) } else if has(&["acik", "light", "pastel", "soft"]) { mixed(c, [255.; 3], 0.4) } else { c }))
}

// ---- what the words say ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Text,
    Cards,
    Menu,
    Steps,
    Numbers,
    Quote,
    Gallery,
    Faq,
    Contact,
}
impl Kind {
    fn class(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Cards => "cards",
            Kind::Menu => "menu",
            Kind::Steps => "steps",
            Kind::Numbers => "numbers",
            Kind::Quote => "quote",
            Kind::Gallery => "gallery",
            Kind::Faq => "faq",
            Kind::Contact => "contact",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Item {
    title: String,
    text: String,
    price: String,
}
#[derive(Clone, Debug, Default)]
struct Part {
    title: String,
    paras: Vec<String>,
    items: Vec<Item>,
    /// The list was numbered.
    counted: bool,
    /// Items that were headings of their own ("### Soru?").
    headed: bool,
    quote: String,
    by: String,
    pics: Vec<(String, String)>,
}

/// Small pictures in the words are what a page made by a machine is known by.
fn no_emoji(s: &str) -> String {
    let out: String = s.chars().filter(|c| !matches!(*c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x2604 | 0x2606..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D | 0x20E3)).collect();
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn bare(s: &str) -> String {
    no_emoji(&s.replace("**", "").replace("__", "").replace('`', "")).trim_matches(|c: char| c == '*' || c == '_' || c.is_whitespace()).to_string()
}

/// "85 TL", "$12", "₺1.250", "free".
fn is_price(s: &str) -> bool {
    let l = crate::text::loose(s);
    let l = l.trim();
    if ["ucretsiz", "free", "bedava"].contains(&l) {
        return true;
    }
    let sign = s.contains(['₺', '$', '€', '£']) || l.split(|c: char| !c.is_alphabetic()).any(|w| ["tl", "lira", "try", "usd", "eur", "gbp", "euro", "dolar"].contains(&w));
    sign && s.chars().any(|c| c.is_ascii_digit()) && s.chars().count() <= 26 && s.split_whitespace().count() <= 5
}
/// A price at the end of `s`, and what stands before it.
fn price_off(s: &str) -> (String, String) {
    let words: Vec<&str> = s.split_whitespace().collect();
    for n in [2usize, 1] {
        if words.len() > n {
            let tail = words[words.len() - n..].join(" ");
            let tail = tail.trim_matches(|c| "()[]*—–-:,.|".contains(c)).trim();
            if is_price(tail) && tail.starts_with(|c: char| c.is_ascii_digit() || "₺$€£".contains(c) || c.is_alphabetic() && n == 1) {
                return (words[..words.len() - n].join(" ").trim_end_matches(|c: char| "—–-:,|(* ".contains(c)).to_string(), tail.to_string());
            }
        }
    }
    (s.to_string(), String::new())
}
fn item_of(line: &str) -> Item {
    let line = line.trim();
    if line.contains('|') {
        let mut c: Vec<String> = line.trim_matches('|').split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        let price = c.iter().rposition(|x| is_price(&bare(x))).filter(|i| *i > 0).map(|i| bare(&c.remove(i))).unwrap_or_default();
        let title = if c.is_empty() { String::new() } else { bare(&c.remove(0)) };
        // "Ad: açıklama | 40 TL"
        if c.is_empty() && title.contains(':') {
            let i = item_of(&title);
            return Item { price, ..i };
        }
        return Item { title, text: no_emoji(&c.join(". ")), price };
    }
    let (rest, price) = price_off(line);
    let strong = rest.strip_prefix("**").and_then(|r| r.split_once("**")).map(|(a, b)| (a.to_string(), b.to_string()));
    let cut = |sep: &str| rest.split_once(sep).filter(|(a, b)| !a.is_empty() && a.chars().count() <= 60 && !b.trim().is_empty() && !a.ends_with("http") && !a.ends_with("https")).map(|(a, b)| (a.to_string(), b.to_string()));
    let (title, text) = strong.or_else(|| cut(": ")).or_else(|| cut(" — ")).or_else(|| cut(" – ")).or_else(|| cut(" - ")).unwrap_or_else(|| if rest.chars().count() <= 64 { (rest.clone(), String::new()) } else { (String::new(), rest.clone()) });
    Item { title: bare(title.trim_end_matches(':')), text: no_emoji(text.trim().trim_start_matches([':', '—', '–', '-', ' '])), price }
}
/// "![altyazı](dosya)" anywhere in a line, and what is left without it.
fn pictures(line: &str) -> (String, Vec<(String, String)>) {
    let (mut rest, mut out) = (line.to_string(), Vec::new());
    while let Some(i) = rest.find("![") {
        let Some(m) = rest[i..].find("](").map(|m| i + m) else { break };
        let Some(e) = rest[m..].find(')').map(|e| m + e) else { break };
        out.push((bare(&rest[i + 2..m]), rest[m + 2..e].trim().trim_matches(['<', '>', '"']).to_string()));
        rest.replace_range(i..=e, "");
    }
    (rest.trim().to_string(), out)
}

/// Markdown out of what models write instead: a fence around all of it, or the page's HTML.
fn tidy(text: &str) -> String {
    let mut s = text.replace("\r\n", "\n");
    // (line breaks written out as two signs)
    if !s.contains('\n') && s.contains("\\n") {
        s = s.replace("\\n", "\n");
    }
    let low = s.to_lowercase();
    if low.contains("</h1>") || low.contains("</p>") || low.contains("</section>") || low.contains("</li>") {
        let mut out = String::new();
        let mut rest = s.as_str();
        while let Some(i) = rest.find('<') {
            out.push_str(&rest[..i].split_whitespace().collect::<Vec<_>>().join(" "));
            let Some(e) = rest[i..].find('>').map(|e| i + e) else { break };
            let tag = rest[i + 1..e].to_lowercase();
            let name: String = tag.chars().take_while(|c| c.is_alphanumeric() || *c == '/').collect();
            rest = &rest[e + 1..];
            match name.as_str() {
                "script" | "style" | "head" | "svg" | "nav" | "footer" => match rest.to_lowercase().find(&format!("</{name}")) {
                    // (the small letters of a few signs are longer: such a place is looked for again)
                    Some(c) if rest.is_char_boundary(c) => rest = &rest[c..],
                    _ => rest = "",
                },
                "h1" => out.push_str("\n\n# "),
                "h2" => out.push_str("\n\n## "),
                "h3" | "h4" | "summary" => out.push_str("\n\n### "),
                "li" => out.push_str("\n- "),
                "blockquote" => out.push_str("\n\n> "),
                "/h1" | "/h2" | "/h3" | "/h4" | "/p" | "p" | "br" | "/li" | "/div" | "div" | "/section" | "/ul" | "/summary" => out.push('\n'),
                "/span" | "/a" | "/b" | "/strong" | "span" | "a" | "b" | "strong" => out.push(' '),
                _ => {}
            }
        }
        s = out.replace("&amp;", "&").replace("&nbsp;", " ").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">");
    }
    s.lines().filter(|l| !l.trim_start().starts_with("```")).collect::<Vec<_>>().join("\n").trim().to_string()
}

fn heading(l: &str) -> Option<(usize, String)> {
    let n = l.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&n) && l.len() > n {
        let t = bare(&l[n..]);
        // "Bölüm 2: Menü" is called "Menü"
        let t = t.split_once(':').filter(|(a, _)| { let a = crate::text::loose(a); ["bolum", "section"].iter().any(|w| a.starts_with(w)) && a.len() < 13 }).map_or(t.clone(), |(_, b)| b.trim().to_string());
        return (!t.is_empty()).then_some((n, t));
    }
    // a line of nothing but thick letters
    let t = l.strip_prefix("**").and_then(|x| x.strip_suffix("**").or_else(|| x.strip_suffix("**:"))).filter(|x| !x.contains("**") && x.chars().count() < 60)?;
    Some((2, bare(t)))
}
/// What a part is called: small letters and numbers, for looking it up and for its address on the page.
fn slug(s: &str) -> String {
    let l = crate::text::loose(s);
    let v: Vec<&str> = l.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut s = v.join("-");
    s.truncate(48);
    if s.is_empty() { "bolum".into() } else { s.trim_matches('-').to_string() }
}

/// The head of the page and its parts.
fn read(text: &str) -> (Part, Vec<Part>) {
    let mut top = Part::default();
    let mut parts: Vec<Part> = Vec::new();
    let mut open_para = false;
    let mut skip = false;
    for raw in tidy(text).lines() {
        let l = raw.trim();
        if l.is_empty() || l.chars().all(|c| "-=*_ ".contains(c)) {
            open_para = false;
            continue;
        }
        if let Some((n, t)) = heading(l) {
            open_para = false;
            skip = false;
            if n == 1 && top.title.is_empty() && parts.is_empty() {
                top.title = t;
            } else if n <= 2 {
                skip = ["footer", "header", "navbar", "navigation", "nav", "alt bilgi", "ust menu", "navigasyon"].contains(&crate::text::loose(&t).as_str());
                if !skip {
                    parts.push(Part { title: t, ..Part::default() });
                }
            } else {
                let p = parts.last_mut().unwrap_or(&mut top);
                let (title, price) = price_off(&t);
                p.items.push(Item { title, price, ..Item::default() });
                p.headed = true;
            }
            continue;
        }
        if skip {
            continue;
        }
        let p = parts.last_mut().unwrap_or(&mut top);
        let (l, pics) = pictures(l);
        let l = l.as_str();
        p.pics.extend(pics);
        if l.is_empty() {
            continue;
        }
        if let Some(q) = l.strip_prefix('>') {
            let q = bare(q);
            if let Some(by) = q.strip_prefix(['—', '–', '-']) {
                p.by = by.trim().to_string();
            } else if !q.is_empty() {
                // "… " — Ayşe, müşteri
                let (a, by) = q.rsplit_once(['—', '–']).filter(|(a, b)| a.chars().count() > 12 && b.chars().count() < 60 && a.trim_end().ends_with(['"', '”', '.', '!', '?', '’'])).map_or((q.clone(), String::new()), |(a, b)| (a.trim().to_string(), b.trim().to_string()));
                if !p.quote.is_empty() {
                    p.quote.push(' ');
                }
                p.quote.push_str(a.trim_matches(['"', '“', '”']));
                if !by.is_empty() {
                    p.by = by;
                }
            }
            continue;
        }
        if l.starts_with('|') {
            let cells = l.trim_matches('|');
            if cells.chars().all(|c| "-:| ".contains(c)) {
                // what stood above the line of dashes was the head of a table
                p.items.pop();
            } else {
                p.items.push(item_of(l));
            }
            open_para = false;
            continue;
        }
        let mark = ["- ", "* ", "• ", "+ "].iter().find_map(|m| l.strip_prefix(m));
        let count = l.split_once(['.', ')']).filter(|(n, r)| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()) && r.starts_with(' ')).map(|x| x.1);
        if let Some(x) = mark.or(count) {
            open_para = false;
            // points under a heading of their own belong to it
            if p.headed && raw.starts_with([' ', '\t', '-', '*', '•']) && count.is_none() {
                if let Some(i) = p.items.last_mut() {
                    let more = no_emoji(&x.replace("**", ""));
                    if i.price.is_empty() && is_price(&more) {
                        i.price = more;
                    } else {
                        i.text = if i.text.is_empty() { more } else { format!("{}\n{more}", i.text) };
                    }
                    continue;
                }
            }
            p.counted |= count.is_some();
            let i = item_of(x);
            if i != Item::default() {
                p.items.push(i);
            }
            continue;
        }
        let said = no_emoji(l);
        if p.headed || (!open_para && raw.starts_with("  ") && !p.items.is_empty()) {
            if let Some(i) = p.items.last_mut() {
                if i.price.is_empty() && is_price(&bare(&said)) {
                    i.price = bare(&said);
                } else {
                    i.text = if i.text.is_empty() { said } else { format!("{} {said}", i.text) };
                }
                continue;
            }
        }
        // a line that is nothing but a link is a button
        let button = |x: &str| x.starts_with('[') && x.ends_with(')') && x.matches("](").count() == 1;
        match p.paras.last_mut().filter(|last| open_para && !button(&said) && !button(last)) {
            Some(last) => {
                last.push(' ');
                last.push_str(&said);
            }
            None => p.paras.push(said),
        }
        open_para = true;
    }
    (top, parts)
}

const CONTACT: &[&str] = &["iletisim", "bize ulas", "contact", "ulasin", "reach us", "adres", "address", "konum", "location", "rezervasyon", "find us", "get in touch"];

fn is_phone(s: &str) -> bool {
    (9..=15).contains(&s.chars().filter(char::is_ascii_digit).count()) && s.chars().all(|c| c.is_ascii_digit() || "+()-/. ".contains(c))
}
fn is_mail(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')) && !s.contains(' ')
}
/// Where a line of the contact part leads.
fn way_to(label: &str, v: &str) -> Option<String> {
    let v = v.trim();
    let l = crate::text::loose(label);
    if is_mail(v) {
        return Some(format!("mailto:{v}"));
    }
    if is_phone(v) {
        let digits: String = v.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        if l.contains("whatsapp") {
            let d = digits.trim_start_matches('+').trim_start_matches("00");
            return Some(format!("https://wa.me/{}", d.strip_prefix('0').map_or(d.to_string(), |r| format!("90{r}"))));
        }
        return Some(format!("tel:{digits}"));
    }
    if v.starts_with("https://") || v.starts_with("http://") {
        return Some(v.to_string());
    }
    let user = v.trim_start_matches('@');
    let plain = !user.is_empty() && user.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    for (n, at) in [("instagram", "https://www.instagram.com/"), ("facebook", "https://www.facebook.com/"), ("twitter", "https://x.com/"), ("youtube", "https://www.youtube.com/@"), ("linkedin", "https://www.linkedin.com/in/"), ("github", "https://github.com/"), ("tiktok", "https://www.tiktok.com/@")] {
        if plain && l.contains(n) {
            return Some(format!("{at}{user}"));
        }
    }
    if ["adres", "address", "konum", "location", "yer"].iter().any(|w| l.starts_with(w)) && v.chars().count() > 6 {
        return Some(format!("https://www.google.com/maps/search/?api=1&query={}", encoded(v)));
    }
    (plain && v.contains('.') && !v.ends_with('.') && v.rsplit('.').next().is_some_and(|e| e.len() >= 2 && e.chars().all(|c| c.is_ascii_alphabetic()))).then(|| format!("https://{v}"))
}
/// The lines of a contact part: label and value.
fn ways(p: &Part) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for i in &p.items {
        let (a, b) = (i.title.clone(), i.text.clone());
        out.push(if b.is_empty() { (String::new(), a) } else { (a, bare(&b)) });
    }
    out
}

fn kind_of(p: &Part) -> Kind {
    let title = crate::text::loose(&p.title);
    let n = p.items.len();
    let all = |f: fn(&Item) -> bool| n > 0 && p.items.iter().all(f);
    let reach = p.items.iter().filter(|i| { let v = if i.text.is_empty() { &i.title } else { &i.text }; is_mail(&bare(v)) || is_phone(&bare(v)) }).count();
    let numeral = |i: &Item| { let t = &i.title; t.chars().count() <= 9 && t.chars().filter(char::is_ascii_digit).count() * 2 >= t.chars().filter(|c| c.is_alphanumeric()).count() && t.chars().any(|c| c.is_ascii_digit()) && !i.text.is_empty() };
    if reach > 0 || (CONTACT.iter().any(|w| title.contains(w)) && p.items.iter().all(|i| i.price.is_empty())) {
        Kind::Contact
    } else if !p.quote.is_empty() && n == 0 {
        Kind::Quote
    } else if n > 0 && p.items.iter().filter(|i| !i.price.is_empty()).count() * 3 >= n * 2 {
        Kind::Menu
    } else if all(|i| i.title.ends_with('?')) || (n > 1 && ["sss", "sikca", "faq", "questions", "sorular"].iter().any(|w| title.contains(w))) {
        Kind::Faq
    } else if n > 1 && p.items.iter().all(numeral) {
        Kind::Numbers
    } else if p.counted {
        Kind::Steps
    } else if n > 0 {
        Kind::Cards
    } else if p.pics.len() > 1 {
        Kind::Gallery
    } else {
        Kind::Text
    }
}

// ---- the page ----

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Words with **thick**, *leaning* and [linked](…) ones among them.
fn inline(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let Some((m, e)) = rest[i..].find("](").and_then(|m| rest[i + m..].find(')').map(|e| (i + m, i + m + e))) else { break };
        out.push_str(&thick(&rest[..i]));
        let (label, to) = (&rest[i + 1..m], rest[m + 2..e].trim());
        match link(to) {
            Some(h) => out.push_str(&format!("<a href=\"{}\">{}</a>", esc(&h), thick(label))),
            None => out.push_str(&thick(label)),
        }
        rest = &rest[e + 1..];
    }
    out.push_str(&thick(rest));
    out
}
fn thick(s: &str) -> String {
    let mut out = String::new();
    for (i, x) in esc(s).split("**").enumerate() {
        out.push_str(&if i % 2 == 1 { format!("<strong>{x}</strong>") } else { x.to_string() });
    }
    if s.matches("**").count() % 2 == 1 { esc(&s.replace("**", "")) } else { out }
}
/// Only addresses that lead somewhere and run nothing.
fn link(to: &str) -> Option<String> {
    let low = to.to_ascii_lowercase();
    if low.starts_with("https://") || low.starts_with("http://") || low.starts_with("mailto:") || low.starts_with("tel:") {
        return Some(to.to_string());
    }
    to.strip_prefix('#').map(|x| format!("#{}", slug(x))).or_else(|| is_mail(to).then(|| format!("mailto:{to}")))
}

fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn turkish(text: &str) -> bool {
    let l = crate::text::loose(text);
    let has = |all: &[&str]| l.split(|c: char| !c.is_alphanumeric()).filter(|w| all.contains(w)).count();
    text.contains(['ğ', 'ı', 'ş', 'İ', 'Ğ', 'Ş']) || has(&["ve", "bir", "icin", "ile", "bu"]) > has(&["the", "and", "for", "with", "a"])
}

fn look_of(site: &Site) -> &'static Look {
    LOOKS.iter().find(|l| l.name == site.design).unwrap_or(&LOOKS[0])
}
/// The design that suits the words, when none was named.
fn suits(text: &str) -> &'static str {
    let l = crate::text::loose(text);
    let words: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).collect();
    let best = LOOKS.iter().map(|k| (words.iter().filter(|w| k.for_words.iter().any(|x| w.starts_with(x) && (x.len() > 3 || *w == x))).count(), k.name)).rev().max_by_key(|x| x.0).filter(|x| x.0 > 0);
    best.map_or_else(|| LOOKS[usize::from(blake3::hash(text.as_bytes()).as_bytes()[0]) % LOOKS.len()].name, |x| x.1)
}
/// A design by its own name or by what people call it.
fn design_of(said: &str) -> Option<&'static str> {
    let l = crate::text::loose(said);
    let l = l.trim();
    if l.is_empty() {
        return None;
    }
    LOOKS.iter().find(|k| k.name == l).or_else(|| LOOKS.iter().find(|k| k.said.iter().chain(k.for_words).any(|w| l.contains(w)))).map(|k| k.name)
}

struct Page {
    /// What stands in <body>, before the scripts.
    body: String,
    style: String,
    title: String,
    about: String,
    lang: &'static str,
    design: &'static str,
    seed: String,
}

/// `pic`: where a picture named in the words is found on the page; None leaves it out.
fn build(site: &Site, pic: &dyn Fn(&str) -> Option<String>) -> Page {
    let look = look_of(site);
    let (top, mut parts) = read(&site.text);
    parts.retain(|p| !(p.title.is_empty() && p.items.is_empty() && p.paras.is_empty()));
    let tr = turkish(&site.text);
    let say = |a: &'static str, b: &'static str| if tr { a } else { b };
    let name = if site.name.trim().is_empty() { top.title.clone() } else { no_emoji(&site.name) };
    let head = if top.title.is_empty() { name.clone() } else { top.title.clone() };
    let mut ids: Vec<String> = Vec::new();
    for p in &parts {
        let mut id = slug(&p.title);
        while ids.contains(&id) || id == "main" || id == "plain" || id == "top" {
            id.push_str("-2");
        }
        ids.push(id);
    }
    let kinds: Vec<Kind> = parts.iter().map(kind_of).collect();
    // ---- bar
    let nav: String = parts.iter().zip(&ids).zip(&kinds).filter(|((p, _), k)| p.title.chars().count() <= 24 && **k != Kind::Quote).take(5).map(|((p, id), _)| format!("<a href=\"#{id}\">{}</a>", esc(&p.title))).collect();
    let mut body = format!(
        "<a class=\"skip\" href=\"#main\">{}</a><header class=\"bar\" data-part=\"bar\"><a class=\"name{}\" href=\"#top\">{}</a><button class=\"more\" aria-label=\"{}\" aria-expanded=\"false\"><svg width=\"26\" height=\"16\" viewBox=\"0 0 26 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2.4\"><path d=\"M0 3h26M0 13h26\"/></svg></button><nav aria-label=\"{}\">{nav}</nav></header><main id=\"main\">",
        say("İçeriğe geç", "Skip to content"), if name.chars().count() > 11 { " long" } else { "" }, esc(&name), say("Menü", "Menu"), say("Bölümler", "Sections"),
    );
    // ---- top
    let n = head.chars().count();
    let longest = head.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0);
    let size = if n > 46 || longest > 17 { " longer" } else if n > 22 || longest > 12 { " long" } else { "" };
    let mut lead: Vec<String> = Vec::new();
    let mut go: Vec<(String, String)> = Vec::new();
    for p in &top.paras {
        // a line of nothing but a link is a button
        let t = p.trim().trim_matches('*');
        match t.strip_prefix('[').and_then(|x| x.strip_suffix(')')).and_then(|x| x.split_once("](")).filter(|(a, _)| !a.contains('[')) {
            Some((label, to)) => {
                let to = to.strip_prefix('#').map(slug).map(|s| ids.iter().find(|i| **i == s).or_else(|| ids.iter().zip(&kinds).find(|(_, k)| **k == Kind::Contact).map(|x| x.0)).or(ids.first()).map(|i| format!("#{i}"))).unwrap_or_else(|| link(to));
                if let Some(to) = to {
                    go.push((bare(label), to));
                }
            }
            None => lead.push(p.clone()),
        }
    }
    if lead.is_empty() {
        lead.extend(top.items.iter().map(|i| if i.text.is_empty() { i.title.clone() } else { format!("{}: {}", i.title, i.text) }));
    }
    if go.is_empty() {
        if let Some(i) = kinds.iter().position(|k| *k == Kind::Contact).or((!parts.is_empty()).then_some(0)) {
            go.push((parts[i].title.clone(), format!("#{}", ids[i])));
        }
    }
    let buttons: String = go.iter().take(2).enumerate().map(|(i, (l, to))| format!("<a class=\"{}\" href=\"{}\">{}</a>", if i == 0 { "btn" } else { "quiet" }, esc(to), esc(l))).collect();
    let photo = top.pics.iter().find_map(|(c, f)| pic(f).map(|u| (c.clone(), u)));
    let img = |c: &str, u: &str, lazy: bool| format!("<img src=\"{}\" alt=\"{}\"{}>", esc(u), esc(c), if lazy { " loading=\"lazy\"" } else { "" });
    let art = match (&photo, look.name) {
        (Some((c, u)), "noir") => format!("<div class=\"art\"><div class=\"ring\"></div><div class=\"disc\">{}</div></div>", img(c, u, false)),
        (Some((c, u)), _) => format!("<div class=\"art\">{}</div>", img(c, u, false)),
        (None, "noir") => "<div class=\"art\" aria-hidden=\"true\"><div class=\"ring\"></div><div class=\"disc\"></div></div>".into(),
        (None, _) => "<div class=\"art\" aria-hidden=\"true\"></div>".into(),
    };
    body.push_str(&format!("<section class=\"top{}\" id=\"top\" data-part=\"top\">{art}<div class=\"in\"><h1 class=\"{}\">{}</h1>", if photo.is_some() { " pic" } else { "" }, size.trim(), esc(&head)));
    // the big name in a paper's head is the page's; the poster keeps lead and buttons together
    body.push_str(&format!("<div class=\"lead\">{}</div><div class=\"go\">{buttons}</div></div></section>", lead.iter().map(|p| format!("<p>{}</p>", inline(p))).collect::<String>()));
    // ---- parts
    for ((p, id), kind) in parts.iter().zip(&ids).zip(&kinds) {
        let list = |f: &dyn Fn(&Item) -> String| -> String { format!("<ul class=\"items\">{}</ul>", p.items.iter().map(|i| format!("<li>{}</li>", f(i))).collect::<String>()) };
        let paras = |c: &str| -> String { p.paras.iter().map(|x| format!("<p{c}>{}</p>", inline(x))).collect() };
        let pics: Vec<(String, String)> = p.pics.iter().filter_map(|(c, f)| pic(f).map(|u| (c.clone(), u))).collect();
        let one = |i: &Item| -> String {
            let h = if i.title.is_empty() { String::new() } else { format!("<h3>{}</h3>", esc(&i.title)) };
            let t = if i.text.is_empty() { String::new() } else { format!("<p class=\"lines\">{}</p>", inline(&i.text)) };
            let c = if i.price.is_empty() { String::new() } else { format!("<span class=\"price\">{}</span>", esc(&i.price)) };
            format!("{h}{t}{c}")
        };
        let title = format!("<h2>{}</h2>", esc(&p.title));
        let figure = |all: &[(String, String)]| all.iter().take(1).map(|(c, u)| format!("<figure>{}</figure>", img(c, u, true))).collect::<String>();
        let inside = match kind {
            Kind::Text => {
                let quote = if p.quote.is_empty() { String::new() } else { format!("<p>{}</p>", inline(&p.quote)) };
                format!("<header>{title}</header>{}<div class=\"say\">{}{quote}</div>", figure(&pics), paras(""))
            }
            Kind::Quote => format!("<header>{title}</header><blockquote>{}</blockquote>{}", esc(&p.quote), if p.by.is_empty() { String::new() } else { format!("<cite>{}</cite>", esc(&p.by)) }),
            Kind::Gallery => format!("<div class=\"hold\"><header>{title}{}</header><ul class=\"items\">{}</ul></div>", paras(""), pics.iter().map(|(c, u)| format!("<li><figure>{}{}</figure></li>", img(c, u, true), if c.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", esc(c)) })).collect::<String>()),
            Kind::Faq => format!("<header>{title}{}</header>{}", paras(""), list(&|i| format!("<details><summary>{}</summary><p class=\"lines\">{}</p></details>", esc(if i.title.is_empty() { &i.text } else { &i.title }), inline(if i.title.is_empty() { "" } else { &i.text })))),
            Kind::Contact => {
                let rows: String = ways(p).iter().map(|(l, v)| {
                    let v2 = bare(v);
                    let inner = way_to(l, &v2).map_or_else(|| inline(v), |h| format!("<a href=\"{}\">{}</a>", esc(&h), esc(&v2)));
                    let label = if l.is_empty() { if is_mail(&v2) { say("E-posta", "Email") } else if is_phone(&v2) { say("Telefon", "Phone") } else { "" }.to_string() } else { l.clone() };
                    format!("<div>{}<dd>{inner}</dd></div>", if label.is_empty() { String::new() } else { format!("<dt>{}</dt>", esc(&label)) })
                }).collect();
                format!("<header>{title}{}</header>{}", paras(""), if rows.is_empty() { String::new() } else { format!("<dl class=\"ways\">{rows}</dl>") })
            }
            Kind::Steps => format!("<header>{title}{}</header>{}", paras(""), list(&one).replacen("<ul", "<ol", 1).replace("</ul>", "</ol>")),
            Kind::Cards | Kind::Menu | Kind::Numbers => format!("<header>{title}{}</header>{}", paras(""), list(&one)),
        };
        let extra = if *kind == Kind::Gallery { format!(" style=\"--n:{}\"", pics.len()) } else { String::new() };
        body.push_str(&format!("<section class=\"s s-{}\" id=\"{id}\" data-part=\"{id}\"{extra}>{inside}</section>", kind.class()));
    }
    body.push_str(&format!("</main><footer class=\"foot\" data-part=\"foot\"><span>{}</span><a href=\"#top\">{}</a></footer>", esc(&name), say("Başa dön", "Back to top")));
    // ---- colours
    let acc = rgb(&site.color).or_else(|| rgb(look.color)).unwrap_or([200., 60., 40.]);
    let paper = if look.name == "plan" { mixed([10., 16., 24.], acc, 0.24) } else { rgb(look.paper).unwrap_or([255.; 3]) };
    let (white, black) = ([255., 255., 255.], [20., 20., 20.]);
    // white is what the eye expects on a full colour, as long as it can be read there
    let on = if contrast(white, acc) >= 3.9 || contrast(white, acc) > contrast(black, acc) { white } else { black };
    let fonts = |css: String| {
        let mut css = css;
        for (n, b) in [("BricolageGrotesque-Regular.otf", BRICO), ("BricolageGrotesque96pt-SemiBold.otf", BRICO_BOLD)] {
            // letters nobody uses are not carried along
            let used = look.css.contains("Bricolage,");
            css = css.replace(&format!("url(fonts/{n})"), &if used { format!("url(data:font/otf;base64,{})", crate::packs::b64(b)) } else { "local(\"-\")".into() });
        }
        css
    };
    let style = fonts(format!(":root{{--acc:{};--on:{};--acci:{}}}\n{BASE}{}", hex(acc), hex(on), hex(ink_of(acc, paper)), look.css));
    let about: String = lead.first().map(|l| bare(l)).unwrap_or_default().chars().take(180).collect();
    let title = if head == name { name } else { format!("{name} · {head}") };
    Page { body, style, title, about, lang: if tr { "tr" } else { "en" }, design: look.name, seed: blake3::hash(format!("{}{}", site.name, look.name).as_bytes()).to_hex()[..12].to_string() }
}

/// The page that is kept: one file, nothing of it from elsewhere, and nothing in it that its words could run.
fn file_of(site: &Site, pic: &dyn Fn(&str) -> Option<String>) -> String {
    let p = build(site, pic);
    let sum = crate::packs::b64(&sha2::Sha256::digest(MOVES.as_bytes()));
    format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';img-src 'self' data: file:;style-src 'unsafe-inline';font-src data:;script-src 'sha256-{sum}';base-uri 'none';form-action 'none'\">\n<title>{}</title>\n<meta name=\"description\" content=\"{}\">\n<style>\n{}\n</style>\n</head>\n<body data-design=\"{}\" data-seed=\"{}\">\n{}\n<script>{MOVES}</script>\n</body>\n</html>\n",
        p.lang, esc(&p.title), esc(&p.about), p.style, p.design, p.seed, p.body
    )
}

// ---- pictures ----

const PICTURES: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif"];
/// The user's own picture, brought into the site's folder. Gives its place on the page.
fn bring(raw: &str, dir: &Path) -> Result<String, String> {
    if let Some(n) = raw.strip_prefix("images/").filter(|n| !n.contains(['/', '\\', ':'])) {
        return if dir.join("images").join(n).is_file() { Ok(raw.to_string()) } else { Err(raw.to_string()) };
    }
    if raw.contains("://") {
        return Err(raw.to_string());
    }
    let p = office::meant(path(raw)?);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if p.to_string_lossy().starts_with("\\\\") || !p.is_file() || !PICTURES.contains(&ext.as_str()) {
        return Err(raw.to_string());
    }
    let name = format!("{}.{ext}", slug(&p.file_stem().unwrap_or_default().to_string_lossy()));
    let to = dir.join("images").join(&name);
    std::fs::create_dir_all(dir.join("images")).map_err(|e| e.to_string())?;
    std::fs::copy(&p, &to).map_err(|e| e.to_string())?;
    Ok(format!("images/{name}"))
}
/// The words with every picture's place on the page in them, and the pictures that were not found.
fn settle(text: &str, dir: &Path) -> (String, Vec<String>) {
    let (mut out, mut gone) = (Vec::new(), Vec::new());
    for l in text.lines() {
        let mut l = l.to_string();
        for (_, f) in pictures(&l).1 {
            match bring(&f, dir) {
                Ok(at) => l = l.replace(&format!("]({f})"), &format!("]({at})")),
                Err(_) => {
                    gone.push(f.clone());
                    l = pictures(&l).0;
                }
            }
        }
        out.push(l);
    }
    (out.join("\n"), gone)
}
fn placed(f: &str) -> Option<String> {
    f.strip_prefix("images/").filter(|n| !n.contains(['/', '\\', ':'])).map(|_| f.to_string())
}

// ---- the two tools ----

fn write(dir: &Path, site: &Site) -> Result<[u8; 32], String> {
    let html = file_of(site, &placed);
    paper::put(&dir.join("site.json"), serde_json::to_string_pretty(site).unwrap_or_default().as_bytes())?;
    paper::put(&dir.join("index.html"), html.as_bytes())?;
    Ok(*blake3::hash(html.as_bytes()).as_bytes())
}
/// Numbers, addresses and mail addresses on the page that the user never gave: a model likes to make them up.
fn made_up(text: &str) -> Vec<String> {
    let (_, parts) = read(text);
    let mut out: Vec<String> = parts.iter().filter(|p| kind_of(p) == Kind::Contact).flat_map(ways).filter(|(l, v)| way_to(l, &bare(v)).is_some()).map(|x| bare(&x.1)).collect();
    out.extend(parts.iter().flat_map(|p| &p.items).filter(|i| !i.price.is_empty() && !["ucretsiz", "free"].contains(&crate::text::loose(&i.price).as_str())).map(|i| i.price.clone()));
    let bare_digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let said = crate::guard::words_said();
    let digits = bare_digits(&said);
    out.retain(|v| { let d = bare_digits(v); !(crate::text::loose(&said).contains(&crate::text::loose(v)) || (d.len() > 1 && digits.contains(&d))) });
    out.dedup();
    out.truncate(6);
    out
}
fn told(site: &Site, dir: &Path, gone: &[String], what: &str) -> String {
    let (_, parts) = read(&site.text);
    let names = parts.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(" / ");
    let mut s = format!("{what} {}. Design: {}. Sections: {names}. The user sees it live in the browser. To change something call site_change with only what changes.", dir.join("index.html").display(), site.design);
    if parts.len() < 3 {
        s.push_str(" It has few sections: add more with site_change (section = its title, text = its content) if you know enough to fill them.");
    }
    if !gone.is_empty() {
        s.push_str(&format!(" Left out, because there is no such picture on this PC: {}.", gone.join(", ")));
    }
    let own = made_up(&site.text);
    if !own.is_empty() {
        s.push_str(&format!(" The user did not give these; tell them to check them: {}.", own.join(", ")));
    }
    s
}

/// Where sites are kept: the Documents folder, or in a trial a folder of its own.
fn documents() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("FOOLMOON_SITES") {
        return Ok(d.into());
    }
    path("Documents")
}

pub(super) fn site_make(call_id: &str, a: &Value) -> Result<String, String> {
    const NAME: &str = "site_make";
    let mut site = from_args(a);
    if read(&site.text).1.is_empty() {
        return Err("text needs the page's words in Markdown: \"# Headline\", a sentence under it, then a \"## Title\" for every section with its content.".into());
    }
    let task = crate::undo::task();
    let again = LAST.guard().as_ref().filter(|k| k.task == task && k.site.name == site.name && untouched(k)).map(|k| k.dir.clone());
    let own = again.is_some();
    let dir = match again {
        Some(d) => d,
        None => {
            let home = match s(a, "folder") {
                "" => documents()?.join(if tr() { "Siteler" } else { "Sites" }),
                f => path(f)?,
            };
            if runs_on_its_own(&home.join("index.html")) {
                ask(call_id, NAME, a)?;
            }
            let base = file_name_of(&site.name);
            // never over something that is there
            (1..).map(|i| home.join(if i == 1 { base.clone() } else { format!("{base} {i}") })).find(|d| !d.exists()).ok_or("no room")?
        }
    };
    if !own {
        let made = crate::undo::first_missing(&dir).unwrap_or_else(|| dir.clone());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::undo::record(&describe(NAME, a).0, crate::undo::Op::Created { path: made });
    }
    let (text, gone) = settle(&site.text, &dir);
    site.text = text;
    let print = write(&dir, &site)?;
    let r = told(&site, &dir, &gone, "Made");
    show(&site, Some(&dir), true);
    crate::cards::file(&dir.join("index.html"));
    *LAST.guard() = Some(Kept { site, dir, task, print });
    Ok(r)
}

/// A folder's name out of a site's: letters of the alphabet it was written in, without what Windows does not take.
fn file_name_of(name: &str) -> String {
    let s: String = name.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).take(50).collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    let low = s.to_ascii_lowercase();
    if s.is_empty() || ["con", "nul", "aux", "prn"].contains(&low.as_str()) { "Site".into() } else { s }
}
fn untouched(k: &Kept) -> bool {
    std::fs::read(k.dir.join("index.html")).is_ok_and(|b| *blake3::hash(&b).as_bytes() == k.print)
}

fn from_args(a: &Value) -> Site {
    let text = tidy(s(a, "text"));
    let name = bare(s(a, "name"));
    let name = if name.is_empty() { read(&text).0.title } else { name };
    let design = design_of(s(a, "design")).unwrap_or_else(|| suits(&format!("{name} {text}"))).to_string();
    Site { name, design, color: color_of(s(a, "color")).unwrap_or_default(), text }
}

/// The page's own source cut into its head and its parts: title and lines.
fn blocks(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
    for l in tidy(text).lines() {
        if let Some((n, t)) = heading(l.trim()) {
            if n == 2 || (n == 1 && out.len() > 1) {
                out.push((t, String::new()));
                continue;
            }
        }
        if let Some(b) = out.last_mut() {
            b.1.push_str(l);
            b.1.push('\n');
        }
    }
    out
}
fn joined(b: &[(String, String)]) -> String {
    b.iter().enumerate().map(|(i, (t, x))| if i == 0 { format!("{}\n", x.trim()) } else { format!("\n## {t}\n{}\n", x.trim()) }).collect::<String>().trim().to_string()
}

/// `site` with a change in it. Gives the change in words.
fn changed(site: &Site, a: &Value) -> Result<(Site, String), String> {
    let mut n = site.clone();
    let mut did: Vec<String> = Vec::new();
    if let Some(d) = design_of(s(a, "design")) {
        n.design = d.into();
        did.push(format!("design {d}"));
    } else if !s(a, "design").is_empty() {
        return Err(format!("There is no such design. There are: {}", DESIGNS.join(", ")));
    }
    if !s(a, "color").is_empty() {
        n.color = color_of(s(a, "color")).ok_or("color is a name (red, kırmızı) or #rrggbb")?;
        did.push(format!("color {}", n.color));
    }
    if !s(a, "name").is_empty() {
        n.name = bare(s(a, "name"));
        did.push(format!("name {}", n.name));
    }
    let mut b = blocks(&n.text);
    let titles = |b: &[(String, String)]| b.iter().skip(1).map(|x| x.0.clone()).collect::<Vec<_>>().join(" / ");
    let (old, new) = (s(a, "old"), s(a, "new"));
    if !old.is_empty() {
        // the words may stand there with other capitals or marks: then the line that holds them is said back
        if !n.text.contains(old) {
            let near = n.text.lines().find(|l| crate::text::loose(l).contains(&crate::text::loose(old)));
            return Err(near.map_or_else(|| format!("“{old}” is not on the page. Its text:\n{}", n.text), |l| format!("“{old}” is not on the page like that. It says: {l}")));
        }
        n.text = n.text.replace(old, new);
        b = blocks(&n.text);
        did.push(format!("“{old}” is now “{new}”"));
    }
    let want = bare(s(a, "section").trim_start_matches('#'));
    let text = tidy(s(a, "text"));
    let w = crate::text::loose(&want);
    let top = ["top", "ust", "hero", "baslik", "headline", "header", "giris", "head", "lead"].contains(&w.as_str()) || (!w.is_empty() && crate::text::loose(&read(&n.text).0.title) == w);
    let at = if w.is_empty() { None } else if top { Some(0) } else {
        b.iter().skip(1).position(|x| crate::text::loose(&x.0) == w).or_else(|| b.iter().skip(1).position(|x| { let t = crate::text::loose(&x.0); t.contains(&w) || (t.len() > 3 && w.contains(&t)) })).map(|i| i + 1)
    };
    if b_(a, "remove") {
        let i = at.filter(|i| *i > 0).ok_or_else(|| format!("There is no section “{want}” to remove. There are: {}", titles(&b)))?;
        let gone = b.remove(i);
        n.text = joined(&b);
        did.push(format!("removed “{}”", gone.0));
    } else if !text.is_empty() {
        let new = blocks(&text);
        if new.len() > 2 && (want.is_empty() || b_(a, "all")) {
            // all of the page over again
            n.text = text;
            did.push("the whole text".into());
        } else {
            // its title comes along when the text brings one
            let (t, x) = if new.len() > 1 { new[1].clone() } else { (String::new(), new[0].1.clone()) };
            let found = at.or_else(|| if want.is_empty() && !t.is_empty() { b.iter().position(|y| crate::text::loose(&y.0) == crate::text::loose(&t)).filter(|i| *i > 0) } else { None });
            match found {
                Some(0) => {
                    // a new line under the headline does not take the headline away
                    let title = read(&n.text).0.title;
                    b[0].1 = if read(&x).0.title.is_empty() && !title.is_empty() { format!("# {title}\n{x}") } else { x };
                    did.push("the top".into());
                }
                Some(i) => {
                    b[i] = (if t.is_empty() { b[i].0.clone() } else { t }, x);
                    did.push(format!("“{}”", b[i].0));
                }
                None if want.is_empty() && t.is_empty() => return Err(format!("section is missing: which part is this text for? There are: top / {}", titles(&b))),
                None => {
                    let t = if t.is_empty() { want.clone() } else { t };
                    // before the way to get in touch, which closes the page
                    let end = b.len();
                    let last = read(&n.text).1.last().is_some_and(|p| kind_of(p) == Kind::Contact);
                    b.insert(if last && end > 1 { end - 1 } else { end }, (t.clone(), x));
                    did.push(format!("added “{t}”"));
                }
            }
            n.text = joined(&b);
        }
    }
    if did.is_empty() {
        return Err(format!("Nothing to change was given. The page's text now:\n{}", n.text));
    }
    Ok((n, did.join(", ")))
}
fn b_(a: &Value, k: &str) -> bool {
    super::b(a, k)
}

/// The site a change is for: the one at hand, or the one named, which may be from days ago.
fn take(name: &str) -> Result<Kept, String> {
    let want = crate::text::loose(name);
    if let Some(k) = LAST.guard().as_ref().filter(|k| (want.is_empty() || crate::text::loose(&k.site.name).contains(&want) || k.dir == Path::new(name)) && k.dir.join("site.json").is_file()) {
        return Ok(Kept { site: k.site.clone(), dir: k.dir.clone(), task: k.task, print: k.print });
    }
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let docs = documents()?;
    let mut homes = vec![docs.join("Siteler"), docs.join("Sites")];
    if name.contains(['\\', '/']) {
        let p = path(name)?;
        all.extend(std::fs::metadata(p.join("site.json")).and_then(|m| m.modified()).ok().map(|m| (m, p.clone())));
        homes.clear();
    }
    for h in homes {
        for e in std::fs::read_dir(h).into_iter().flatten().flatten() {
            if let Ok(m) = std::fs::metadata(e.path().join("site.json")).and_then(|m| m.modified()) {
                all.push((m, e.path()));
            }
        }
    }
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    let called = |p: &Path| crate::text::loose(&p.file_name().unwrap_or_default().to_string_lossy());
    let hit = all.iter().find(|(_, p)| want.is_empty() || name.contains(['\\', '/']) || called(p).contains(&want) || want.contains(&called(p)));
    let Some((_, dir)) = hit else {
        let names = all.iter().take(12).map(|x| x.1.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect::<Vec<_>>().join(", ");
        return Err(if names.is_empty() { "No website has been made yet. Make one with site_make.".into() } else { format!("There is no site “{name}”. There are: {names}") });
    };
    let site: Site = std::fs::read(dir.join("site.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("The site's site.json cannot be read.")?;
    let print = *blake3::hash(file_of(&site, &placed).as_bytes()).as_bytes();
    Ok(Kept { site, dir: dir.clone(), task: 0, print })
}

pub(super) fn site_change(call_id: &str, a: &Value) -> Result<String, String> {
    const NAME: &str = "site_change";
    let k = take(s(a, "site"))?;
    let only_open = ["section", "text", "design", "color", "name", "old", "new"].iter().all(|x| s(a, x).trim().is_empty()) && !b_(a, "remove");
    if only_open {
        show(&k.site, Some(&k.dir), true);
        let r = format!("The site is open in the browser. Its text:\n{}", k.site.text);
        *LAST.guard() = Some(k);
        return Ok(r);
    }
    let (mut site, did) = changed(&k.site, a)?;
    if !untouched(&k) {
        ask(call_id, NAME, a)?;
    }
    let task = crate::undo::task();
    for f in ["index.html", "site.json"] {
        let p = k.dir.join(f);
        if let Some(backup) = crate::undo::backup(&p) {
            crate::undo::record(&describe(NAME, a).0, crate::undo::Op::Overwrote { path: p, backup });
        }
    }
    let (text, gone) = settle(&site.text, &k.dir);
    site.text = text;
    let print = write(&k.dir, &site)?;
    let r = told(&site, &k.dir, &gone, &format!("Changed: {did}."));
    show(&site, Some(&k.dir), true);
    *LAST.guard() = Some(Kept { site, dir: k.dir, task, print });
    Ok(r)
}

// ---- the preview ----

struct View {
    site: Site,
    dir: Option<PathBuf>,
    v: u64,
    done: bool,
    /// Nobody has seen it yet: the words are written before the eyes of the one who opens it.
    new: bool,
}
struct Server {
    port: u16,
    key: String,
}
static VIEW: Mutex<Option<View>> = Mutex::new(None);
static TURN: Condvar = Condvar::new();
static SERVER: Mutex<Option<Server>> = Mutex::new(None);
static OPEN: AtomicUsize = AtomicUsize::new(0);
static SEEN: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn address() -> Result<String, String> {
    let mut g = SERVER.guard();
    if g.is_none() {
        let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = l.local_addr().map_err(|e| e.to_string())?.port();
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| e.to_string())?;
        let key: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let k = key.clone();
        std::thread::Builder::new().name("foolmoon-site".into()).spawn(move || {
            for c in l.incoming().flatten() {
                if OPEN.load(Ordering::Relaxed) > 24 {
                    continue;
                }
                OPEN.fetch_add(1, Ordering::Relaxed);
                let k = k.clone();
                let done = std::thread::Builder::new().name("foolmoon-site-page".into()).spawn(move || {
                    let _ = serve(c, port, &k);
                    OPEN.fetch_sub(1, Ordering::Relaxed);
                });
                if done.is_err() {
                    OPEN.fetch_sub(1, Ordering::Relaxed);
                }
            }
        }).map_err(|e| e.to_string())?;
        *g = Some(Server { port, key });
    }
    let sv = g.as_ref().ok_or("no server")?;
    Ok(format!("http://127.0.0.1:{}/{}/", sv.port, sv.key))
}

/// Puts the page in the preview, and opens the preview when nobody has it open.
fn show(site: &Site, dir: Option<&Path>, done: bool) {
    {
        let mut g = VIEW.guard();
        let new = g.as_ref().is_none_or(|v| v.site.name != site.name);
        if g.as_ref().is_some_and(|v| v.site == *site && v.done == done && v.dir.as_deref() == dir) && watched() {
            return;
        }
        let v = g.as_ref().map_or(0, |v| v.v) + 1;
        *g = Some(View { site: site.clone(), dir: dir.map(Path::to_path_buf).or_else(|| g.as_ref().filter(|_| !new).and_then(|v| v.dir.clone())), v, done, new });
    }
    TURN.notify_all();
    if cfg!(test) || watched() || crate::perms::refused("open_url").is_some() {
        return;
    }
    // it is being opened: not a second time while the browser starts
    *SEEN.guard() = Some(std::time::Instant::now() + Duration::from_secs(12));
    let Ok(a) = address() else { return };
    // a trial watches the page itself
    #[cfg(debug_assertions)]
    if let Ok(f) = std::env::var("FOOLMOON_SITE_AT") {
        let _ = std::fs::write(f, &a);
        return;
    }
    let _ = crate::shell::open_web(&a);
}
/// A browser asks for news of the page all the time, half a minute apart at most.
fn watched() -> bool {
    SEEN.guard().is_some_and(|t| t > std::time::Instant::now() || t.elapsed() < Duration::from_secs(3))
}

fn serve(c: TcpStream, port: u16, key: &str) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(10)))?;
    c.set_write_timeout(Some(Duration::from_secs(20)))?;
    let mut head = Vec::new();
    let mut buf = [0u8; 2048];
    let mut c = c;
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = c.read(&mut buf)?;
        if n == 0 || head.len() > 16_384 {
            return Ok(());
        }
        head.extend_from_slice(&buf[..n]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let host = lines.find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("host")).map(|x| x.1.trim().to_string())).unwrap_or_default();
    let mut say = |code: &str, kind: &str, csp: &str, body: &[u8]| -> std::io::Result<()> {
        write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: {csp}\r\n\r\n", body.len())?;
        c.write_all(body)?;
        c.flush()
    };
    const SHUT: &str = "default-src 'none';frame-ancestors 'none'";
    let at = first.get(1).copied().unwrap_or("");
    let rest = at.strip_prefix('/').and_then(|p| p.strip_prefix(key)).and_then(|p| p.strip_prefix('/'));
    let (Some(rest), true, true) = (rest, first.first() == Some(&"GET"), host == format!("127.0.0.1:{port}")) else {
        return say("404 Not Found", "text/plain", SHUT, b"");
    };
    let (what, query) = rest.split_once('?').unwrap_or((rest, ""));
    if what.is_empty() {
        let mut n = [0u8; 16];
        let _ = getrandom::fill(&mut n);
        let nonce: String = n.iter().map(|x| format!("{x:02x}")).collect();
        let Some(html) = preview(&nonce) else { return say("404 Not Found", "text/plain", SHUT, b"") };
        *SEEN.guard() = Some(std::time::Instant::now() + Duration::from_secs(4));
        return say("200 OK", "text/html; charset=utf-8", &format!("default-src 'none';img-src 'self' data:;style-src 'unsafe-inline';font-src data:;script-src 'nonce-{nonce}';connect-src 'self';base-uri 'none';form-action 'none';frame-ancestors 'none'"), html.as_bytes());
    }
    if what == "live" {
        let have: u64 = query.strip_prefix("v=").and_then(|v| v.parse().ok()).unwrap_or(0);
        let until = std::time::Instant::now() + Duration::from_secs(25);
        *SEEN.guard() = Some(until);
        let mut g = VIEW.guard();
        while g.as_ref().is_some_and(|v| v.v == have) {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            g = TURN.wait_timeout(g, left).map_or_else(|e| e.into_inner().0, |x| x.0);
        }
        let body = g.as_ref().map(|v| { let p = build(&v.site, &shown); json!({"v": v.v, "done": v.done, "look": look(&v.site), "title": p.title, "html": p.body}) }).unwrap_or(json!({"v": have}));
        drop(g);
        *SEEN.guard() = Some(std::time::Instant::now() + Duration::from_secs(4));
        return say("200 OK", "application/json", SHUT, body.to_string().as_bytes());
    }
    // a picture of the site, and nothing else of the PC
    let dir = VIEW.guard().as_ref().and_then(|v| v.dir.clone());
    let pic = what.strip_prefix("images/").filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') && !n.starts_with('.')).zip(dir).map(|(n, d)| d.join("images").join(n));
    let kind = pic.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).filter(|e| PICTURES.contains(&e.as_str()));
    match (pic.and_then(|p| std::fs::read(p).ok()), kind) {
        (Some(b), Some(k)) => say("200 OK", &format!("image/{}", if k == "jpg" { "jpeg" } else { &k }), SHUT, &b),
        _ => say("404 Not Found", "text/plain", SHUT, b""),
    }
}
/// While it is being written a picture still has its place on the PC: it is shown once it has been brought in.
fn shown(f: &str) -> Option<String> {
    placed(f)
}
/// What cannot change without the page being loaded again.
fn look(s: &Site) -> String {
    format!("{} {} {}", s.name, look_of(s).name, s.color)
}
fn preview(nonce: &str) -> Option<String> {
    let mut g = VIEW.guard();
    let v = g.as_mut()?;
    let p = build(&v.site, &shown);
    let first = std::mem::take(&mut v.new);
    Some(format!(
        "<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><link rel=\"icon\" href=\"data:,\"><title>{}</title><style>\n{}\n</style></head><body data-design=\"{}\" data-seed=\"{}\" data-v=\"{}\" data-look=\"{}\" data-show=\"{}\">{}<script type=\"text/plain\" id=\"plain\">{}</script><script nonce=\"{nonce}\">{MOVES}</script><script nonce=\"{nonce}\">{LIVE}</script></body></html>",
        p.lang, esc(&p.title), p.style, p.design, p.seed, v.v, esc(&look(&v.site)), u8::from(first), p.body, p.body.replace("</script", "<\\/script")
    ))
}

// ---- as it is being written ----

thread_local! { static WORK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
static SENT: Mutex<(usize, Option<std::time::Instant>)> = Mutex::new((0, None));

/// Work the user asked for, on this thread: only then does a page come up while the model is still writing (an exam asks models too).
pub(crate) struct Work;
impl Work {
    pub(crate) fn begin() -> Self {
        WORK.set(true);
        *SENT.guard() = (0, None);
        Self
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        WORK.set(false);
        // a page that was begun and never made goes back to what there is
        let last = LAST.guard().as_ref().map(|k| (k.site.clone(), k.dir.clone()));
        let begun = VIEW.guard().as_ref().is_some_and(|v| !v.done);
        if let (true, Some((s, d))) = (begun, last) {
            show(&s, Some(&d), true);
        }
    }
}
/// An unfinished call, made whole: what of it has come so far.
fn so_far(args: &str) -> Option<Value> {
    let (mut inside, mut esc, mut deep) = (false, false, Vec::new());
    for c in args.chars() {
        match c {
            _ if esc => esc = false,
            '\\' if inside => esc = true,
            '"' => inside = !inside,
            '{' if !inside => deep.push('}'),
            '[' if !inside => deep.push(']'),
            '}' | ']' if !inside => { deep.pop(); }
            _ => {}
        }
    }
    let end: String = deep.iter().rev().collect();
    let mut s = args.to_string();
    if inside {
        // a sign written out in letters that is not all there yet
        if let Some(i) = s.rfind("\\u").filter(|i| s.len() - i < 6) {
            s.truncate(i);
        } else if esc {
            s.pop();
        }
        s.push('"');
    }
    ["", ":\"\"", "\"\"", "null"].iter().find_map(|m| serde_json::from_str(&format!("{s}{m}{end}")).ok()).or_else(|| serde_json::from_str(&format!("{}{end}", s.trim_end().trim_end_matches(','))).ok())
}
/// A call to one of the tools here is coming in: what is there of the page is shown at once. Nothing is written to the disk.
pub(crate) fn coming(name: &str, args: &str) {
    if !WORK.get() || !matches!(name, "site_make" | "site_change") {
        return;
    }
    {
        let mut g = SENT.guard();
        if g.0 == args.len() || g.1.is_some_and(|t| t.elapsed() < Duration::from_millis(140)) {
            return;
        }
        *g = (args.len(), Some(std::time::Instant::now()));
    }
    let a = json!({});
    if crate::perms::refused(name).is_some() || crate::guard::needs_ok(name, &a) || crate::perms::must_ask(name, &a) {
        return;
    }
    let Some(a) = so_far(args) else { return };
    // the last line is still being written, and half of "**" or of a link is none
    if name == "site_make" {
        let mut site = from_args(&a);
        let (top, parts) = read(&site.text);
        if top.title.is_empty() || (parts.is_empty() && top.paras.is_empty()) {
            return;
        }
        // which design it is must not change with every word
        let begun = VIEW.guard().as_ref().filter(|v| !v.done && v.site.name == site.name).map(|v| (v.site.design.clone(), v.site.color.clone()));
        if let Some((d, c)) = begun.filter(|_| s(&a, "design").is_empty()) {
            (site.design, site.color) = (d, c);
        }
        show(&site, None, false);
    } else if !s(&a, "text").is_empty() && !s(&a, "section").is_empty() {
        if let Ok((site, _)) = take(s(&a, "site")).and_then(|k| changed(&k.site, &a)) {
            show(&site, None, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAFE: &str = "# Sabah **kavrulan** kahve\nHer gün 07.00'de açılan küçük bir mahalle kahvecisi.\n[Menüye bak](#menu)\n\n## Menü 🍰\n- Filtre kahve: Etiyopya, günlük | 90 TL\n- **Flat white** — çift shot 120 TL\n- Limonlu kek (85 ₺)\n\n## Nasıl çalışıyoruz\n1. Seçiyoruz: çiftlikten\n2. Kavuruyoruz: her sabah\n\n## Sık sorulanlar\n### Köpekle gelinir mi?\nEvet.\n### Süt yerine ne var?\nYulaf ve badem.\n\n## Sayılarla\n- 1987: ilk dükkan\n- %100: yerli süt\n\n> \"Mahallenin en iyi kahvesi.\" — Ayşe\n\n## Bir söz\n> \"Mahallenin en iyi kahvesi burada.\" — Ayşe\n\n## İletişim\n- Telefon: 0212 555 44 33\n- WhatsApp: 0532 111 22 33\n- E-posta: merhaba@ornek.com\n- Adres: Çınar Sokak 4, Kadıköy";

    #[test]
    fn words_become_the_parts_they_are() {
        let (top, p) = read(CAFE);
        assert_eq!(top.title, "Sabah kavrulan kahve");
        let k: Vec<Kind> = p.iter().map(kind_of).collect();
        assert_eq!(k, [Kind::Menu, Kind::Steps, Kind::Faq, Kind::Numbers, Kind::Quote, Kind::Contact]);
        assert_eq!(p[0].title, "Menü");
        assert_eq!(p[0].items[0], Item { title: "Filtre kahve".into(), text: "Etiyopya, günlük".into(), price: "90 TL".into() });
        assert_eq!(p[0].items[1], Item { title: "Flat white".into(), text: "çift shot".into(), price: "120 TL".into() });
        assert_eq!((p[0].items[2].title.as_str(), p[0].items[2].price.as_str()), ("Limonlu kek", "85 ₺"));
        assert_eq!((p[4].quote.as_str(), p[4].by.as_str()), ("Mahallenin en iyi kahvesi burada.", "Ayşe"));
        assert_eq!(suits(CAFE), "atelier");
        // a table, a fence and a page of HTML say the same
        let (_, t) = read("```markdown\n# A\n## Menu\n| Name | Price |\n|---|---|\n| Tea | $2 |\n| Cake | $4 |\n```");
        assert_eq!((kind_of(&t[0]), t[0].items.len(), t[0].items[0].price.as_str()), (Kind::Menu, 2, "$2"));
        let (h, t) = read("<html><head><title>x</title></head><body><h1>Hi</h1><p>There</p><script>alert(1)</script><section><h2>What</h2><ul><li>One: first</li><li>Two: second</li></ul></section></body></html>");
        assert_eq!((h.title.as_str(), h.paras[0].as_str(), t.len(), t[0].items.len()), ("Hi", "There", 1, 2));
    }

    #[test]
    fn nothing_in_the_words_can_run() {
        let bad = "# <script>alert(1)</script>\n<img src=x onerror=alert(1)> [x](javascript:alert(1)) [y](https://a.b/\"onmouseover=1)\n## \"><b>\n- a\" onclick=\"x: <i>b</i> | 5 TL\n![\" onerror=\"x](images/a.png)";
        for d in DESIGNS {
            let h = build(&Site { name: "<b>".into(), design: (*d).into(), color: String::new(), text: bad.into() }, &placed).body;
            assert!(!h.contains("<script") && !h.contains("<img src=x") && !h.contains("javascript:") && !h.contains("<i>") && !h.contains("\" onerror") && !h.contains("\" onclick") && !h.contains("\"onmouseover"), "{d}: {h}");
        }
        let f = file_of(&Site { name: "A".into(), text: CAFE.into(), ..Site::default() }, &placed);
        assert!(f.contains("href=\"tel:02125554433\"") && f.contains("https://wa.me/905321112233") && f.contains("mailto:merhaba@ornek.com") && f.contains("lang=\"tr\""));
        assert!(!f.contains("url(fonts/"));
    }

    #[test]
    fn letters_can_be_read_in_every_colour() {
        for (n, c) in COLORS {
            let c = rgb(c).unwrap();
            for l in LOOKS {
                assert!(contrast(ink_of(c, rgb(l.paper).unwrap()), rgb(l.paper).unwrap()) >= 4.5, "{n} on {}", l.name);
            }
        }
        assert_eq!(color_of("koyu yeşil"), Some(hex(mixed(rgb("#2f8a55").unwrap(), [0.; 3], 0.35))));
        assert_eq!(color_of("#C33"), Some("#cc3333".into()));
        assert_eq!(color_of("maviye"), Some("#2b6be4".into()));
        assert_eq!(color_of("güzel"), None);
        assert_eq!(design_of("gazete gibi"), Some("paper"));
    }

    #[test]
    fn one_part_changes_and_the_rest_stays() {
        let s0 = Site { name: "Kahve".into(), design: "atelier".into(), color: String::new(), text: CAFE.into() };
        let c = |a: Value| changed(&s0, &a);
        let (n, _) = c(json!({"section": "menu", "text": "- Çay: demli | 30 TL"})).unwrap();
        let (_, p) = read(&n.text);
        assert_eq!((p.len(), p[0].title.as_str(), p[0].items.len(), p[1].items.len()), (6, "Menü", 1, 2));
        let (n, _) = c(json!({"section": "Ekip", "text": "- Can: kavurur\n- Ece: yapar"})).unwrap();
        assert_eq!(read(&n.text).1.iter().map(|p| p.title.clone()).collect::<Vec<_>>()[4..], ["Bir söz", "Ekip", "İletişim"]);
        let (n, _) = c(json!({"section": "Sayılarla", "remove": true})).unwrap();
        assert_eq!(read(&n.text).1.len(), 5);
        let (n, _) = c(json!({"section": "top", "text": "Yeni bir cümle."})).unwrap();
        assert_eq!((read(&n.text).0.title.as_str(), read(&n.text).0.paras[0].as_str()), ("Sabah kavrulan kahve", "Yeni bir cümle."));
        let (n, _) = c(json!({"old": "0212 555 44 33", "new": "0216 1"})).unwrap();
        assert!(n.text.contains("0216 1") && !n.text.contains("0212"));
        assert!(c(json!({"section": "yok", "remove": true})).unwrap_err().contains("Menü"));
        assert!(c(json!({"old": "olmayan", "new": "x"})).is_err() && c(json!({"text": "yalnız"})).unwrap_err().contains("section"));
        assert_eq!(c(json!({"design": "gazete", "color": "mavi"})).unwrap().0.design, "paper");
    }

    #[test]
    fn an_unfinished_call_shows_what_is_there() {
        assert_eq!(so_far("{\"name\":\"Kah").unwrap()["name"], "Kah");
        assert_eq!(so_far("{\"name\":\"Kahve\",\"text\":\"# A\\nB\\").unwrap()["text"], "# A\nB");
        assert_eq!(so_far("{\"name\":\"Kahve\",\"text\":\"a \\u01").unwrap()["text"], "a ");
        for a in ["{\"name\":\"x\",", "{\"name\":\"x\",\"te", "{\"name\":\"x\",\"text\"", "{\"name\":\"x\",\"text\":", "{\"name\":\"x\"}"] {
            assert_eq!(so_far(a).unwrap()["name"], "x", "{a}");
        }
    }

    #[test]
    fn a_site_is_made_changed_and_seen() {
        let d = std::env::temp_dir().join(format!("fm-site-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Bir Foto.png"), b"png").unwrap();
        let text = format!("{CAFE}\n\n## Dükkan\n![Tezgâh]({})\n![yok](C:\\yok.png)", d.join("Bir Foto.png").display());
        let r = run("t", "site_make", &json!({"name": "Çınar Kahve", "text": text, "folder": d.to_string_lossy()})).unwrap();
        assert!(r.contains("C:\\yok.png") && r.contains("0212 555 44 33"), "{r}");
        let site = d.join("Çınar Kahve");
        assert!(site.join("index.html").is_file() && site.join("images").join("bir-foto.png").is_file());
        // seen in the preview, by the one who has the address and by nobody else
        let at = address().unwrap();
        let (host, key) = at.trim_start_matches("http://").trim_end_matches('/').split_once('/').unwrap();
        let get = |path: String, host_said: &str| {
            let mut c = TcpStream::connect(host).unwrap();
            write!(c, "GET {path} HTTP/1.1\r\nHost: {host_said}\r\n\r\n").unwrap();
            let mut out = Vec::new();
            c.read_to_end(&mut out).unwrap();
            String::from_utf8_lossy(&out).into_owned()
        };
        assert!(get(format!("/{key}/"), host).contains("Çınar Kahve"));
        assert!(get(format!("/{key}/images/bir-foto.png"), host).ends_with("png"));
        for (p, h) in [("/".to_string(), host), (format!("/{key}/"), "evil.example"), (format!("/{key}/images/../site.json"), host), (format!("/{key}/images/..%5Csite.json"), host), (format!("/{key}/site.json"), host)] {
            assert!(get(p.clone(), h).starts_with("HTTP/1.1 404"), "{p}");
        }
        run("t", "site_change", &json!({"section": "Bir söz", "text": "> \"Yine geleceğim, söz.\" — Can"})).unwrap();
        let news: Value = serde_json::from_str(get(format!("/{key}/live?v=0"), host).split_once("\r\n\r\n").unwrap().1).unwrap();
        assert!(news["html"].as_str().unwrap().contains("Yine geleceğim"));
        assert!(std::fs::read_to_string(site.join("index.html")).unwrap().contains("Yine geleceğim"));
        // the same name is another site another time; what a hand has changed is asked about
        std::fs::write(site.join("index.html"), "elle").unwrap();
        assert!(run("t", "site_change", &json!({"color": "mavi"})).is_err() && std::fs::read_to_string(site.join("index.html")).unwrap() == "elle");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A page written as a model writes it, for a browser to watch: FOOLMOON_LIVE is the file the address goes into.
    #[test]
    #[ignore]
    fn a_page_is_written_before_the_eyes() {
        let to = std::env::var("FOOLMOON_LIVE").unwrap();
        let text = std::fs::read_to_string(format!("{to}.md")).unwrap();
        let d = std::env::temp_dir().join(format!("fm-live-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        crate::guard::new_turn();
        let work = Work::begin();
        let args = json!({"name": "Çınar Kahve", "design": "atelier", "text": text, "folder": d.to_string_lossy()});
        let whole = args.to_string();
        let pace = std::env::var("FOOLMOON_PACE").ok().and_then(|v| v.parse().ok()).unwrap_or(9usize);
        let ends: Vec<usize> = whole.char_indices().map(|x| x.0).step_by(pace).collect();
        for (n, i) in ends.into_iter().enumerate() {
            coming("site_make", &whole[..i]);
            if VIEW.guard().is_some() && n % 40 == 0 {
                std::fs::write(&to, address().unwrap()).unwrap();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        run("t", "site_make", &args).unwrap();
        std::thread::sleep(Duration::from_secs(5));
        for a in [json!({"section": "Menü", "text": "- Filtre kahve: Kenya, bu haftanın çekirdeği | 95 TL\n- Kedi dili: bademli | 60 TL\n- Limonlu kek: Ece'nin annesinin tarifi | 85 TL"}), json!({"section": "Söz", "remove": true}), json!({"color": "koyu yeşil"})] {
            run("t", "site_change", &a).unwrap();
            std::thread::sleep(Duration::from_secs(5));
        }
        drop(work);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Every design with a page of its own, to be looked at: FOOLMOON_SITES is the folder they go to.
    #[test]
    #[ignore]
    fn sites_to_look_at() {
        let to = PathBuf::from(std::env::var("FOOLMOON_SITES").unwrap());
        for f in std::fs::read_dir(to.join("words")).unwrap().flatten() {
            let text = std::fs::read_to_string(f.path()).unwrap();
            let (first, rest) = text.split_once('\n').unwrap();
            let v: Vec<&str> = first.split('|').map(str::trim).collect();
            let site = Site { name: v[0].into(), design: v[1].into(), color: color_of(v[2]).unwrap_or_default(), text: rest.into() };
            std::fs::write(to.join(f.path().with_extension("html").file_name().unwrap()), file_of(&site, &|p| Some(p.to_string()))).unwrap();
        }
    }
}
