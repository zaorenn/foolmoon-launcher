//! User settings that live on the Rust side: global hotkeys for commands, window gap, extra
//! file-search folders, launch at login and MoonAgent's model. Stored as settings.json next to the snippets.
//!
//! Global hotkeys are registered with RegisterHotKey on the keyboard-hook thread (the thread
//! that runs the message loop receives WM_HOTKEY), so changes are posted to that thread and the
//! caller waits for the result to report shortcuts another app already owns.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN};
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

pub const WM_REHOOK: u32 = WM_APP + 7;
/// Alt+Space (the second way to open the launcher) was registered.
pub static ALT_SPACE: AtomicBool = AtomicBool::new(false);
/// Settings is checking the shortcuts: hotkeys are counted, not run.
static TESTING: AtomicBool = AtomicBool::new(false);
static HITS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
const BASE: i32 = 100;
/// Shortcuts that work out of the box. A shortcut the user cleared is stored as "" so it stays off.
const DEFAULT_HOTKEYS: [(&str, &str); 1] = [("clip", "Ctrl+Shift+V")];

fn with_defaults(mut s: Settings) -> Settings {
    for (cmd, combo) in DEFAULT_HOTKEYS {
        // A default only fills a command that has no shortcut and whose combo is still free.
        if !s.hotkeys.contains_key(cmd) && !s.hotkeys.values().any(|c| c == combo) {
            s.hotkeys.insert(cmd.into(), combo.into());
        }
    }
    s
}

/// The first release of this repository is a beta, so a fresh install follows its beta updates.
/// An existing settings file keeps the user's saved channel preference.
fn first_run_defaults() -> Settings {
    Settings { update_beta: true, ..Settings::default() }
}

