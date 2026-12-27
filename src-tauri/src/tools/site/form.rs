//! What a site looks like when nobody named one of the ready designs: put together anew for each one out of parts that go with one
//! another, by what was asked for, by what the site is about, and by what the last sites looked like, so that two never look alike.

use super::{color_of, contrast, hex, ink_of, light, mixed, rgb, Rgb};

/// One choice: its name and the words, without marks, that ask for it. `about`: what it suits when nobody asked.
struct Pick(&'static str, &'static [&'static str], &'static [&'static str]);
struct Axis {
    name: &'static str,
    picks: &'static [Pick],
}
const AXES: &[Axis] = &[
    Axis { name: "tone", picks: &[
        Pick("ivory", &["krem", "cream", "sicak", "warm", "dogal", "natural", "vintage", "retro", "nostaljik"], &["firin", "kitap", "book", "wedding", "dugun", "bakery"]),
        Pick("white", &["beyaz", "white", "temiz", "clean", "minimal", "sade", "simple", "ferah", "aydinlik"], &["dis", "dent", "klinik", "clinic", "portfol", "doktor", "doctor"]),
        Pick("night", &["koyu", "dark", "gece", "night", "siyah", "black", "karanlik", "luks", "luxury", "sinematik"], &["oyun", "game", "bar", "muzik", "band", "grup", "concert"]),
        Pick("full", &["cesur", "bold", "canli", "vivid", "parlak", "loud", "carpici", "enerjik", "energetic"], &["festival", "spor", "gym", "fitness", "cocuk", "kids"]),
        Pick("tint", &["pastel", "yumusak", "soft", "tatli", "sirin", "cute", "neseli", "cheerful", "renkli", "colorful", "colourful"], &["pasta", "cicek", "flower", "cocuk", "kids", "kedi", "kopek", "pet"]),
        Pick("stone", &["gri", "gray", "grey", "beton", "concrete", "endustriyel", "industrial", "brutalist", "sert", "ciddi", "serious"], &["mimar", "architect", "insaat", "construction", "hukuk", "avukat", "law"]),
        Pick("dusk", &["gizemli", "moody", "derin", "deep", "sik", "elegant", "zarif", "romantik", "romantic"], &["restoran", "restaurant", "otel", "hotel", "sarap", "wine", "spa"]),
    ] },
    Axis { name: "type", picks: &[
        Pick("grotesk", &["modern", "genc", "young"], &["startup", "uygulama", "app", "ajans", "agency"]),
        Pick("serif", &["serif", "zarif", "elegant", "sik", "luks", "luxury", "editorial", "dergi"], &["hukuk", "law", "restoran", "restaurant", "sarap", "wine", "dugun", "wedding"]),
        Pick("book", &["klasik", "classic", "geleneksel", "traditional", "eski", "vintage"], &["kitap", "book", "yazar", "firin", "bakery", "muze", "museum"]),
        Pick("condensed", &["dar", "condensed", "sportif", "sporty", "guclu", "strong", "enerjik", "endustriyel", "industrial"], &["spor", "gym", "fitness", "festival", "oto", "car", "konser", "concert"]),
        Pick("soft", &["yumusak", "soft", "samimi", "friendly", "yuvarlak", "round", "sicak", "warm", "sirin", "neseli"], &["cocuk", "kids", "dis", "dent", "veteriner", "pet", "kafe", "cafe"]),
        Pick("mono", &["teknik", "technical", "mono", "daktilo", "typewriter", "hacker", "retro", "kod"], &["yazilim", "software", "kod", "developer", "muhendis", "engineer", "elektronik"]),
        Pick("black", &["kalin", "heavy", "cesur", "bold", "brutalist", "carpici", "loud", "buyuk"], &["burger", "pizza", "kaykay", "skate", "oyun", "game"]),
        Pick("light", &["ince", "thin", "light", "hafif", "ferah", "sakin", "calm", "minimal", "sade"], &["yoga", "spa", "mimar", "architect", "fotograf", "photo", "otel", "hotel"]),
    ] },
    Axis { name: "top", picks: &[
        Pick("split", &[], &[]), Pick("left", &[], &[]),
        Pick("centre", &["ortali", "centred", "centered", "simetrik", "symmetric"], &["dugun", "wedding", "yoga"]),
        Pick("wall", &["tam ekran", "full screen", "sinematik", "cinematic"], &["otel", "hotel", "festival"]),
        Pick("word", &["dev yazi", "tipografik", "typographic", "huge"], &["grup", "band", "ajans", "agency"]),
        Pick("rail", &["yan menu", "sidebar", "kenar"], &["portfol", "belge", "docs", "muze", "museum"]),
        Pick("under", &[], &[]), Pick("plate", &["katmanli", "layered"], &[]),
    ] },
    Axis { name: "set", picks: &[
        Pick("side", &["duzenli", "ordered"], &["hukuk", "law", "danisman", "consult"]),
        Pick("wide", &["genis", "wide", "ferah"], &["fotograf", "photo", "mimar", "architect"]),
        Pick("boxes", &["kutu", "kart", "boxes", "cards", "bento"], &["uygulama", "app", "oyun", "game", "startup"]),
        Pick("stair", &["dinamik", "dynamic", "asimetrik", "asymmetric"], &["ajans", "agency", "dans", "dance"]),
        Pick("centre", &["ortali", "centred", "centered", "simetrik", "symmetric"], &["dugun", "wedding", "kafe", "cafe"]),
    ] },
    Axis { name: "edge", picks: &[
        Pick("hard", &["keskin", "sharp", "sert", "brutalist", "koseli", "teknik"], &["mimar", "architect", "hukuk", "law"]),
        Pick("soft", &["modern"], &[]),
        Pick("round", &["yuvarlak", "round", "yumusak", "soft", "sirin", "cute", "neseli"], &["cocuk", "kids", "pet", "dis"]),
    ] },
    Axis { name: "art", picks: &[
        Pick("tiles", &["desenli", "desen", "pattern", "patterned"], &[]), Pick("big", &["buyuk", "bold"], &[]), Pick("scatter", &["neseli", "cheerful", "playful", "eglenceli"], &["cocuk", "kids"]),
        Pick("flow", &["akici", "dalgali", "wavy", "flowing"], &["muzik", "music", "dans", "deniz", "sea", "sorf", "surf"]),
        Pick("dots", &["retro", "noktali", "halftone", "yarim ton", "yarimton", "dotted", "puantiye", "popart", "pop art"], &["fotograf", "photo", "dergi"]), Pick("rays", &["enerjik", "energetic", "isik"], &["festival", "spor"]),
        Pick("paper", &["gravur", "engraving", "vintage"], &["kitap", "muze", "museum"]), Pick("poster", &["geometrik", "geometric", "bauhaus"], &["tasarim", "design", "okul", "school"]),
        Pick("atelier", &["manzara", "landscape", "dogal"], &["ciftlik", "farm", "bahce", "garden"]), Pick("plan", &["teknik", "technical", "topografik"], &["harita", "muhendis", "engineer", "dagci", "hiking"]),
    ] },
    Axis { name: "bar", picks: &[Pick("plain", &["minimal", "sade"], &[]), Pick("line", &[], &[]), Pick("block", &["sert", "brutalist"], &[])] },
    // what lies over the grounds and the pictures: nothing, unless somebody asks for it
    Axis { name: "over", picks: &[
        Pick("none", &["dokusuz", "duz", "flat", "plain"], &[]), Pick("dots", &["halftone", "yarim ton", "yarimton", "noktali", "puantiye", "dotted", "popart", "pop art", "cizgi roman", "comic"], &[]),
        Pick("lines", &["cizgili", "striped", "tarama", "hatch", "scanline"], &[]), Pick("grain", &["grenli", "gren", "grain", "grainy", "film", "kumlu", "noise", "dokulu", "textured"], &[]), Pick("grid", &["kareli", "izgara", "grid", "milimetrik", "checkered"], &[]),
    ] },
];

/// The shapes site.js can draw, and the words that call for one.
const ICONS: &[(&str, &[&str])] = &[
    ("cup", &["kafe", "cafe", "kahve", "coffee", "cay", "tea"]), ("wheat", &["firin", "bakery", "ekmek", "bread", "un", "pastane", "ciftlik", "farm", "bira", "brew"]),
    ("fork", &["restoran", "restaurant", "lokanta", "yemek", "food", "mutfak", "kitchen", "meze", "burger", "pizza", "kebap", "kebab", "asci", "chef", "catering"]),
    ("vinyl", &["muzik", "music", "grup", "band", "dj", "plak", "vinyl", "konser", "concert", "sarkici", "singer", "albun", "album"]), ("paw", &["kedi", "kopek", "veteriner", "pet", "hayvan", "cat", "dog", "animal", "mama"]),
    ("tooth", &["dis", "disci", "dent", "dental", "dentist"]), ("weight", &["gym", "fitness", "spor", "antrenor", "trainer", "crossfit", "halter"]), ("scissors", &["kuafor", "berber", "barber", "hair", "sac", "terzi", "tailor"]),
    ("camera", &["fotograf", "photo", "photographer", "kamera", "camera", "film", "video"]), ("flower", &["cicek", "flower", "florist", "bahce", "garden", "guzellik", "beauty", "spa"]), ("leaf", &["dogal", "organik", "organic", "bitki", "plant", "yoga", "doga", "nature", "cevre", "vegan"]),
    ("book", &["kitap", "book", "yazar", "author", "okul", "school", "ders", "kurs", "course", "kutuphane", "library", "egitim", "blog"]), ("gear", &["makine", "machine", "tamir", "repair", "muhendis", "engineer", "usta", "sanayi", "servis", "elektrik", "tesisat"]),
    ("car", &["araba", "oto", "car", "araci", "galeri", "taksi", "taxi", "garaj", "garage", "rent"]), ("house", &["emlak", "ev", "estate", "house", "home", "mimar", "architect", "insaat", "construction", "mobilya", "furniture", "pansiyon", "bungalov"]),
    ("pillars", &["hukuk", "avukat", "law", "lawyer", "muze", "museum", "banka", "finans", "finance", "tarih", "history"]), ("plane", &["seyahat", "travel", "tur", "gezi", "tatil", "holiday", "ucus", "flight", "kargo"]),
    ("wave", &["deniz", "sea", "plaj", "beach", "sorf", "surf", "tekne", "boat", "yuzme", "swim", "balik", "fish", "havuz"]), ("hill", &["dag", "mountain", "kamp", "camp", "hiking", "doga", "kayak", "ski", "yuruyus"]), ("pad", &["oyun", "game", "gaming", "esports", "espor", "gamer"]),
    ("code", &["yazilim", "software", "kod", "code", "developer", "gelistirici", "uygulama", "app", "startup"]), ("heart", &["dugun", "wedding", "saglik", "health", "klinik", "clinic", "yardim", "charity", "dernek", "ask", "love"]),
];
/// Colours a site is given when none was asked for.
const COLORS: &[&str] = &["#d8432b", "#e2703a", "#e8a21c", "#8a8f2a", "#2f7d4f", "#0f8b8d", "#1f6fb2", "#2f49d1", "#5b3cc4", "#9a3fb0", "#cf3f7f", "#a3243b", "#7a4a2b", "#1f3a4d", "#b8c734", "#ff7f6b"];

fn words(s: &str) -> Vec<String> {
    crate::text::loose(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}
/// Short words count only whole: "un" is not in "uni".
fn hit(words: &[String], w: &str) -> bool {
    words.iter().any(|x| x == w || (w.len() > 3 && x.starts_with(w)))
}
fn hits(words: &[String], list: &[&str]) -> usize {
    list.iter().filter(|w| if let Some((a, b)) = w.split_once(' ') { words.windows(2).any(|p| p[0].starts_with(a) && p[1].starts_with(b)) } else { hit(words, w) }).count()
}

/// A look as it is kept: "tone=night type=serif …".
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Form(Vec<(&'static str, &'static str)>);
impl Form {
    /// Only names that are known: what stands in a file somebody may have written goes into the page.
    pub(super) fn read(s: &str) -> Self {
        let given: Vec<(&str, &str)> = s.split_whitespace().filter_map(|x| x.split_once('=')).collect();
        let of = |n: &str| given.iter().find(|g| g.0 == n).map(|g| g.1);
        let mut all: Vec<(&'static str, &'static str)> = AXES.iter().map(|a| (a.name, a.picks.iter().find(|p| Some(p.0) == of(a.name)).unwrap_or(&a.picks[0]).0)).collect();
        all.extend(ICONS.iter().find(|i| Some(i.0) == of("icon")).map(|i| ("icon", i.0)));
        Self(all)
    }
    pub(super) fn get(&self, axis: &str) -> &'static str {
        self.0.iter().find(|x| x.0 == axis).map_or("", |x| x.1)
    }
    pub(super) fn text(&self) -> String {
        self.0.iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join(" ")
    }
    /// What the page's <body> carries.
    pub(super) fn attrs(&self) -> String {
        self.0.iter().map(|(a, b)| format!(" data-{a}=\"{b}\"")).collect()
    }
}

/// Whether these words say how something looks.
pub(super) fn speaks(asked: &str) -> bool {
    let ask = words(asked);
    AXES.iter().any(|a| a.picks.iter().any(|p| hits(&ask, p.1) > 0))
}

/// Whether they ask for a look that is simply another one.
pub(super) fn wants_other(asked: &str) -> bool {
    hits(&words(asked), &["baska", "bambaska", "farkli", "another", "different", "other", "yeni", "new", "yeniden", "sasirt", "surprise", "degis"]) > 0
}
/// What two looks differ in, for the model that asked.
pub(super) fn differs(a: &Form, b: &Form) -> String {
    b.0.iter().filter(|(n, v)| a.get(n) != *v).map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", ")
}

/// A look for a site. `asked`: how it should look, in somebody's words; `about`: its name and words; `last`: the looks of the sites
/// before it, newest first; `now`: the look it has, of which only what `asked` speaks of changes (all of it when that is nothing).
pub(super) fn choose(asked: &str, about: &str, last: &[Form], now: Option<&Form>) -> Form {
    let (ask, about_words) = (words(asked), words(about));
    let speaks = speaks(asked);
    let dice = blake3::hash(format!("{asked}|{about}|{}", now.map(Form::text).unwrap_or_default()).as_bytes());
    let mut all: Vec<(&'static str, &'static str)> = AXES.iter().enumerate().map(|(n, a)| {
        if let Some(f) = now.filter(|_| speaks && !a.picks.iter().any(|p| hits(&ask, p.1) > 0)) {
            return (a.name, f.get(a.name));
        }
        if a.name == "over" && !a.picks.iter().any(|p| hits(&ask, p.1) > 0) {
            return (a.name, "none");
        }
        let best = a.picks.iter().enumerate().max_by_key(|(i, p)| {
            let mut v = 100 * hits(&ask, p.1) as i64 + 4 * hits(&about_words, p.2).min(1) as i64 + i64::from(dice.as_bytes()[(n * 11 + i) % 32] % 6);
            // what the last sites looked like is not done again
            for (k, f) in last.iter().take(4).enumerate() {
                if f.get(a.name) == p.0 {
                    v -= [14, 8, 5, 3][k];
                }
            }
            if now.is_some_and(|f| f.get(a.name) == p.0) {
                v -= 20;
            }
            v
        });
        (a.name, best.map_or(a.picks[0].0, |x| x.1.0))
    }).collect();
    let icon = ICONS.iter().map(|i| (about_words.iter().filter(|w| i.1.iter().any(|x| *w == x || (x.len() > 3 && w.starts_with(x)))).count(), i.0)).rev().max_by_key(|x| x.0).filter(|x| x.0 > 0);
    all.extend(now.map(|f| f.get("icon")).filter(|i| !i.is_empty()).or(icon.map(|i| i.1)).map(|i| ("icon", i)));
    Form(all)
}

fn hue(c: Rgb) -> f64 {
    let (r, g, b) = (c[0], c[1], c[2]);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = (hi - lo).max(0.001);
    let h = if hi == r { (g - b) / d } else if hi == g { 2. + (b - r) / d } else { 4. + (r - g) / d };
    (h * 60.).rem_euclid(360.)
}
fn of_hue(h: f64, s: f64, l: f64) -> Rgb {
    let a = s * l.min(1. - l);
    [0., 8., 4.].map(|n| { let k = (n + h / 30.) % 12.; 255. * (l - a * (k - 3.).min(9. - k).clamp(-1., 1.)) })
}
/// A main colour when nobody asked for one: none like those of the last sites.
pub(super) fn color(asked: &str, about: &str, last: &[String]) -> String {
    // ("siyah, sade" speaks of the ground, not of a colour)
    if let Some(c) = color_of(asked).filter(|c| rgb(c).is_some_and(|c| c.iter().copied().fold(0., f64::max) - c.iter().copied().fold(255., f64::min) > 40.)) {
        return c;
    }
    let dice = blake3::hash(about.as_bytes());
    let used: Vec<f64> = last.iter().take(5).filter_map(|c| rgb(c)).map(hue).collect();
    COLORS.iter().enumerate().max_by_key(|(i, c)| {
        let h = rgb(c).map_or(0., hue);
        let near = used.iter().map(|u| { let d = (u - h).abs(); d.min(360. - d) }).fold(180., f64::min);
        // (within reach of one another any will do, and the dice decide)
        near.min(48.) as i64 + i64::from(dice.as_bytes()[*i] % 24)
    }).map_or(COLORS[0], |x| x.1).to_string()
}

/// The page's colours: two grounds, what is written on each, the main colour and a second one.
pub(super) fn colors(f: &Form, acc: Rgb, second: &str) -> String {
    let (white, black) = ([255.; 3], [18., 17., 16.]);
    let h = hue(acc);
    let reads = |on: Rgb| if contrast(white, on) >= 3.9 || contrast(white, on) > contrast(black, on) { white } else { black };
    let mut main = acc;
    let deep = mixed(acc, [14., 12., 16.], 0.72);
    let (bg, ink, alt) = match f.get("tone") {
        "white" => ([255.; 3], [17.; 3], mixed(acc, [246.; 3], 0.9)),
        "night" => (mixed(acc, [13., 13., 15.], 0.94), [244., 241., 236.], mixed(acc, [30., 29., 32.], 0.86)),
        "full" => {
            // a ground of one full colour: what stood out in it before is now ink
            let g = if light(acc) > 0.55 { acc } else { mixed(acc, [0.; 3], 0.06) };
            let ink = reads(g);
            main = if ink == white { mixed(acc, [0.; 3], 0.62) } else { black };
            (g, ink, if ink == white { mixed(acc, [0.; 3], 0.3) } else { mixed(acc, [255.; 3], 0.5) })
        }
        "tint" => (mixed(acc, [255.; 3], 0.84), mixed(acc, [16., 14., 18.], 0.84), [255.; 3]),
        "stone" => ([214., 211., 204.], [22., 22., 22.], [193., 189., 181.]),
        "dusk" => (deep, mixed(acc, [255., 248., 238.], 0.9), mixed(acc, [14., 12., 16.], 0.56)),
        _ => (mixed(acc, [250., 245., 235.], 0.96), [30., 26., 22.], mixed(acc, [240., 230., 212.], 0.88)),
    };
    // a dark ground needs a main colour that can be seen on it, and a light one too
    let dark = light(bg) < 0.2;
    for i in 1..=12 {
        if contrast(main, bg) >= 1.9 {
            break;
        }
        main = mixed(main, if dark { [255.; 3] } else { [0.; 3] }, f64::from(i) * 0.04);
    }
    let turn = [165., 40., 205., -50.][usize::from(blake3::hash(f.text().as_bytes()).as_bytes()[3] % 4)];
    // the colours that were asked for, and no other: beside them only shades of the main one
    let c3 = if let Some(c) = rgb(second) { c } else if second.is_empty() { of_hue(h + turn, 0.62, if dark { 0.66 } else { 0.6 }) } else { mixed(acc, [0.; 3], if dark { 0.45 } else { 0.35 }) };
    let c4 = if second.is_empty() { of_hue(h - turn / 2., 0.5, 0.42) } else { mixed(acc, [0.; 3], 0.6) };
    let soft = |i: Rgb, g: Rgb| (0..8).map(|n| mixed(i, g, 0.34 - f64::from(n) * 0.045)).find(|c| contrast(*c, g) >= 4.6).unwrap_or(i);
    // (grey between black and white bears neither well)
    let alt = (0..=10).map(|n| mixed(alt, bg, f64::from(n) / 10.)).find(|a| contrast(ink, *a) >= 5.5 || contrast(reads(*a), *a) >= 5.5).unwrap_or(bg);
    let alti = if contrast(ink, alt) >= 6. { ink } else { reads(alt) };
    let all: [(&str, Rgb); 20] = [
        ("bg", bg), ("ink", ink), ("ink2", soft(ink, bg)), ("line", mixed(bg, ink, 0.24)), ("alt", alt), ("alti", alti), ("alti2", soft(alti, alt)), ("altl", mixed(alt, alti, 0.24)), ("acc", main), ("on", reads(main)),
        ("acci", ink_of(main, bg)), ("alta", ink_of(main, alt)), ("c3", c3), ("c4", c4), ("ink3", reads(c3)), ("bg0", bg), ("ink0", ink), ("ink20", soft(ink, bg)), ("acci0", ink_of(main, bg)), ("paper", bg),
    ];
    format!(":root{{{}color-scheme:{}}}\n", all.iter().map(|(n, c)| format!("--{n}:{};", hex(*c))).collect::<String>(), if dark { "dark" } else { "light" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_sites_never_look_alike() {
        // ten cafés in a row, as somebody makes them who tries it out
        let mut last: Vec<Form> = Vec::new();
        let mut shades: Vec<String> = Vec::new();
        for i in 0..10 {
            let about = format!("Kahve {i} mahalle kahvecisi");
            let f = choose("", &about, &last, None);
            assert_eq!(f.get("icon"), "cup");
            if let Some(b) = last.first() {
                for a in AXES.iter().filter(|a| a.name != "over") {
                    assert_ne!(f.get(a.name), b.get(a.name), "{} twice in a row", a.name);
                }
            }
            for b in last.iter().take(3) {
                assert!(["tone", "type", "top", "art"].iter().filter(|a| f.get(a) == b.get(a)).count() <= 1, "{} / {}", f.text(), b.text());
            }
            let c = color("", &about, &shades);
            assert!(shades.iter().take(2).all(|s| *s != c));
            shades.insert(0, c);
            last.insert(0, f);
        }
    }

    #[test]
    fn what_was_asked_for_is_what_comes() {
        let last = [choose("koyu, zarif, serif", "x", &[], None)];
        for l in [&[][..], &last[..]] {
            let f = choose("koyu, zarif, serif", "Dört Mevsim Restoran", l, None);
            assert!(["night", "dusk"].contains(&f.get("tone")) && f.get("type") == "serif" && f.get("icon") == "fork", "{}", f.text());
        }
        let was = choose("", "Pati Veteriner", &[], None);
        // a change of one thing leaves the rest; no word at all makes another one
        let now = choose("yuvarlak köşeli yazılar daktilo gibi", "Pati Veteriner", &[], Some(&was));
        assert!(now.get("type") == "mono" && now.get("tone") == was.get("tone") && now.get("top") == was.get("top"));
        let new = choose("", "Pati Veteriner", &[], Some(&was));
        assert!(AXES.iter().all(|a| (new.get(a.name) != was.get(a.name)) != (a.name == "over")) && new.get("icon") == "paw");
        assert_eq!(Form::read(&new.text()), new);
        assert!(!Form::read("tone=\"><script> top=rail icon=x").attrs().contains("script"));
        assert_eq!(color("lacivert ve sade", "x", &[]), color_of("lacivert").unwrap());
    }

    #[test]
    fn every_ground_can_be_read_on() {
        let v = |css: &str, n: &str| rgb(css.split(&format!("--{n}:")).nth(1).unwrap().split(';').next().unwrap()).unwrap();
        for c in COLORS.iter().copied().chain(["#ffffff", "#000000", "#f2bd1d", "#e9e6df", "#26262a"]) {
            for t in AXES[0].picks {
                let f = Form::read(&format!("tone={}", t.0));
                let css = colors(&f, rgb(c).unwrap(), "");
                for (a, b, least) in [("ink", "bg", 4.5), ("ink2", "bg", 4.5), ("acci", "bg", 4.5), ("alti", "alt", 4.5), ("alti2", "alt", 4.5), ("alta", "alt", 4.5), ("on", "acc", 3.8), ("acc", "bg", 1.5)] {
                    let k = contrast(v(&css, a), v(&css, b));
                    assert!(k >= least, "{c} {}: {a} on {b} is {k:.2}", t.0);
                }
            }
        }
    }
}
