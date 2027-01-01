//! Achievements: small goals that show what FoolMoon can do, and what they open for the profile: a tag to wear beside one's name, frames,
//! name styles, effects.
//!
//! - Counted here, kept here (`trophies.json`, numbers only, never what was opened or written). Friends see the tags somebody chose to
//!   wear and nothing else. Everything can be turned off.
//! - What could be chosen before achievements existed stays open to everybody; only what came with them is earned.
//! - A tag given by hand (the maker's) is no achievement: the server says who has it (`cloud_people.rs`), and nobody can put it on
//!   by claiming it.

use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use tauri::Emitter;

pub struct Goal {
    pub id: &'static str,
    pub group: &'static str,
    icon: &'static str,
    /// How often, for each of its up to three steps.
    steps: &'static [u32],
    /// Its name (the tag says it too), and what to do for it.
    tr: [&'static str; 2],
    en: [&'static str; 2],
    /// The page of Settings, or the window, where one begins with it.
    go: &'static str,
}
const fn g(id: &'static str, group: &'static str, icon: &'static str, steps: &'static [u32], go: &'static str, tr: [&'static str; 2], en: [&'static str; 2]) -> Goal {
    Goal { id, group, icon, steps, tr, en, go }
}

pub const GOALS: &[Goal] = &[
    g("days", "start", "moon", &[2, 30, 365], "", ["Yol arkadaşı", "FoolMoon'u farklı günlerde kullan"], ["Fellow traveller", "Use FoolMoon on different days"]),
    g("tour", "start", "bulb", &[1, 4, 8], "guide", ["Meraklı", "Rehberdeki kısa turlardan birini sonuna kadar izle"], ["Curious", "Watch one of the short tours in the guide to its end"]),
    g("launch", "start", "search", &[10, 250, 2500], "launcher", ["Işık hızı", "Başlat tuşuna bas, uygulamanın ilk harflerini yaz, Enter'a bas"], ["Speed of light", "Press the Start key, type an app's first letters, press Enter"]),
    g("find", "start", "doc", &[3, 100, 1000], "launcher", ["İz sürücü", "Aramada bir dosya bul ve aç"], ["Tracker", "Find a file in the search and open it"]),
    g("family", "start", "app", &[2, 5, 8], "comps", ["Büyük aile", "FoolMoon'un başka uygulamalarını da kur"], ["Big family", "Install more of FoolMoon's apps"]),
    g("clip", "hands", "clip", &[5, 100, 1000], "keys", ["Hafıza kutusu", "Pano geçmişinden eski bir şey yapıştır"], ["Memory box", "Paste something older from the clipboard history"]),
    g("snip", "hands", "enter", &[1, 50, 500], "launcher", ["Kestirme", "Sık yazdığın bir metni kaydet, sonra tek hamlede yapıştır"], ["Shortcut", "Save a text you write often, then paste it in one go"]),
    g("text", "hands", "pen", &[3, 50, 500], "keys", ["Kalem dostu", "Bir metni seç; düzelttir, kısalttır ya da çevirt"], ["Good with words", "Select a text and have it fixed, shortened or translated"]),
    g("window", "hands", "win", &[5, 100, 1000], "windows", ["Düzenli", "Pencereleri bir komutla yan yana yerleştir"], ["Tidy", "Put windows side by side with one command"]),
    g("desk", "hands", "desk", &[1, 20, 200], "windows", ["Mimar", "Açık pencerelerini çalışma alanı olarak kaydet, sonra geri aç"], ["Architect", "Save your open windows as a workspace, and open it again"]),
    g("shot", "hands", "crop", &[3, 100, 1000], "keys", ["Kadraj", "Ekranın bir parçasının görüntüsünü al"], ["In frame", "Take a picture of a part of the screen"]),
    g("words", "hands", "scribble", &[1, 25, 250], "keys", ["Metin avcısı", "Bir resmin içindeki yazıyı kopyala"], ["Word hunter", "Copy the words inside a picture"]),
    g("film", "hands", "cam", &[1, 20, 100], "keys", ["Yönetmen", "Ekranını filme al"], ["Director", "Film your screen"]),
    g("make", "hands", "refresh", &[1, 25, 250], "launcher", ["Simyacı", "Bir dosyayı başka bir türe dönüştür"], ["Alchemist", "Turn a file into another kind"]),
    g("moon", "moon", "sparkle", &[3, 100, 1000], "moon", ["Ay ile konuşan", "MoonAgent'a bir şey sor"], ["Moon talker", "Ask MoonAgent something"]),
    g("task", "moon", "check", &[5, 200, 2000], "moon", ["Buyurun efendim", "MoonAgent'a bir iş yaptır: uygulama açsın, sesi kıssın, dosya bulsun"], ["At your service", "Let MoonAgent do something: open an app, turn the sound down, find a file"]),
    g("say", "moon", "mic", &[3, 100, 1000], "voice", ["Söz uçmaz", "Yazmak yerine konuş: dikte tuşunu basılı tut"], ["Spoken for", "Speak instead of typing: hold the dictation key"]),
    g("wait", "moon", "wait", &[1, 10, 50], "launcher", ["Zaman bükücü", "Şu olunca bunu yap de: indirme bitince bilgisayarı kapat gibi"], ["Time bender", "Say when this, do that: like shut down when the download is over"]),
    g("teach", "moon", "chip", &[1, 3, 10], "links", ["Usta", "MoonAgent'a yeni bir beceri ya da hizmet ekle"], ["Mentor", "Give MoonAgent a new skill or service"]),
    g("undo", "moon", "undo", &[1, 10], "moon", ["Vazgeçtim", "MoonAgent'ın yaptığını geri al"], ["On second thought", "Take back what MoonAgent did"]),
    g("focus", "day", "timer", &[25, 600, 6000], "launcher", ["Derin dalış", "Odak sayacıyla çalış; sayı dakikadır"], ["Deep dive", "Work with the focus timer; the number is minutes"]),
    g("note", "day", "note", &[1, 50, 500], "launcher", ["Aklımda", "Kısa bir not al"], ["Noted", "Take a short note"]),
    g("todo", "day", "list", &[3, 50, 500], "launcher", ["Listeci", "Yapılacaklar listene bir iş ekle"], ["List maker", "Add something to your to-do list"]),
    g("timer", "day", "wait", &[1, 25, 250], "launcher", ["Saat gibi", "Bir geri sayım kur"], ["Like clockwork", "Set a timer"]),
    g("get", "day", "down", &[1, 50, 500], "comps", ["Kapan", "MoonGet ile bir dosya indir"], ["Good catch", "Download a file with MoonGet"]),
    g("look", "style", "palette", &[1, 5, 20], "look", ["Stilist", "Kendi görünümünü yap, kaydet ya da paylaş"], ["Stylist", "Make a look of your own, save it or share it"]),
    g("dock", "style", "dock", &[1, 10, 50], "dock", ["Terzi", "Görev çubuğuna başka bir görünüm giydir"], ["Tailor", "Dress the taskbar in another look"]),
    g("pet", "style", "smile", &[3, 100, 1000], "look", ["Dost canlısı", "Masaüstündeki küçük dostunla ilgilen"], ["Animal friend", "Look after the little friend on your desktop"]),
    g("friend", "call", "people", &[1, 5, 15], "call", ["İlk dost", "MoonCall'da arkadaş edin"], ["First friend", "Make friends on MoonCall"]),
    g("msg", "call", "chats", &[10, 500, 5000], "call", ["Sohbet kuşu", "Arkadaşlarına yaz"], ["Chatterbird", "Write to your friends"]),
    g("talk", "call", "phone", &[10, 600, 6000], "call", ["Hattın ucunda", "Arkadaşlarınla konuş; sayı dakikadır"], ["On the line", "Talk with your friends; the number is minutes"]),
    g("room", "call", "home", &[1, 3, 10], "call", ["Ev sahibi", "Arkadaşların için bir grup kur"], ["Host", "Make a group for your friends"]),
    g("give", "call", "upload", &[1, 25, 250], "call", ["Eli açık", "Bir arkadaşına dosya, görünüm ya da şarkı gönder"], ["Open-handed", "Send a friend a file, a look or a song"]),
    g("hear", "call", "phones", &[1, 10, 100], "call", ["Aynı şarkı", "Bir arkadaşının dinlediği şarkıya katıl"], ["Same song", "Join in on what a friend listens to"]),
    g("poke", "call", "hand", &[3, 50, 500], "call", ["Buradayım", "Bir arkadaşına el salla"], ["Over here", "Wave at a friend"]),
    g("play", "play", "play", &[1, 50, 500], "play", ["Oyuna geldim", "MoonPlay'den bir oyun aç"], ["Player one", "Start a game from MoonPlay"]),
    g("wish", "play", "star", &[1, 10, 50], "play", ["Fiyat avcısı", "Bir oyunu istek listene koy, ucuzlayınca haber gelsin"], ["Bargain hunter", "Put a game on your wish list and hear when it gets cheaper"]),
    g("save", "play", "box", &[1, 10, 50], "play", ["Kaldığım yerden", "Bir oyunun kaydını yedekle"], ["Where I left off", "Keep a copy of a game's save"]),
    g("veil", "safe", "hide", &[1], "privacy", ["Gizli yüz", "Bir gizlilik seviyesi seç"], ["Hidden side", "Choose a privacy level"]),
    g("lock", "safe", "lock", &[1], "account", ["Çift kilit", "Hesabına ikinci adım ekle"], ["Two locks", "Add a second step to your account"]),
    g("backup", "safe", "shield", &[1, 10, 50], "about", ["Yedekli", "Ayarlarını yedekle"], ["Just in case", "Back up your settings"]),
    g("phone", "safe", "mobile", &[1, 50, 500], "devices", ["Köprü", "Eşleştirdiğin telefona ya da bilgisayara bir şey gönder"], ["Bridge", "Send something to a phone or PC you paired"]),
    // (told only once they are found)
    g("owl", "secret", "moon", &[1, 10, 50], "", ["Gece kuşu", "Gece yarısından sonra da uyanıktın"], ["Night owl", "You were awake after midnight"]),
    g("dawn", "secret", "sun", &[1, 10, 50], "", ["Şafak", "Güneşten önce başladın"], ["Daybreak", "You began before the sun"]),
    g("full", "secret", "moon", &[1, 6, 13], "", ["Dolunay", "Dolunay gecesinde buradaydın"], ["Full moon", "You were here on the night of a full moon"]),
    g("year", "secret", "sparkle", &[1], "", ["İlk gün", "Yılın ilk gününü burada karşıladın"], ["Day one", "You greeted the first day of a year here"]),
    g("thirteen", "secret", "star", &[1], "", ["13'ün cuması", "Uğursuz günde de bir şey olmadı"], ["Friday the 13th", "Nothing went wrong on the unlucky day"]),
];

/// The phases of the moon one goes through with what the steps are worth.
const PHASES: [u32; 8] = [0, 40, 120, 260, 480, 800, 1300, 2000];
const WORTH: [u32; 3] = [10, 25, 50];
const MONTHS: usize = 12;

/// What is earned for the profile: where it is worn, its name there, and the phase it comes with.
const EARNED: &[(&str, &str, u8)] = &[
    ("ink", "frost", 1), ("edge", "tide", 1), ("effect", "moons", 2), ("edge", "phases", 2), ("ink", "ember", 2), ("cover", "tide", 2), ("ink", "shine", 3), ("edge", "comet", 3),
    ("effect", "lanterns", 4), ("cover", "nebula", 4), ("ink", "aurora", 4), ("edge", "constellation", 5), ("effect", "stardust", 5), ("cover", "eclipse", 6), ("edge", "eclipse", 6), ("ink", "eclipse", 7),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Kept {
    n: BTreeMap<String, u32>,
    /// When each step was reached, seconds.
    got: BTreeMap<String, Vec<u64>>,
    /// The last day each of the counters that go by days went up.
    on: BTreeMap<String, String>,
    /// The same counts month by month ("2027-01"), for the month's card; a year of them.
    m: BTreeMap<String, BTreeMap<String, u32>>,
    /// Nothing is counted.
    off: bool,
    /// Reached, but not said.
    silent: bool,
    /// Steps not looked at yet.
    new: Vec<String>,
}

impl Kept {
    /// The steps reached by `id` now that were not reached before.
    fn reach(&mut self, g: &Goal, now: u64) -> Vec<usize> {
        let n = self.n.get(g.id).copied().unwrap_or(0);
        let at = self.got.entry(g.id.into()).or_default();
        let have = at.len();
        let is = g.steps.iter().filter(|s| n >= **s).count();
        at.resize(is.max(have), now);
        if at.is_empty() {
            self.got.remove(g.id);
        }
        (have..is).collect()
    }
    /// `by` more of `id` in the month of `date`.
    fn in_month(&mut self, date: &str, id: &str, by: u32) {
        let Some(month) = date.get(..7) else { return };
        let n = self.m.entry(month.into()).or_default().entry(id.into()).or_default();
        *n = n.saturating_add(by);
        while self.m.len() > MONTHS {
            self.m.pop_first();
        }
    }
    fn points(&self) -> u32 {
        GOALS.iter().map(|g| WORTH[..self.got.get(g.id).map_or(0, Vec::len).min(g.steps.len())].iter().sum::<u32>()).sum()
    }
    /// What another copy (a backup, another PC) had reached is not lost, and nothing is counted twice.
    fn with(mut self, o: Kept) -> Kept {
        for (k, v) in o.n {
            let n = self.n.entry(k).or_default();
            *n = (*n).max(v);
        }
        for (month, v) in o.m {
            let mine = self.m.entry(month).or_default();
            for (k, v) in v {
                let n = mine.entry(k).or_default();
                *n = (*n).max(v);
            }
        }
        while self.m.len() > MONTHS {
            self.m.pop_first();
        }
        for (k, v) in o.got {
            let mine = self.got.entry(k).or_default();
            for (i, at) in v.into_iter().take(3).enumerate() {
                match mine.get_mut(i) {
                    Some(t) => *t = (*t).min(at),
                    None => mine.push(at),
                }
            }
        }
        self
    }
}
fn phase_of(points: u32) -> u8 {
    PHASES.iter().filter(|p| points >= **p).count() as u8 - 1
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static WROTE: AtomicU64 = AtomicU64::new(0);
fn file() -> PathBuf {
    crate::store::dir().join("trophies.json")
}
fn now() -> u64 {
    crate::chats::now_ms() / 1000
}
fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut k = KEPT.guard();
    f(k.get_or_insert_with(|| crate::store::read(&file()).unwrap_or_default()))
}
/// Writes what was counted; a click now and then is not worth a write each.
pub fn save() {
    if cfg!(test) {
        return;
    }
    let b = with(|k| serde_json::to_vec(k).unwrap_or_default());
    WROTE.store(now(), Relaxed);
    let _ = crate::store::write(&file(), &b);
}

/// Something was done, `by` times (or minutes).
pub fn did(id: &'static str, by: u32) {
    count(id, by, |n| n.saturating_add(by));
}
/// There are this many of them now.
pub fn peak(id: &'static str, n: u32) {
    count(id, 0, |had| had.max(n));
}
fn count(id: &'static str, by: u32, f: impl FnOnce(u32) -> u32) {
    if cfg!(test) {
        return;
    }
    let Some(g) = GOALS.iter().find(|g| g.id == id) else { return };
    let (steps, before, after, say) = with(|k| {
        if k.off {
            return (vec![], 0, 0, false);
        }
        if by > 0 {
            k.in_month(&crate::day::today(), id, by);
        }
        let had = k.n.get(id).copied().unwrap_or(0);
        let n = f(had);
        if n == had {
            return (vec![], 0, 0, false);
        }
        k.n.insert(id.into(), n);
        let before = phase_of(k.points());
        let steps = k.reach(g, now());
        k.new.extend(steps.iter().map(|s| format!("{id}.{}", s + 1)));
        (steps, before, phase_of(k.points()), !k.silent)
    });
    if !steps.is_empty() || now().saturating_sub(WROTE.load(Relaxed)) > 60 {
        // (never on the thread that was asked for something else)
        std::thread::spawn(save);
    }
    let (Some(step), Some(app)) = (steps.last(), crate::moon::app()) else { return };
    let _ = app.emit("trophies", ());
    if say {
        let tr = crate::tools::tr();
        let w = if tr { g.tr } else { g.en };
        let mut text = if tr { format!("{}. “{}” etiketi artık senin.", w[1], w[0]) } else { format!("{}. The tag “{}” is yours now.", w[1], w[0]) };
        if *step > 0 {
            text = if tr { format!("“{}” {}. kademeye çıktı.", w[0], step + 1) } else { format!("“{}” is now at step {}.", w[0], step + 1) };
        }
        if after > before {
            text += &if tr { format!(" Ayın büyüdü: {}.", PHASE_TR[after as usize]) } else { format!(" Your moon grew: {}.", PHASE_EN[after as usize]) };
        }
        crate::messages::own(app, if tr { "Başarım" } else { "Achievement" }, &text);
    }
}
const PHASE_TR: [&str; 8] = ["Yeni ay", "Hilal", "İlk dördün", "Şişkin ay", "Dolunay", "Süper ay", "Kanlı ay", "Tutulma"];
const PHASE_EN: [&str; 8] = ["New moon", "Crescent", "First quarter", "Gibbous", "Full moon", "Supermoon", "Blood moon", "Eclipse"];

/// Once a day at most.
fn today(id: &'static str, date: &str) {
    if with(|k| !k.off && k.on.insert(id.into(), date.into()).as_deref() != Some(date)) {
        did(id, 1);
    }
}
/// The share of the moon that is lit, 0 to 1.
fn lit(ms: u64) -> f64 {
    let days = (ms as f64 - 947_182_440_000.) / 86_400_000.;
    (1. - (std::f64::consts::TAU * days / 29.530_588_853).cos()) / 2.
}
/// Which of the hidden ones a moment is for. `day` 0 is a Sunday.
fn moments(month: u16, date: u16, day: u16, hour: u16, lit: f64) -> Vec<&'static str> {
    let mut v = vec![];
    if hour < 5 {
        v.push("owl");
    }
    if (5..7).contains(&hour) {
        v.push("dawn");
    }
    if lit > 0.985 && !(7..18).contains(&hour) {
        v.push("full");
    }
    if (month, date) == (1, 1) {
        v.push("year");
    }
    if (date, day) == (13, 5) {
        v.push("thirteen");
    }
    v
}
/// The user is here and does something: the ones that go by days.
fn here() {
    static LOOKED: AtomicU64 = AtomicU64::new(0);
    let t = now();
    if t.saturating_sub(LOOKED.swap(t, Relaxed)) < 300 {
        return;
    }
    let date = crate::day::today();
    today("days", &date);
    let l = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    for id in moments(l.wMonth, l.wDay, l.wDayOfWeek, l.wHour, lit(crate::chats::now_ms())) {
        today(id, &date);
    }
    peak("family", crate::family::count());
}

/// Every word from a window passes here: most of what is counted is one of them.
pub fn saw(cmd: &str, body: &tauri::ipc::InvokeBody) {
    let tauri::ipc::InvokeBody::Json(v) = body else { return };
    if cmd == "call_do" {
        return call(v["what"]["do"].as_str().unwrap_or_default());
    }
    let Some(id) = of(cmd, v) else { return };
    here();
    did(id, 1);
}
fn of(cmd: &str, v: &Value) -> Option<&'static str> {
    Some(match cmd {
        "app_launch" => "launch",
        "file_reveal" => "find",
        "open_target" if v["target"].as_str().is_some_and(|t| t.get(1..2) == Some(":")) => "find",
        "clip_paste" | "shot_paste" => "clip",
        "snippet_paste" => "snip",
        "text_task" => "text",
        "wm_run" => "window",
        "desk_save" | "desk_open" => "desk",
        "clip_ocr" | "shot_words" => "words",
        "wait_add" => "wait",
        "skills_import" | "mcp_save" | "server_save" => "teach",
        "moon_undo" => "undo",
        "note_save" => "note",
        "todo_save" => "todo",
        "timer_start" => "timer",
        "pack_save_local" | "pack_share_encode" | "pack_share_import" | "pack_import" => "look",
        "winshell_set_dock" | "winshell_apply_preset" | "winshell_apply_dock_style" => "dock",
        "pet_action" => "pet",
        "play_do" if v["what"] == "play" => "play",
        "play_wish" => "wish",
        "play_save" => "save",
        "veil_set" => "veil",
        "backup_export" | "cloud_push" => "backup",
        "phone_send" => "phone",
        _ => return None,
    })
}
/// The same for what is asked of MoonCall.
fn call(what: &str) {
    let id = match what {
        "say" | "forward" => "msg",
        "room-new" => "room",
        "offer" | "give" | "give-song" | "pool-add" => "give",
        "hear" => "hear",
        "nudge" => "poke",
        _ => return,
    };
    here();
    did(id, 1);
    if id == "msg" {
        peak("friend", crate::call::friends().len() as u32);
    }
}

fn is_month(k: &str) -> bool {
    let b = k.as_bytes();
    b.len() == 7 && b[4] == b'-' && k.get(..4).is_some_and(|y| y.parse::<u16>().is_ok()) && k.get(5..).and_then(|m| m.parse().ok()).is_some_and(|m: u8| (1..=12).contains(&m))
}
/// For a backup: what was reached, not whether it is counted here.
pub fn carry() -> Value {
    with(|k| json!({"n": k.n, "got": k.got, "on": k.on, "m": k.m}))
}
pub fn take(v: &Value) {
    let Ok(o) = serde_json::from_value::<Kept>(v.clone()) else { return };
    // (only what is known, and no numbers from the moon)
    let known = |k: &String| GOALS.iter().any(|g| g.id == k);
    let o = Kept { n: o.n.into_iter().filter(|(k, _)| known(k)).collect(), got: o.got.into_iter().filter(|(k, _)| known(k)).collect(), m: o.m.into_iter().filter(|(k, _)| is_month(k)).map(|(k, v)| (k, v.into_iter().filter(|(k, _)| known(k)).collect())).collect(), ..Kept::default() };
    with(|k| *k = std::mem::take(k).with(o));
    save();
}

#[tauri::command]
pub fn trophies_get() -> Value {
    let tr = crate::tools::tr();
    with(|k| {
        let points = k.points();
        let phase = phase_of(points);
        let goals: Vec<Value> = GOALS.iter().map(|g| {
            let at = k.got.get(g.id).cloned().unwrap_or_default();
            let w = if tr { g.tr } else { g.en };
            json!({"id": g.id, "group": g.group, "icon": g.icon, "steps": g.steps, "n": k.n.get(g.id).copied().unwrap_or(0), "at": at, "name": w[0], "how": if g.group == "secret" && at.is_empty() { "" } else { w[1] }, "go": g.go})
        }).collect();
        json!({"off": k.off, "silent": k.silent, "months": k.m, "points": points, "phase": phase, "phases": PHASES, "names": if tr { PHASE_TR } else { PHASE_EN }, "new": k.new, "goals": goals,
            "earned": EARNED.iter().map(|(kind, id, at)| json!({"kind": kind, "id": id, "phase": at, "open": phase >= *at})).collect::<Vec<_>>(), "maker": crate::cloud::people::am_maker()})
    })
}
/// "seen": the new ones were looked at. "off"/"on": counted or not. "silent"/"loud": said or not. "clear": all of it is forgotten.
#[tauri::command]
pub fn trophies_set(what: String) -> Value {
    with(|k| match what.as_str() {
        "seen" => k.new.clear(),
        "off" => k.off = true,
        "on" => k.off = false,
        "silent" => k.silent = true,
        "loud" => k.silent = false,
        "clear" => *k = Kept { off: k.off, silent: k.silent, ..Kept::default() },
        _ => {}
    });
    save();
    trophies_get()
}
/// What only a page knows: a tour was watched to its end.
#[tauri::command]
pub fn trophies_did(id: String) {
    if id == "tour" {
        did("tour", 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_goal_is_known_once_and_its_steps_go_up() {
        for (i, g) in GOALS.iter().enumerate() {
            assert!(!GOALS[..i].iter().any(|o| o.id == g.id), "{} twice", g.id);
            assert!(!GOALS[..i].iter().any(|o| o.tr[0] == g.tr[0] || o.en[0] == g.en[0]), "{}: a name twice", g.id);
            assert!(!g.steps.is_empty() && g.steps.len() <= 3 && g.steps.windows(2).all(|w| w[0] < w[1]), "{}", g.id);
            assert!(mooncall::look::tag(&format!("{}.3", g.id)), "{} cannot be worn", g.id);
        }
        assert!(EARNED.iter().all(|e| (e.2 as usize) < PHASES.len()));
        // (the last phase can be reached, and not only by doing everything)
        let all: u32 = GOALS.iter().map(|g| WORTH[..g.steps.len()].iter().sum::<u32>()).sum();
        assert!(all > PHASES[7] + 800, "{all}");
    }

    #[test]
    fn what_is_worn_for_a_phase_is_known_to_friends_too() {
        use mooncall::look::{COVERS, EDGES, EFFECTS, INKS};
        for (kind, id, _) in EARNED {
            assert!(match *kind { "ink" => INKS, "edge" => EDGES, "cover" => COVERS, _ => EFFECTS }.contains(id), "{kind} {id}");
        }
    }

    #[test]
    fn a_step_is_reached_once() {
        let g = GOALS.iter().find(|g| g.id == "clip").unwrap();
        let mut k = Kept::default();
        k.n.insert("clip".into(), 4);
        assert!(k.reach(g, 1).is_empty() && k.points() == 0 && k.got.is_empty());
        k.n.insert("clip".into(), 100);
        assert_eq!((k.reach(g, 2), k.points()), (vec![0, 1], 35));
        assert!(k.reach(g, 3).is_empty());
        assert_eq!(k.got["clip"], [2, 2]);
    }

    #[test]
    fn two_pcs_together_have_the_better_of_both() {
        let k = |n: u32, at: Vec<u64>| Kept { n: [("clip".to_string(), n)].into(), got: [("clip".to_string(), at)].into(), ..Kept::default() };
        let both = k(9, vec![50]).with(k(120, vec![70, 80]));
        assert_eq!((both.n["clip"], both.got["clip"].clone()), (120, vec![50, 80]));
        assert_eq!(both.clone().with(both.clone()), both, "the same twice changes nothing");
    }

    #[test]
    fn a_month_has_its_own_counts_and_a_year_of_them_is_kept() {
        let mut k = Kept::default();
        k.in_month("2026-12-31", "clip", 2);
        k.in_month("2027-01-01", "clip", 3);
        k.in_month("2027-01-02", "clip", 1);
        assert_eq!((k.m["2026-12"]["clip"], k.m["2027-01"]["clip"]), (2, 4));
        let both = k.clone().with(k.clone());
        assert_eq!(both, k, "the same twice changes nothing");
        for m in 2..=12 {
            k.in_month(&format!("2027-{m:02}-01"), "clip", 1);
        }
        assert_eq!((k.m.len(), k.m.contains_key("2026-12")), (MONTHS, false));
        k.in_month("", "clip", 1);
        assert_eq!(k.m.len(), MONTHS);
        assert_eq!(["2027-01", "2027-13", "20270-1", "x027-01", "2027-1", "aaé-01"].map(is_month), [true, false, false, false, false, false]);
    }

    #[test]
    fn phases_and_moments() {
        assert_eq!([0, 39, 40, 480, 9999].map(phase_of), [0, 0, 1, 4, 7]);
        assert_eq!(moments(1, 1, 5, 2, 0.2), ["owl", "year"]);
        assert_eq!(moments(3, 13, 5, 22, 0.99), ["full", "thirteen"]);
        assert!(moments(3, 13, 4, 12, 1.0).is_empty());
        // full moons of 24 December 2026 and 22 January 2027 (UTC), and a new moon between
        assert!(lit(1_798_075_680_000) > 0.985 && lit(1_800_620_220_000) > 0.985 && lit(1_799_454_000_000) < 0.02);
    }

    #[test]
    fn what_is_counted_is_named_in_the_list() {
        for (c, v) in [("app_launch", json!({})), ("play_do", json!({"what": "play"})), ("phone_send", json!({}))] {
            assert!(GOALS.iter().any(|g| Some(g.id) == of(c, &v)), "{c}");
        }
        assert_eq!((of("play_do", &json!({"what": "folder"})), of("settings_get", &json!({}))), (None, None));
    }
}