/// One of the user's own voice commands: when it is said, it is done on the spot, with no model.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct VoiceCmd {
    /// The ways it is said, separated by commas ("çalışma modu, odaklan").
    pub say: String,
    /// "app" opens the app or game named in `arg`; "open" a web address, folder, file or another
    /// program's link ("ms-settings:bluetooth"); "type" types `arg` into the window in front;
    /// "cmd" runs one of FoolMoon's commands ("sys:lock", "wm:left-half", "clip"…); "do" does
    /// other voice commands in turn, one per line of `arg`.
    pub kind: String,
    pub arg: String,
    /// Kept, but not listened for.
    pub off: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    /// command id ("clip", "emoji", "files", "wm:left-half", …) -> combo ("Ctrl+Alt+ArrowLeft")
    pub hotkeys: BTreeMap<String, String>,
    pub gap: i32,
    pub roots: Vec<String>,
    pub autostart: bool,
    /// MoonAgent's model server ("foolmoon" / "lmstudio" / "ollama") and model; empty picks one automatically.
    pub moon_provider: String,
    pub moon_model: String,
    /// Who MoonAgent asks, first to last: "pc" (the models here), "custom:<id>" (a server added by
    /// address) or an agent's id ("hermes", "opencode"…); the next when one does not answer. Empty =
    /// the one chosen above, nobody else.
    pub moon_order: Vec<String>,
    /// The context MoonAgent's model is loaded with, in tokens (8192–131072); 0 = automatic, sized
    /// to the conversation and to the graphics card's memory.
    pub moon_ctx: u32,
    /// FoolMoon's engine guesses ahead while it writes, with a model whose file can (engine.rs, `guesses`).
    pub engine_fast: bool,
    /// Hold-to-talk key ("RightAlt", "RightCtrl", "CapsLock", "F13"…, "Off"); empty = RightAlt.
    pub dict_key: String,
    /// Hold-to-talk key whose words go to MoonAgent as a command; empty or "Off" = none.
    pub agent_key: String,
    /// Microphone for dictation (a device id); empty = Windows' default.
    pub dict_mic: String,
    /// "windows" or "whisper"; empty = Whisper when installed, otherwise Windows.
    pub dict_engine: String,
    /// "tr", "en" or empty for automatic.
    pub dict_lang: String,
    /// How dictated words are written: "" as they are said, or put right by the chosen model as "fix", "formal", "mail" or "casual" (style.rs).
    pub dict_style: String,
    /// Microphone sensitivity: what the microphone hears is multiplied by this (0.5–4), for the
    /// waveform, the voice detector and Whisper alike; 0 = as it comes.
    pub mic_gain: f64,
    /// The pause that ends a hands-free request (after the wake word, in a conversation), in ms
    /// (400–4000); 0 = 1200.
    pub vad_ms: u32,
    /// The Whisper model to listen with ("model-turbo", "model-small", "model-base"); empty or not
    /// installed = the best installed one for this PC.
    pub dict_model: String,
    /// The user's word book: names, brands and terms dictation spells their way (dictpolish.rs).
    pub dict_words: Vec<String>,
    /// Thinking sounds ("ııı", "eee", "um") are kept in the text as they were said.
    pub dict_fillers_keep: bool,
    /// What was dictated is not kept in the history.
    pub dict_history_off: bool,
    /// UI and MoonAgent language: "tr", "en" or empty to follow Windows.
    pub lang: String,
    /// The first-run setup was completed.
    pub onboarded: bool,
    /// Which setup that was (`SETUP`): a new one is shown once to everybody.
    pub setup: u32,
    /// command id -> alias typed in the launcher ("lock" -> "l")
    pub aliases: BTreeMap<String, String>,
    /// The user's own voice commands (Settings ▸ Voice commands), done with no model.
    pub voice_cmds: Vec<VoiceCmd>,
    /// Spoken replies: "windows", "piper", "kokoro", "serce", "pocket", "moss" or "chatterbox"; empty = windows.
    pub tts_engine: String,
    /// engine -> chosen voice (a Windows voice name, Piper/Kokoro/Pocket/MOSS voice id or a clip path)
    pub tts_voice: BTreeMap<String, String>,
    /// Speaking speed, 0.5–2; 0 = normal.
    pub tts_speed: f64,
    /// MoonWidgets are shown on the desktop.
    pub widgets: bool,
    /// MoonCall is on: this PC can be reached by friends.
    pub call: bool,
    /// Friends see what plays here, and that a focus session runs. Off until switched on in MoonCall.
    pub call_music: bool,
    pub call_focus: bool,
    /// Friends see which game runs here. Off until switched on in MoonPlay or MoonCall.
    pub call_play: bool,
    /// Files a friend sends come in without a question, unless they can run or are large. Off until switched on in MoonCall.
    pub call_take: bool,
    /// No short sounds when a call opens or ends, somebody comes or goes, or the microphone is switched.
    pub call_hush: bool,
    /// No message waits sealed on the server for a friend whose PC is off. (Only those who are signed in have it.)
    pub call_post_off: bool,
    /// An address in a message is not looked up for its title and picture before it is sent.
    pub call_links_off: bool,
    /// How much the outside sees (veil.rs): "" as everything else is set, "half", "crescent" or "new". Only the Privacy page changes it.
    pub privacy: String,
    /// The Moon Pet was turned off.
    pub pet_off: bool,
    /// Where the pet lives: "" on the taskbar, "notch" docked in the notch.
    pub pet_home: String,
    /// Where MoonAgent's answers are shown while the pet is on the taskbar: "" as subtitles above
    /// the pet, "notch" in the notch. A docked pet always talks in the notch.
    pub pet_replies: String,
    /// The pet drawn instead of the Moon Pet: the id of a kept pack (see packs.rs), "" for none.
    pub pet_pack: String,
    /// Listen for "Hey Moon" and take a spoken command hands-free.
    pub wake_word: bool,
    /// Keep listening for the wake word while a game or video fills the screen. Off by default:
    /// game sound and voice chat ("hey man, drop here") would wake it.
    pub wake_in_games: bool,
    /// Read incoming WhatsApp, Discord, Telegram… notifications so MoonAgent can read and answer them.
    pub msg_watch: bool,
    /// Keep every app's notifications for MoonAgent to read, not only chat apps' (off by default).
    pub msg_all: bool,
    /// MoonAgent may not use the mouse and keyboard (it asks once per task when allowed).
    pub computer_off: bool,
    /// Clicks and keys even while a game's anti-cheat runs (off: only the screen is read then).
    pub game_input: bool,
    /// Music plays in FoolMoon's own background player instead of a tab of the user's own
    /// browser (where they are signed in to YouTube already). Off by default.
    pub music_player: bool,
    /// Permission group ("files", "web", …; see perms.rs) -> "ask" or "off"; missing = automatic.
    pub tool_modes: BTreeMap<String, String>,
    /// Most tool calls one task may make (0 = 40) and most minutes it may take (0 = 15).
    pub agent_steps: u32,
    pub agent_minutes: u32,
    /// The keyboard hook is switched off (Win key, talk keys and snippets go to Windows as they are).
    pub hook_off: bool,
    /// Keep the keyboard hook while a game's anti-cheat runs (off: it steps aside then).
    pub hook_in_games: bool,
    /// Don't ask GitHub for a newer version (Settings ▸ About); checking is on by default.
    pub update_off: bool,
    /// A separate model that looks at screenshots for a chat model that cannot see; empty = none.
    pub vision_model: String,
    /// Let more than one model stay loaded at a time (LM Studio, Ollama, FoolMoon's engine). Off:
    /// one brain only, for ordinary PCs; turning it on is for machines with memory to spare.
    pub many_models: bool,
    /// MoonAgent's model on this PC (FoolMoon's engine, LM Studio, Ollama) answers at once instead
    /// of thinking first; hosted services keep their own setting. Off by default: with
    /// MoonAgent's instructions and tools, Qwen 3.5 9B picked the right tool for 88–93% of the
    /// everyday commands in evals/agent.jsonl when it thought first and for 64–72% when it did not,
    /// and without thinking it often said it had done what it had not ("I opened the calculator",
    /// with no tool called). Thinking cost about half a second a turn on a fast graphics card.
    /// Takes the place of agent_think, which was off unless turned on.
    pub agent_quick: bool,
    /// MoonAgent's personality. The name it answers to; empty = MoonAgent.
    pub agent_name: String,
    /// "friendly", "professional", "playful", "calm" or "direct"; empty = friendly.
    pub agent_tone: String,
    /// "short", "balanced" or "detailed"; empty = short (replies are spoken).
    pub agent_length: String,
    /// Address the user formally ("siz" in Turkish).
    pub agent_formal: bool,
    /// What MoonAgent calls the user; empty = no name.
    pub user_name: String,
    /// The user's own instructions, followed before the built-in style.
    pub agent_notes: String,
    /// MoonAgent has got to know the user (asked their name and how to talk) in a first chat.
    pub intro_done: bool,
    /// How many times MoonAgent has started that first chat on its own; it stops offering after two.
    pub intro_offers: u32,
    /// Where FoolMoon's own engine keeps downloaded models; empty picks a drive with room.
    pub models_dir: String,
    /// The language MoonAgent answers (and speaks) in whatever the user speaks: "tr", "en", "de"…;
    /// empty answers in the language the user writes in.
    pub reply_lang: String,
    /// Another word or name that wakes MoonAgent, next to "Hey Moon" and the name it was given.
    pub wake_phrase: String,
    /// After every spoken request MoonAgent listens again once it has answered. Off by default:
    /// listening on and on picks up the room, so a conversation starts only when asked for ("Hey
    /// Moon, let's talk") or with the mic button in the notch.
    pub talk_auto: bool,
    /// Talking over a spoken reply does not stop it (on by default: it stops and listens).
    pub barge_off: bool,
    /// What is finished of a longer spoken request waits for its end too (by default it is done while the rest is being said).
    pub early_off: bool,
    /// Programs whose copies are never kept in the clipboard history ("keepass", "chrome.exe"…),
    /// besides the password managers FoolMoon already knows.
    pub clip_skip: Vec<String>,
    /// Unpinned clipboard entries older than this many days are forgotten; 0 = kept until deleted.
    pub clip_days: u32,
    /// Domains that wait in MoonBrowser during a Work focus session; None uses `foolmoon_core::focus::BLOCK`.
    pub focus_sites: Option<Vec<String>>,
    /// MoonAgent's chats and memory, the clipboard history and notes are written as plain JSON
    /// instead of sealed for this Windows account (see vault.rs).
    pub plain_files: bool,
    /// Minutes the model server, Whisper and a neural voice may sit unused before they are
    /// stopped; 0 = ten, res::NEVER = keep them.
    pub engines_idle: u32,
    /// Windows' own combinations FoolMoon answers instead (combos.rs): switch -> on. Left out: as it
    /// comes, which is on for all but Win+E.
    pub win_keys: BTreeMap<String, bool>,
    /// Keys that do something else (keymap.rs): the key's name -> what it does when tapped and when held.
    pub keymap: BTreeMap<String, crate::keymap::Job>,
    /// The screen's corners (corners.rs): "tl", "tr", "bl", "br" -> a command, as a shortcut has one.
    pub corners: BTreeMap<String, String>,
    /// How long the pointer rests in one before it counts, in milliseconds; 0 = as it comes.
    pub corner_ms: u32,
    /// What is taken from the screen is copied but not kept in the Screenshots folder.
    pub snap_no_file: bool,
    /// No card with the picture after something was taken.
    pub snap_no_card: bool,
    /// A day something is due on, read in a downloaded PDF, is not offered (dues.rs).
    pub no_dues: bool,
    /// One-time codes in notifications are not looked for.
    pub no_codes: bool,
    /// An error window is not explained in the notch (errors.rs).
    pub no_errors: bool,
    /// The last five minutes of the main screen are held ready (snap/replay.rs).
    pub replay: bool,
    /// Pre-releases are offered too (the beta channel).
    pub update_beta: bool,
    /// While running a beta with `update_beta` off, wait for the next stable release instead of offering newer betas.
    pub update_leave_beta: bool,
    /// The parts of Windows behind the launcher and the dock run in efficiency mode (quiet.rs).
    pub quiet_shell: bool,
}

