//! What a plain sentence asks for, read by its shape. Two uses:
//!
//! - `direct`: everything is said ("D:\a.txt dosyasını sil", "copy "see you" to my clipboard"): done on the spot, without a model.
//! - `hint`: which tool a sentence is plainly about. The model still does it, but hears which tool does it, and is held to it
//!   when it only talks. Small models know the tools and still answer "Tamamdır, not aldım." with nothing done, or ask back what
//!   was just said: in 162 commands a 2B model missed 50, nearly all of them in these two ways.
//!
//! A sentence has to fit a shape from its first word to its last, so one that asks for more than that goes to the model.

use super::norm;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Path,
    Quote,
    Num,
    Colon,
}
#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    /// Without marks on its letters and without the ending after an apostrophe.
    n: String,
    raw: String,
    at: usize,
    end: usize,
}

/// Words that say nothing about what is wanted.
const AIR: &[&str] = &["lutfen", "please", "hadi", "misin", "misiniz", "musun", "musunuz", "just", "kindly"];

const QUOTES: &[(char, char)] = &[('"', '"'), ('“', '”'), ('«', '»'), ('„', '“'), ('\'', '\'')];

/// The sentence in pieces: words, paths, what is in quotes, numbers. Paths and quotes are one piece, however many words they have.
fn cut(text: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    let bare = |c: char| c.is_whitespace() || ",;!?()".contains(c);
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        let fresh = !text[..i].chars().next_back().is_some_and(char::is_alphanumeric);
        if let Some((open, close)) = QUOTES.iter().find(|q| q.0 == c && fresh) {
            let inner = &rest[open.len_utf8()..];
            // an apostrophe closes only where a word ends
            let shut = inner.match_indices(*close).find(|(k, m)| *close != '\'' || !inner[k + m.len()..].chars().next().is_some_and(char::is_alphanumeric)).map(|(k, _)| k);
            if let Some(k) = shut.filter(|&k| k > 0) {
                let raw = inner[..k].trim().to_string();
                let end = i + open.len_utf8() + k + close.len_utf8();
                out.push(Tok { kind: if drive(&raw) { Kind::Path } else { Kind::Quote }, n: String::new(), raw, at: i, end });
                i = end + ending(&text[end..]);
                continue;
            }
        }
        if fresh && drive(rest) {
            let len = path_len(rest);
            out.push(Tok { kind: Kind::Path, n: String::new(), raw: rest[..len].trim_end_matches('\\').to_string(), at: i, end: i + len });
            i += len + ending(&rest[len..]);
            continue;
        }
        if bare(c) {
            i += c.len_utf8();
            continue;
        }
        if c == ':' {
            out.push(Tok { kind: Kind::Colon, n: ":".into(), raw: ":".into(), at: i, end: i + 1 });
            i += 1;
            continue;
        }
        let len = rest.char_indices().find(|(k, c)| bare(*c) || (*c == ':' && rest[k + 1..].chars().next().is_none_or(char::is_whitespace))).map_or(rest.len(), |(k, _)| k);
        let raw = rest[..len].trim_end_matches('.').to_string();
        let n = norm(&raw).replace('’', "'");
        let n = n.split('\'').next().unwrap_or_default().to_string();
        let num = !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
        if !raw.is_empty() {
            out.push(Tok { kind: if num { Kind::Num } else { Kind::Word }, n, raw, at: i, end: i + len });
        }
        i += len;
    }
    out
}

/// "D:\…"
fn drive(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// The ending Turkish hangs on a path or a quote: 'ı, 'na, e.
fn ending(rest: &str) -> usize {
    let r = rest.trim_start_matches(['\'', '’']);
    let skip = rest.len() - r.len();
    let word = r.chars().take_while(|c| c.is_alphabetic()).map(char::len_utf8).sum::<usize>();
    if word <= 8 { skip + word } else { 0 }
}

/// How much of what starts here is the path: up to its file ending, else up to the word that says it is a folder, else one word.
fn path_len(s: &str) -> usize {
    let stop = s.char_indices().skip(3).find(|(k, c)| "\"“”<>|?*\n,;".contains(*c) || (*c == ' ' && drive(&s[k + 1..]))).map_or(s.len(), |(k, _)| k);
    let s = &s[..stop];
    for (k, _) in s.match_indices('.') {
        let ext = s[k + 1..].chars().take_while(|c| c.is_ascii_alphanumeric()).count();
        let after = s[k + 1 + ext..].chars().next();
        if (1..=5).contains(&ext) && after.is_none_or(|c| !(c.is_alphanumeric() || "\\/._-".contains(c))) {
            return k + 1 + ext;
        }
    }
    if let Some(k) = [" klasör", " dizin", " folder", " directory", " içinde", " içine", " altında", " altına", " deposu"].iter().filter_map(|w| s.find(w)).min() {
        return k;
    }
    s.char_indices().find(|(_, c)| c.is_whitespace() || "'’!".contains(*c)).map_or(s.len(), |(k, _)| k)
}

fn base_folder(w: &str) -> Option<&'static str> {
    const ALL: &[(&str, &str)] = &[
        ("masaust", "Desktop"), ("desktop", "Desktop"), ("indirilen", "Downloads"), ("indirme", "Downloads"), ("downloads", "Downloads"), ("belgeler", "Documents"), ("dokumanlar", "Documents"),
        ("documents", "Documents"), ("resimler", "Pictures"), ("pictures", "Pictures"), ("videolar", "Videos"), ("videos", "Videos"), ("muzikler", "Music"),
    ];
    ALL.iter().find(|(s, _)| w.starts_with(s)).map(|x| x.1)
}

