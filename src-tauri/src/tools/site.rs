//! Websites MoonAgent makes, and changes while the user watches.
//!
//! A model gives only the words, as Markdown; which kind of section they make and how all of it looks is known here (../../site).
//! What comes out is one file that opens anywhere, with nothing fetched from anywhere. A preview on this PC shows the page while
//! it is still being written: the model's words arrive there as they come, with a pointer where the work is going on.

mod form;
mod set;

use super::*;
use form::Form;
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
    said: &'static [&'static str],
}
const LOOKS: &[Look] = &[
    Look { name: "noir", css: include_str!("../../site/noir.css"), color: "#ff5a36", paper: "#141110", said: &[] },
    Look { name: "paper", css: include_str!("../../site/paper.css"), color: "#a92a1c", paper: "#f1ede2", said: &["gazete", "newspaper"] },
    Look { name: "poster", css: include_str!("../../site/poster.css"), color: "#e8402c", paper: "#f4efe4", said: &["afis"] },
    Look { name: "atelier", css: include_str!("../../site/atelier.css"), color: "#c25a36", paper: "#f3e9da", said: &["kemerli", "arched"] },
    Look { name: "plan", css: include_str!("../../site/plan.css"), color: "#3d8bff", paper: "#142235", said: &["teknik cizim", "technical drawing", "blueprint"] },
    Look { name: "scene", css: include_str!("../../site/scene.css"), color: "#e8674a", paper: "#26405c", said: &["manzara", "landscape", "gokyuzu"] },
];
/// Put together for this one site (site/form.rs), as nearly all of them are.
const OWN: Look = Look { name: "own", css: include_str!("../../site/own.css"), color: "#d8432b", paper: "#faf5eb", said: &[] };
#[cfg(test)]
const DESIGNS: &[&str] = &["noir", "paper", "poster", "atelier", "plan", "scene"];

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
    /// The other colour that was named beside it: "#rrggbb", or "none" for black, white and grey, with which nothing else goes.
    #[serde(skip_serializing_if = "String::is_empty")]
    second: String,
    /// How it should look, in the words it was asked for with, and what was made of them (form.rs).
    style: String,
    form: String,
    /// Rules of its own that came with a change: what the rest cannot do.
    css: String,
    /// What was set by hand on the page (set.rs), part by part.
    #[serde(skip_serializing_if = "set::Sets::is_empty")]
    sets: set::Sets,
    /// The page as it was written: a newer FoolMoon would write the same site a little differently, and that is nobody's work on it.
    #[serde(skip_serializing_if = "String::is_empty")]
    print: String,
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
/// A change waits for the user's yes in FoolMoon, which the page says.
static ASKS: AtomicBool = AtomicBool::new(false);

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
    let exact = |plain: bool| words.iter().rev().find_map(|w| COLORS.iter().find(|(n, c)| w == n && (plain || !plain_color(c))));
    // ("kırmızı ve siyah" is a red site on black)
    let c = exact(false).or_else(|| exact(true)).or_else(|| words.iter().rev().find_map(|w| COLORS.iter().find(|(n, _)| n.len() > 3 && w.starts_with(n))))?;
    let c = rgb(c.1)?;
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    Some(hex(if has(&["koyu", "dark", "deep"]) { mixed(c, [0.; 3], 0.35) } else if has(&["acik", "light", "pastel", "soft"]) { mixed(c, [255.; 3], 0.4) } else { c }))
}