impl Settings {
    /// The engine, voice and speed to speak with.
    pub fn speech(&self) -> (String, String, f64) {
        let engine = if crate::voice::ENGINES.contains(&self.tts_engine.as_str()) { self.tts_engine.clone() } else { "windows".into() };
        let voice = self.tts_voice.get(&engine).cloned().unwrap_or_default();
        let speed = if self.tts_speed > 0.0 { self.tts_speed.clamp(0.5, 2.0) } else { 1.0 };
        (engine, voice, speed)
    }
}

static CUR: Mutex<Option<Settings>> = Mutex::new(None);
static IDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static REPLY: Mutex<Option<Sender<Vec<String>>>> = Mutex::new(None);
pub static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);

fn file() -> PathBuf {
    crate::store::dir().join("settings.json")
}

/// Stored settings (launch at login is read from the registry by get()).
pub fn stored() -> Settings {
    let mut c = CUR.guard();
    c.get_or_insert_with(|| {
        let mut s = with_defaults(crate::store::read_values(&file()).unwrap_or_else(first_run_defaults));
        // whether FoolMoon starts with Windows lives in the Run key, not in the file
        s.autostart = autostart_on();
        s
    })
    .clone()
}

pub fn get() -> Settings {
    let mut s = stored();
    s.autostart = autostart_on();
    if let Some(c) = CUR.guard().as_mut() {
        c.autostart = s.autostart;
    }
    s
}