/// The forms an order takes; "sildim" and "silme" are not among them.
const FORMS: &[(&str, &str)] = &[
    ("{SIL}", "sil|silsene|silin|siler|silebilir|siliver|kaldir"),
    ("{TASI}", "tasi|tasisana|tasir|tasiyabilir|tasiyiver|at"),
    ("{KOP}", "kopyala|kopyalasana|kopyalar|kopyalayabilir|kopyalayiver"),
    ("{AC}", "ac|acsana|acar|acabilir|aciver"),
    ("{YAP}", "yap|yapsana|yapar|yapabilir|yapiver|cevir|cevirir|cevirsene|donustur|donusturur"),
    ("{GEC}", "gec|gecir|gecirir|gecer|al|alir|yap|yapar|yapsana|cevir|cevirir"),
    ("{KUR}", "olustur|olusturur|olustursana|olusturabilir|ac|acar|acsana|yap|yapar|yapsana"),
    ("{GOS}", "goster|gosterir|gostersene|gosterebilir"),
    ("{YAZ}", "yaz|yazar|yazsana|yazabilir|yaziver"),
    ("{KOY}", "koy|koyar|koysana|kopyala|kopyalar|kopyalasana|at|atar|al|ekle"),
    ("{BAS}", "bas|basar|bassana|tikla|tiklar|tiklasana"),
    ("{THE}", "the|a|an|my|this|that"),
];

