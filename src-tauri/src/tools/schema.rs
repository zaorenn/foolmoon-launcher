//! The tool list sent to the model, and the short titles the notch shows for a call.

use super::*;

pub(super) fn f(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"type":"function","function":{"name":name,"description":desc,"parameters":{"type":"object","properties":props,"required":required}}})
}

/// Arguments in the types the tool declares. The XML call form is all text and small models
/// often quote numbers, so "5" for an integer or "true" for a yes/no used to be skipped by tools
/// that read `as_u64` / `as_bool` (start_game's minutes, click_text's nth, type_here's enter).
pub fn typed_args(name: &str, mut args: Value) -> Value {
    let Some((props, need)) = takes(name) else { return args };
    // {"arguments": {…}}: the call wrapped once more
    if let Some(inner) = args.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).filter(|(k, v)| v.is_object() && !props.contains_key(*k) && ["arguments", "args", "parameters", "params", "input"].contains(&k.as_str())).map(|x| x.1.clone()) {
        args = inner;
    }
    if let Some(obj) = args.as_object_mut() {
        renamed(obj, &props, &need);
        for (k, v) in obj.iter_mut() {
            if let Some(kind) = props.get(k).and_then(|p| p["type"].as_str()) {
                *v = typed(kind, std::mem::take(v));
            }
            if let Some(one) = props.get(k).and_then(|p| p["enum"].as_array()).and_then(|all| one_of(all, v)) {
                *v = one;
            }
        }
    }
    args
}

type Props = serde_json::Map<String, Value>;
/// The arguments a tool has, and those it needs.
fn takes(name: &str) -> Option<(Props, Vec<String>)> {
    let all = schema();
    let p = &all.as_array()?.iter().find(|t| t["function"]["name"] == name)?["function"]["parameters"];
    let need = p["required"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(str::to_string)).collect();
    Some((p["properties"].as_object()?.clone(), need))
}

/// Other names small models give an argument.
const ALSO: &[(&str, &[&str])] = &[
    ("path", &["file", "file_path", "filepath", "filename", "file_name", "folder", "folder_path", "dir", "directory", "location"]),
    ("folder", &["path", "dir", "directory", "project"]),
    ("from", &["source", "src", "source_path", "path", "file"]),
    ("to", &["destination", "dest", "target", "destination_path", "folder"]),
    ("query", &["q", "search", "search_query", "text", "keywords", "topic", "song", "name", "title"]),
    ("topic", &["query", "name", "text", "subject"]),
    ("name", &["app", "app_name", "application", "program", "game", "title", "skill", "query"]),
    ("text", &["content", "message", "value", "note", "task", "body", "string"]),
    ("content", &["text", "body", "data"]),
    ("url", &["link", "address", "href", "query", "site"]),
    ("chat", &["to", "contact", "recipient", "person", "name", "channel"]),
    ("place", &["city", "location", "name", "query"]),
    ("fact", &["text", "content", "memory"]),
    ("lesson", &["text", "content"]),
    ("about", &["text", "query", "fact", "topic"]),
    ("item", &["text", "task", "name", "title"]),
    ("which", &["name", "label", "id", "timer"]),
    ("keys", &["key", "shortcut", "combo", "hotkey"]),
    ("duration", &["time", "length", "minutes"]),
    ("time", &["at", "when", "hour"]),
    ("script", &["command", "code", "cmd"]),
    ("sentence", &["text", "what", "condition"]),
    ("what", &["text", "message", "reason"]),
    ("task", &["text", "prompt", "message", "question"]),
    ("format", &["to", "target", "type", "extension"]),
    ("message", &["text", "msg"]),
    ("layout", &["position", "mode"]),
    ("mode", &["theme", "value"]),
    ("action", &["command", "type", "state"]),
];

/// An argument that is needed and not there takes the value given under another name, when the tool has no use for that name itself.
fn renamed(obj: &mut Props, props: &Props, need: &[String]) {
    let lacks = |obj: &Props| need.iter().filter(|n| obj.get(*n).is_none_or(Value::is_null)).cloned().collect::<Vec<_>>();
    for want in lacks(obj) {
        let other = ALSO.iter().find(|a| a.0 == want).and_then(|a| a.1.iter().find(|k| obj.contains_key(**k) && !props.contains_key(**k)));
        // (minutes for a duration are minutes)
        if let Some((k, v)) = other.and_then(|k| obj.remove(*k).map(|v| (*k, v))) {
            let v = if want == "duration" && k == "minutes" { json!(format!("{}m", v.to_string().trim_matches('"'))) } else { v };
            obj.insert(want, v);
        }
    }
    // one is missing and one is left over: they are the same
    let left: Vec<String> = obj.keys().filter(|k| !props.contains_key(*k)).cloned().collect();
    if let ([want], [k]) = (lacks(obj).as_slice(), left.as_slice()) {
        if let Some(v) = obj.remove(k) {
            obj.insert(want.clone(), v);
        }
    }
}

/// The choice of `all` that `v` means: "Left_Half" is left-half, "left" only when one begins so.
fn one_of(all: &[Value], v: &Value) -> Option<Value> {
    let bare = |s: &str| s.trim().to_lowercase().replace(['_', ' '], "-");
    let want = bare(v.as_str()?);
    if want.is_empty() {
        return None;
    }
    let same = all.iter().find(|x| x.as_str().is_some_and(|x| bare(x) == want));
    let mut near = all.iter().filter(|x| x.as_str().is_some_and(|x| want.len() >= 3 && bare(x).starts_with(&want)));
    same.or_else(|| near.next().filter(|_| near.next().is_none())).cloned()
}

/// What a call lacks, said so that the next one is right.
pub fn lacking(name: &str, args: &Value) -> Option<String> {
    // (these say themselves what is wrong with a paper)
    if PAPER.contains(&name) || SITE.contains(&name) || name.starts_with("mcp__") {
        return None;
    }
    let (props, need) = takes(name)?;
    let gone: Vec<&str> = need.iter().filter(|n| args[n.as_str()].is_null()).map(String::as_str).collect();
    if gone.is_empty() {
        return None;
    }
    let all = props.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
    Some(super::t(&format!("Eksik: {}. {name} şunları alır: {all}. Kullanıcının cümlesinde varsa oradan al ve yeniden çağır.", gone.join(", ")), &format!("Missing: {}. {name} takes: {all}. Take it from what the user said, if it is there, and call again.", gone.join(", "))))
}

pub(super) fn tool_names() -> Vec<String> {
    schema().as_array().into_iter().flatten().filter_map(|t| t["function"]["name"].as_str().map(str::to_string)).collect()
}

/// The tool a model means by a name it wrote a little differently ("functions.open_app", "openApp", "open-app"). None when it is right
/// already, or no tool's.
pub fn meant_tool(name: &str) -> Option<String> {
    let all = tool_names();
    if all.iter().any(|n| n == name) {
        return None;
    }
    let bare = |s: &str| s.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect::<String>();
    let want = bare(name.rsplit(['.', ':', '/']).next().unwrap_or(name));
    all.into_iter().find(|n| !want.is_empty() && bare(n) == want)
}