/// Applies everything except hotkeys (which need the hook thread). Called at start-up too.
pub fn apply_basic(s: &Settings) {
    crate::wm::GAP.store(s.gap.clamp(0, 64), Ordering::Relaxed);
    *crate::files::EXTRA.guard() = s.roots.clone();
    crate::winkey::DICT_VK.store(dict_vk(&s.dict_key), Ordering::Relaxed);
    let agent = if s.agent_key.is_empty() { 0 } else { dict_vk(&s.agent_key) };
    crate::winkey::AGENT_VK.store(if agent == dict_vk(&s.dict_key) { 0 } else { agent }, Ordering::Relaxed);
    crate::tools::LANG.store(match s.lang.as_str() { "tr" => 1, "en" => 2, _ => 0 }, Ordering::Relaxed);
    crate::dictation::set_gain(s.mic_gain);
    crate::vault::set_plain(s.plain_files);
    crate::keymap::apply(&s.keymap);
    crate::corners::apply(s);
}

/// Virtual key for the dictation key name (0 = off).
pub fn dict_vk(name: &str) -> u16 {
    match name {
        "" | "RightAlt" => 0xA5,
        "RightCtrl" => 0xA3,
        "CapsLock" => 0x14,
        "ScrollLock" => 0x91,
        "Pause" => 0x13,
        "Insert" => 0x2D,
        k if k.starts_with('F') => k[1..].parse::<u16>().ok().filter(|n| (13..=24).contains(n)).map(|n| 0x6F + n).unwrap_or(0),
        _ => 0,
    }
}

/// The setup of this version. Raised only when there is a new one that everybody should see; what somebody has set stays as it is.
pub const SETUP: u32 = 2;
/// The setup is still to be shown: to somebody new, and once to whoever knows only an earlier one.
pub fn setup_due(s: &Settings) -> bool {
    !s.onboarded || s.setup < SETUP
}
/// Marks the first-run setup as done.
pub fn mark_onboarded() {
    let mut s = get();
    s.onboarded = true;
    s.setup = SETUP;
    set(s);
}