/// (shape, tool, arguments). In a shape: a|b either, word* begins so, ? may be missing. P a path, Q something in quotes, N a number,
/// W some words, R all the rest, F a kind of file, B a folder Windows has for everyone, K keys.
const SHAPES: &[(&str, &str, &str)] = &[
    /* files */
    ("P dosya*|klasor*? {SIL}", "delete_path", "path={P1}"),
    ("delete|remove|trash {THE}? file|folder? P", "delete_path", "path={P1}"),
    ("P dosya*|klasor*? P klasor*? icine|altina? {TASI}", "move_path", "from={P1};to={P2}"),
    ("move {THE}? file|folder? P to|into {THE}? folder? P folder?", "move_path", "from={P1};to={P2}"),
    ("P dosya*|klasor*? B klasor*? {TASI}", "move_path", "from={P1};to={B1}"),
    ("move {THE}? file|folder? P to|into {THE}? B folder?", "move_path", "from={P1};to={B1}"),
    ("P dosya*|klasor*? P klasor*? icine? {KOP}", "copy_path", "from={P1};to={P2}"),
    ("copy {THE}? file|folder? P to|into {THE}? folder? P folder?", "copy_path", "from={P1};to={P2}"),
    ("P dosya*|klasor*? B klasor*? {KOP}", "copy_path", "from={P1};to={B1}"),
    ("copy {THE}? file|folder? P to|into {THE}? B folder?", "copy_path", "from={P1};to={B1}"),
    ("P dosya*|klasor*? {AC}", "open_path", "path={P1}"),
    ("open|show {THE}? file|folder? P", "open_path", "path={P1}"),
    ("P dosya*|klasor*? nerede? klasor*|gezgin*|explorer*? secili? {GOS}", "reveal_path", "path={P1}"),
    ("show|reveal {THE}? file? P in {THE}? file? explorer|folder", "reveal_path", "path={P1}"),
    ("P dosya*|resm*|video*? F bicim*|format*|olarak? {YAP}|kaydet", "convert_file", "path={P1};format={F1}"),
    ("convert|turn|change {THE}? file? P to|into {THE}? F", "convert_file", "path={P1};format={F1}"),
    ("P klasor*? icinde|icine|altinda|altina? Q|W diye|adinda|adli|isimli|adiyla yeni? bir? yeni? klasor {KUR}", "make_dir", "path={P1}\\{X1}"),
    ("B klasor*? icinde|icine? Q|W diye|adinda|adli|isimli|adiyla yeni? bir? yeni? klasor {KUR}", "make_dir", "path={B1}\\{X1}"),
    ("create|make {THE}? new? folder|directory called|named Q|W in|on|inside {THE}? folder? P folder?", "make_dir", "path={P1}\\{X1}"),
    ("create|make {THE}? new? folder|directory called|named Q|W in|on|inside {THE}? B folder?", "make_dir", "path={B1}\\{X1}"),
    ("P dosya*? Q {YAZ}", "write_text", "path={P1};content={Q1}"),
    ("write Q in|into|to {THE}? file? P", "write_text", "path={P1};content={Q1}"),
    /* the clipboard, typing */
    ("Q yazi*|metn*|soz*? pano* {KOY}", "clipboard_set", "text={Q1}"),
    ("pano* Q yazi*|metn*? {KOY}", "clipboard_set", "text={Q1}"),
    ("copy|put {THE}? words|word|text|line? Q to|on|in|into {THE}? clipboard", "clipboard_set", "text={Q1}"),
    ("pano* ne var|yaziyor|yazili", "clipboard_get", ""),
    ("pano* oku|okur|okusana", "clipboard_get", ""),
    ("read|show me? {THE}? clipboard", "clipboard_get", ""),
    ("imlec* oldugu yere Q {YAZ}", "type_text", "text={Q1}"),
    ("kullandigim|acik|actigim program*|uygulama*|pencere* Q {YAZ}", "type_text", "text={Q1}"),
    ("buraya|suraya Q {YAZ}", "type_text", "text={Q1}"),
    ("type|write Q where {THE}? cursor is", "type_text", "text={Q1}"),
    ("type Q", "type_text", "text={Q1}"),
    ("type Q in|into {THE}? app|window|program i|i'm|am? was|am? using?", "type_text", "text={Q1}"),
    /* windows and looks */
    ("bu|su? pencere* sol yari*|taraf* yasla|al|koy|yerlestir|diz", "window_layout", "layout=left-half"),
    ("bu|su? pencere* sag yari*|taraf* yasla|al|koy|yerlestir|diz", "window_layout", "layout=right-half"),
    ("bu|su? pencere* ortala", "window_layout", "layout=center"),
    ("windows*|sistem*|bilgisayar*? koyu|karanlik tema*|mod* {GEC}", "dark_mode", "mode=dark"),
    ("windows*|sistem*|bilgisayar*? acik|aydinlik tema*|mod* {GEC}", "dark_mode", "mode=light"),
    ("switch|change|set|turn|put windows to|into dark mode|theme", "dark_mode", "mode=dark"),
    ("switch|change|set|turn|put windows to|into light mode|theme", "dark_mode", "mode=light"),
    ("W pencere*|uygulama*? one getir|al|cikar", "focus_app", "name={W1}"),
    ("bring {THE}? W window|app? to {THE}? front", "focus_app", "name={W1}"),
    /* what is kept */
    ("save|write|add|take {THE}? note : R", "note_add", "text={R}"),
    ("read me? my notes to? me?", "notes_read", ""),
    ("show me? my notes", "notes_read", ""),
    ("tick|check|cross off Q|W", "todo_done", "item={X1}"),
    ("sunu|bunu unutma|hatirla : R", "remember", "fact={R}"),
    ("sunu|bunu aklinda tut : R", "remember", "fact={R}"),
    ("remember that R", "remember", "fact={R}"),
    ("remember this? : R", "remember", "fact={R}"),
    ("W ile ilgili|alakali bildig*|bildikler*|her? sey*? unut", "forget", "about={W1}"),
    ("W hakkinda bildig*|bildikler* unut", "forget", "about={W1}"),
    ("forget what|everything|all you know|remember about {THE}? W", "forget", "about={W1}"),
    ("bundan|sundan ders cikar|al : R", "learn", "lesson={R}"),
    ("sunu|bunu ogren : R", "learn", "lesson={R}"),
    ("learn this for? next? time? : R", "learn", "lesson={R}"),
    ("bana? artik|hep? bana? bundan? sonra? bana? kisa cevap*|yanit* ver|yaz", "set_persona", "length=short"),
    ("bana? artik|hep? bana? bundan? sonra? bana? uzun|ayrintili|detayli cevap*|yanit* ver|yaz", "set_persona", "length=detailed"),
    ("from now on call me W", "set_persona", "user_name={W1}"),
    ("call me W from now on", "set_persona", "user_name={W1}"),
    ("bana artik W de", "set_persona", "user_name={W1}"),
    ("bana? bundan sonra bana? W de", "set_persona", "user_name={W1}"),
    /* messages: the exact words are in quotes, and a card shows them before they go */
    ("whatsapp* W Q {YAZ}|gonder|de|soyle", "send_message", "app=WhatsApp;chat={W1};text={Q1}"),
    ("discord* W Q {YAZ}|gonder|de|soyle", "send_message", "app=Discord;chat={W1};text={Q1}"),
    ("send|text|message|tell W Q on|over|in|via whatsapp", "send_message", "app=WhatsApp;chat={W1};text={Q1}"),
    ("send|text|message|tell W Q on|over|in|via discord", "send_message", "app=Discord;chat={W1};text={Q1}"),
    ("send Q to W on|over|in|via whatsapp", "send_message", "app=WhatsApp;chat={W1};text={Q1}"),
    ("send Q to W on|over|in|via discord", "send_message", "app=Discord;chat={W1};text={Q1}"),
    /* the screen */
    ("ekran*? x? N y? N nokta*|konum*? {BAS}", "click", "x={N1};y={N2}"),
    ("click at|on? x? N y? N", "click", "x={N1};y={N2}"),
    ("ekran*? Q yazi*|yazan*|dugme*|buton*|baglanti*|link*? {BAS}", "click_text", "text={Q1}"),
    ("click|press {THE}? text|button|link|word? Q button|link|text? on? {THE}? screen?", "click_text", "text={Q1}"),
    ("ondeki|bu|su|acik? pencere*|ekran*? W dugme*|buton* {BAS}", "click_text", "text={W1}"),
    ("click|press {THE}? W button in|on? {THE}? window|screen|app? in? front?", "click_text", "text={W1}"),
    ("fare*|imlec* x? N y? N nokta*? gotur|tasi|getir tiklama?", "move_mouse", "x={N1};y={N2}"),
    ("move {THE}? mouse|pointer|cursor to x? N y? N without? clicking?", "move_mouse", "x={N1};y={N2}"),
    ("N N nokta* N N nokta* surukle", "drag", "from_x={N1};from_y={N2};to_x={N3};to_y={N4}"),
    ("drag from N N to N N", "drag", "from_x={N1};from_y={N2};to_x={N3};to_y={N4}"),
    ("sayfa*|ekran*? biraz? asagi|asagiya biraz? kaydir|in", "scroll", "direction=down"),
    ("sayfa*|ekran*? biraz? yukari|yukariya biraz? kaydir|cik", "scroll", "direction=up"),
    ("scroll {THE}? page|screen? down {THE}? bit|little?", "scroll", "direction=down"),
    ("scroll {THE}? page|screen? up {THE}? bit|little?", "scroll", "direction=up"),
    ("K bas|basar|bassana", "press_keys", "keys={K1}"),
    ("press|hit K", "press_keys", "keys={K1}"),
    /* pages of results, FoolMoon's own windows */
    ("tarayici*|google*? Q ara|arama* sonuc*? {AC}|{GOS}", "open_search_page", "query={Q1}"),
    ("open {THE}? google? results|search page? for Q|W in {THE}? browser", "open_search_page", "query={X1}"),
    ("eski|onceki? konusma*|sohbet* {AC}|{GOS}", "open_conversations", ""),
    ("show|open me? our|my|the old|earlier|past? conversations|chats", "open_conversations", ""),
];