/// Of two colours that are named, the one that is not the main one ("siyah ve kırmızı"). None when only one is.
fn second_of(said: &str) -> Option<String> {
    let main = color_of(said)?;
    let l = crate::text::loose(said);
    let mut all: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter_map(|w| COLORS.iter().find(|(n, _)| w == *n).map(|c| c.1)).collect();
    all.sort_unstable();
    all.dedup();
    if all.len() < 2 {
        return None;
    }
    Some(all.iter().rev().find(|c| **c != main && !plain_color(c)).map_or("none", |c| c).to_string())
}
/// Black, white and grey.
fn plain_color(c: &str) -> bool {
    rgb(c).is_some_and(|c| c.iter().copied().fold(0., f64::max) - c.iter().copied().fold(255., f64::min) <= 40.)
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
    if site.design == OWN.name {
        return &OWN;
    }
    LOOKS.iter().find(|l| l.name == site.design).unwrap_or(&LOOKS[0])
}
/// The sites made before, newest first, without the one in `not`.
fn before(not: Option<&Path>) -> Vec<Site> {
    let Ok(docs) = documents() else { return Vec::new() };
    if cfg!(test) && std::env::var_os("FOOLMOON_SITES").is_none() {
        return Vec::new();
    }
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = ["Siteler", "Sites"].iter().filter_map(|h| std::fs::read_dir(docs.join(h)).ok()).flatten().flatten().map(|e| e.path()).filter(|p| Some(p.as_path()) != not)
        .filter_map(|p| Some((std::fs::metadata(p.join("site.json")).and_then(|m| m.modified()).ok()?, p))).collect();
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    all.iter().take(5).filter_map(|(_, p)| serde_json::from_slice(&std::fs::read(p.join("site.json")).ok()?).ok()).collect()
}
/// Gives a site its look: a ready design when one was named, and else one of its own.
fn dress(site: &mut Site, before: &[Site], now: Option<&Form>) {
    let about = format!("{} {}", site.name, site.text.chars().take(400).collect::<String>());
    let forms: Vec<Form> = before.iter().filter(|s| s.design == OWN.name).map(|s| Form::read(&s.form)).collect();
    let ready = design_of(&site.style);
    site.design = ready.unwrap_or(OWN.name).into();
    // a colour by itself changes the colours, and nothing else
    let stays = now.filter(|_| color_of(&site.style).is_some() && !form::speaks(&site.style) && !form::wants_other(&site.style));
    site.form = stays.cloned().unwrap_or_else(|| form::choose(&site.style, &about, &forms, now)).text();
    if let Some(c) = second_of(&site.style) {
        site.second = c;
    }
    if site.color.is_empty() {
        site.color = ready.map(|_| String::new()).unwrap_or_else(|| form::color(&site.style, &about, &before.iter().map(|s| s.color.clone()).collect::<Vec<_>>()));
    }
}
/// The rules of `css` that stand by themselves, each with its selector.
fn each_rule(css: &str) -> Vec<(&str, &str)> {
    let (mut out, mut from, mut deep) = (Vec::new(), 0, 0);
    for (i, c) in css.char_indices() {
        match c {
            '{' => deep += 1,
            '}' => {
                deep -= 1;
                if deep == 0 {
                    let whole = &css[from..=i];
                    out.push((whole.split('{').next().unwrap_or("").trim(), whole));
                    from = i + 1;
                }
            }
            _ => {}
        }
    }
    out
}
/// A button is called .btn here, whatever a model calls it.
fn our_names(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(i) = rest.find('{') {
        let (sel, tail) = rest.split_at(i);
        let end = tail.find('}').map_or(tail.len(), |e| e + 1);
        let mut s = sel.to_string();
        for w in ["a.button", ".button", ".cta", "button"] {
            let mut from = 0;
            while let Some(at) = s[from..].find(w).map(|x| x + from) {
                let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '#');
                let alone = !s[..at].ends_with(part) && !s[at + w.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
                if alone {
                    s.replace_range(at..at + w.len(), ".btn");
                }
                from = at + if alone { 4 } else { w.len() };
            }
        }
        out.push_str(&s);
        out.push_str(&tail[..end]);
        rest = &tail[end..];
    }
    out + rest
}
/// The selectors of `css` that nothing on the page answers to: rules for them would change nothing, and be told as done.
fn meets_nothing(css: &str, body: &str) -> Vec<String> {
    let has = |t: &str| match t.chars().next() {
        Some('#') => body.contains(&format!("id=\"{}\"", &t[1..])),
        Some('.') => body.split("class=\"").skip(1).any(|c| c.split('"').next().is_some_and(|c| c.split(' ').any(|x| x == &t[1..]))),
        _ => ["html", "body"].contains(&t) || body.contains(&format!("<{t}>")) || body.contains(&format!("<{t} ")),
    };
    let known = |sel: &str| {
        // what stands in brackets (":not(.x)", "[data-x]") is not looked at
        let mut deep = 0;
        let plain: String = sel.chars().map(|c| match c { '(' | '[' => { deep += 1; ' ' } ')' | ']' => { deep -= 1; ' ' } _ if deep > 0 => ' ', c => c }).collect();
        plain.split(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~' | '*')).filter(|w| !w.is_empty()).all(|w| {
            let w = w.split(':').next().unwrap_or("");
            let cuts: Vec<usize> = w.char_indices().filter(|(i, c)| *i > 0 && matches!(c, '.' | '#')).map(|x| x.0).chain([w.len()]).collect();
            let mut from = 0;
            cuts.into_iter().all(|to| { let t = &w[from..to]; from = to; t.is_empty() || has(t) })
        })
    };
    each_rule(css).into_iter().map(|r| r.0).filter(|s| !s.starts_with('@') && !s.split(',').any(known)).map(str::to_string).collect()
}
fn on_top(selector: &str) -> bool {
    selector.split(',').any(|x| [".top", "#top", "section.top", "body .top"].contains(&x.trim()))
}
/// These rules without what was made of the opening and its picture.
fn without_top(css: &str) -> String {
    each_rule(css).into_iter().filter(|r| !(on_top(r.0) || r.0.contains(".art"))).map(|r| r.1.trim()).collect::<Vec<_>>().join("\n")
}
/// The model's rules, and what they need to be seen: a ground given to the opening lies under its picture, which then makes way.
fn seen_rules(css: &str) -> String {
    let covered = each_rule(css).iter().any(|(sel, r)| on_top(sel) && r.contains("background") && !r.contains("background:none"));
    format!("{css}{}", if covered { "\n.top .art>*{display:none}.top .art{background:none}" } else { "" })
}
/// What stands on the page, for the one who writes CSS for it.
fn bones(site: &Site) -> String {
    let parts = read(&site.text).1;
    let all = ids_of(&parts).iter().zip(&parts).map(|(id, p)| format!("#{id} ({})", match kind_of(p) { Kind::Contact => ".ways", _ if p.items.is_empty() => ".say", _ => ".items>li with h3, p, .price" })).collect::<Vec<_>>().join(", ");
    format!("Your rules win over the page's own. Colours: var(--bg) var(--ink) var(--acc) var(--on) var(--c3) var(--alt). The page: .bar (.name, nav a), .top (.art = the picture, .in with h1, .lead, .btn), {all}, .foot; every section also has the class .s, with header h2. Patterns are made of radial-gradient and repeating-linear-gradient with background-size, on ::before or ::after with position:absolute, inset:0 and pointer-events:none; also filter, mix-blend-mode, mask, shadows, @keyframes. No url()")
}
/// Rules out of a change, as far as they are only about looks: nothing that leaves the style sheet or fetches anything.
fn rules(css: &str) -> Result<String, String> {
    let css = css.trim().trim_start_matches("```css").trim_matches('`').trim();
    let low = css.to_ascii_lowercase();
    if ["<", "url(", "@import", "\\", "image-set", "expression("].iter().any(|x| low.contains(x)) {
        return Err("css takes only plain rules: no url(), @import, backslashes or tags.".into());
    }
    if !css.contains('{') || css.matches('{').count() != css.matches('}').count() {
        return Err("css is not whole: \"selector{property:value}\", with every { closed.".into());
    }
    Ok(css.to_string())
}
/// A design by its own name or by what people call it.
fn design_of(said: &str) -> Option<&'static str> {
    let l = crate::text::loose(said);
    let l = l.trim();
    if l.is_empty() {
        return None;
    }
    LOOKS.iter().find(|k| k.name == l).or_else(|| LOOKS.iter().find(|k| k.said.iter().any(|w| l.contains(w)))).map(|k| k.name)
}

/// Where each part is found on the page.
fn ids_of(parts: &[Part]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for p in parts {
        let mut id = slug(&p.title);
        while ids.contains(&id) || ["main", "plain", "top", "bar", "foot"].contains(&id.as_str()) {
            id.push_str("-2");
        }
        ids.push(id);
    }
    ids
}

/// How much of a row of six the `i`th of `n` boxes takes: rows of unlike halves and of three, and never a hole at the end.
fn box_of(i: usize, n: usize) -> usize {
    let mut left = n;
    let mut at = 0;
    for row in [[4, 2, 0], [2, 2, 2], [2, 4, 0], [3, 3, 0]].iter().cycle() {
        // four are two and two; one alone fills its row
        let row: &[usize] = match (left, row[2]) { (0, _) => break, (1, _) => &[6], (2 | 4, 2) => &[2, 4], (3, _) if at > 0 => &[2, 2, 2], (_, 0) => &row[..2], _ => row };
        if i < at + row.len() {
            return row[i - at];
        }
        (at, left) = (at + row.len(), left - row.len());
    }
    2
}

struct Page {
    /// What stands in <body>, before the scripts.
    body: String,
    style: String,
    title: String,
    about: String,
    lang: &'static str,
    /// What <body> says about the look.
    attrs: String,
}