/// Saves and applies new settings. Returns the hotkeys that could not be registered.
pub fn set(mut s: Settings) -> Vec<String> {
    // a window that was open before never takes privacy back
    s.privacy = stored().privacy;
    put(s)
}
pub(crate) fn put(mut s: Settings) -> Vec<String> {
    // Compared with what was last read, not with the Run key read again now: most callers change
    // one thing on top of stored(), and the key turned on outside FoolMoon (Task Manager, the
    // Startup page) used to be deleted by a pet or voice change that never meant to touch it.
    let old = stored();
    s.onboarded |= old.onboarded; // a window opened before setup finished must not undo it
    s.setup = s.setup.max(old.setup);
    let roots_changed = old.roots != s.roots;
    if old.autostart != s.autostart {
        set_autostart(s.autostart);
    }
    if let Some(dir) = file().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = crate::store::write(&file(), &serde_json::to_vec_pretty(&s).unwrap_or_default());
    apply_basic(&s);
    let (engine, _, _) = s.speech();
    if old.speech().0 != engine {
        crate::voice::stop_worker();
        crate::voice::warm(&engine);
    }
    let wake = (old.wake_word != s.wake_word).then_some(s.wake_word);
    // the listener hears a new name, wake word, microphone or language from the start
    let rewake = s.wake_word && wake.is_none() && (old.agent_name != s.agent_name || old.wake_phrase != s.wake_phrase || old.dict_mic != s.dict_mic || old.dict_lang != s.dict_lang || old.dict_model != s.dict_model);
    let new_model = old.dict_model != s.dict_model;
    let watch = (old.msg_watch != s.msg_watch).then_some(s.msg_watch);
    let all_changed = old.msg_all != s.msg_all;
    let rewrite = old.plain_files != s.plain_files;
    let channel = old.update_beta != s.update_beta;
    let replay = (old.replay != s.replay).then_some(s.replay);
    *CUR.guard() = Some(s);
    crate::combos::refresh();
    crate::quiet::refresh();
    if rewrite {
        std::thread::spawn(crate::vault::rewrite_all);
    }
    if channel {
        std::thread::spawn(crate::updater::recheck);
    }
    if let Some(on) = replay {
        crate::snap::switched(on);
    }
    // the warm Whisper server loads the newly chosen model
    if new_model && crate::whisper::running() {
        std::thread::spawn(crate::whisper::warm);
    }
    if let Some(on) = wake {
        crate::wake::enable(on);
    } else if rewake {
        std::thread::spawn(crate::wake::restart);
    }
    if let Some(on) = watch {
        crate::messages::enable(on);
    } else if all_changed {
        std::thread::spawn(crate::messages::reread);
    }
    if roots_changed {
        std::thread::spawn(crate::files::rebuild);
    }
    // An open Settings window shows what MoonAgent changed (its name for the user, its manner).
    crate::moon::emit("settings-changed", serde_json::Value::Null);
    rehook()
}

/// Asks the hook thread to re-register the hotkeys and waits for its answer.
pub fn rehook() -> Vec<String> {
    let tid = HOOK_THREAD.load(Ordering::Relaxed);
    if tid == 0 {
        return Vec::new();
    }
    let (tx, rx) = channel();
    *REPLY.guard() = Some(tx);
    unsafe {
        let _ = PostThreadMessageW(tid, WM_REHOOK, Default::default(), Default::default());
    }
    rx.recv_timeout(Duration::from_millis(1500)).unwrap_or_default()
}

/// Runs on the hook thread.
pub fn register_all() {
    let mut ids = IDS.guard();
    for i in 0..ids.len() {
        unsafe {
            let _ = UnregisterHotKey(None, BASE + i as i32);
        }
    }
    ids.clear();
    let mut failed = Vec::new();
    let hotkeys = stored().hotkeys;
    for (cmd, combo) in &hotkeys {
        if combo.is_empty() {
            continue; // turned off
        }
        let Some((mods, vk)) = parse(combo) else {
            failed.push(cmd.clone());
            continue;
        };
        let id = BASE + ids.len() as i32;
        // (with a terminal in front it waits for the next window)
        let lent = combo == PASTES_THERE && LET_GO.load(Ordering::Relaxed);
        if lent || unsafe { RegisterHotKey(None, id, mods | MOD_NOREPEAT, vk) }.is_ok() {
            ids.push(cmd.clone());
        } else {
            failed.push(cmd.clone());
            ids.push(String::new()); // keep ids aligned; the slot stays unused
        }
    }
    if let Some(tx) = REPLY.guard().take() {
        let _ = tx.send(failed);
    }
}