#[derive(Default, Clone)]
struct Caps(Vec<(char, String)>);
impl Caps {
    /// "P1" the first path, "X1" the first quote or words, "R" the rest.
    fn get(&self, slot: &str) -> Option<&str> {
        let (k, n) = (slot.chars().next()?, slot[1..].parse::<usize>().unwrap_or(1));
        self.0.iter().filter(|(c, _)| *c == k || (k == 'X' && matches!(c, 'Q' | 'W'))).nth(n - 1).map(|x| x.1.as_str())
    }
}

fn fits(alt: &str, t: &Tok) -> bool {
    match alt.strip_suffix('*') {
        Some(start) => t.kind == Kind::Word && t.n.starts_with(start),
        None if alt == ":" => t.kind == Kind::Colon,
        None => t.kind == Kind::Word && (t.n == alt || t.raw.eq_ignore_ascii_case(alt)),
    }
}

fn go(shape: &[&str], toks: &[Tok], text: &str, caps: &mut Caps) -> bool {
    let Some((&want, shape)) = shape.split_first() else { return toks.is_empty() };
    let (want, may) = want.strip_suffix('?').map_or((want, false), |w| (w, true));
    let kept = caps.0.len();
    for alt in want.split('|').filter(|a| !a.is_empty()) {
        let slot = Some(alt).filter(|a| a.len() == 1).and_then(|a| a.chars().next()).filter(char::is_ascii_uppercase);
        let Some(slot) = slot else {
            if toks.first().is_some_and(|t| fits(alt, t)) && go(shape, &toks[1..], text, caps) {
                return true;
            }
            caps.0.truncate(kept);
            continue;
        };
        let most = if matches!(slot, 'W' | 'R' | 'K') { toks.len() } else { toks.len().min(1) };
        // as few words as will do; the rest always runs to the end
        for n in (if slot == 'R' { toks.len().max(1) } else { 1 })..=most {
            let took = &toks[..n];
            let said = text.get(took[0].at..took[n - 1].end).unwrap_or_default().trim().trim_end_matches(['.', '!', '?']);
            let got = match slot {
                'P' => (took[0].kind == Kind::Path).then(|| took[0].raw.clone()),
                'Q' => (took[0].kind == Kind::Quote).then(|| took[0].raw.clone()),
                'N' => (took[0].kind == Kind::Num).then(|| took[0].n.clone()),
                'F' => Some(took[0].clone()).filter(|t| t.kind == Kind::Word).and_then(|t| super::jobs::format_of(&t.raw)).map(str::to_string),
                'B' => Some(&took[0]).filter(|t| t.kind == Kind::Word).and_then(|t| base_folder(&t.n)).map(str::to_string),
                'K' => (n <= 4).then(|| super::jobs::keys_of(said)).flatten(),
                'W' => (n <= 6 && took.iter().all(|t| matches!(t.kind, Kind::Word | Kind::Num))).then(|| super::jobs::stem(said)),
                _ => Some(said.to_string()),
            };
            let Some(got) = got.filter(|g| !g.is_empty()) else { continue };
            caps.0.push((slot, got));
            if go(shape, &toks[n..], text, caps) {
                return true;
            }
            caps.0.truncate(kept);
        }
    }
    may && go(shape, toks, text, caps)
}

fn whole(shape: &str) -> String {
    FORMS.iter().fold(shape.to_string(), |s, (k, v)| s.replace(k, v))
}

fn pieces(text: &str) -> Vec<Tok> {
    let mut t = cut(text);
    t.retain(|t| t.kind != Kind::Word || !AIR.contains(&t.n.as_str()));
    let polite = t.len() > 2 && ["can", "could", "would", "will"].contains(&t[0].n.as_str()) && t[1].n == "you";
    if polite { t.split_off(2) } else { t }
}

/// The tool and its arguments when the sentence says all of it and nothing else.
pub(super) fn direct(text: &str) -> Option<(&'static str, Value)> {
    let text = text.trim();
    if text.chars().count() > 400 || text.contains('\n') {
        return None;
    }
    let toks = pieces(text);
    SHAPES.iter().find_map(|(shape, tool, args)| {
        let shape = whole(shape);
        let mut caps = Caps::default();
        if !go(&shape.split(' ').collect::<Vec<_>>(), &toks, text, &mut caps) {
            return None;
        }
        let mut out = serde_json::Map::new();
        for (k, v) in args.split(';').filter_map(|a| a.split_once('=')) {
            let mut v = v.to_string();
            while let Some((a, b)) = v.find('{').zip(v.find('}')).filter(|(a, b)| a < b) {
                let got = caps.get(&v[a + 1..b])?.replace(['{', '}'], "");
                v = format!("{}{got}{}", &v[..a], &v[b + 1..]);
            }
            out.insert(k.to_string(), json!(v));
        }
        Some((*tool, Value::Object(out)))
    })
}

/// Can it be done as said? What is not there, or is there already, is looked into by the model.
pub(super) fn ready(tool: &str, a: &Value) -> bool {
    let there = |k: &str| a[k].as_str().is_some_and(|p| crate::tools::path(p).is_ok_and(|p| p.exists()));
    match tool {
        "delete_path" | "open_path" | "reveal_path" | "convert_file" => there("path"),
        "move_path" | "copy_path" => there("from"),
        "write_text" => !there("path"),
        "make_dir" => a["path"].as_str().and_then(|p| p.rsplit('\\').next()).is_some_and(|n| super::jobs::file_name(n).is_ok()),
        _ => true,
    }
}

/// What the user hears, where the tool's own words are for a model.
pub(super) fn heard(tool: &str, a: &Value) -> Option<String> {
    let t = |a: &str, b: &str| Some(crate::tools::t(a, b));
    match tool {
        "remember" => t("Aklımda tutacağım.", "I'll remember that."),
        "learn" => t("Öğrendim, bir dahaki sefere öyle yapacağım.", "Learned. I'll do it that way next time."),
        "set_persona" => match a["user_name"].as_str() {
            Some(n) => t(&format!("Tamam, {n}."), &format!("Okay, {n}.")),
            None => t("Tamam, bundan sonra öyle.", "Okay, from now on."),
        },
        _ => None,
    }
}