pub(super) fn typed(kind: &str, v: Value) -> Value {
    let text = v.as_str().map(|s| s.trim().to_string());
    match (kind, &text) {
        ("integer", Some(s)) => s.parse::<i64>().ok().or_else(|| s.parse::<f64>().ok().filter(|f| f.is_finite()).map(|f| f.round() as i64)).map(Value::from).unwrap_or(v),
        ("number", Some(s)) => s.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::from).unwrap_or(v),
        ("boolean", Some(s)) => match s.fold().as_str() {
            "true" | "yes" | "evet" | "1" => Value::Bool(true),
            "false" | "no" | "hayir" | "0" => Value::Bool(false),
            _ => v,
        },
        ("string", None) if v.is_number() || v.is_boolean() => Value::String(v.to_string()),
        _ => v,
    }
}

pub fn schema() -> Value {
    let mut v = base_schema();
    if let Some(a) = v.as_array_mut() {
        a.extend(crate::computer::schema());
        if crate::code::enabled() {
            a.extend(crate::code::schema());
        }
        a.extend(reach_schema());
        a.extend(crate::mcp::schema());
    }
    v
}

/// Detects compact local models (<= 9B) where pruning unused tool schemas dramatically improves
/// latency and tool-selection accuracy.
pub fn is_compact_model(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    // "35b-a3b": thirty-five billion, of which three work at a time. Its size is the first number
    let whole = m.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).any(|w| w.strip_suffix('b').and_then(|n| n.parse::<f32>().ok()).is_some_and(|n| n > 9.0));
    if whole {
        return false;
    }
    for tag in ["0.5b", "1b", "1.5b", "2b", "3b", "4b", "5b", "6b", "7b", "8b", "9b"] {
        if let Some(pos) = m.find(tag) {
            let before_ok = pos == 0 || !(m.as_bytes()[pos - 1].is_ascii_alphanumeric() || m.as_bytes()[pos - 1] == b'.');
            let after_pos = pos + tag.len();
            let after_ok = after_pos >= m.len() || !m.as_bytes()[after_pos].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
    }
    false
}

/// Small models always have these, whatever was asked.
const CORE: &[&str] = &["open_app", "search_web", "open_settings", "enable_tools", "undo_last", "remember", "forget", "learn", "set_persona", "open_conversations", "open_connections", "wait_for_user"];

/// What a small model is offered for what was asked: the first letters of the words that call for it, the kinds of tools (perms::GROUPS) and
/// single tools beside them. A test sees to it that every tool there is stands somewhere.
struct Bucket {
    words: &'static [&'static str],
    groups: &'static [&'static str],
    tools: &'static [&'static str],
}
const BUCKETS: &[Bucket] = &[
    Bucket {
        words: &["cal", "muzi", "sarki", "play", "song", "music", "spotify", "youtube", "video", "durakla", "pause", "sonraki", "onceki", "ses", "volume", "mute", "sessiz", "hoparlor", "kulakli", "speaker", "headphone", "headset", "film", "izle", "watch"],
        groups: &["media"],
        tools: &["play_music", "youtube_play", "download_media", "open_url"],
    },
    Bucket {
        words: &["ara", "web", "internet", "site", "link", "url", "http", "fiyat", "urun", "satin", "buy", "price", "resim", "foto", "image", "picture", "nedir", "kimdir", "kim", "what", "who", "ozet", "summar", "oku", "read", "hava", "weather", "google", "tarayici", "browser", "sekme", "tab", "haber", "news", "sayfa", "page", "bul", "find"],
        groups: &["web"],
        tools: &["list_browsers"],
    },
    Bucket {
        words: &["dosya", "klasor", "masaustu", "indir", "belge", "file", "folder", "desktop", "download", "document", "tasi", "move", "kopyala", "copy", "sil", "delete", "donustur", "convert", "webp", "png", "jpg", "pdf", "mp3", "mp4", "zip", "cop", "recycle", "yer", "bul", "find", "ac", "open", "rename", "adini"],
        groups: &["files", "read_files"],
        tools: &["open_path", "download_media", "clipboard_get", "clipboard_set"],
    },
    Bucket {
        words: &["not", "note", "yapilacak", "todo", "liste", "list", "pano", "clipboard", "metin", "text", "yaz", "write", "type", "secili", "select", "cevir", "translate", "duzelt", "hatirlat", "remind"],
        groups: &["clipboard"],
        tools: &["note_add", "notes_read", "todo_add", "todos_list", "todo_done", "timer", "alarm", "write_text"],
    },
    Bucket {
        words: &["pencere", "window", "sol", "sag", "left", "right", "yarim", "yari", "tam", "maximi", "minimi", "kapat", "close", "ac", "open", "baslat", "start", "launch", "odak", "focus", "oyun", "game", "program", "uygulama", "app"],
        groups: &["apps"],
        tools: &["list_running_apps", "list_games", "list_browsers"],
    },
    Bucket {
        words: &["timer", "sayac", "alarm", "hatirlat", "remind", "koyu", "acik", "dark", "light", "tema", "theme", "kilit", "lock", "uyku", "uyut", "sleep", "kapat", "shut", "restart", "yeniden", "cpu", "islemci", "ram", "bellek", "memory", "pil", "batarya", "battery", "sistem", "system", "yavas", "slow", "disk", "bilgisayar", "computer", "pc", "bitince", "olunca", "when", "dakika", "saat", "minute", "hour", "dk"],
        groups: &["system", "commands"],
        tools: &["timer", "alarm", "timers_list", "timer_cancel", "wait_for", "system_info", "pc_slow", "list_running_apps", "close_app", "empty_recycle_bin"],
    },
    Bucket {
        words: &["mesaj", "message", "whatsapp", "discord", "telegram", "instagram", "yaz", "write", "soyle", "tell", "gonder", "send", "cevap", "reply", "kim", "who"],
        groups: &["messages"],
        tools: &[],
    },
    Bucket {
        words: &["ekran", "screen", "bak", "look", "gor", "see", "tikla", "tikli", "click", "bas", "press", "tus", "key", "kaydir", "scroll", "surukle", "drag", "fare", "mouse", "imlec", "dugme", "button", "doldur", "fill", "yaz", "type", "su", "bu", "this", "that"],
        groups: &[],
        tools: &["look_at_screen", "click", "click_text", "click_element", "move_mouse", "drag", "scroll", "press_keys", "type_here", "wait", "type_text"],
    },
    Bucket {
        words: &["powershell", "komut", "command", "terminal", "kod", "code", "git", "commit", "proje", "project", "repo", "derle", "build", "test", "hata", "error", "bug", "script", "betik", "fonksiyon", "function"],
        groups: &["commands", "code", "read_files", "files"],
        tools: &[],
    },
    Bucket { words: PAPER_WORDS, groups: &["files", "read_files"], tools: &["open_path"] },
    Bucket { words: TALK_WORDS, groups: &["messages"], tools: &[] },
    Bucket { words: SITE_WORDS, groups: &["web"], tools: &["site_make", "site_change", "find_files", "open_path"] },
    Bucket { words: &["ajan", "agent", "claude", "codex", "gemini", "opencode", "hermes", "beceri", "skill"], groups: &["services"], tools: &[] },
];

/// Tools for papers, and the words that call for them. Their descriptions are long and they are seldom needed: a model on this PC sees them
/// only when a paper is spoken of, was written, or is being worked on, so that the conversation keeps its room.
const PAPER: &[&str] = &["word_write", "word_add"];
const PAPER_WORDS: &[&str] = &[
    "word", "docx", "belge", "document", "odev", "homework", "assignment", "essay", "kompozisyon", "makale", "article", "dilekce", "petition", "rapor", "report", "mektup", "letter", "tutanak", "sozlesme", "contract", "ozgecmis", "cv", "resume",
];