/// What every terminal pastes with.
const PASTES_THERE: &str = "Ctrl+Shift+V";
/// It is let go of while a terminal is in front.
static LET_GO: AtomicBool = AtomicBool::new(false);

/// Another window came to the front (on the hook thread). Clipboard history's own shortcut is the one terminals paste with, and a
/// shortcut held for the whole of Windows never reaches them: while one is in front it is theirs.
pub fn front_changed(front: windows::Win32::Foundation::HWND) {
    let terminal = crate::procs::exe_of_window(front).is_some_and(|exe| is_terminal(&exe));
    if LET_GO.swap(terminal, Ordering::Relaxed) == terminal {
        return;
    }
    let hotkeys = stored().hotkeys;
    for (i, cmd) in IDS.guard().iter().enumerate().filter(|(_, c)| hotkeys.get(*c).is_some_and(|k| k == PASTES_THERE)) {
        let id = BASE + i as i32;
        let back = match parse(PASTES_THERE) {
            _ if terminal => unsafe { UnregisterHotKey(None, id) }.is_ok(),
            Some((mods, vk)) => unsafe { RegisterHotKey(None, id, mods | MOD_NOREPEAT, vk) }.is_ok(),
            None => false,
        };
        if !back {
            log::warn!("{cmd}: {PASTES_THERE} could not be {}", if terminal { "let go of" } else { "taken back" });
        }
    }
}

fn is_terminal(exe: &str) -> bool {
    const THEM: [&str; 18] = [
        "moonterm", "windowsterminal", "conhost", "openconsole", "cmd", "powershell", "pwsh", "wezterm-gui", "alacritty", "kitty", "mintty", "tabby", "hyper", "warp", "rio", "putty", "conemu64", "termius",
    ];
    let name = exe.rsplit(['\\', '/']).next().unwrap_or_default().to_ascii_lowercase();
    THEM.contains(&name.trim_end_matches(".exe"))
}

/// A hotkey arrived on the hook thread. While Settings checks the shortcuts it is only counted.
pub fn hotkey_hit(id: i32) -> bool {
    if !TESTING.load(Ordering::Relaxed) {
        return false;
    }
    HITS.guard().push(id);
    true
}

/// One shortcut as Settings shows it.
#[derive(Serialize, Clone, Debug)]
pub struct KeyCheck {
    /// The command ("clip", "wm:left-half"…); "launcher" for Alt+Space.
    pub cmd: String,
    pub combo: String,
    /// "ok" (registered; with `press`, also delivered), "taken" (another app owns it),
    /// "invalid" (not a key combination Windows accepts) or "silent" (pressed, but Windows did
    /// not pass it on).
    pub state: String,
}