/// (tool, groups of words that all have to be there, in any order). P, Q and N as above. Only sentences that ask: a word of the past
/// ("indirmiştim") is in none of them.
const HINTS: &[(&str, &str)] = &[
    ("site_change", "site*|websites* rengi*|tasarimi*|bolum*|baslig*|yazisi* yap|degistir|ekle|sil|kaldir|cevir"),
    ("site_change", "website|site|page color|colour|design|section|heading|title change|make|add|remove|delete my|the"),
    ("site_make", "site|sitesi|websitesi|web yap|olustur|hazirla|kur|tasarla|yapar|hazirlar"),
    ("site_make", "website|site|homepage|landing make|build|create|design"),
    ("clipboard_set", "pano* kopyala|koy|al|at|ekle|kopyalar"),
    ("clipboard_set", "clipboard copy|put that|this|text|words"),
    ("clipboard_get", "pano* ne|oku"),
    ("clipboard_get", "clipboard what|what's|read|show"),
    ("selected_text", "sectigim|secili|sectiklerim yazi*|metn*|cumle*|kism*|paragraf* cevir*|acikla*|ozetle*|duzelt*|oku*|yorumla*"),
    ("selected_text", "selected|highlighted|selection text|selection|sentence|paragraph|part|line explain|translate|summarize|summarise|fix|read|what"),
    ("wait_for_user", "ben giris yapana|girene kadar bekle"),
    ("wait_for_user", "wait until|till i sign*|log* in"),
    ("wait_for", "bitince|bittiginde|bittigi|tamamlaninca|tamamlandigi|tamamlandiginda|kapaninca|gelince|dolunca haber|soyle|kapat*|uyut*|uyku*|kilitle*"),
    ("wait_for", "when|once done|finishes|finished|ends|closes|complete|completes tell|let|sleep|shut|lock|restart"),
    ("wait", "N saniye|dakika bekle"),
    ("wait", "wait for second|seconds"),
    ("learn", "ders cikar|al"),
    ("learn", "bunu|sunu ogren"),
    ("learn", "learn this|that"),
    ("remember", "unutma|hatirla|aklinda bunu|sunu|adi|adim|dogum|seviyorum|sevmiyorum|alerj*"),
    ("remember", "remember that|this"),
    ("forget", "unut bildig*|bildikler*|soyledig*"),
    ("forget", "forget what|everything|that"),
    ("note_add", "not al|dus|tut"),
    ("note_add", "note save|take|make|add|write"),
    ("notes_read", "notlarim*|notlarda oku|goster|ne"),
    ("notes_read", "notes read|show|what"),
    ("todo_done", "yapilacak* tamamladim|bitti|bitirdim|isaretle"),
    ("todo_done", "tick|cross|check off"),
    ("todo_add", "yapilacak* ekle"),
    ("todos_list", "yapilacak* ne|neler|goster|oku"),
    ("use_skill", "beceri*|skill* oku|kullan|read|use|follow"),
    ("open_connections", "baglamak istiyorum"),
    ("open_connections", "link|connect to with? you moonagent? want|like|let"),
    ("open_conversations", "eski|onceki konusma*|sohbet* ac|goster|bul"),
    ("open_conversations", "old|earlier|past conversations|chats show|open|find"),
    ("enable_tools", "kodlama|kod araclar* ac"),
    ("enable_tools", "coding tools turn|enable"),
    ("list_browsers", "tarayici* hangi|neler kurulu|yuklu|var"),
    ("list_browsers", "browsers which|what installed|have"),
    ("list_games", "oyun* hangi|neler|liste* yuklu|kurulu|var"),
    ("list_games", "games list|which|what installed|have"),
    ("list_running_apps", "program*|uygulama* hangi|neler|ne acik|calisiyor"),
    ("list_running_apps", "apps|programs|applications which|what open|running"),
    ("system_info", "ram*|disk*|bellek*|depolama* ne|kac|bos"),
    ("system_info", "disk|memory|ram|storage how|much free|have|left"),
    ("pc_slow", "neden|niye yavas*"),
    ("pc_slow", "why slow"),
    ("talks_find", "ne|neler konus*|konustuk|konusmustuk"),
    ("talks_find", "what did we|they talk|say about|on"),
    ("messages_recent", "mesaj* son|gelen|yeni oku|goster|ne|var"),
    ("messages_recent", "messages latest|last|new|recent|my read|show|what"),
    ("send_message", "whatsapp*|discord* yaz|gonder|soyle"),
    ("send_message", "whatsapp|discord send|tell|text"),
    ("look_at_screen", "ekran* ne|bak gor*|var|yaziyor|bak"),
    ("look_at_screen", "screen look|what|see|read"),
    ("find_files", "dosya*|belge*|ozgecmis*|fotograf* bul|nerede"),
    ("find_files", "find my|the file|document|folder"),
    ("find_products", "bul|oner|goster lira|tl|satin|ucuz|fiyat*"),
    ("find_products", "find|show|recommend buy|cheap|under|price*"),
    ("find_images", "resim*|resm*|fotograf*|gorsel* goster|bul"),
    ("find_images", "pictures|images|photos show|find of"),
    ("search_web", "internet* ara|arastir|bak"),
    ("search_web", "search web|internet|online"),
    ("look_up", "kimdir|nedir"),
    ("look_up", "who was|is"),
    ("open_search_page", "arama* sonuc* ac|goster"),
    ("open_search_page", "results page open|show browser"),
    ("open_search_page", "google* arama* tarayici*|chrome*|edge*|firefox*|zen* ac|goster"),
    ("open_search_page", "google|search chrome|edge|firefox|browser open results|search"),
    ("media", "youtube*|muzi*|sarki*|video*|calan|calani duraklat|duraklatir|durdur|durdurur|sustur|beklet|bekletir"),
    ("media", "music|song|video|youtube|playing pause|resume|unpause|stop|skip"),
    ("play_music", "dinle* ac|cal|koy|bul sey*|muzi*|sarki*|parca*"),
    ("play_music", "neseli|sakin|hareketli|huzunlu|rahatlatici|enerjik sey*|muzi*|sarki*|parca* ac|cal|koy"),
    ("play_music", "play|put something|music|songs calm|happy|upbeat|relaxing|sad|quiet|to|for"),
    ("youtube_play", "youtube* video*|izle* ac|oynat|goster"),
    ("youtube_play", "youtube video open|play|show|watch"),
    ("download_media", "video*|sarki*|sayfa*|muzi* indir|indirir|indirsene"),
    ("download_media", "download video|song|music"),
    ("timer_cancel", "sayac*|zamanlayici*|alarm* iptal"),
    ("timer_cancel", "timer|alarm cancel|stop"),
    ("undo_last", "undo what|that|last|it"),
    ("run_powershell", "powershell"),
    ("read_page", "http* oku|ozetle|cevir"),
    ("read_page", "http* read|summarize|summarise|sum|translate"),
    ("open_path", "B gezgin*|explorer*|klasor* goster|ac"),
    ("open_path", "B explorer|folder open|show"),
    ("word_write", "docx|word yaz|hazirla|olustur|yazar|hazirlar dilekce*|odev*|rapor*|mektup*|ozet*|kompozisyon*|makale*|belge*|tablo*|kelimelik"),
    ("word_write", "docx|word write|make|create|prepare report|letter|essay|paper|table|petition|homework|document"),
    ("list_dir", "P klasor*|dizin* ne|neler|listele"),
    ("list_dir", "P folder|directory what|list|show"),
    ("list_dir", "B neler|ne var"),
    ("read_text", "P dosya* oku|ozetle|ne"),
    ("convert_file", "E F|pdf|word|docx|excel cevir|cevirir|donustur|donusturur|convert|turn"),
    ("write_text", "E olustur|yaz|yazar|olusturur icine|iceri*|icinde"),
    ("write_text", "E create|make|write with|saying|containing|put"),
    ("read_text", "E oku|okur|ozetle"),
    ("read_text", "E read|summarize|summarise"),
    ("read_text", "P read|summarize|summarise"),
    ("read_lines", "P satir*|lines"),
    ("write_text", "P Q yaz|ekle|write|append|add"),
    ("move_path", "P tasi|move"),
    ("copy_path", "P kopyala|copy"),
    ("delete_path", "P sil|delete"),
    ("convert_file", "P F yap|cevir|donustur|convert"),
    ("make_dir", "klasor olustur|ac diye|adinda"),
    ("make_dir", "folder create|make called|named"),
    ("code_search", "P kod*|code|proje* ara|search|find Q"),
    ("patch_file", "P Q yerine|replace"),
    ("project_run", "P test*|derle|build|lint calistir|run|the|derle"),
    ("git_inspect", "P depo*|git|repo ne|log|diff|status|show"),
    ("git_commit", "P commit et|everything|with|message"),
    ("type_text", "Q yaz|type imlec*|program*|uygulama*|cursor|app"),
    ("click_text", "tikla|bas|click|press yazi*|dugme*|buton*|text|button"),
    ("press_keys", "ctrl*|alt*|shift* bas|press"),
    ("focus_app", "pencere* one getir"),
    ("window_layout", "pencere* yan|yanyana|alt|kose* diz|dizer|yerlestir|koy|bol|sirala"),
    ("window_layout", "windows side|tile|grid|half|corner arrange|put|tile|line|snap"),
    ("system_power", "bilgisayar*|pc*|makine*|ekran* kilitle|kilitler|kilitleyiver|kilitlesene"),
    ("system_power", "lock computer|pc|screen|laptop my|the"),
    ("open_settings", "nereden|nerede kisayol*|ayar*|tema*|dil*|ses*|bildirim* degis*|ayarla*|acilir|acarim|yapilir|kapatilir|kapatirim"),
    ("open_settings", "where shortcut*|setting*|theme|language|voice|notifications change|set|turn|find"),
    ("dark_mode", "tema*|mod* koyu|karanlik yap*|gec*|al|ac"),
    ("set_persona", "bundan|artik sonra|cevap*|bana bana|cevap*|kisa|uzun|de"),
    ("set_persona", "call me now|on"),
];