/// `pic`: where a picture named in the words is found on the page; None leaves it out.
fn build(site: &Site, pic: &dyn Fn(&str) -> Option<String>) -> Page {
    let look = look_of(site);
    let form = Form::read(&site.form);
    let own = look.name == OWN.name;
    let (top, mut parts) = read(&site.text);
    parts.retain(|p| !(p.title.is_empty() && p.items.is_empty() && p.paras.is_empty()));
    let tr = turkish(&site.text);
    let say = |a: &'static str, b: &'static str| if tr { a } else { b };
    let name = if site.name.trim().is_empty() { top.title.clone() } else { no_emoji(&site.name) };
    let head = if top.title.is_empty() { name.clone() } else { top.title.clone() };
    let ids = ids_of(&parts);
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
    let turn = usize::from(blake3::hash(site.form.as_bytes()).as_bytes()[5]);
    for (n, ((p, id), kind)) in parts.iter().zip(&ids).zip(&kinds).enumerate() {
        let list = |f: &dyn Fn(&Item) -> String| -> String { format!("<ul class=\"items\">{}</ul>", p.items.iter().enumerate().map(|(n, i)| format!("<li{}>{}</li>", if own { format!(" style=\"--i:{n};--c:{}\"", box_of(n, p.items.len())) } else { String::new() }, f(i))).collect::<String>()) };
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
        // every other part stands on the second ground, beginning with the first or with the second
        let (second, way) = if own { (if (n + turn) % 2 == 1 { " on2" } else { "" }, format!(" data-v=\"{}\"", (n + turn / 2) % 3)) } else { ("", String::new()) };
        body.push_str(&format!("<section class=\"s s-{}{second}\" id=\"{id}\" data-part=\"{id}\"{way}{extra}>{inside}</section>", kind.class()));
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
            let used = if own { form.get("type") == "grotesk" } else { look.css.contains("Bricolage,") };
            css = css.replace(&format!("url(fonts/{n})"), &if used { format!("url(data:font/otf;base64,{})", crate::packs::b64(b)) } else { "local(\"-\")".into() });
        }
        css
    };
    let colors = if own { form::colors(&form, acc, &site.second) } else { format!(":root{{--acc:{};--on:{};--acci:{}}}\n", hex(acc), hex(on), hex(ink_of(acc, paper))) };
    let style = fonts(format!("@layer site{{\n{colors}{BASE}{}\n}}\n{}", look.css, rules(&site.css).map(|c| seen_rules(&c)).unwrap_or_default()));
    let about: String = lead.first().map(|l| bare(l)).unwrap_or_default().chars().take(180).collect();
    let title = if head == name { name } else { format!("{name} · {head}") };
    Page { body, style, title, about, lang: if tr { "tr" } else { "en" }, attrs: format!("data-design=\"{}\" data-seed=\"{}\"{}", look.name, &blake3::hash(format!("{}{}{}", site.name, look.name, site.form).as_bytes()).to_hex()[..12], if own { form.attrs() } else { String::new() }) }
}