/// Where each shortcut stands. With `press`, every registered shortcut is really pressed and
/// counts only if Windows delivers it; the commands themselves do not run.
pub fn check(press: bool) -> Vec<KeyCheck> {
    let ids = IDS.guard().clone();
    let mut out = Vec::new();
    let mut targets: Vec<(usize, i32, String)> = Vec::new();
    for (cmd, combo) in stored().hotkeys.into_iter().filter(|(_, c)| !c.is_empty()) {
        let state = match (parse(&combo), ids.iter().position(|c| *c == cmd)) {
            (None, _) => "invalid",
            (Some(_), Some(i)) => {
                targets.push((out.len(), BASE + i as i32, combo.clone()));
                "ok"
            }
            (Some(_), None) => "taken",
        };
        out.push(KeyCheck { cmd, combo, state: state.into() });
    }
    let alt = ALT_SPACE.load(Ordering::Relaxed);
    if alt {
        targets.push((out.len(), 1, "Alt+Space".into()));
    }
    out.push(KeyCheck { cmd: "launcher".into(), combo: "Alt+Space".into(), state: if alt { "ok" } else { "taken" }.into() });
    if press {
        TESTING.store(true, Ordering::Relaxed);
        for (at, id, combo) in targets {
            let Some((mods, vk)) = parse(&combo) else { continue };
            HITS.guard().clear();
            crate::winkey::press_combo(mods.0, vk as u16);
            let got = (0..40).any(|_| {
                std::thread::sleep(Duration::from_millis(15));
                HITS.guard().contains(&id)
            });
            if !got {
                out[at].state = "silent".into();
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        TESTING.store(false, Ordering::Relaxed);
    }
    out
}

pub fn command_for(id: i32) -> Option<String> {
    let ids = IDS.guard();
    ids.get((id - BASE) as usize).filter(|c| !c.is_empty()).cloned()
}

/// "Ctrl+Alt+ArrowLeft" -> (modifiers, virtual key). Key names follow KeyboardEvent.code minus
/// its "Key"/"Digit" prefix, as the settings recorder writes them.
pub fn parse(combo: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for p in combo.split('+') {
        match p {
            "Ctrl" => mods |= MOD_CONTROL,
            "Alt" => mods |= MOD_ALT,
            "Shift" => mods |= MOD_SHIFT,
            "Win" => mods |= MOD_WIN,
            k => key = Some(k),
        }
    }
    let k = key?;
    let vk = match k {
        _ if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.as_bytes()[0].to_ascii_uppercase() as u32,
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Enter" => 0x0D,
        "Space" => 0x20,
        "Backspace" => 0x08,
        "Delete" => 0x2E,
        "Insert" => 0x2D,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "Comma" => 0xBC,
        "Period" => 0xBE,
        "Minus" => 0xBD,
        "Equal" => 0xBB,
        "Slash" => 0xBF,
        "Semicolon" => 0xBA,
        "Quote" => 0xDE,
        "BracketLeft" => 0xDB,
        "BracketRight" => 0xDD,
        "Backslash" => 0xDC,
        "Backquote" => 0xC0,
        _ if k.starts_with('F') => {
            let n: u32 = k[1..].parse().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            0x6F + n
        }
        _ => return None,
    };
    // A bare letter would steal typing everywhere; require a modifier unless it is an F-key.
    if mods.0 == 0 && !(0x70..=0x87).contains(&vk) {
        return None;
    }
    Some((mods, vk))
}

/* ---------- launch at login (HKCU Run key) ---------- */

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "FoolMoon";
use windows::core::HSTRING;

// Read straight from the registry: get() asks on every call, and starting reg.exe each time
// cost a process per settings read.
fn autostart_on() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), &HSTRING::from(RUN_VALUE), RRF_RT_REG_SZ, None, None, Some(&mut size)) }.is_ok()
}

/// What Windows starts it with.
#[cfg_attr(debug_assertions, allow(dead_code))]
pub const SIGN_IN: &str = "--sign-in";

/// Windows starts its own list late on purpose, one after the other: FoolMoon, at the end of it, came 35 seconds after the desktop. A
/// task for the sign-in starts it at once; the Run value stays as the switch, and for where no task can be made.
fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    std::process::Command::new(PathBuf::from(root).join(r"System32\schtasks.exe")).args(args).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success())
}
fn task_name() -> String {
    format!("FoolMoon start ({})", std::env::var("USERNAME").unwrap_or_default())
}
fn sign_in_task(on: bool) -> bool {
    let (env, run, name) = (|n: &str| std::env::var(n).unwrap_or_default(), schtasks, task_name());
    if !on {
        return run(&["/Delete", "/TN", &name, "/F"]);
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let text = sign_in_xml(&exe.to_string_lossy(), &format!("{}\\{}", env("USERDOMAIN"), env("USERNAME")));
    let file = std::env::temp_dir().join(format!("foolmoon-sign-in-{}.xml", std::process::id()));
    let bytes: Vec<u8> = [0xFEFFu16].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let made = std::fs::write(&file, bytes).is_ok() && run(&["/Create", "/TN", &name, "/XML", &file.to_string_lossy(), "/F"]);
    let _ = std::fs::remove_file(&file);
    made
}
fn sign_in_xml(exe: &str, user: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (exe, user) = (safe(exe), safe(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts FoolMoon when you sign in, without the wait of Windows' start-up list. Made and removed by Settings in FoolMoon (Launch at login).</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>{SIGN_IN}</Arguments></Exec></Actions>
</Task>
"#
    )
}
/// Turned off in Windows' own list (Task Manager, Settings ▸ Startup): what is there then is an odd first byte.
fn refused() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let (mut b, mut n) = ([0u8; 12], 12u32);
    let key = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(RUN_VALUE), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.is_ok() && b[0] & 1 == 1
}
fn run_value() -> String {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), &HSTRING::from(RUN_VALUE), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.is_ok();
    if ok { String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]) } else { String::new() }
}
/// Whoever had FoolMoon start with Windows before there was a task gets it too; whoever turned it off in Windows loses it. Only for the
/// copy Windows starts: one run from elsewhere changes nothing.
pub fn start_early() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(20));
        let run = run_value().to_lowercase();
        let Some(exe) = std::env::current_exe().ok().map(|e| format!("\"{}\"", e.to_string_lossy().to_lowercase())).filter(|e| run.starts_with(e.as_str())) else { return };
        if refused() {
            sign_in_task(false);
        } else if run != format!("{exe} {SIGN_IN}") || !schtasks(&["/Query", "/TN", &task_name()]) {
            set_autostart(true);
        }
    });
}