/// Tools for work on code; they are switched on when a sentence is plainly about one of them.
pub(crate) const CODING: &[&str] = &["code_search", "read_lines", "patch_file", "project_run", "git_inspect", "git_commit"];

/// Tools that need nothing looked up before them: when the words are plainly about one of these and a model reaches for another, the
/// round is asked for again with this one alone (see `moon::turns::strayed`).
pub(crate) const PLAIN: &[&str] = &[
    "clipboard_set", "clipboard_get", "selected_text", "site_make", "site_change", "wait_for", "wait_for_user", "remember", "note_add", "notes_read", "todo_add", "todos_list", "media", "play_music", "search_web",
    "open_search_page", "window_layout", "system_power", "open_settings", "list_browsers", "list_games", "word_write", "dark_mode", "timer_cancel", "open_path", "read_text", "send_message", "convert_file", "write_text",
];

/// The tool a sentence is plainly about.
pub(crate) fn hint(text: &str) -> Option<&'static str> {
    let toks = pieces(text);
    if toks.is_empty() || toks.len() > 28 {
        return None;
    }
    if let Some((tool, _)) = direct(text) {
        return Some(tool);
    }
    let one = |alt: &str| match alt {
        "P" => toks.iter().any(|t| t.kind == Kind::Path),
        "Q" => toks.iter().any(|t| t.kind == Kind::Quote),
        "N" => toks.iter().any(|t| t.kind == Kind::Num),
        // a file by its name alone ("notlar.txt")
        "E" => toks.iter().any(|t| t.kind == Kind::Word && ["txt", "md", "csv", "json", "log", "docx", "xlsx", "pdf"].iter().any(|x| t.n.ends_with(&format!(".{x}")))),
        "F" => toks.iter().any(|t| t.kind == Kind::Word && super::jobs::format_of(t.raw.split(['\'', '’']).next().unwrap_or_default()).is_some()),
        "B" => toks.iter().any(|t| t.kind == Kind::Word && base_folder(&t.n).is_some()),
        _ => toks.iter().any(|t| fits(alt, t) || (alt == "http*" && t.raw.starts_with("http"))),
    };
    HINTS.iter().find(|(_, groups)| groups.split(' ').filter(|g| !g.ends_with('?')).all(|g| g.split('|').any(one))).map(|h| h.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> String {
        direct(text).map_or("-".into(), |(t, a)| format!("{t} {a}"))
    }

    #[test]
    fn what_is_said_whole_is_done_without_a_model() {
        for (text, want) in [
            (r"D:\eski.txt dosyasını sil", r#"delete_path {"path":"D:\\eski.txt"}"#),
            (r"delete the file C:\My Work\old one.txt please", r#"delete_path {"path":"C:\\My Work\\old one.txt"}"#),
            (r"D:\a.txt dosyasını D:\Belgeler klasörüne taşı", r#"move_path {"from":"D:\\a.txt","to":"D:\\Belgeler"}"#),
            (r"D:\a.txt'yi masaüstüne kopyalar mısın", r#"copy_path {"from":"D:\\a.txt","to":"Desktop"}"#),
            (r"copy C:\Work\b.txt to E:\Backup", r#"copy_path {"from":"C:\\Work\\b.txt","to":"E:\\Backup"}"#),
            (r"D:\Tatil\foto.png dosyasını jpg yap", r#"convert_file {"format":"jpg","path":"D:\\Tatil\\foto.png"}"#),
            (r"convert C:\Work\talk.wav to mp3", r#"convert_file {"format":"mp3","path":"C:\\Work\\talk.wav"}"#),
            (r"D:\Belgeler içinde Ödevler diye klasör oluştur", r#"make_dir {"path":"D:\\Belgeler\\Ödevler"}"#),
            ("belgelerimde Projeler diye bir klasör oluştur", r#"make_dir {"path":"Documents\\Projeler"}"#),
            (r"create a folder called New Plans in C:\Work", r#"make_dir {"path":"C:\\Work\\New Plans"}"#),
            (r"D:\Tatil\foto.jpg nerede, klasöründe seçili göster", r#"reveal_path {"path":"D:\\Tatil\\foto.jpg"}"#),
            (r"show C:\Work\report.docx in File Explorer", r#"reveal_path {"path":"C:\\Work\\report.docx"}"#),
            (r#""0212 555 00 00" yazısını panoya koy"#, r#"clipboard_set {"text":"0212 555 00 00"}"#),
            (r#"copy the words "see you soon" to my clipboard"#, r#"clipboard_set {"text":"see you soon"}"#),
            ("panomda ne yazıyor", "clipboard_get {}"),
            (r#"kullandığım programa "geliyorum" yaz"#, r#"type_text {"text":"geliyorum"}"#),
            (r#"type "on my way" into the app I was using"#, r#"type_text {"text":"on my way"}"#),
            ("pencereyi sol yarıya yasla", r#"window_layout {"layout":"left-half"}"#),
            ("Windows'u koyu temaya geçir", r#"dark_mode {"mode":"dark"}"#),
            ("Word penceresini öne getir", r#"focus_app {"name":"Word"}"#),
            ("Visual Studio Code'u öne getir", r#"focus_app {"name":"Visual Studio Code"}"#),
            ("bring the Chrome window to the front", r#"focus_app {"name":"Chrome"}"#),
            ("save a note: the wifi code is on the fridge", r#"note_add {"text":"the wifi code is on the fridge"}"#),
            ("şunu unutma: kız kardeşimin adı Elif", r#"remember {"fact":"kız kardeşimin adı Elif"}"#),
            ("remember that I am allergic to peanuts.", r#"remember {"fact":"I am allergic to peanuts"}"#),
            ("bundan ders çıkar: o klasör için önce D sürücüsüne bakacaksın", r#"learn {"lesson":"o klasör için önce D sürücüsüne bakacaksın"}"#),
            ("bana artık kısa cevaplar ver", r#"set_persona {"length":"short"}"#),
            ("from now on call me Captain", r#"set_persona {"user_name":"Captain"}"#),
            (r#"WhatsApp'tan Ece'ye "yarım saate oradayım" yaz"#, r#"send_message {"app":"WhatsApp","chat":"Ece","text":"yarım saate oradayım"}"#),
            (r#"send Sam "running late" on Discord"#, r#"send_message {"app":"Discord","chat":"Sam","text":"running late"}"#),
            ("ekranda 500, 300 noktasına tıkla", r#"click {"x":"500","y":"300"}"#),
            ("click at x 200, y 800", r#"click {"x":"200","y":"800"}"#),
            (r#"ekrandaki "Devam et" yazısına tıkla"#, r#"click_text {"text":"Devam et"}"#),
            ("öndeki pencerede Kaydet düğmesine bas", r#"click_text {"text":"Kaydet"}"#),
            ("press the Export button in the window in front", r#"click_text {"text":"Export"}"#),
            ("100,100 noktasından 600,600 noktasına sürükle", r#"drag {"from_x":"100","from_y":"100","to_x":"600","to_y":"600"}"#),
            ("sayfayı aşağı kaydır", r#"scroll {"direction":"down"}"#),
            ("Ctrl+S'ye bas", r#"press_keys {"keys":"ctrl+s"}"#),
            ("press alt and tab", r#"press_keys {"keys":"alt+tab"}"#),
            (r#"tarayıcıda "ikinci el gitar" arama sonuçlarını aç"#, r#"open_search_page {"query":"ikinci el gitar"}"#),
            ("open a Google results page for cheap flights in my browser", r#"open_search_page {"query":"cheap flights"}"#),
            ("eski konuşmalarımızı aç", "open_conversations {}"),
        ] {
            assert_eq!(said(text), want, "{text}");
        }
    }

    #[test]
    fn what_asks_for_more_or_tells_of_the_past_is_not_done_here() {
        for text in [
            r"D:\eski.txt dosyasını silme", r"D:\eski.txt dosyasını dün sildim", r"D:\a.txt dosyasını sil ve D:\b.txt dosyasını aç", r"D:\a.txt dosyasını sil, sonra bana haber ver",
            "bana bir hikaye yaz", "panoya ne koydum bilmiyorum", "Ece'ye geliyorum yaz", "bana merhaba de", "forget it", "remember the milk", "bas gitar çal", "sayfayı aşağı kaydırdım", "press release yaz",
            "I closed Discord yesterday", "not almayı seviyorum", "call me later", "tıkla ve kazan ne demek",
        ] {
            assert_eq!(said(text), "-", "{text}");
        }
    }

    #[test]
    fn the_tool_a_sentence_is_about() {
        for (text, want) in [
            ("seçtiğim yazıyı çevir", "selected_text"), ("explain the text I have selected", "selected_text"), ("ben Steam'e giriş yapana kadar bekle", "wait_for_user"),
            ("wait until I have signed in to Epic myself", "wait_for_user"), ("5 saniye bekle", "wait"), ("sana Gmail'imi bağlamak istiyorum", "open_connections"), ("I want to link my Notion to you", "open_connections"),
            ("bu bilgisayarda hangi tarayıcılar kurulu", "list_browsers"), ("list my installed games", "list_games"), ("şu an hangi programlar açık", "list_running_apps"),
            ("how much free disk space and memory do I have", "system_info"), ("read my latest WhatsApp messages", "messages_recent"), ("ekranda ne görüyorsun", "look_at_screen"),
            (r"D:\Belgeler klasöründe ne var", "list_dir"), (r"D:\proje deposunda ne değişmiş", "git_inspect"), (r"D:\proje testlerini çalıştır", "project_run"), ("who was Ada Lovelace", "look_up"),
            ("undo what you just did", "undo_last"), ("sunum becerini oku, ona göre çalış", "use_skill"), ("özgeçmişimi bul", "find_files"), ("https://ornek.com/yazi sayfasını oku, özetle", "read_page"),
            ("kafem için bir site yap", "site_make"), ("dişçi muayenehanem için web sitesi hazırla", "site_make"), ("build me a website for my band", "site_make"),
            ("sitenin rengini lacivert yap", "site_change"), ("siteye fiyatlar bölümü ekle", "site_change"), ("change the color of my website to green", "site_change"),
            // what a 2B and a 4B model missed with every word of it there
            ("YouTube'daki videoyu duraklat ama kapatma", "media"), ("arkada çalan müziği bir dakikalığına beklet", "media"), ("pause the music for a minute", "media"),
            ("Rust'ta ownership nedir, internette ara", "search_web"), ("indirilenleri dosya gezgininde göster", "open_path"), ("masaüstündeki notlar.txt dosyasını oku", "read_text"),
            ("belediyeye sokak lambası için bir dilekçe yaz, belgelerime docx olarak kaydet", "word_write"), ("pencereleri yan yana diz", "window_layout"), ("put my windows side by side", "window_layout"),
            ("kahve almaya çıkıyorum, bilgisayarı kilitleyiver", "system_power"), ("panoya merhaba dünya kopyala", "clipboard_set"), ("WhatsApp'ta Ayşe'ye geliyorum yaz", "send_message"),
            ("masaüstüne alisveris.txt diye bir dosya oluştur, içine süt ve ekmek yaz", "write_text"), ("masaüstündeki rapor.docx dosyasını pdf'e çevir", "convert_file"), ("doğum günüm 5 Mayıs, unutma", "remember"),
            ("klavye kısayollarını nereden değiştiririm", "open_settings"), ("akşam yemeği hazırlarken dinleyebileceğim neşeli bir şeyler aç", "play_music"),
            ("Blender’daki işim sürüyor, tamamlandığı anda makineyi uyutuver", "wait_for"), ("Google'da hava durumu aramasını Chrome'da aç", "open_search_page"),
            ("bana 2000 lira altı kablosuz kulaklık bul", "find_products"), ("show me pictures of red pandas", "find_images"), ("internette ara: 2026 Dünya Kupası'nı kim kazandı", "search_web"),
        ] {
            assert_eq!(hint(text), Some(want), "{text}");
        }
        for text in [
            "merhaba", "teşekkür ederim, süpersin", "canım sıkkın biraz konuşalım mı", "I had a long day, just talk to me", "dün akşam o videoyu indirmiştim, çok güzeldi", "I closed Discord yesterday and slept early",
            "dün bir site yaptım, çok yoruldum", "bu site güvenli mi", "müzik dinlemeyi seviyorum", "what is the best music for studying", "bilgisayarım kilitlendi", "dilekçe nasıl yazılır",
            "bugün pencereleri sildim", "bana neşeli bir şey anlat", "the video was great", "Word mü daha iyi, LibreOffice mi", "bir şarkı sözü yazar mısın, iki satır", "write me a two line poem about rain", "explain gravity in two sentences", "Türkiye'nin başkenti neresi", "12 kere 12 kaç eder", "bana kısa bir fıkra anlat",
        ] {
            assert_eq!(hint(text), None, "{text}");
        }
    }
}