/// What was said in kept calls and recordings, kept back the same way.
const TALK: &[&str] = &["talks_find"];
const TALK_WORDS: &[&str] = &["konus", "talk", "said", "dedi", "demis", "soyledi", "soyleni", "bahset", "toplanti", "meeting", "gorusme", "conversation", "aramada", "recording", "kayit", "oluyo", "olmustu"];

/// What is done in the user's own browser window, kept back the same way.
const TABS: &[&str] = &["browser_do"];
const TABS_WORDS: &[&str] = &["sekme", "tab", "tabs", "tarayici", "browser", "moonbrowser", "kaydir", "scroll"];
/// Tools for websites, kept back the same way.
const SITE: &[&str] = &["site_make", "site_change"];
const SITE_WORDS: &[&str] = &["site", "websi", "websayfa", "web", "website", "webpage", "landing", "portfol", "homepage", "tanitim", "blog"];

/// The words of a sentence, without the marks on letters.
fn words_of(text: &str) -> Vec<String> {
    crate::text::loose(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}
/// A word begins with `start`: Turkish hangs its endings behind. Two letters are too few for that and have to be all of it, or all but an ending
/// after an apostrophe, which is a word of its own here.
fn begins(word: &str, start: &str) -> bool {
    if start.len() <= 2 { word == start } else { word.starts_with(start) }
}

/// Fewer tools for a small model on this PC (4B–9B), chosen by what was asked: it is faster and picks better. `used`: the tools this task has
/// called already, whose neighbours stay at hand.
pub fn schema_for_prompt(prompt: &str, model: &str, used: &[&str]) -> Value {
    let mut full = schema();
    let trimmed = prompt.trim();
    let words = words_of(trimmed);
    for (set, call, at_hand) in [(PAPER, PAPER_WORDS, super::paper::at_hand()), (SITE, SITE_WORDS, super::site::at_hand()), (TALK, TALK_WORDS, false), (TABS, TABS_WORDS, false)] {
        let wanted = at_hand || words.iter().any(|w| call.iter().any(|x| begins(w, x))) || used.iter().any(|t| set.contains(t));
        if let (false, Some(l)) = (wanted, full.as_array_mut()) {
            l.retain(|t| !t["function"]["name"].as_str().is_some_and(|n| set.contains(&n)));
        }
    }
    if !is_compact_model(model) || trimmed.is_empty() || trimmed == "…" {
        return full;
    }
    let Some(arr) = full.as_array() else { return full };
    let holds = |b: &Bucket, tool: &str| b.tools.contains(&tool) || crate::perms::group_of(tool).is_some_and(|g| b.groups.contains(&g));
    let on: Vec<&Bucket> = BUCKETS.iter().filter(|b| words.iter().any(|w| b.words.iter().any(|x| begins(w, x))) || used.iter().any(|t| !CORE.contains(t) && holds(b, t))).collect();
    if on.is_empty() {
        return full;
    }
    let aim = crate::fixes::tool_for(trimmed);
    let keep = |name: &str| CORE.contains(&name) || aim.as_deref() == Some(name) || name.starts_with("mcp_") || name == "use_skill" || on.iter().any(|b| holds(b, name));
    Value::Array(arr.iter().filter(|t| keep(t["function"]["name"].as_str().unwrap_or(""))).cloned().collect())
}

/// Tools that reach past this PC's own tools: connections, skills and other agents. Skills and
/// agents are offered only when some are installed.
pub(super) fn reach_schema() -> Vec<Value> {
    let str_ = |d: &str| json!({"type":"string","description":d});
    let pages = super::SETTINGS_PAGES;
    let mut out = vec![
        f("open_settings", "Open FoolMoon's Settings at a page when the user wants to change or see something in FoolMoon: speech = your spoken voice, its engine and speed; voice = dictation and voice command keys, microphone, Hey Moon, conversation mode, end-of-speech pause; cmds = everything done by voice without a model, and the user's own voice commands; moon = your model, context length and personality; look = colours, launcher, notch and Moon Pet; general = language, theme, start with Windows, the Windows key; keys = shortcuts; links = connected services; comps = downloads; windows = window gap; search = searched folders; about = version. Then tell them in one sentence what to do there.", json!({"page": {"type":"string","enum": pages}}), &["page"]),
        f("enable_tools", "Turn on more tools for this task. coding: search a project's code, read line ranges, patch files, build or test the project, look at git and commit. Call it before working on source code.", json!({"domain": {"type":"string","enum":["coding"]}}), &["domain"]),
        f("open_conversations", "Open the user's conversations with you in a big window, to read old ones, go back to one, start a new one or delete one.", json!({}), &[]),
    ];
    out.push(f("open_connections", "Open FoolMoon's Settings at Connections, where the user links services (GitHub, Gmail, Outlook, calendars, Notion and thousands more through MCP) and adds skills. Use it when they want something you cannot reach yet, and tell them in a sentence what to do there.", json!({}), &[]));
    if !crate::skills::list().is_empty() {
        out.push(f("use_skill", "Read a skill's full instructions before a task it covers (your skills are listed in your instructions).", json!({"name": str_("The skill's name")}), &["name"]));
    }
    let agents = crate::acp::installed();
    if !agents.is_empty() {
        let names = agents.iter().map(|a| format!("{} ({})", a.id, a.name)).collect::<Vec<_>>().join(", ");
        let ids: Vec<&str> = agents.iter().map(|a| a.id.as_str()).collect();
        out.push(f("ask_agent", &format!("Hand a task to another AI agent installed on this PC and get its answer: {names}. Use it for long coding or research work it does better, or when the user asks for it by name. It does not see this conversation, so give it everything it needs."), json!({"agent": {"type":"string","enum": ids}, "task": str_("The whole task")}), &["agent", "task"]));
    }
    out
}

/// Websites: made whole, then changed a piece at a time.
fn site_schema() -> Vec<Value> {
    let str_ = |d: &str| json!({"type":"string","description":d});
    vec![
        f("site_make", "Make a finished website (a shop, a person, an event, a product, an idea). The user watches it come up in the browser. You write the words and say how it looks; every site gets a look of its own.", json!({"name": str_("The site's name"), "style": str_("Only what the user said about its look, in their words (\"dark, elegant, serif\", \"like a newspaper\"). Empty if they said nothing: then one is made that suits it"), "text": str_("The whole page in Markdown: \"# headline\", a sentence or two under it, then the \"## section\" parts THIS subject needs, named and ordered for it and not the same About, Services, Contact every time. Paragraphs, \"- Name: description | price\" lists, \"1. step\" lists, \"### question?\" with its answer, \"> quote\", ![caption](C:\\photo.jpg), \"- Phone: ...\" to get in touch. Real, specific sentences in the user's language, none that would fit any other site. Leave out prices, numbers, addresses and quotes the user did not give."), "color": str_("Main colour, only if the user named one"), "folder": str_("Where to put it, only if the user said")}), &["name", "text"]),
        f("site_change", "Change the website you made, or open it: only what is to change. The user sees it happen live.", json!({"section": str_("Title of the section to write anew or to add; top = headline and the words under it"), "text": str_("The section's new content in Markdown"), "remove": {"type":"boolean","description":"Remove that section"}, "old": str_("Words on the page to replace"), "new": str_("What they become"), "style": str_("A ready look, in words: \"darker, serif\", \"halftone\", \"grain\", \"rounder\"; \"another\" makes a wholly different one. Colours the user names go in color too"), "css": str_("For every other wish about the look, an effect, a pattern, a movement, a size or a place: the CSS rules, written by you. They win over the page's own (.top .art, .top h1, .bar, .btn, .s, #section-id, .items>li)"), "color": str_("New main colour"), "name": str_("New name"), "site": str_("Which site, if not the last one")}), &[]),
    ]
}

pub(super) fn base_schema() -> Value {
    let mut all = base_list();
    if let Some(l) = all.as_array_mut() {
        l.extend(site_schema());
    }
    all
}
fn base_list() -> Value {
    let str_ = |d: &str| json!({"type":"string","description":d});
    let browser = json!({"type":"string","description":"Optional browser name (chrome, edge, firefox, zen, brave, opera...). Empty = default browser."});
    let private = json!({"type":"boolean","description":"Open in a private/incognito window."});
    json!([
        f("play_music", "Play music for the user, for real, and only when they ask for something to play: a song, an artist, an album, a genre or a mood. Never to stop, pause or resume (that is media). It starts where the user chose in Settings (a tab in their own browser, or FoolMoon's own background player when they turned it on) with similar songs after it, and tells you whether it really plays. Leave query empty for the user's favourite music, or pass what you know they like. Leave app on auto unless the user names a place: app=browser for their browser or a browser tab, app=player for FoolMoon's own player, app=spotify for Spotify.", json!({"query": str_("What to play, e.g. \"Tarkan Şımarık\", \"lofi\", \"90s rock\""), "app": json!({"type":"string","enum":["auto","browser","player","spotify"],"description":"auto = where the user chose; browser = a new tab in the user's own browser, opened behind what they are doing; player = FoolMoon's own background player; spotify = the Spotify app"}), "browser": browser.clone()}), &[]),
        f("youtube_play", "Search YouTube and open the first matching video in the browser to watch it (for music use play_music).", json!({"query": str_("What to play"), "browser": browser, "private": private}), &["query"]),
        f("open_url", "Open a web address.", json!({"url": str_("http(s) URL or domain"), "browser": browser, "private": private}), &["url"]),
        f("search_web", "Search the web and get the results as text (title, link, snippet) to answer from, without opening a browser. Then read the best one or two with read_page.", json!({"query": str_("Search text")}), &["query"]),
        f("find_products", "Find products to buy or compare: each one's photo, price (and old price), rating, store and link from online stores. The user sees them as picture cards in the notch. Use it for any shopping or product question before anything else.", json!({"query": str_("What to look for, e.g. gaming laptop under 40000 TL, wireless earbuds"), "count": {"type":"integer","description":"How many (default 8, at most 12)"}}), &["query"]),
        f("find_images", "Find pictures of something (a place, an idea, how something looks, an animal, a person) and show them to the user as a gallery in the notch.", json!({"query": str_("What the pictures should show"), "count": {"type":"integer","description":"How many (default 10)"}}), &["query"]),
        f("look_up", "Who or what something is (a person, film, game, book, place, thing, idea): a short encyclopedia summary with a picture, shown to the user as a card.", json!({"topic": str_("The name or topic")}), &["topic"]),
        f("open_search_page", "Open a search results page in the user's browser. Only when the user asks to see the results there themselves (\"open it in Chrome\", \"show me the Google results\"); to find something out, use search_web and read_page instead.", json!({"query": str_("Search text"), "engine": str_("google (default), bing, duckduckgo, youtube, wikipedia, maps, or a quicklink keyword"), "browser": browser, "private": private}), &["query"]),
        f("browser_do", "Do something in the browser window the user has open: its tabs, the page in front, its video. Only when they ask for it. what: for tab, close and beside the number, 'last' or words of the tab's name; for find the words; for space its name; for skip seconds (-10 is back); for speed 0.25 to 4; for zoom 1, -1 or 0; for mute, pin and star on or off; for later tomorrow, in3 or monday; for ask what the browser's own agent should do on the page (click, fill in, compare, read), in the user's words.", json!({"do": {"type":"string","enum": crate::intent::tabs::ACTS}, "what": str_("What it is done with, when it needs something")}), &["do"]),
        f("list_browsers", "List the web browsers installed on this PC.", json!({}), &[]),
        f("open_app", "Start an installed application by name.", json!({"name": str_("App name, e.g. Spotify, Notepad, VS Code")}), &["name"]),
        f("start_game", "Start an installed game (Epic, Steam, GOG or any other) through its own launcher and wait until it reaches its main menu or lobby, getting past splash screens, 'press any key' and news pop-ups. Use it whenever the user wants a game opened or made ready, for example while they step away. Afterwards go through the game's menus (shop, modes) with click_text and look_at_screen.", json!({"name": str_("The game's name, e.g. Fortnite, Counter-Strike 2"), "wait": {"type":"boolean","description":"Wait until its menu is ready (default true)"}, "minutes": {"type":"integer","description":"Longest wait in minutes (default 6)"}}), &["name"]),
        f("list_games", "List the games installed through Epic, Steam and GOG.", json!({}), &[]),
        f("list_dir", "List the files and folders in a folder.", json!({"path": str_("Folder path; Desktop, Downloads, Documents... work as shortcuts")}), &["path"]),
        f("make_dir", "Create a folder (and missing parent folders).", json!({"path": str_("Folder path")}), &["path"]),
        f("move_path", "Move or rename a file or folder. If `to` is an existing folder, the item goes inside it.", json!({"from": str_("Source path"), "to": str_("Destination path or folder")}), &["from", "to"]),
        f("copy_path", "Copy a file or folder.", json!({"from": str_("Source path"), "to": str_("Destination path or folder")}), &["from", "to"]),
        f("delete_path", "Move a file or folder to the Recycle Bin (asks the user).", json!({"path": str_("Path to delete")}), &["path"]),
        f("find_files", "Find files by name in the user's folders. Returns full paths.", json!({"query": str_("Part of the file name"), "limit": {"type":"integer","description":"Max results (default 20)"}}), &["query"]),
        f("read_text", "Read a text file, a Word, Excel or PowerPoint document or a PDF.", json!({"path": str_("File path")}), &["path"]),
        f("write_text", "Write a text file (asks before overwriting an existing file).", json!({"path": str_("File path"), "content": str_("Full text"), "append": {"type":"boolean","description":"Append instead of replacing"}}), &["path", "content"]),
        // every word here takes room from the conversation of a small model: as few as it can be used with
        f("word_write", "Write a Word document (.docx): homework, report, letter. The full text, without LaTeX or Markdown.", json!({"path": str_("New .docx"), "title": {"type":"string"}, "words": {"type":"integer","description":"Length the user asked for, else 0"}, "blocks": {"type":"array","description":"In order. heading, text: text. list: items. table: rows, the first is the head","items":{"type":"object","properties":{
            "kind": {"type":"string","enum":["heading","text","list","table"]}, "text": {"type":"string"}, "items": {"type":"array","items":{"type":"string"}}, "rows": {"type":"array","items":{"type":"array","items":{"type":"string"}}}},"required":["kind"]}}}), &["path", "title", "words", "blocks"]),
        f("word_add", "Add paragraphs under headings of the document you just wrote.", json!({"path": {"type":"string"}, "add": {"type":"array","items":{"type":"object","properties":{"heading": {"type":"string"}, "text": {"type":"string"}},"required":["heading","text"]}}}), &["path", "add"]),
        f("open_path", "Open a file or folder with its default app.", json!({"path": str_("Path")}), &["path"]),
        f("reveal_path", "Show a file selected in File Explorer.", json!({"path": str_("Path")}), &["path"]),
        f("convert_file", "Convert an image, a sound or a video to another format, or a Word, Excel or PowerPoint document to pdf.", json!({"path": str_("Source file"), "format": str_("Target extension, e.g. png, mp3"), "output": str_("Optional output path")}), &["path", "format"]),
        f("download_media", "Download a video or its audio from YouTube or another site with yt-dlp.", json!({"url": str_("Video URL, or search words to take the first YouTube result, or \"open\" for the video on the page that is open in the browser, or \"playing\" for the song that is playing now"), "kind": json!({"type":"string","enum":["video","audio"],"description":"video = mp4, audio = mp3"}), "folder": str_("Optional target folder (default Downloads)")}), &["url"]),
        f("media", "Control music/video playback, volume and where the sound comes out (list-outputs, set-output with the device). pause (or stop) pauses whatever is playing, in any app or browser tab, and says what it paused; play resumes it. Use these rather than play-pause, which toggles.", json!({"action": json!({"type":"string","enum":["pause","play","stop","play-pause","next","previous","mute","unmute","volume-up","volume-down","set-volume","get-volume","list-outputs","set-output"]}), "percent": {"type":"integer","description":"For set-volume: 0-100"}, "device": {"type":"string","description":"For set-output: the device's name or its kind, e.g. headphones, speakers"}}), &["action"]),
        f("system_power", "Lock, sleep, restart, shut down or sign out (asks the user except for lock).", json!({"action": json!({"type":"string","enum":["lock","sleep","restart","shutdown","sign-out"]})}), &["action"]),
        f("empty_recycle_bin", "Empty the Recycle Bin (asks the user).", json!({}), &[]),
        f("dark_mode", "Switch Windows between dark and light mode.", json!({"mode": json!({"type":"string","enum":["dark","light","toggle"]})}), &["mode"]),
        f("clipboard_get", "Read the text on the clipboard.", json!({}), &[]),
        f("clipboard_set", "Put text on the clipboard.", json!({"text": str_("Text")}), &["text"]),
        f("type_text", "Type text into the app the user was using.", json!({"text": str_("Text to type")}), &["text"]),
        f("window_layout", "Arrange the window the user was using.", json!({"layout": json!({"type":"string","enum":["left-half","right-half","top-half","bottom-half","first-third","center-third","last-third","first-two-thirds","last-two-thirds","top-left","top-right","bottom-left","bottom-right","center","reasonable-size","almost-maximize","maximize","maximize-height","make-larger","make-smaller","next-display","previous-display","restore","minimize"]})}), &["layout"]),
        f("timer", "Start a countdown timer; it is announced aloud when it ends.", json!({"duration": str_("e.g. 90s, 5m, 1h30m"), "label": str_("What the timer is for")}), &["duration"]),
        f("weather", "Current weather and a 3-day forecast for a place.", json!({"place": str_("City or place name")}), &["place"]),
        f("list_running_apps", "List the open apps (windows): app name, window title, memory use and which one is in front; optionally also the heaviest background processes. Name the apps in your answer; mention memory only when the user asks about it.", json!({"background": {"type":"boolean","description":"Also list background processes"}}), &[]),
        f("close_app", "Close an app like clicking its X (it may ask to save). force=true ends it even if it will not close or has no window (asks the user).", json!({"name": str_("App or process name, e.g. Spotify, chrome, notepad"), "force": {"type":"boolean","description":"End the process if it does not close"}}), &["name"]),
        f("focus_app", "Bring an open app's window to the front (restores it if minimised).", json!({"name": str_("App name or part of its window title")}), &["name"]),
        f("pc_slow", "Why this PC is slow right now: looks for about a second and names the program or cause, worst first.", json!({}), &[]),
        f("system_info", "This PC's status: Windows version, CPU and its current load, RAM use, free disk space, battery, uptime and local IP. When the user asks why it is slow, use pc_slow instead.", json!({}), &[]),
        f("note_add", "Save a note for the user (kept on this PC, shown in the launcher's Notes).", json!({"text": str_("The note")}), &["text"]),
        f("notes_read", "Read the user's saved notes (newest first).", json!({}), &[]),
        f("todo_add", "Add an item to the user's to-do list.", json!({"text": str_("The task"), "due": str_("Optional due time as local YYYY-MM-DD HH:MM")}), &["text"]),
        f("todos_list", "Read the user's to-do list (open items first).", json!({"all": {"type":"boolean","description":"Also list finished items"}}), &[]),
        f("todo_done", "Tick off a to-do item.", json!({"item": str_("The item's text or a few words of it")}), &["item"]),
        f("remember", "Keep a lasting fact about the user so you still know it in later conversations: people in their life, their work, preferences, how they like things done. Use it when the user tells you something about themselves worth keeping or asks you to remember something; not for one-off details. Write the fact as one short standalone sentence in the language the user speaks.", json!({"fact": str_("The fact, e.g. \"Kız kardeşinin adı Elif.\" or \"Their sister is called Elif.\"")}), &["fact"]),
        f("forget", "Forget remembered facts that contain these words, or all of them with \"all\".", json!({"about": str_("Words the facts contain, or \"all\"")}), &["about"]),
        f("learn", "Save a lesson for next time when something you tried on this PC failed or went wrong and the user then explained or showed how to do it, or corrected you: where a file or folder really is, which app, site or way to use, what a name they use means. Save it once it worked or the user confirmed it. Write one short instruction you can follow next time, in the language the user speaks.", json!({"lesson": str_("E.g. \"Rapor, D:\\İş\\rapor.docx dosyası; 'raporu aç' denince onu aç.\" or \"Start Elden Ring through Steam, not by searching for an exe.\"")}), &["lesson"]),
        f("set_persona", "Change how you talk to the user or what you call them, when they tell you how they want it (also while getting to know them). Pass only what they asked for.", json!({
            "user_name": str_("What to call the user"),
            "tone": json!({"type":"string","enum":["friendly","professional","playful","calm","direct"],"description":"friendly = warm, professional = polite and no jokes, playful = witty, calm = gentle, direct = no small talk"}),
            "length": json!({"type":"string","enum":["short","balanced","detailed"],"description":"How long replies should be"}),
            "formal": {"type":"boolean","description":"true to address them formally (siz), false for sen"},
            "reply_language": json!({"type":"string","enum":["auto","tr","en","de","fr","es","it","pt","ru","ar","ja","zh","hi"],"description":"The language to always answer in, when the user asks for one (\"answer me in English from now on\"); auto = the language they speak"}),
            "instruction": str_("A standing instruction in the user's words, e.g. \"Bana patron de.\""),
            "done": {"type":"boolean","description":"true once you have finished getting to know the user"}
        }), &[]),
        f("alarm", "Set an alarm for a time of day (rings and speaks even if it is tomorrow).", json!({"time": str_("Local time HH:MM, 24-hour"), "date": str_("Optional YYYY-MM-DD; default the next time that clock time comes"), "label": str_("What it is for")}), &["time"]),
        f("timers_list", "List running timers and alarms with the time left.", json!({}), &[]),
        f("wait_for", "Do something once, later, when something happens: a program closes or finishes working (a render, an export), the downloads are done, what plays now is over, a friend comes online, somebody writes, the battery fills or runs low, the internet comes back, the phone is near, a place on the screen changes or says a word (the user then points at the place).", json!({"sentence": str_("'when <that happens>, <what to do>' in the user's language, e.g. 'when Blender is done, shut down the PC', 'when Ada writes, tell me'")}), &["sentence"]),
        f("timer_cancel", "Cancel a timer or alarm.", json!({"which": str_("Its label or time, or 'all'")}), &["which"]),
        f("talks_find", "Find what was said in the user's kept calls and recordings: who said it, on which day, at what time.", json!({"question": str_("The user's question with its day, hour, person and words, e.g. 'salı günü saat 3'te Elif ne dedi'")}), &["question"]),
        f("messages_recent", "Read the messages and notifications that arrived, newest first: chat apps' (WhatsApp, Discord, Telegram, Signal, Slack, Teams...), and every app's when the user allowed all notifications.", json!({"app": str_("Optional app name to filter by")}), &[]),
        f("send_message", "Send a message in WhatsApp or Discord, e.g. to answer a message that just arrived (asks the user, showing the exact text). Write the text exactly as the user wants it sent, in their language.", json!({"app": json!({"type":"string","enum":["WhatsApp","Discord"]}), "chat": str_("Contact, group or channel name as it appears in the app"), "text": str_("The message to send")}), &["app", "chat", "text"]),
        f("run_powershell", "Run a PowerShell script: your main way to check and do things on this PC (processes, files, settings, services, installed apps). Read-only scripts (Get-*, Test-Path, Select-String…) run at once; scripts that change something ask the user first. Returns its output.", json!({"script": str_("PowerShell code")}), &["script"]),
        f("read_page", "Read the text of a web page (an article, docs, a search result) to answer or summarise from it, without opening a browser.", json!({"url": str_("http(s) URL")}), &["url"]),
        f("undo_last", "Undo the changes of your last task: files moved, copied, created, overwritten or deleted, notes, to-dos, remembered facts, how you talk, dark mode, the clipboard. Use it when the user says undo, geri al or that it was wrong. Mouse and keyboard work, sent messages and connected services cannot be undone.", json!({}), &[]),
        f("wait_for_user", "Pause until the user has done something only they can do: sign in, type a password or a code, approve on their phone, solve a captcha. Shows a card in the notch and goes on by itself once done_when appears on screen or in the window title, or when the user presses Continue. Never ask for passwords in chat.", json!({"what": str_("What the user should do, one short sentence in their language, e.g. \"Spotify'da hesabına giriş yap\""), "done_when": str_("Optional text that appears once it is done, e.g. a word on the page after signing in")}), &["what"]),
    ])
}

/// The last part of a path, for titles: "C:\Users\a\b.txt" → "b.txt".
pub(super) fn short(p: &str) -> String {
    let p = p.trim_end_matches(['\\', '/']);
    let last = p.rsplit(['\\', '/']).next().unwrap_or(p);
    if last.is_empty() { p.to_string() } else { last.to_string() }
}

/// Short notch title and ACP kind for a call.
pub fn describe(name: &str, a: &Value) -> (String, &'static str) {
    if let Some((tr_t, en_t, kind)) = crate::computer::describe(name, a) {
        return (if tr() { tr_t } else { en_t }, kind);
    }
    if let Some(d) = name.starts_with("mcp__").then(|| crate::mcp::describe(name)).flatten() {
        return d;
    }
    let (tr_t, en_t, kind) = match name {
        "play_music" => {
            let q = if s(a, "query").trim().is_empty() { if tr() { "favori müziğin".to_string() } else { "your favourite music".to_string() } } else { s(a, "query").to_string() };
            let (tr_where, en_where) = match s(a, "app").fold().as_str() {
                "spotify" => ("Spotify'da ", " on Spotify:"),
                "browser" => ("Tarayıcıda ", " in the browser:"),
                _ => ("", ":"),
            };
            (format!("{tr_where}çalınıyor: {q}"), format!("Playing{en_where} {q}"), "fetch")
        }
        // without the user asking for the browser these run behind the scenes (tools::without_browser)
        "youtube_play" if !crate::guard::wants_browser() => (format!("YouTube'da aranıyor: {}", s(a, "query")), format!("Searching YouTube: {}", s(a, "query")), "search"),
        "open_url" if !crate::guard::wants_browser() => (format!("Okunuyor: {}", s(a, "url")), format!("Reading {}", s(a, "url")), "fetch"),
        "open_search_page" if !crate::guard::wants_browser() => (format!("Aranıyor: {}", s(a, "query")), format!("Searching: {}", s(a, "query")), "search"),
        "youtube_play" => (format!("YouTube'da oynatılıyor: {}", s(a, "query")), format!("Playing on YouTube: {}", s(a, "query")), "fetch"),
        "open_url" => (format!("Açılıyor: {}", s(a, "url")), format!("Opening {}", s(a, "url")), "fetch"),
        "open_search_page" => (format!("Tarayıcıda aranıyor: {}", s(a, "query")), format!("Searching in the browser: {}", s(a, "query")), "search"),
        "search_web" | "web_search" => (format!("Web'de aranıyor: {}", s(a, "query")), format!("Searching the web: {}", s(a, "query")), "search"),
        "find_products" => (format!("Ürünlere bakılıyor: {}", s(a, "query")), format!("Looking up products: {}", s(a, "query")), "search"),
        "find_images" => (format!("Görsellere bakılıyor: {}", s(a, "query")), format!("Finding pictures: {}", s(a, "query")), "search"),
        "look_up" => (format!("Bilgiye bakılıyor: {}", s(a, "topic")), format!("Looking up {}", s(a, "topic")), "search"),
        "browser_do" => (format!("Tarayıcıda: {} {}", s(a, "do"), s(a, "what")).trim_end().into(), format!("In the browser: {} {}", s(a, "do"), s(a, "what")).trim_end().into(), "execute"),
        "list_browsers" => ("Tarayıcılar listeleniyor".into(), "Listing browsers".into(), "read"),
        "open_app" => (format!("{} açılıyor", s(a, "name")), format!("Opening {}", s(a, "name")), "execute"),
        "start_game" => (format!("{} hazırlanıyor", s(a, "name")), format!("Getting {} ready", s(a, "name")), "execute"),
        "list_games" => ("Kurulu oyunlara bakılıyor".into(), "Looking at installed games".into(), "read"),
        "list_dir" => (format!("Klasör okunuyor: {}", short(s(a, "path"))), format!("Listing {}", short(s(a, "path"))), "read"),
        "make_dir" => (format!("Klasör oluşturuluyor: {}", short(s(a, "path"))), format!("Creating folder {}", short(s(a, "path"))), "edit"),
        "move_path" => (format!("Taşınıyor: {} → {}", short(s(a, "from")), short(s(a, "to"))), format!("Moving {} → {}", short(s(a, "from")), short(s(a, "to"))), "move"),
        "copy_path" => (format!("Kopyalanıyor: {} → {}", short(s(a, "from")), short(s(a, "to"))), format!("Copying {} → {}", short(s(a, "from")), short(s(a, "to"))), "move"),
        "delete_path" => (format!("Geri dönüşüm kutusuna: {}", short(s(a, "path"))), format!("Move to Recycle Bin: {}", short(s(a, "path"))), "delete"),
        "find_files" => (format!("Dosya aranıyor: {}", s(a, "query")), format!("Finding files: {}", s(a, "query")), "search"),
        "read_text" => (format!("Okunuyor: {}", short(s(a, "path"))), format!("Reading {}", short(s(a, "path"))), "read"),
        "enable_tools" => ("Kodlama araçları açılıyor".into(), "Turning on the coding tools".into(), "think"),
        "code_search" => (format!("Kodda aranıyor: {}", s(a, "query")), format!("Searching the code: {}", s(a, "query")), "search"),
        "read_lines" => (format!("Okunuyor: {}", short(s(a, "path"))), format!("Reading {}", short(s(a, "path"))), "read"),
        "patch_file" => (format!("Değiştiriliyor: {}", short(s(a, "path"))), format!("Patching {}", short(s(a, "path"))), "edit"),
        "project_run" => (format!("Proje: {}", s(a, "action")), format!("Project: {}", s(a, "action")), "execute"),
        "git_inspect" => (format!("git {}", s(a, "what")), format!("git {}", s(a, "what")), "read"),
        "git_commit" => ("Commit atılıyor".into(), "Committing".into(), "edit"),
        "write_text" => (format!("Yazılıyor: {}", short(s(a, "path"))), format!("Writing {}", short(s(a, "path"))), "edit"),
        "word_write" => (format!("Word belgesi yazılıyor: {}", short(s(a, "path"))), format!("Writing the document {}", short(s(a, "path"))), "edit"),
        "site_make" => (format!("Site yapılıyor: {}", short(s(a, "name"))), format!("Making the website {}", short(s(a, "name"))), "edit"),
        "site_change" => ("Site değiştiriliyor".into(), "Changing the website".into(), "edit"),
        "word_add" => (format!("Belgeye ekleniyor: {}", short(s(a, "path"))), format!("Adding to {}", short(s(a, "path"))), "edit"),
        "open_path" => (format!("Açılıyor: {}", short(s(a, "path"))), format!("Opening {}", short(s(a, "path"))), "execute"),
        "reveal_path" => (format!("Klasörde gösteriliyor: {}", short(s(a, "path"))), format!("Showing {} in Explorer", short(s(a, "path"))), "read"),
        "convert_file" => (format!("{} → {}", short(s(a, "path")), s(a, "format").to_uppercase()), format!("Converting {} → {}", short(s(a, "path")), s(a, "format").to_uppercase()), "edit"),
        "download_media" => {
            let audio = s(a, "kind") == "audio";
            (if audio { "Ses indiriliyor (MP3)".into() } else { "Video indiriliyor (MP4)".into() }, if audio { "Downloading audio (MP3)".into() } else { "Downloading video (MP4)".into() }, "fetch")
        }
        "media" => {
            let act = s(a, "action");
            let pct = n(a, "percent");
            (format!("Medya: {act}{}", pct.map(|p| format!(" %{p:.0}")).unwrap_or_default()), format!("Media: {act}{}", pct.map(|p| format!(" {p:.0}%")).unwrap_or_default()), "execute")
        }
        "system_power" => {
            let act = s(a, "action");
            let trn = match act { "lock" => "Bilgisayar kilitleniyor", "sleep" => "Uyku moduna geçiliyor", "restart" => "Yeniden başlatılıyor", "shutdown" => "Bilgisayar kapatılıyor", _ => "Oturum kapatılıyor" };
            let en = match act { "lock" => "Locking the PC", "sleep" => "Going to sleep", "restart" => "Restarting", "shutdown" => "Shutting down", _ => "Signing out" };
            (trn.into(), en.into(), "execute")
        }
        "empty_recycle_bin" => ("Geri dönüşüm kutusu boşaltılıyor".into(), "Emptying the Recycle Bin".into(), "delete"),
        "dark_mode" => ("Tema değiştiriliyor".into(), "Switching light/dark mode".into(), "execute"),
        "clipboard_get" => ("Pano okunuyor".into(), "Reading the clipboard".into(), "read"),
        "clipboard_set" => ("Panoya kopyalanıyor".into(), "Copying to clipboard".into(), "edit"),
        "type_text" => ("Metin yazılıyor".into(), "Typing text".into(), "edit"),
        "window_layout" => (format!("Pencere: {}", crate::wm::label(s(a, "layout"), true)), format!("Window: {}", crate::wm::label(s(a, "layout"), false)), "execute"),
        "timer" => (format!("Zamanlayıcı: {}", s(a, "duration")), format!("Timer: {}", s(a, "duration")), "other"),
        "weather" => (format!("Hava durumu: {}", s(a, "place")), format!("Weather: {}", s(a, "place")), "fetch"),
        "list_running_apps" => ("Açık uygulamalara bakılıyor".into(), "Checking running apps".into(), "read"),
        "close_app" => (format!("{} kapatılıyor{}", s(a, "name"), if b(a, "force") { " (zorla)" } else { "" }), format!("Closing {}{}", s(a, "name"), if b(a, "force") { " (force)" } else { "" }), if b(a, "force") { "delete" } else { "execute" }),
        "focus_app" => (format!("{} öne getiriliyor", s(a, "name")), format!("Switching to {}", s(a, "name")), "execute"),
        "pc_slow" => ("Bilgisayara bakılıyor".into(), "Looking at the PC".into(), "read"),
        "system_info" => ("Sistem bilgisi okunuyor".into(), "Reading system info".into(), "read"),
        "note_add" => ("Not kaydediliyor".into(), "Saving a note".into(), "edit"),
        "notes_read" => ("Notlar okunuyor".into(), "Reading notes".into(), "read"),
        "todo_add" => (format!("Yapılacaklara eklendi: {}", s(a, "text")), format!("Added to to-do: {}", s(a, "text")), "edit"),
        "todos_list" => ("Yapılacaklar okunuyor".into(), "Reading the to-do list".into(), "read"),
        "todo_done" => (format!("Tamamlandı: {}", s(a, "item")), format!("Done: {}", s(a, "item")), "edit"),
        "remember" => ("Hatırlanıyor".into(), "Remembering".into(), "edit"),
        "forget" => (format!("Unutuluyor: {}", s(a, "about")), format!("Forgetting: {}", s(a, "about")), "edit"),
        "learn" => ("Öğreniliyor".into(), "Learning".into(), "edit"),
        "set_persona" => ("Konuşma tarzı ayarlanıyor".into(), "Adjusting how I talk".into(), "edit"),
        "alarm" => (format!("Alarm: {}", s(a, "time")), format!("Alarm: {}", s(a, "time")), "other"),
        "timers_list" => ("Zamanlayıcılara bakılıyor".into(), "Checking timers".into(), "read"),
        "wait_for" => (format!("Bekliyor: {}", s(a, "sentence")), format!("Waiting: {}", s(a, "sentence")), "other"),
        "timer_cancel" => (format!("İptal: {}", s(a, "which")), format!("Cancelling {}", s(a, "which")), "other"),
        "talks_find" => ("Konuşmalara bakılıyor".into(), "Looking through conversations".into(), "read"),
        "messages_recent" => ("Bildirimlere bakılıyor".into(), "Checking notifications".into(), "read"),
        "send_message" => (format!("{} → {}: “{}”", s(a, "app"), s(a, "chat"), s(a, "text")), format!("{} → {}: “{}”", s(a, "app"), s(a, "chat"), s(a, "text")), "execute"),
        "read_page" => (format!("Sayfa okunuyor: {}", host_of(s(a, "url"))), format!("Reading {}", host_of(s(a, "url"))), "fetch"),
        "undo_last" => ("Son yapılanlar geri alınıyor".into(), "Undoing the last task".into(), "edit"),
        "open_connections" => ("Bağlantılar açılıyor".into(), "Opening Connections".into(), "execute"),
        "open_settings" => (format!("Ayarlar açılıyor: {}", page_name(s(a, "page"), true)), format!("Opening Settings: {}", page_name(s(a, "page"), false)), "execute"),
        "open_conversations" => ("Sohbetler açılıyor".into(), "Opening the conversations".into(), "execute"),
        "use_skill" => (format!("Skill okunuyor: {}", s(a, "name")), format!("Reading the {} skill", s(a, "name")), "read"),
        "ask_agent" => (format!("{} çalışıyor", agent_name(s(a, "agent"))), format!("{} is working on it", agent_name(s(a, "agent"))), "think"),
        "wait_for_user" => (format!("Senin sıran: {}", s(a, "what")), format!("Your turn: {}", s(a, "what")), "other"),
        "run_powershell" => {
            let first: String = s(a, "script").lines().next().unwrap_or("").chars().take(60).collect();
            (format!("PowerShell: {first}"), format!("PowerShell: {first}"), "execute")
        }
        _ => (name.to_string(), name.to_string(), "other"),
    };
    (if tr() { tr_t } else { en_t }, kind)
}

#[cfg(test)]
mod router_tests {
    use super::*;

    #[test]
    fn detects_compact_local_models() {
        assert!(is_compact_model("qwen3.5-4b"));
        assert!(is_compact_model("llama-3.1-8b-instruct"));
        assert!(is_compact_model("gemma3:9b"));
        assert!(!is_compact_model("qwen3.5-32b"));
        assert!(!is_compact_model("gpt-4o"));
        // a mixture is as big as all of it, not as the part that works at a time
        assert!(!is_compact_model("qwen3.6-35b-a3b"));
        assert!(!is_compact_model("qwen3-30b-a3b-instruct"));
        assert!(is_compact_model("gemma-4-e4b-it") || !is_compact_model("gemma-4-26b-a4b"));
        assert!(is_compact_model("lfm2.5-1.2b") || is_compact_model("qwen3.5-0.5b"));
    }

    #[test]
    fn narrows_tools_for_4b_model_by_intent() {
        let full_len = schema().as_array().unwrap().len();
        let music = schema_for_prompt("Tarkan çal", "qwen3.5-4b", &[]);
        let music_len = music.as_array().unwrap().len();
        assert!(music_len < full_len, "expected fewer tools ({music_len} < {full_len})");
        assert!(music.as_array().unwrap().iter().any(|t| t["function"]["name"] == "play_music"));

        let win = schema_for_prompt("pencereyi sol yarıya al", "qwen3.5-4b", &[]);
        assert!(win.as_array().unwrap().iter().any(|t| t["function"]["name"] == "window_layout"));
        assert!(win.as_array().unwrap().len() < full_len);

        // Large models receive everything but the tools for papers and websites, and those when one is spoken of
        assert_eq!(schema_for_prompt("Tarkan çal", "qwen3.5-32b", &[]).as_array().unwrap().len(), full_len - PAPER.len() - SITE.len() - TALK.len() - TABS.len());
        assert_eq!(schema_for_prompt("…", "qwen3.5-32b", &[]), schema_for_prompt("Tarkan çal", "qwen3.5-32b", &[]), "what is read ahead stays read");
        for say in ["bana bir ödev hazırla", "write me a report on tides", "CV'mi yaz", "dilekçemi Word olarak kaydet"] {
            assert_eq!(schema_for_prompt(say, "qwen3.5-32b", &[]).as_array().unwrap().len(), full_len - SITE.len() - TALK.len() - TABS.len(), "{say}");
            assert!(offered(say, &[]).iter().any(|t| t == "word_write"), "{say}");
        }
        assert_eq!(schema_for_prompt("devam et", "qwen3.5-32b", &["word_write"]).as_array().unwrap().len(), full_len - SITE.len() - TALK.len() - TABS.len());
        assert_eq!(schema_for_prompt("salı günü Elif'le ne konuştuk", "qwen3.5-32b", &[]).as_array().unwrap().len(), full_len - PAPER.len() - SITE.len() - TABS.len());
        for say in ["YouTube sekmesine geç", "scroll the page down", "tarayıcıda bunu yap"] {
            assert!(offered(say, &[]).iter().any(|t| t == "browser_do"), "{say}");
        }
        for say in ["bana bir site yap", "kafem için websitesi hazırla", "make a landing page for my band"] {
            assert!(offered(say, &[]).iter().any(|t| t == "site_make"), "{say}");
        }
    }

    fn offered(prompt: &str, used: &[&str]) -> Vec<String> {
        schema_for_prompt(prompt, "qwen3.5-4b", used).as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn every_tool_there_is_can_reach_a_small_model() {
        let mut all: Vec<Value> = base_schema().as_array().unwrap().clone();
        all.extend(crate::computer::schema());
        all.extend(crate::code::schema());
        all.extend(reach_schema());
        for t in all {
            let name = t["function"]["name"].as_str().unwrap().to_string();
            let held = CORE.contains(&name.as_str()) || name == "use_skill" || BUCKETS.iter().any(|b| b.tools.contains(&name.as_str()) || crate::perms::group_of(&name).is_some_and(|g| b.groups.contains(&g)));
            assert!(held, "{name} is in no bucket: a small model never sees it");
        }
        // and every kind and tool named above is there
        for b in BUCKETS {
            assert!(b.groups.iter().all(|g| crate::perms::GROUPS.iter().any(|(n, _)| n == g)));
        }
    }

    #[test]
    fn a_small_model_has_what_was_asked_for() {
        for (say, tool) in [("ekrana bak", "look_at_screen"), ("şuna tıkla", "click_text"), ("look at my screen", "look_at_screen"), ("Elif'e yaz: yoldayım", "send_message"), ("tell Can I am late", "send_message"), ("sesi kıs", "media"), ("10 dk sonra hatırlat", "timer"), ("Word'ü kapat", "close_app"), ("indirilenleri aç", "list_dir")] {
            assert!(offered(say, &[]).iter().any(|t| t == tool), "{say}: {tool}");
        }
        // "ram" is no part of "program"
        assert!(!offered("programı küçült", &[]).iter().any(|t| t == "system_info"));
        // what the task began with stays at hand
        assert!(offered("müzik", &["look_at_screen"]).iter().any(|t| t == "click"));
    }
}