/// The page that is kept: one file, nothing of it from elsewhere, and nothing in it that its words could run.
fn file_of(site: &Site, pic: &dyn Fn(&str) -> Option<String>) -> String {
    let p = build(site, pic);
    let sum = crate::packs::b64(&sha2::Sha256::digest(MOVES.as_bytes()));
    format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';img-src 'self' data: file:;style-src 'unsafe-inline';font-src data:;script-src 'sha256-{sum}';base-uri 'none';form-action 'none'\">\n<title>{}</title>\n<meta name=\"description\" content=\"{}\">\n<style>\n{}{}\n</style>\n</head>\n<body {}>\n{}\n<script>{MOVES}</script>\n</body>\n</html>\n",
        p.lang, esc(&p.title), esc(&p.about), p.style, set::css(&site.sets, site.design == OWN.name), p.attrs, p.body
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
/// The little coloured pictures a model strews over a text: gone, and where one stood for a word ("📍 Kadıköy") the word itself.
fn plain_marks(text: &str, tr: bool) -> String {
    let pic = |c: char| matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x2604 | 0x2607..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x20E3 | 0x200D);
    text.lines().map(|l| {
        if !l.contains(pic) {
            return l.to_string();
        }
        let (dash, rest) = l.trim_start().strip_prefix("- ").map_or(("", l.trim_start()), |r| ("- ", r));
        let word = match rest.chars().next() {
            Some('📍' | '🏠') => if tr { "Adres" } else { "Address" },
            Some('📞' | '☎' | '📱') => if tr { "Telefon" } else { "Phone" },
            Some('📧' | '✉') => if tr { "E-posta" } else { "Email" },
            _ => "",
        };
        let plain = rest.replace(pic, "").split_whitespace().collect::<Vec<_>>().join(" ");
        if word.is_empty() || plain.is_empty() { format!("{dash}{plain}") } else if plain.contains(": ") { format!("- {plain}") } else { format!("- {word}: {plain}") }
    }).collect::<Vec<_>>().join("\n")
}
fn settle(text: &str, dir: &Path) -> (String, Vec<String>) {
    let (mut out, mut gone) = (Vec::new(), Vec::new());
    // (kept where the user spoke of them, or writes with them)
    let said = crate::guard::words_said();
    let text = if said.to_lowercase().contains("emoji") || plain_marks(&said, true) != said.lines().collect::<Vec<_>>().join("\n") { text.to_string() } else { plain_marks(text, turkish(text)) };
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
    let print = blake3::hash(html.as_bytes());
    let kept = Site { print: print.to_hex().to_string(), ..site.clone() };
    paper::put(&dir.join("site.json"), serde_json::to_string_pretty(&kept).unwrap_or_default().as_bytes())?;
    paper::put(&dir.join("index.html"), html.as_bytes())?;
    Ok(*print.as_bytes())
}
/// The page as FoolMoon left it, for a site that was not made just now.
fn print_of(dir: &Path, site: &Site) -> [u8; 32] {
    let said = std::fs::read(dir.join("site.json")).ok().and_then(|b| serde_json::from_slice::<Site>(&b).ok()).and_then(|s| blake3::Hash::from_hex(s.print).ok());
    if let Some(p) = said {
        return *p.as_bytes();
    }
    // one from before that was kept: both files were written in the same moment, and the page not since
    let at = |f: &str| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok();
    let together = at("index.html").zip(at("site.json")).is_some_and(|(a, b)| a.duration_since(b).unwrap_or_else(|e| e.duration()) < Duration::from_secs(2));
    match std::fs::read(dir.join("index.html")) {
        Ok(b) if together => *blake3::hash(&b).as_bytes(),
        _ => *blake3::hash(file_of(site, &placed).as_bytes()).as_bytes(),
    }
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
    // "Yetişkin: 50 TL", "10:00 - 22:00", "20+ kedi", in a sentence or a list
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(|c: char| matches!(c, '-' | '–' | '(' | ')' | ',' | ';' | '*' | '.' | '|' | '"'))).filter(|w| !w.is_empty()).collect();
    for w in words.iter().filter(|w| (w.contains('@') && w.contains('.')) || w.to_uppercase().contains("XXX")) {
        if !crate::text::loose(&said).contains(&crate::text::loose(w)) && !out.iter().any(|o| o.contains(w)) {
            out.push(w.to_string());
        }
    }
    for (i, w) in words.iter().enumerate().filter(|x| x.1.starts_with(|c: char| c.is_ascii_digit() || "₺$€%".contains(c))) {
        let next = words.get(i + 1).copied().filter(|n| ["tl", "lira", "₺", "€", "$"].contains(&crate::text::loose(n).as_str()));
        let clock = w.split_once([':', '.']).filter(|(h, m)| !h.is_empty() && h.len() < 3 && m.len() == 2 && bare_digits(&format!("{h}{m}")).len() == h.len() + 2).map(|x| x.0);
        if next.is_none() && clock.is_none() && !w.contains(['₺', '$', '€', '%', '+']) {
            continue;
        }
        let d = clock.map_or_else(|| bare_digits(w), str::to_string);
        let known = said.split(|c: char| !c.is_ascii_digit()).any(|x| !x.is_empty() && x.trim_start_matches('0') == d.trim_start_matches('0')) || (d.len() > 2 && digits.contains(&d));
        let it = next.map_or(w.to_string(), |n| format!("{w} {n}"));
        if !known && !out.iter().any(|o| o.contains(&it)) {
            out.push(it);
        }
    }
    out.dedup();
    out.truncate(8);
    out
}
/// What a page still wants before it is good: said to the model that wrote it, which then puts it right before the user's eyes.
fn weak(site: &Site) -> Vec<String> {
    let (top, parts) = read(&site.text);
    let l = |s: &str| crate::text::loose(s).trim().to_string();
    let mut out = Vec::new();
    if l(&top.title).is_empty() || l(&top.title) == l(&site.name) {
        out.push("section \"top\": the headline is only the name; write a line that says what is special here (the name stands above it already)".to_string());
    }
    for p in &parts {
        if ["hakkimizda", "hakkinda", "biz kimiz", "neler var", "hizmetlerimiz", "hizmetler", "neden biz", "ozellikler", "about", "about us", "services", "our services", "features", "why us", "who we are"].contains(&l(&p.title).trim_matches(|c: char| !c.is_alphanumeric())) {
            out.push(format!("section \"{}\": such a title and text could stand on any site; give it another title and say something only this place could say", p.title));
        } else if p.items.len() > 2 && !p.counted && p.items.iter().filter(|i| i.text.is_empty() && i.price.is_empty()).count() * 2 > p.items.len() {
            out.push(format!("section \"{}\": bare words in a list; write each as \"- Name: a few words about it\"", p.title));
        }
    }
    out.truncate(4);
    let own = made_up(&site.text);
    if !own.is_empty() {
        out.push(format!("the user never gave these, take them out: {}", own.join(", ")));
    }
    out
}
fn told(site: &Site, dir: &Path, gone: &[String], what: &str) -> String {
    let (_, parts) = read(&site.text);
    let names = parts.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(" / ");
    let mut s = format!("{what} {}. Look: {}. Sections: {names}. The user sees it live in the browser, and can click a part there and say what should change. To change something call site_change with only what changes.", dir.join("index.html").display(), if site.design == OWN.name { &site.form } else { &site.design });
    if parts.len() < 3 {
        s.push_str(" It has few sections: add more with site_change (section = its title, text = its content) if you know enough to fill them.");
    }
    if !gone.is_empty() {
        s.push_str(&format!(" Left out, because there is no such picture on this PC: {}.", gone.join(", ")));
    }
    // a page just written is gone over once by the one who wrote it
    let poor = if what == "Made" { weak(site) } else { Vec::new() };
    if !poor.is_empty() {
        return format!("{s} NOT READY YET. Before you answer, write the page again with these put right, in one site_change call with only text = the whole page: {}. The rest stays as good as it is.", poor.iter().enumerate().map(|(i, p)| format!("{}) {p}", i + 1)).collect::<Vec<_>>().join("; "));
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
    let r = told(&site, &dir, &gone, if own { "Made again" } else { "Made" });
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
    let mut site = Site { name, color: color_of(s(a, "color")).unwrap_or_default(), style: bare([s(a, "style"), s(a, "design")].into_iter().find(|x| !x.is_empty()).unwrap_or("")), text, ..Site::default() };
    // the look a page began with, while it is written, is the one it is made with
    let task = crate::undo::task();
    let made = LAST.guard().as_ref().is_some_and(|k| k.task == task && k.site.name == site.name);
    let begun = VIEW.guard().as_ref().filter(|v| (!v.done || made) && v.site.name == site.name && v.site.style == site.style).map(|v| v.site.clone());
    match begun {
        Some(b) => {
            (site.design, site.form) = (b.design, b.form);
            if site.color.is_empty() {
                site.color = b.color;
            }
        }
        None => dress(&mut site, &before(None), None),
    }
    site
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
    let style = bare([s(a, "style"), s(a, "design")].into_iter().find(|x| !x.is_empty()).unwrap_or(""));
    if !style.is_empty() {
        if !form::speaks(&style) && !form::wants_other(&style) && color_of(&style).is_none() && design_of(&style).is_none() {
            return Err(format!("NOTHING was changed: there is no ready look for “{style}”. Make it yourself, now, with css in site_change. {}", bones(site)));
        }
        let now = Form::read(&n.form);
        let had = std::mem::replace(&mut n.style, style.clone());
        // another look altogether has another colour, too
        if color_of(&style).is_some() || !form::speaks(&style) {
            n.color.clear();
            n.second.clear();
        }
        // a site from before there were looks of its own gets one whole
        dress(&mut n, &before(None), (site.design == OWN.name).then_some(&now));
        if !had.is_empty() && design_of(&style).is_none() {
            n.style = format!("{had}, {style}");
        }
        let then = Form::read(&n.form);
        // a picture that was asked for is not left under a ground from an earlier wish, nor away
        if then.get("art") != now.get("art") {
            n.css = without_top(&n.css);
            n.sets.get_mut("top").map(|t| t.remove("pic"));
        }
        let new = form::differs(&now, &then);
        did.push(format!("look: {}", if site.design != n.design { n.design.clone() } else if new.is_empty() { format!("colour {}", n.color) } else { new }));
    }
    if !s(a, "css").is_empty() {
        let css = our_names(&rules(s(a, "css"))?);
        let none = meets_nothing(&css, &build(&n, &placed).body);
        if !none.is_empty() {
            return Err(format!("NOTHING was changed: there is no {} on the page. Write the css again with what is there. {}", none.join(" and no "), bones(&n)));
        }
        if n.css.len() + css.len() > 12_000 {
            return Err("There are too many css rules on this site already.".into());
        }
        n.css = format!("{}\n{css}", n.css).trim().to_string();
        did.push("css".into());
    }
    if !s(a, "color").is_empty() {
        n.color = color_of(s(a, "color")).ok_or("color is a name (red, kırmızı) or #rrggbb")?;
        n.second = second_of(s(a, "color")).or_else(|| second_of(&style)).unwrap_or_default();
        did.push(format!("color {}", n.color));
    }
    if !s(a, "name").is_empty() {
        n.name = bare(s(a, "name"));
        did.push(format!("name {}", n.name));
    }
    let mut b = blocks(&n.text);
    let titles = |b: &[(String, String)]| b.iter().skip(1).map(|x| x.0.clone()).collect::<Vec<_>>().join(" / ");
    let (old, new) = (s(a, "old"), s(a, "new"));
    // a part and what it becomes, in a few words: its title
    let title = bare(new.trim_start_matches('#'));
    if old.is_empty() && s(a, "text").is_empty() && !title.is_empty() && title.chars().count() < 80 {
        let w = crate::text::loose(&bare(s(a, "section").trim_start_matches('#')));
        if let Some(i) = b.iter().skip(1).position(|x| !w.is_empty() && crate::text::loose(&x.0) == w).map(|i| i + 1) {
            did.push(format!("“{}” is called “{title}” now", b[i].0));
            b[i].0 = title;
            n.text = joined(&b);
        }
    }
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
    let fixed = match w.as_str() { "bar" | "menu bar" | "ust cubuk" => "bar", "foot" | "footer" | "sayfanin alti" => "foot", "resim" | "picture" | "art" | "gorsel" | "image" => "top", _ if top => "top", _ => "" };
    if b_(a, "remove") && !fixed.is_empty() && at.is_none_or(|i| i == 0) {
        // the opening keeps its words: what goes is its picture, with the ground the model may have given it
        if fixed == "top" {
            n.css = without_top(&n.css);
        }
        n.sets.entry(fixed.to_string()).or_default().insert("pic".into(), "none".into());
        did.push(if fixed == "top" { "the picture at the top is gone".into() } else { format!("the {fixed} is gone") });
    } else if b_(a, "remove") {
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
    let print = print_of(dir, &site);
    Ok(Kept { site, dir: dir.clone(), task: 0, print })
}

pub(super) fn site_change(call_id: &str, a: &Value) -> Result<String, String> {
    const NAME: &str = "site_change";
    let k = take(s(a, "site"))?;
    let only_open = ["section", "text", "style", "css", "design", "color", "name", "old", "new"].iter().all(|x| s(a, x).trim().is_empty()) && !b_(a, "remove");
    if only_open {
        show(&k.site, Some(&k.dir), true);
        let r = format!("The site is open in the browser. Its text:\n{}", k.site.text);
        *LAST.guard() = Some(k);
        return Ok(r);
    }
    let (mut site, did) = changed(&k.site, a)?;
    // what was set by hand on a part goes with it when its title changes
    let (was, now) = (ids_of(&read(&k.site.text).1), ids_of(&read(&site.text).1));
    if was.len() == now.len() {
        site.sets = std::mem::take(&mut site.sets).into_iter().map(|(id, v)| (was.iter().position(|w| *w == id && !now.contains(&id)).map_or(id, |i| now[i].clone()), v)).collect();
    }
    // what only sounds like a change is not told as one
    if file_of(&site, &placed) == file_of(&k.site, &placed) {
        return Err(format!("NOTHING on the page changed ({did}): it looks exactly as before, so do not say it is done. Do what the user asked in another way, now, for the look with css. {}", bones(&k.site)));
    }
    if !untouched(&k) {
        ASKS.store(true, Ordering::Relaxed);
        let may = ask(call_id, NAME, a);
        ASKS.store(false, Ordering::Relaxed);
        may?;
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

// ---- what the user points at ----

struct Point {
    /// The part's title, or "top".
    part: String,
    /// The picture was clicked, no words.
    art: bool,
    /// The words under the pointer, in short.
    words: String,
    at: std::time::Instant,
}
static POINT: Mutex<Option<Point>> = Mutex::new(None);
/// The turn that runs was asked for on the page itself.
static THERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) fn asked_there() -> bool {
    THERE.load(Ordering::Relaxed)
}
fn point_at(id: &str, words: &str) -> String {
    let title = match id {
        "" => String::new(),
        "top" | "bar" | "foot" => id.to_string(),
        _ => {
            let parts = VIEW.guard().as_ref().map(|v| read(&v.site.text).1).unwrap_or_default();
            ids_of(&parts).iter().position(|i| i == id).map(|i| parts[i].title.clone()).unwrap_or_default()
        }
    };
    *POINT.guard() = (!title.is_empty()).then(|| Point { part: title.clone(), art: id == "top" && words.is_empty(), words: words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect(), at: std::time::Instant::now() });
    title
}
/// The site made before that these words speak of ("Mırnav sitesini aç"), unless they ask for a new one.
pub(crate) fn named(text: &str) -> Option<String> {
    let l = crate::text::loose(text);
    let words: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if !words.iter().any(|w| w.starts_with("site") || *w == "website" || w.starts_with("websi")) || words.iter().any(|w| ["yap", "yapar", "yapalim", "olustur", "hazirla", "make", "create", "build", "yeni", "new"].contains(w)) {
        return None;
    }
    before(None).into_iter().map(|s| s.name).find(|n| is_named(n, &words))
}
/// The words that make a name its own, all or the first of them, are among these.
fn is_named(name: &str, words: &[&str]) -> bool {
    let n = crate::text::loose(name);
    n.split(|c: char| !c.is_alphanumeric()).find(|w| w.chars().count() > 3).is_some_and(|w| words.iter().any(|x| x.starts_with(w)))
}
/// The site that is open before the user, when nothing on it was clicked.
pub(crate) fn open_now() -> Option<String> {
    // (the site of one test is not before the user of another)
    if cfg!(test) {
        return None;
    }
    let v = VIEW.guard();
    let site = &v.as_ref().filter(|v| v.done && watched())?.site;
    Some(format!("the website you made, \"{}\", is open before the user in their browser: a wish for how something looks or reads is most likely about it, and is done with site_change", site.name))
}
/// What a model is told of the place the user clicked on the page: which part it is, what stands there now and how it is changed.
pub(crate) fn pointed() -> Option<String> {
    let g = POINT.guard();
    let p = g.as_ref().filter(|p| asked_there() || (p.at.elapsed() < Duration::from_secs(120) && watched()))?;
    let site = VIEW.guard().as_ref().map(|v| v.site.clone())?;
    let (all, parts) = (blocks(&site.text), read(&site.text).1);
    let (section, sel, text) = match p.part.as_str() {
        "bar" => ("the bar with the site's name (site_change name)".to_string(), ".bar".to_string(), site.name.clone()),
        "foot" => ("the foot of the page".into(), ".foot".into(), site.name.clone()),
        "top" if p.art => ("the PICTURE at the top of the page (section \"top\"; to take the picture away: remove)".into(), ".top .art (it covers .top; the drawing inside it is .top .art>*)".into(), String::new()),
        "top" => ("section \"top\"".into(), ".top".into(), all.first().map(|b| b.1.clone()).unwrap_or_default()),
        t => (format!("section \"{t}\""), ids_of(&parts).iter().zip(&parts).find(|x| x.1.title == t).map(|x| format!("#{}", x.0)).unwrap_or_default(), all.iter().find(|b| b.0 == t).map(|b| b.1.clone()).unwrap_or_default()),
    };
    let text: String = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ").chars().take(1200).collect();
    let words = if p.words.is_empty() { String::new() } else { format!(", on the words \"{}\"", p.words) };
    Some(format!("on the page of the website \"{}\" the user clicked {section}{words}: \"this\" and \"here\" mean that place. Its text now, lines parted by /: {text}. To change what it says call site_change with section and its whole new text, or old and new for a few words; for how it looks (size, colour, place, space) call site_change with css and the selector {sel}; to take the whole part away, remove; to take only the clicked words away, old with these words and new empty. A look such as halftone, grain or lines is ready made: style. Leave everything else", site.name))
}
/// Asked for on the page: done as a turn like any other. Gives what is said about it.
fn ask_there(part: &str, words: &str, said: &str) -> (u16, String) {
    if crate::moon::working() {
        return (409, t("Şu an başka bir iş yapıyorum. Bitince yeniden söyle.", "I am busy with something else. Say it again when I am done."));
    }
    let title = point_at(part, words);
    let name = VIEW.guard().as_ref().map(|v| v.site.name.clone()).unwrap_or_default();
    let place = match title.as_str() {
        "" | "foot" => name,
        "top" => t(&format!("{name}, sayfanın başı"), &format!("{name}, top of the page")),
        "bar" => t(&format!("{name}, üst çubuk"), &format!("{name}, the bar")),
        p => format!("{name}, “{p}”"),
    };
    struct There;
    impl Drop for There {
        fn drop(&mut self) {
            THERE.store(false, Ordering::Relaxed);
            *POINT.guard() = None;
        }
    }
    THERE.store(true, Ordering::Relaxed);
    let _there = There;
    match crate::moon::straight(&format!("{place}: {said}")) {
        Ok(_) => (200, crate::moon::transcript().iter().rev().find(|m| m["role"] == "assistant").and_then(|m| m["text"].as_str().or(m["content"].as_str())).unwrap_or("").chars().take(600).collect()),
        Err(e) => (500, e.chars().take(600).collect()),
    }
}

/// Set by hand on the page: written at once, no model asked.
fn set_there(a: &Value) -> (u16, String) {
    if crate::moon::working() {
        return (409, t("Şu an sayfayı değiştiriyorum. Bitince yeniden dene.", "I am changing the page. Try again when I am done."));
    }
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.guard();
    let done = || -> Result<(), String> {
        let (site, dir) = VIEW.guard().as_ref().filter(|v| v.done).and_then(|v| Some((v.site.clone(), v.dir.clone()?))).ok_or_else(|| t("Bu sayfa henüz bitmedi.", "This page is not finished yet."))?;
        let print = print_of(&dir, &site);
        let mut k = Kept { site, dir, task: LAST.guard().as_ref().map_or(0, |k| k.task), print };
        if !untouched(&k) {
            return Err(t("Bu dosya dışarıda değiştirilmiş; üstüne yazmadım.", "This file was changed elsewhere; I did not write over it."));
        }
        set::put(&mut k.site.sets, a)?;
        k.print = write(&k.dir, &k.site)?;
        show(&k.site, Some(&k.dir), true);
        *LAST.guard() = Some(k);
        Ok(())
    };
    done().map_or_else(|e| (400, e), |()| (200, String::new()))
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
    let end = head.windows(4).position(|w| w == b"\r\n\r\n").map_or(head.len(), |i| i + 4);
    let mut sent = head.split_off(end);
    let head = String::from_utf8_lossy(&head).into_owned();
    let field = |n: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|x| x.1.trim().to_string()).unwrap_or_default();
    let (origin, long) = (field("origin"), field("content-length").parse::<usize>().unwrap_or(0));
    let mut lines = head.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let host = field("host");
    // (what came along is read before the answer: a connection closed over unread bytes takes the answer with it)
    if long <= 6000 {
        while sent.len() < long {
            let n = c.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            sent.extend_from_slice(&buf[..n]);
        }
    }
    let mut say = |code: &str, kind: &str, csp: &str, body: &[u8]| -> std::io::Result<()> {
        write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: {csp}\r\n\r\n", body.len())?;
        c.write_all(body)?;
        c.flush()
    };
    const SHUT: &str = "default-src 'none';frame-ancestors 'none'";
    let at = first.get(1).copied().unwrap_or("");
    let rest = at.strip_prefix('/').and_then(|p| p.strip_prefix(key)).and_then(|p| p.strip_prefix('/'));
    let (Some(rest), true) = (rest, host == format!("127.0.0.1:{port}")) else {
        return say("404 Not Found", "text/plain", SHUT, b"");
    };
    // what the user points at and says on the page: only from the page itself, by its address and by where it was sent from
    if first.first() == Some(&"POST") && matches!(rest, "point" | "say" | "set") && origin == format!("http://{host}") && long <= 6000 {
        let a: Value = serde_json::from_slice(&sent).unwrap_or_default();
        let said: String = s(&a, "said").trim().chars().take(1000).collect();
        let (code, back) = if rest == "set" { set_there(&a) } else if rest == "point" { (200, point_at(s(&a, "part"), s(&a, "words"))) } else if said.is_empty() { (400, String::new()) } else { ask_there(s(&a, "part"), s(&a, "words"), &said) };
        let code = match code { 200 => "200 OK", 409 => "409 Conflict", 400 => "400 Bad Request", _ => "500 Internal Server Error" };
        return say(code, "application/json", SHUT, json!({"said": back}).to_string().as_bytes());
    }
    if first.first() != Some(&"GET") {
        return say("404 Not Found", "text/plain", SHUT, b"");
    }
    let (what, query) = rest.split_once('?').unwrap_or((rest, ""));
    if what.is_empty() {
        let mut n = [0u8; 16];
        let _ = getrandom::fill(&mut n);
        let nonce: String = n.iter().map(|x| format!("{x:02x}")).collect();
        let Some(html) = preview(&nonce) else { return say("404 Not Found", "text/plain", SHUT, b"") };
        *SEEN.guard() = Some(std::time::Instant::now() + Duration::from_secs(4));
        return say("200 OK", "text/html; charset=utf-8", &format!("default-src 'none';img-src 'self' data:;style-src 'unsafe-inline';font-src data:;script-src 'nonce-{nonce}';connect-src 'self';base-uri 'none';form-action 'none';frame-ancestors 'none'"), html.as_bytes());
    }
    if what == "asks" {
        return say("200 OK", "application/json", SHUT, json!({"asks": ASKS.load(Ordering::Relaxed)}).to_string().as_bytes());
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
        let body = g.as_ref().map(|v| { let p = build(&v.site, &shown); json!({"v": v.v, "done": v.done, "look": look(&v.site), "title": p.title, "html": p.body, "sets": v.site.sets, "css": set::css(&v.site.sets, v.site.design == OWN.name)}) }).unwrap_or(json!({"v": have}));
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
    format!("{} {} {} {} {}", s.name, look_of(s).name, s.color, s.form, &blake3::hash(s.css.as_bytes()).to_hex()[..8])
}
fn preview(nonce: &str) -> Option<String> {
    let mut g = VIEW.guard();
    let v = g.as_mut()?;
    let p = build(&v.site, &shown);
    // a page that is whole is shown whole: only one that is still being written is written before the eyes
    let first = std::mem::take(&mut v.new) && !v.done;
    Some(format!(
        "<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><link rel=\"icon\" href=\"data:,\"><title>{}</title><style>\n{}\n</style><style id=\"sets\">{}</style></head><body {} data-v=\"{}\" data-look=\"{}\" data-done=\"{}\" data-show=\"{}\" data-sets=\"{}\">{}<script type=\"text/plain\" id=\"plain\">{}</script><script nonce=\"{nonce}\">{MOVES}</script><script nonce=\"{nonce}\">{LIVE}</script></body></html>",
        p.lang, esc(&p.title), p.style, set::css(&v.site.sets, v.site.design == OWN.name), p.attrs, v.v, esc(&look(&v.site)), u8::from(v.done), u8::from(first), esc(&serde_json::to_string(&v.site.sets).unwrap_or_default()), p.body, p.body.replace("</script", "<\\/script")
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
        let site = from_args(&a);
        let (top, parts) = read(&site.text);
        if top.title.is_empty() || (parts.is_empty() && top.paras.is_empty()) {
            return;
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
        // a table, a fence and a page of HTML say the same
        let (_, t) = read("```markdown\n# A\n## Menu\n| Name | Price |\n|---|---|\n| Tea | $2 |\n| Cake | $4 |\n```");
        assert_eq!((kind_of(&t[0]), t[0].items.len(), t[0].items[0].price.as_str()), (Kind::Menu, 2, "$2"));
        let (h, t) = read("<html><head><title>x</title></head><body><h1>Hi</h1><p>There</p><script>alert(1)</script><section><h2>What</h2><ul><li>One: first</li><li>Two: second</li></ul></section></body></html>");
        assert_eq!((h.title.as_str(), h.paras[0].as_str(), t.len(), t[0].items.len()), ("Hi", "There", 1, 2));
    }

    #[test]
    fn nothing_in_the_words_can_run() {
        let bad = "# <script>alert(1)</script>\n<img src=x onerror=alert(1)> [x](javascript:alert(1)) [y](https://a.b/\"onmouseover=1)\n## \"><b>\n- a\" onclick=\"x: <i>b</i> | 5 TL\n![\" onerror=\"x](images/a.png)";
        for d in DESIGNS.iter().chain(&["own"]) {
            let h = build(&Site { name: "<b>".into(), design: (*d).into(), text: bad.into(), ..Site::default() }, &placed).body;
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
        let s0 = Site { name: "Kahve".into(), design: "atelier".into(), text: CAFE.into(), ..Site::default() };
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
        // what there is no ready look for is written by the model, and said so
        let e = c(json!({"style": "cam gibi buzlu"})).unwrap_err();
        assert!(e.starts_with("NOTHING was changed") && e.contains("#menu (.items>li"), "{e}");
        let own = Site { design: "own".into(), form: Form::read("tone=ivory").text(), ..s0.clone() };
        let (n, did) = changed(&own, &json!({"style": "halftone yap"})).unwrap();
        assert!(n.form.contains("over=dots") && n.form.contains("art=dots") && n.form.contains("tone=ivory") && did.contains("over dots"), "{} {did}", n.form);
        // a rule for what is not there would be told as done
        let e = changed(&own, &json!({"css": ".hero-glow{color:red}"})).unwrap_err();
        assert!(e.contains("no .hero-glow on the page"), "{e}");
        let glow = changed(&own, &json!({"css": ".top button, a.button:hover{box-shadow:0 0 20px red}\n#menu .items>li:nth-child(2) h3{color:red}\n@media (max-width:600px){.zz{color:red}}"})).unwrap().0;
        assert!(glow.css.starts_with(".top .btn, .btn:hover{box-shadow"), "{}", glow.css);
        let two = changed(&own, &json!({"color": "siyah ve kırmızı"})).unwrap().0;
        assert!(two.color == "#d8322c" && two.second == "none" && two.form == own.form && changed(&own, &json!({"style": "kırmızı"})).unwrap().0.form == own.form);
        assert_eq!((second_of("mavi ve sarı").as_deref(), second_of("koyu mavi")), (Some("#2b6be4"), None));
        let red = Site { css: ".top{background:red}\n#menu h2{color:red}".into(), ..own.clone() };
        assert_eq!(changed(&red, &json!({"style": "halftone"})).unwrap().0.css, "#menu h2{color:red}");
        assert!(changed(&own, &json!({"style": "bambaşka bir şey"})).unwrap().0.form != own.form);
        // the picture at the top goes, with the ground that was given to it; a ground given to the opening is not hidden under the picture
        let dotted = Site { css: ".top{background:radial-gradient(#000 25%,red 26%);color:white}\n#menu h2{color:red}".into(), ..s0.clone() };
        assert!(build(&dotted, &placed).style.contains(".top .art>*{display:none}"));
        let (n, did) = changed(&dotted, &json!({"section": "top", "remove": true})).unwrap();
        assert!(n.css == "#menu h2{color:red}" && set::css(&n.sets, true).contains(".top .art{display:none}") && n.text == s0.text && did.contains("picture"), "{} {did}", n.css);
        assert!(set::css(&c(json!({"section": "bar", "remove": true})).unwrap().0.sets, true).contains(".bar{display:none}"));
        // its look: another one, and rules that only paint
        let (n, _) = c(json!({"style": "koyu ve lacivert, daktilo yazısı"})).unwrap();
        assert!(n.design == "own" && n.form.contains("tone=night") && n.form.contains("type=mono") && n.color == color_of("koyu lacivert").unwrap() && n.text == s0.text, "{} {}", n.form, n.color);
        let (n, _) = c(json!({"css": "#menu h2{text-align:center}"})).unwrap();
        assert!(build(&n, &placed).style.ends_with("#menu h2{text-align:center}"));
        for bad in ["</style><script>x</script>", "a{background:url(http://x)}", "@import 'x';a{}", "a{color:red", "\\75rl(x){}"] {
            assert!(c(json!({"css": bad})).is_err() && !build(&Site { css: bad.into(), ..s0.clone() }, &placed).style.contains(bad), "{bad}");
        }
    }

    #[test]
    fn a_poor_page_is_gone_over() {
        crate::guard::new_turn();
        let s = |name: &str, text: &str| Site { name: name.into(), text: text.into(), ..Site::default() };
        let w = weak(&s("Mırnav", "# Mırnav\nSıcak.\n## Hakkımızda\nİyi.\n## Köşeler\n- Oturma\n- Menü\n- Fotoğraf\n## Saatler\nHer gün 10:00 - 22:00, giriş 50 TL, 20+ kedi, 2019 yılından beri"));
        assert!(w.len() == 4 && w[0].contains("headline") && w[1].contains("Hakkımızda") && w[2].contains("Köşeler") && ["10:00", "22:00", "50 TL", "20+"].iter().all(|x| w[3].contains(x)) && !w[3].contains("2019"), "{w:?}");
        assert!(made_up("# X\n## Yaz\nBize info@mirnav.com ya da 0216 XXX XX yaz").len() == 2);
        assert_eq!(plain_marks("# Kedi evi 🐱\n📍 Kadıköy\n- 📞 Telefon: 0216\n1️⃣ Bir – ok ★", true), "# Kedi evi\n- Adres: Kadıköy\n- Telefon: 0216\n1 Bir – ok ★");
        assert!(weak(&s("Mırnav", "# On iki kedi, bir soba\nOtur, biri gelir.\n## Kimler var\n- Paşa: soba başını bırakmaz\n- Limon: çanta sever")).is_empty());
    }

    #[test]
    fn a_newer_foolmoon_does_not_take_its_own_page_for_somebody_elses() {
        let d = std::env::temp_dir().join(format!("fm-print-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let site = Site { name: "Ev".into(), text: "# Ev\nBir söz.".into(), design: "own".into(), ..Site::default() };
        let print = write(&d, &site).unwrap();
        assert_eq!(print_of(&d, &site), print);
        // written by an older one, which kept no print and wrote the page in another way
        std::fs::write(d.join("site.json"), serde_json::to_string(&site).unwrap()).unwrap();
        std::fs::write(d.join("index.html"), "<p>older</p>").unwrap();
        let k = |print| Kept { site: site.clone(), dir: d.clone(), task: 0, print };
        assert!(untouched(&k(print_of(&d, &site))));
        // worked on since: that one is asked about
        write(&d, &site).unwrap();
        std::fs::write(d.join("index.html"), "<p>mine</p>").unwrap();
        assert!(!untouched(&k(print_of(&d, &site))));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_site_is_known_by_its_name() {
        assert!(is_named("Mırnav Kedi Kafesi", &["mirnav", "sitesini", "ac"]) && is_named("Son Işık", &["isik", "sitesi"]));
        assert!(!is_named("Mırnav Kedi Kafesi", &["hurriyet", "sitesini", "ac"]));
        assert!(named("Mırnav için bir site yap").is_none());
    }

    #[test]
    fn boxes_leave_no_hole() {
        for n in 1..=14 {
            let mut row = 0;
            for i in 0..n {
                row += box_of(i, n);
                assert!(row <= 6, "{i} of {n}");
                row %= 6;
            }
            assert_eq!(row, 0, "{n} boxes");
        }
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
        // a place on the page is pointed at, by the page and by nothing else
        let post = |from: &str, what: &str, body: &str| {
            let mut c = TcpStream::connect(host).unwrap();
            write!(c, "POST /{key}/{what} HTTP/1.1\r\nHost: {host}\r\nOrigin: {from}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let mut out = Vec::new();
            c.read_to_end(&mut out).unwrap();
            String::from_utf8_lossy(&out).into_owned()
        };
        let here = format!("http://{host}");
        assert!(post("https://evil.example", "point", r#"{"part":"menu"}"#).starts_with("HTTP/1.1 404") && pointed().is_none());
        assert!(post(&here, "say", r#"{"part":"menu","said":" "}"#).starts_with("HTTP/1.1 400"));
        assert!(post(&here, "point", r#"{"part":"menu","words":"Flat  white"}"#).contains("Menü"));
        let told = pointed().unwrap();
        assert!(told.contains("section \"Menü\", on the words \"Flat white\"") && told.contains("Limonlu kek") && told.contains("selector #menu") && !told.contains('\n'), "{told}");
        // set by hand: in the file at once, and it moves along when the part gets another title
        // (another test may hold a turn just now, and the page is not written then)
        let post = |from: &str, what: &str, body: &str| loop {
            let r = post(from, what, body);
            if !r.starts_with("HTTP/1.1 409") {
                break r;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let r = post(&here, "set", r#"{"part":"menu","round":30,"align":"center"}"#);
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(std::fs::read_to_string(site.join("index.html")).unwrap().contains("#menu{text-align:center}"));
        assert!(post(&here, "set", r#"{"part":"menu","round":"1px}body{display:none"}"#).starts_with("HTTP/1.1 400"));
        run("t", "site_change", &json!({"section": "Menü", "new": "Tezgâhta"})).unwrap();
        assert!(std::fs::read_to_string(site.join("index.html")).unwrap().contains("#tezgahta{text-align:center}"));
        run("t", "site_change", &json!({"section": "Tezgâhta", "new": "Menü"})).unwrap();
        post(&here, "point", r#"{"part":"yok"}"#);
        assert!(pointed().is_none());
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
            let mut site = Site { name: v[0].into(), design: v[1].into(), color: color_of(v[2]).unwrap_or_default(), text: rest.into(), ..Site::default() };
            // "Ad | own | | tone=night type=serif": a look set by hand; without it one is chosen
            match v.get(3).filter(|f| f.contains('=')) {
                Some(f) => {
                    site.form = f.to_string();
                    if site.color.is_empty() {
                        site.color = form::color("", &site.name, &[]);
                    }
                }
                None if site.design == "own" => { site.style = v.get(3).unwrap_or(&"").to_string(); dress(&mut site, &[], None) }
                None => {}
            }
            std::fs::write(to.join(f.path().with_extension("html").file_name().unwrap()), file_of(&site, &|p| Some(p.to_string()))).unwrap();
        }
    }
}