fn set_autostart(on: bool) {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    unsafe {
        if on {
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let data: Vec<u16> = format!("\"{exe}\" {SIGN_IN}").encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), &HSTRING::from(RUN_VALUE), REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), &HSTRING::from(RUN_VALUE));
        }
    }
    if !sign_in_task(on) && on {
        crate::logs::write("foolmoon", "no task for the sign-in could be made: Windows' start-up list starts FoolMoon, later");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_setup_is_shown_once_to_everybody() {
        let s = |onboarded, setup| Settings { onboarded, setup, ..Settings::default() };
        assert!(setup_due(&s(false, 0)) && setup_due(&s(true, 0)) && setup_due(&s(true, SETUP - 1)));
        assert!(!setup_due(&s(true, SETUP)));
        // a file from before knows nothing of it, and keeps everything else
        let old: Settings = serde_json::from_str(r#"{"onboarded": true, "dict_key": "F13"}"#).unwrap();
        assert!(setup_due(&old) && old.onboarded && old.dict_key == "F13");
    }

    #[test]
    fn the_sign_in_task_starts_this_program_for_this_account() {
        let x = sign_in_xml(r"C:\a & b\foolmoon.exe", r"PC\Ada <x>");
        assert!(x.contains(r#"<Command>"C:\a &amp; b\foolmoon.exe"</Command><Arguments>--sign-in</Arguments>"#), "{x}");
        assert_eq!(x.matches(r"<UserId>PC\Ada &lt;x&gt;</UserId>").count(), 2);
    }

    #[test]
    fn a_terminal_is_known_by_its_program() {
        for exe in [r"C:\Program Files\MoonTerm\moonterm.exe", r"C:\Program Files\WindowsApps\x\WindowsTerminal.exe", "pwsh.exe"] {
            assert!(is_terminal(exe), "{exe}");
        }
        for exe in [r"C:\MoonTerm\moonbrowser.exe", "notepad.exe", ""] {
            assert!(!is_terminal(exe), "{exe}");
        }
    }

    #[test]
    fn reads_the_run_key_like_reg_exe() {
        // only reads: whether the entry is there must match what reg.exe says
        use std::os::windows::process::CommandExt;
        let reg = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("reg.exe")).unwrap_or_else(|| "reg.exe".into());
        let out = std::process::Command::new(reg).args(["query", &format!(r"HKCU\{RUN_KEY}"), "/v", RUN_VALUE]).creation_flags(0x0800_0000).output().unwrap();
        assert_eq!(autostart_on(), out.status.success());
    }

    /// The old thinking switch was stored as off in every settings file, chosen or not. It is let
    /// go, so FoolMoon's own model thinks first until answering at once is chosen.
    #[test]
    fn an_old_settings_file_leaves_the_model_thinking_first() {
        let s: Settings = serde_json::from_str(r#"{"agent_think": false, "gap": 8}"#).unwrap();
        assert!(!s.agent_quick && s.gap == 8);
        assert!(!serde_json::to_string(&s).unwrap().contains("agent_think"));
    }

    #[test]
    fn a_new_beta_install_follows_beta_updates() {
        assert!(first_run_defaults().update_beta);
        let saved: Settings = serde_json::from_str(r#"{"update_beta": false}"#).unwrap();
        assert!(!saved.update_beta, "an existing user's saved choice is kept");
    }
}
