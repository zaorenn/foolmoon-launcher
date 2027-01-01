//! What Luna's model understood (mind.rs), done: up to three jobs, in the order they were said. A job this file does not know, or whose
//! app, person or file is not found for certain, goes to the big model with the whole sentence: nothing is made up here. What
//! asks before it is done asks here too, however sure the model was: every tool goes through `call`.

use super::*;
use crate::mind::{Answer, Job, SURE};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[path = "kept.rs"]
pub(crate) mod kept;

type Said = (String, Result<String, String>);

/// How a job is done.
enum Do {
    Is(Intent),
    Tool(&'static str, Value),
    /// A tool whose answer is meant for a model; the user, who sees the cards it brings, is told this.
    Card(&'static str, Value, String),
    Fn(Box<dyn FnOnce() -> Said>),
}
/// Why it is not done here.
#[derive(Debug, PartialEq)]
pub(super) enum Not {
    /// The big model's.
    Mine,
    /// This part was not said: (its name, the question).
    Said(&'static str, String),
}
type Plan = Result<Do, Not>;

fn t(a: &str, b: &str) -> String {
    crate::tools::t(a, b)
}

/// A question that waits for its answer: the jobs, which of them lacks what, and the sentence they came from.
struct Open {
    jobs: Vec<Job>,
    which: usize,
    part: &'static str,
    text: String,
    at: Instant,
}
static OPEN: Mutex<Option<Open>> = Mutex::new(None);
/// The last answer: the same sentence is looked at twice, once to see whether it can be done here.
static LAST: Mutex<Option<(String, Instant, Answer)>> = Mutex::new(None);

fn asked(text: &str) -> Option<Answer> {
    let n = text.split_whitespace().count();
    // a long text is something to talk about, and a picture is looked at by a model that can
    if n == 0 || n > 60 || text.contains('\n') || crate::moon::looking() {
        return None;
    }
    if let Some((_, _, a)) = crate::Lock::guard(&LAST).as_ref().filter(|(s, at, _)| s == text && at.elapsed() < Duration::from_secs(5)) {
        return Some(a.clone());
    }
    let a = crate::mind::ask(text)?;
    *crate::Lock::guard(&LAST) = Some((text.into(), Instant::now(), a.clone()));
    Some(a)
}

/// What is asked for, when the model is sure of it and all of it is known here.
fn plans(text: &str) -> Option<(Vec<Job>, Vec<Plan>)> {
    let a = asked(text)?;
    if a.sure < SURE || a.jobs.is_empty() {
        return None;
    }
    let one = a.jobs.len() == 1;
    let p: Vec<Plan> = a.jobs.iter().map(|j| plan(j, text, one)).collect();
    (!p.iter().any(|p| matches!(p, Err(Not::Mine)))).then_some((a.jobs, p))
}

/// All of it can be done, and nothing has to be asked first.
pub(super) fn whole(text: &str) -> bool {
    plans(text).is_some_and(|(j, p)| p.iter().all(Result::is_ok) && !j.iter().any(|j| j.id.starts_with("wait.") || j.id.starts_with("info.")))
}

pub(super) fn doable(text: &str) -> bool {
    waiting(text) || (crate::luna::has() && (so_much(text).is_some() || word_for(text).is_some() || in_rule(text).is_some())) || plans(text).is_some()
}

/// `text` done by Luna's model; None when it is not for it.
pub(super) fn done(text: &str) -> Option<Said> {
    let (jobs, p) = plans(text)?;
    Some(run(jobs, p, text))
}

/// What is said in so many words that no model is needed to know it: an amount in another unit, words in another language.
pub(super) fn plain(text: &str) -> Option<Said> {
    if !crate::luna::has() {
        return None;
    }
    match so_much(text).or_else(|| word_for(text)).or_else(|| in_rule(text))? {
        Ok(Do::Fn(f)) => Some(f()),
        _ => None,
    }
}

/// What is kept on purpose, asked for in the everyday words; nothing that is already understood as something else.
fn in_rule(text: &str) -> Option<Plan> {
    let text = called(text).unwrap_or_else(|| text.to_string());
    let (id, parts) = kept::rule(&text)?;
    // ("tekrar kaydını aç" is no program of that name)
    if !id.starts_with("shot.replay") && parse(&text).is_some() {
        return None;
    }
    let parts = parts.into_iter().map(|(n, p)| (n.to_string(), crate::mind::Part::Said(p))).collect();
    Some(plan(&Job { id: id.into(), parts }, &text, true)).filter(|p| p.is_ok())
}

/// What the big model is to think over: said in so many words, or as Luna's model reads it.
pub(super) fn think_over(text: &str) -> Option<String> {
    if let Some(q) = kept::to_think(text) {
        return Some(q);
    }
    let a = asked(text).filter(|a| a.sure >= SURE && a.jobs.len() == 1)?;
    let j = a.jobs.first().filter(|j| j.id == "moon.think")?;
    Some(j.parts.iter().find(|(n, _)| n == "query").map(|(_, p)| p.text().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| text.to_string()))
}
/// An answer that is worked out here, and the kept pictures that go with it.
fn tell(title: String, f: impl FnOnce() -> Result<String, String> + 'static) -> Plan {
    Ok(Do::Fn(Box::new(move || (title, f()))))
}

pub(super) fn took_back(text: &str) -> Option<String> {
    let a = asked(text).filter(|a| a.sure >= SURE)?;
    let j = a.jobs.first().filter(|j| j.id == "talk.wrong")?;
    Some(j.parts.iter().find(|(n, _)| n == "meant").map(|(_, p)| p.text().to_string()).unwrap_or_default())
}

fn run(jobs: Vec<Job>, plans: Vec<Plan>, text: &str) -> Said {
    // asked before anything is done: half a wish done and half a question is confusing
    if let Some((which, part, ask)) = plans.iter().enumerate().find_map(|(i, p)| match p {
        Err(Not::Said(part, ask)) => Some((i, *part, ask.clone())),
        _ => None,
    }) {
        *crate::Lock::guard(&OPEN) = Some(Open { jobs, which, part, text: text.into(), at: Instant::now() });
        return ("MoonAgent".into(), Ok(ask));
    }
    let n = jobs.len();
    let (mut titles, mut said) = (vec![], vec![]);
    for (i, (job, p)) in jobs.iter().zip(plans).enumerate() {
        let Ok(p) = p else { continue };
        if job.id.starts_with("web.") || job.id == "video.play" {
            crate::guard::browser_too();
        }
        let before = crate::fg::front_now();
        let (title, r) = carry(p, text).unwrap_or_else(|| (String::new(), Err(t("bunu yapamadım.", "I couldn't do this one."))));
        let r = match r {
            Ok(r) => r,
            Err(e) if n == 1 => return (title, Err(e)),
            // the ones after it may lean on it
            Err(e) => {
                let what = if title.is_empty() { job.parts.first().map(|p| p.1.text().to_string()).unwrap_or_else(|| job.id.clone()) } else { title };
                let left = n - i - 1;
                said.push(t(&format!("“{what}” olmadı: {e}"), &format!("“{what}” did not work: {e}")));
                if left > 0 {
                    said.push(t("Sonrakini yapmadım.", "I left what came after it."));
                }
                return (what, Err(said.join("\n")));
            }
        };
        crate::mind::done(std::slice::from_ref(job));
        if i + 1 < n && matches!(job.id.as_str(), "app.open" | "web.open" | "file.open" | "folder.open") {
            // what comes next is meant for what this one opened
            crate::fg::wait_new_front(before, Duration::from_secs(3));
        }
        titles.push(title);
        said.push(r);
    }
    (titles.join(" · "), Ok(said.join("\n")))
}

fn carry(p: Do, text: &str) -> Option<Said> {
    match p {
        Do::Is(i) => act(i, text, 0),
        Do::Tool(name, args) => Some(call(name, args)),
        Do::Card(name, args, done) => {
            let (title, r) = call(name, args);
            Some((title, r.map(|_| done)))
        }
        Do::Fn(f) => Some(f()),
    }
}

/* ---- a question's answer ---- */

fn waiting(text: &str) -> bool {
    let mut o = crate::Lock::guard(&OPEN);
    if o.as_ref().is_some_and(|o| o.at.elapsed() > Duration::from_secs(90)) {
        *o = None;
    }
    o.is_some() && parse(text).is_none() && text.split_whitespace().count() <= 12
}

/// `text` as the answer to what was asked last. Something else that is asked for instead ends the question.
pub(super) fn answered(text: &str) -> Option<Said> {
    if !waiting(text) {
        *crate::Lock::guard(&OPEN) = None;
        return None;
    }
    let o = crate::Lock::guard(&OPEN).take()?;
    let low = norm(text);
    let low = low.trim_matches(['.', '!', ' ']);
    if ["vazgec", "vazgectim", "bosver", "bos ver", "iptal", "iptal et", "hicbiri", "hayir", "gerek yok", "never mind", "nevermind", "cancel", "forget it", "no", "none", "nothing"].contains(&low) {
        return Some(("MoonAgent".into(), Ok(t("Tamam, vazgeçtim.", "Okay, never mind."))));
    }
    if asked(text).is_some_and(|a| a.sure >= SURE && !a.jobs.is_empty()) {
        return None;
    }
    let mut jobs = o.jobs;
    jobs[o.which].parts.retain(|(n, _)| n != o.part);
    jobs[o.which].parts.push((o.part.into(), crate::mind::Part::Said(text.trim().trim_end_matches(['.', '!']).into())));
    let one = jobs.len() == 1;
    let p: Vec<Plan> = jobs.iter().map(|j| plan(j, &o.text, one)).collect();
    if p.iter().any(|p| matches!(p, Err(Not::Mine))) {
        return None;
    }
    Some(run(jobs, p, &o.text))
}

/* ---- what a job is here ---- */

/// The job with what it needs, ready to be done. `whole`: the sentence, and `one`: nothing else is asked for in it.
fn plan(job: &Job, whole: &str, one: bool) -> Plan {
    let (id, way) = job.id.split_once('/').unwrap_or((&job.id, ""));
    let part = |n: &str| job.parts.iter().find(|(k, _)| k == n).map(|(_, p)| p.text().trim()).filter(|s| !s.is_empty());
    let need = |n: &'static str, tr: &str, en: &str| part(n).ok_or_else(|| Not::Said(n, t(tr, en)));
    let is = |i: Intent| Ok(Do::Is(i));
    let on = |yes: &str| way == yes;
    let either = |a: &str, b: &str| way == a || way == b;
    let tr_text = turkish_words(whole);
    match id {
        /* apps and windows */
        "app.open" => {
            let n = need("app", "Hangi uygulama?", "Which app?")?;
            known_app(n).map(|names| Do::Is(Intent::OpenApp(names)))
        }
        "app.close" => is(Intent::CloseApp(running(need("app", "Hangi uygulama?", "Which app?")?)?)),
        "app.kill" => Ok(Do::Tool("close_app", json!({"name": title_case(running(need("app", "Hangi uygulama?", "Which app?")?)?.first().ok_or(Not::Mine)?), "force": true}))),
        "app.focus" => Ok(Do::Tool("focus_app", json!({"name": running(need("app", "Hangi uygulama?", "Which app?")?)?.first().ok_or(Not::Mine)?}))),
        "app.list" | "pc.heavy" => Ok(Do::Tool("list_running_apps", if id == "pc.heavy" { json!({"background": true}) } else { json!({}) })),
        "window.layout" if crate::wm::IDS.contains(&way) && way != "on-top" => Ok(Do::Tool("window_layout", json!({"layout": way}))),
        "window.on_top" if either("on", "off") => {
            let on = on("on");
            Ok(Do::Fn(Box::new(move || {
                aside();
                let r = crate::wm::keep_on_top(on).map(|_| if on { t("Pencere üstte kalacak.", "The window stays on top.") } else { t("Pencere artık üstte tutulmuyor.", "The window is no longer kept on top.") });
                (t("Pencere", "Window"), r)
            })))
        }
        "window.desktop" => is(Intent::Keys("win+d")),
        "desk.open" => is(Intent::Desk { what: "open", name: desk(need("desk", "Hangi masa?", "Which desk?")?)? }),
        "desk.save" => is(Intent::Desk { what: "save", name: desk(need("desk", "Masanın adı ne olsun?", "What should the desk be called?")?)? }),
        "desk.back" => is(Intent::Desk { what: "back", name: String::new() }),

        /* sound and what plays */
        "volume.step" if either("up", "down") => match part("by").and_then(percent_of) {
            Some(by) => {
                let up = on("up");
                Ok(Do::Fn(Box::new(move || {
                    if crate::perms::mode("media") == crate::perms::Mode::Off {
                        return (t("Ses", "Volume"), Err(off_note()));
                    }
                    sound_back();
                    (t("Ses", "Volume"), crate::tools::media(if up { "volume-up" } else { "volume-down" }, Some(by as f64)))
                })))
            }
            None => is(Intent::Media(if on("up") { "volume-up" } else { "volume-down" })),
        },
        "volume.set" => is(Intent::Volume(percent_of(need("percent", "Yüzde kaç?", "What percent?")?).or_else(|| if one { free::percent(whole) } else { None }).ok_or(Not::Mine)?)),
        "volume.mute" if either("on", "off") => is(Intent::Media(if on("on") { "mute" } else { "unmute" })),
        "volume.get" => is(Intent::Media("get-volume")),
        "output.set" => Ok(Do::Tool("media", json!({"action": "set-output", "device": stem(need("device", "Hangi cihaz?", "Which device?")?)}))),
        "output.list" => Ok(Do::Tool("media", json!({"action": "list-outputs"}))),
        "music.play" => {
            let place = part("in").map(norm).and_then(|p| [("spotify", "spotify"), ("youtube", "youtube"), ("tarayici", "browser"), ("browser", "browser")].iter().find(|(n, _)| p.contains(n)).map(|x| x.1));
            is(match part("song").and_then(free::bare) {
                None => music(String::new(), place),
                Some(s) => match play_intent(&format!("{s} çal")) {
                    Some(Intent::ToolWith("play_music", mut a)) => {
                        if let Some(p) = place {
                            a.retain(|(k, _)| *k != "app");
                            a.push(("app", p.into()));
                        }
                        Intent::ToolWith("play_music", a)
                    }
                    _ => music(s, place),
                },
            })
        }
        "music.pause" => is(Intent::Media("pause")),
        "music.resume" => is(Intent::Media("play")),
        "music.next" => is(Intent::Media("next")),
        "music.previous" => is(Intent::Media("previous")),
        "music.now" => is(Intent::NowPlaying),
        "tab.list" => is(Intent::PageNow),
        "video.play" => is(Intent::ToolWith("youtube_play", vec![("query", need("query", "Hangi video?", "Which video?")?.into())])),
        "load.video" | "load.audio" => match part("query") {
            None => is(Intent::OpenVideo { audio: id == "load.audio" }),
            Some(q) if pointed(q) => is(Intent::OpenVideo { audio: id == "load.audio" }),
            Some(q) => Ok(Do::Tool("download_media", json!({"url": q, "kind": if id == "load.audio" { "audio" } else { "video" }}))),
        },

        /* files and folders */
        "folder.open" => is_folder(need("folder", "Hangi klasör?", "Which folder?")?),
        "folder.list" => Ok(Do::Tool("list_dir", json!({"path": folder(need("folder", "Hangi klasör?", "Which folder?")?)?}))),
        "folder.new" => {
            let name = file_name(need("name", "Klasörün adı ne olsun?", "What should the folder be called?")?)?;
            let base = part("in").map_or_else(|| Ok(folder_names("desktop").0.to_string()), folder)?;
            Ok(Do::Tool("make_dir", json!({"path": format!("{}\\{name}", base.trim_end_matches('\\'))})))
        }
        "download.last" if either("open", "show") => is(Intent::LastDownload(on("open"))),
        "file.open" if part("with").is_none() => Ok(Do::Tool("open_path", json!({"path": file(need("file", "Hangi dosya?", "Which file?")?)?}))),
        "file.show" => Ok(Do::Tool("reveal_path", json!({"path": file(need("file", "Hangi dosya?", "Which file?")?)?}))),
        "file.find" => {
            let said = need("query", "Ne arayayım?", "What should I look for?")?;
            let query = strip_kind(&stem(said), FILE_WORDS);
            let within = part("folder").map(folder).transpose()?;
            Ok(Do::Fn(Box::new(move || look_for(&query, within))))
        }
        "file.move" | "file.copy" => {
            let (from, to) = (file(need("file", "Hangi dosya?", "Which file?")?)?, folder(need("to", "Hangi klasöre?", "To which folder?")?)?);
            Ok(Do::Tool(if id == "file.move" { "move_path" } else { "copy_path" }, json!({"from": from, "to": to})))
        }
        "file.rename" => {
            let from = file(need("file", "Hangi dosya?", "Which file?")?)?;
            let name = file_name(need("name", "Yeni adı ne olsun?", "What should it be called?")?)?;
            let p = std::path::Path::new(&from);
            // its kind stays unless another is said
            let name = match p.extension().and_then(|e| e.to_str()) {
                Some(e) if p.is_file() && !norm(&name).ends_with(&format!(".{}", norm(e))) => format!("{name}.{e}"),
                _ => name,
            };
            Ok(Do::Tool("move_path", json!({"from": from, "to": p.with_file_name(name).to_string_lossy()})))
        }
        "file.delete" => Ok(Do::Tool("delete_path", json!({"path": file(need("file", "Hangi dosya?", "Which file?")?)?}))),
        "convert.file" => {
            let from = file(need("file", "Hangi dosya?", "Which file?")?)?;
            Ok(Do::Tool("convert_file", json!({"path": from, "format": format_of(need("format", "Hangi biçime?", "To which format?")?).ok_or(Not::Mine)?})))
        }
        "bin.empty" => Ok(Do::Tool("empty_recycle_bin", json!({}))),
        "clip.read" => Ok(Do::Tool("clipboard_get", json!({}))),
        "clip.set" if part("text").is_some_and(|x| points(x, whole)) => Ok(Do::Fn(Box::new(|| {
            aside();
            match crate::fg::selection().filter(|s| !s.trim().is_empty()) {
                Some(s) => call("clipboard_set", json!({ "text": s })),
                None => (t("Pano", "Clipboard"), Err(t("Seçili bir yazı yok.", "No text is selected."))),
            }
        }))),
        "clip.set" => Ok(Do::Tool("clipboard_set", json!({"text": need("text", "Panoya ne koyayım?", "What should I put on the clipboard?")?}))),

        /* the screen and the hand */
        "shot.area" => is(Intent::Keys("win+shift+s")),
        "shot.film" => is(Intent::Keys("win+shift+r")),
        "shot.draw" => is(Intent::Keys("win+shift+d")),
        "shot.replay" => {
            let last = kept::how_far_back(part("for").unwrap_or(""));
            tell(t("Son dakikalar", "The last minutes"), move || {
                let (path, long) = crate::snap::keep_last(Duration::from_secs(last))?;
                crate::cards::file(&path);
                crate::undo::record(&t("Son dakikalar kaydedildi", "The last minutes were saved"), crate::undo::Op::Created { path: path.clone() });
                Ok(kept::length_said(long.as_secs(), tr_text))
            })
        }
        "shot.replay_on" if either("on", "off") => {
            let yes = on("on");
            tell(t("Tekrar kaydı", "Instant replay"), move || {
                if yes {
                    crate::snap::hold(true)?;
                }
                let mut s = crate::settings::stored();
                s.replay = yes;
                crate::settings::put(s);
                Ok(if yes {
                    t("Açtım. Ana ekranın son 5 dakikası hazır duruyor; “son 30 saniyeyi kaydet” deyince dosya olur.", "It is on. The last 5 minutes of your main screen are held ready; say “save the last 30 seconds” and they become a file.")
                } else {
                    t("Kapattım, tutulan görüntü de silindi.", "It is off, and what was held is gone.")
                })
            })
        }
        "screen.qr" if either("read", "open") => is(Intent::Code { open: on("open") }),
        "hand.click" => Ok(Do::Tool("click_text", json!({"text": need("text", "Neye tıklayayım?", "What should I click?")?}))),
        "hand.scroll" if ["up", "down", "left", "right"].contains(&way) => Ok(Do::Tool("scroll", json!({"direction": way}))),
        "hand.press" => Ok(Do::Tool("press_keys", json!({"keys": keys_of(need("key", "Hangi tuş?", "Which key?")?).ok_or(Not::Mine)?}))),

        /* notes, things to do, time */
        "note.add" => is(Intent::Note(need("text", "Ne yazayım?", "What should it say?")?.into())),
        "note.read" => Ok(Do::Tool("notes_read", json!({}))),
        "todo.add" => {
            let what = need("text", "Ne yazayım?", "What should it say?")?.to_string();
            let due = match (part("day"), part("at")) {
                (None, None) => None,
                (d, a) => Some(moment(d, a, whole, one).ok_or(Not::Mine)?),
            };
            Ok(Do::Fn(Box::new(move || (t("Yapılacaklar", "To-do"), match crate::notes::add_todo(&what, due) {
                Some(x) => {
                    crate::undo::record(&x.text, crate::undo::Op::Todo { id: x.id });
                    Ok(due.map_or_else(|| t("Yapılacaklara ekledim.", "Added to your to-do list."), |d| t(&format!("Yapılacaklara ekledim: {}.", local_text(d)), &format!("Added to your to-do list for {}.", local_text(d)))))
                }
                None => Err(t("Boş görev.", "Empty task.")),
            }))))
        }
        "todo.read" => Ok(Do::Tool("todos_list", json!({}))),
        "todo.done" => Ok(Do::Tool("todo_done", json!({"item": need("item", "Hangisi bitti?", "Which one is done?")?}))),
        "timer.start" => {
            let span = need("for", "Ne kadar süre?", "For how long?")?;
            let secs = span_of(span).or_else(|| if one { span_of(whole) } else { None }).ok_or(Not::Mine)?;
            is(Intent::Timer { secs, label: part("about").map(|a| label(a, &tokens(a), &[])).unwrap_or_default() })
        }
        "timer.list" => is(Intent::ListTimers),
        "timer.cancel" => {
            let kind = if ["alarm", "hatirlat", "remind", "uyandir"].iter().any(|w| norm(whole).contains(w)) { "alarm" } else { "zamanlayıcı" };
            is(Intent::Cancel { which: format!("{} {kind}", part("timer").unwrap_or_default()).trim().into() })
        }
        "alarm.set" => {
            let at = clock_of(need("at", "Saat kaçta?", "At what time?")?, part("day"), whole, one).ok_or(Not::Mine)?;
            is(Intent::Alarm { day: at.day, weekday: at.weekday, h: at.h, m: at.m, twelve: at.twelve, label: part("about").map(|a| label(a, &tokens(a), &[])).unwrap_or_default() })
        }
        "watch.run" => match way {
            "start" => is(Intent::Stopwatch("start")),
            "read" => is(Intent::Stopwatch("read")),
            "stop" => is(Intent::Stopwatch("stop")),
            _ => Err(Not::Mine),
        },
        "wait.tell" | "wait.do" => {
            let e = need("event", "Ne olunca?", "When what happens?")?;
            let mut ways = if one { vec![whole.to_string()] } else { vec![] };
            if id == "wait.tell" {
                ways.extend([format!("{e} haber ver"), format!("tell me {e}"), format!("tell me when {e}")]);
            } else {
                let a = need("act", "Ne yapayım?", "What should I do then?")?;
                ways.extend([format!("{e} {a}"), format!("{e}, {a}"), format!("{a} {e}"), format!("when {e}, {a}")]);
            }
            ways.iter().find_map(|w| crate::waits::meant(w)).map(|a| Do::Is(Intent::Wait(a))).ok_or(Not::Mine)
        }
        "wait.list" => is(Intent::Waits),

        /* what is asked */
        "info.time" => is(Intent::Clock(false)),
        "info.date" => match part("day").or_else(|| if one { day_in(whole) } else { None }) {
            None => is(Intent::Clock(true)),
            Some(d) => is(match date_of(d).ok_or(Not::Mine)? {
                0 => Intent::Clock(true),
                n => Intent::DateOn(n),
            }),
        },
        "info.time_in" => {
            let p = need("place", "Hangi şehir?", "Which city?")?.to_string();
            let names = crate::tools::places(&p);
            if place_of(&p).is_empty() {
                return is(Intent::Clock(false));
            }
            if let Some((n, zone)) = names.iter().find_map(|n| crate::convert::zone(&norm(n)).map(|z| (n, z))) {
                return is(Intent::TimeIn { city: city_case(n), zone });
            }
            Ok(Do::Fn(Box::new(move || {
                let r = crate::tools::clock_at(&p).map(|(city, off)| time_there(&city, off, crate::tools::tr()));
                (t("Saat", "Time"), r)
            })))
        }
        "info.weather" => {
            let place = part("place").map(place_of).unwrap_or_default();
            let (from, to) = match part("day").or_else(|| if one { day_in(whole) } else { None }) {
                None => (0, 0),
                Some(d) => days::span(d, today()).ok_or(Not::Mine)?,
            };
            Ok(Do::Fn(Box::new(move || {
                let title = t("Hava durumu", "Weather");
                if crate::perms::refused("weather").is_some() {
                    return (title, Err(off_note()));
                }
                (title, crate::tools::weather_days(&place, from, to))
            })))
        }
        "info.sum" => sum(part("sum"), whole, one),
        "info.convert" => convert(need("amount", "Ne kadar?", "How much?")?, part("to"), whole, tr_text),
        "info.coin" => is(Intent::Coin),
        "info.dice" => is(Intent::Dice(match part("count") {
            None => 1,
            // ("biraz" and the like: one)
            Some(c) => match crate::convert::count(c, tr_text).filter(|n| n.fract() == 0.0) {
                None => 1,
                Some(n) if (1.0..=10.0).contains(&n) => n as u8,
                Some(_) => return Ok(Do::Fn(Box::new(|| (t("Zar", "Dice"), Err(t("Bir seferde en çok 10 zar atabilirim.", "I can roll 10 dice at most at once.")))))),
            },
        })),
        "info.pick" => {
            let n = |p: &str| part(p).map(|s| crate::convert::count(s, tr_text).filter(|n| n.fract() == 0.0 && n.abs() < 1e12).map(|n| n as i64).ok_or(Not::Mine)).transpose();
            let (a, b) = match (n("from")?, n("to")?) {
                (Some(a), Some(b)) => (a, b),
                // one number alone is the most it may be
                (Some(n), None) | (None, Some(n)) => (1, n),
                _ => (1, 100),
            };
            is(Intent::Pick(a.min(b), a.max(b)))
        }
        "info.look_up" => Ok(Do::Tool("look_up", json!({"topic": stem(need("topic", "Neyi merak ediyorsun?", "What about?")?)}))),

        /* the web */
        "web.open" => is(Intent::OpenUrl(address(need("site", "Hangi site?", "Which site?")?).ok_or(Not::Mine)?)),
        "web.private" => Ok(Do::Tool("open_url", json!({"url": address(need("site", "Hangi site?", "Which site?")?).ok_or(Not::Mine)?, "private": true}))),
        "web.search_on" => {
            let (site, q) = (need("site", "Hangi sitede?", "On which site?")?, need("query", "Ne arayayım?", "What should I look for?")?);
            let low = norm(site);
            let engine = [("google", "google"), ("youtube", "youtube"), ("vikipedi", "wikipedia"), ("wikipedi", "wikipedia"), ("harita", "maps"), ("map", "maps"), ("bing", "bing"), ("duckduckgo", "duckduckgo")].iter().find(|(n, _)| low.contains(n)).map(|x| x.1);
            is(match (engine, address(site)) {
                (Some(e), _) => search(e, q.into()),
                // a site whose own search is not known: Google, on that site only
                (None, Some(url)) => search("google", format!("site:{} {q}", url.trim_start_matches("https://").trim_start_matches("www.").split('/').next().unwrap_or_default())),
                _ => return Err(Not::Mine),
            })
        }
        "web.route" => is(Intent::Directions(crate::tools::places(need("place", "Nereye?", "Where to?")?).into_iter().next().ok_or(Not::Mine)?)),
        "web.nearby" => is(Intent::Nearby(need("query", "Ne arayayım?", "What should I look for?")?.into())),
        "web.products" => Ok(Do::Card("find_products", json!({"query": need("query", "Ne arayayım?", "What should I look for?")?}), t("Bulduklarım bunlar.", "Here is what I found."))),
        "web.images" => Ok(Do::Card("find_images", json!({"query": need("query", "Neyin resmini arayayım?", "Pictures of what?")?}), t("Bulduğum resimler bunlar.", "Here are the pictures I found."))),
        // read and told by a model that is chosen; without one the results are opened
        "web.search" if crate::cmd::agent::chosen() == crate::moon::ID && !crate::moon::has_model() => {
            is(search("google", need("query", "Ne arayayım?", "What should I look for?")?.into()))
        }

        /* people */
        "msg.reply" => is(Intent::Reply(need("text", "Ne yazayım?", "What should it say?")?.into())),
        "msg.read" => {
            let app = part("app").map(|a| crate::messages::chat_app(a).map(String::from).unwrap_or_else(|| stem(a))).unwrap_or_default();
            let Some(who) = part("from") else { return Ok(Do::Tool("messages_recent", json!({ "app": app }))) };
            let who = norm(&stem(who));
            let from: Vec<_> = crate::messages::recent((!app.is_empty()).then_some(app.as_str())).into_iter().filter(|m| norm(&m.from).contains(&who)).take(5).collect();
            if from.is_empty() {
                return Ok(Do::Tool("messages_recent", json!({ "app": app })));
            }
            if crate::perms::refused("messages_recent").is_some() {
                return Ok(Do::Fn(Box::new(|| (t("Mesajlar", "Messages"), Err(off_note())))));
            }
            Ok(Do::Fn(Box::new(move || (t("Mesajlar", "Messages"), Ok(from.iter().rev().map(|m| format!("{} ({}): {}", m.from, m.app, m.text)).collect::<Vec<_>>().join("\n"))))))
        }
        "msg.send" => {
            let (to, what) = (need("to", "Kime?", "To whom?")?, need("text", "Ne yazayım?", "What should it say?")?);
            let app = part("app").map(norm);
            // MoonCall's own friends first, unless another app is said
            if app.as_deref().is_none_or(|a| a.contains("mooncall") || a.contains("moon call")) {
                if let Some((id, name)) = crate::pals::who(to) {
                    return is(Intent::Friend(crate::pals::Ask { what: "write", id, name, text: what.into() }));
                }
            }
            let who = stem(to);
            let app = match app.as_deref() {
                Some(a) => crate::messages::chat_app(a).ok_or(Not::Mine)?.to_string(),
                // where they wrote last
                None => match crate::messages::recent(None).into_iter().find(|m| norm(&m.from) == norm(&who)) {
                    Some(m) => m.app,
                    None => return Err(Not::Said("app", t("WhatsApp'tan mı, Discord'dan mı?", "On WhatsApp or Discord?"))),
                },
            };
            if !matches!(app.as_str(), "WhatsApp" | "Discord") {
                return Err(Not::Mine);
            }
            Ok(Do::Tool("send_message", json!({"app": app, "chat": who, "text": what})))
        }
        // everything at once: silenced it is by Windows itself
        "notice.hush" if part("who").or(part("app")).is_none() => is(Intent::WinSettings("dnd")),
        "notice.hear" if part("who").or(part("app")).is_none() => Ok(Do::Fn(Box::new(|| (t("Bildirimler", "Notifications"), crate::moon::app().map(|a| crate::notices::all_heard(a, crate::tools::tr())).ok_or_else(|| "no app".into()))))),
        "notice.hush" | "notice.hear" => {
            let n = part("who").or(part("app")).ok_or(Not::Mine)?;
            let who = app_names(&norm(&owner_off(n))).ok_or(Not::Mine)?;
            let minutes = match part("for") {
                _ if id == "notice.hear" => None,
                None => Some(0),
                Some(f) if ["bugun", "today", "gun boyu", "all day"].iter().any(|d| norm(f).contains(d)) => Some(24 * 60),
                Some(f) => Some((span_of(f).ok_or(Not::Mine)? / 60).max(1)),
            };
            is(Intent::Hush { who, minutes })
        }
        "call.start" | "call.nudge" | "call.about" => friend(match (id, way) {
            ("call.start", _) => "call",
            ("call.nudge", "wave") => "wave",
            ("call.nudge", "poke") => "poke",
            ("call.about", _) => "about",
            _ => return Err(Not::Mine),
        }, need("who", "Kimi?", "Who?")?, ""),
        "call.write" => friend("write", need("to", "Kime?", "To whom?")?, need("text", "Ne yazayım?", "What should it say?")?),
        "call.open" => match part("who") {
            Some(w) => friend("open", w, ""),
            None => Ok(Do::Fn(Box::new(|| ("MoonCall".into(), crate::moon::app().ok_or_else(|| "no app".to_string()).and_then(|a| crate::call::open(a, None)).map(|_| t("MoonCall açıldı.", "MoonCall is open.")))))),
        },
        "call.hear" if on("off") => is(Intent::Friend(crate::pals::Ask { what: "hush", id: String::new(), name: String::new(), text: String::new() })),
        "call.hear" => friend("hear", need("who", "Kiminle?", "With whom?")?, ""),
        "phone.ring" => is(Intent::Device("ring", false)),
        "phone.battery" => is(Intent::Device("battery", false)),
        "device.page" if either("phone", "pc") => is(Intent::Device("page", on("pc"))),
        "device.clip" if either("phone", "pc") => is(Intent::Device("clip", on("pc"))),

        /* the PC */
        "game.start" => {
            let n = need("game", "Hangi oyun?", "Which game?")?;
            let games = crate::games::installed();
            let g = free::names_in(n, n).iter().find_map(|x| crate::games::named(&games, x).map(|g| g.name.clone())).ok_or(Not::Mine)?;
            Ok(Do::Tool("start_game", json!({ "name": g })))
        }
        "game.list" => Ok(Do::Tool("list_games", json!({}))),
        "pc.info" => Ok(Do::Tool("system_info", json!({}))),
        "pc.stat" => match ["disk", "ram", "cpu", "ip", "uptime"].iter().find(|k| **k == way) {
            Some(k) => is(Intent::PcStat(k)),
            None => Err(Not::Mine),
        },
        "pc.slow" => is(Intent::PcStat("slow")),
        "pc.battery" => is(Intent::Battery),
        "pc.day" => is(Intent::Day),
        "power.lock" | "power.sleep" | "power.restart" | "power.off" | "power.sign_out" => {
            // "when the film ends", "do not": what waits is another job, and what is not to happen none
            if id != "power.lock" && one && free::later_or_not(&norm(whole).replace("bu kadar", "").replace("yeterince", "")) {
                return Err(Not::Mine);
            }
            Ok(Do::Tool("system_power", json!({"action": match id { "power.lock" => "lock", "power.sleep" => "sleep", "power.restart" => "restart", "power.off" => "shutdown", _ => "sign-out" }})))
        }
        "power.screen_off" => is(Intent::Keys("screen-off")),
        "power.awake" if on("off") => is(Intent::Awake(None)),
        "power.awake" => is(Intent::Awake(Some(match part("for") {
            None => 0,
            Some(f) => (span_of(f).ok_or(Not::Mine)? / 60).max(1),
        }))),
        "win.page" => {
            let Some(page) = part("page") else {
                let bright = ["parlak", "bright"].iter().any(|w| norm(whole).contains(w));
                return is(Intent::WinSettings(if bright { "brightness" } else { "settings" }));
            };
            let said = norm(page);
            win_uri(&said).map(|(uri, a, b)| Do::Fn(Box::new(move || (t("Windows Ayarları", "Windows Settings"), crate::shell::open(uri, "open").map(|_| t(&format!("{a} ayarlarını açtım."), &format!("I opened the {b} settings.")))))))
                .or_else(|| win_page_asked(&format!("{} ayarlari", said.split('\'').next().unwrap_or(&said).trim_end_matches(" ayarlari").trim_end_matches(" ayarlarini"))).map(|k| Do::Is(Intent::WinSettings(k))))
                .ok_or(Not::Mine)
        }
        "look.dark" if either("dark", "light") => Ok(Do::Tool("dark_mode", json!({ "mode": way }))),

        /* writing */
        "write.type" => Ok(Do::Tool("type_text", json!({"text": need("text", "Ne yazayım?", "What should I type?")?}))),
        "write.style" => is(Intent::Style(crate::style::Ask {
            how: if way == "short" { crate::style::How::Short } else { crate::style::named(way).ok_or(Not::Mine)? },
            to: crate::style::To::Here,
            what: part("text").filter(|x| !points(x, whole) && !only_asks(x)).unwrap_or_default().into(),
        })),
        "write.translate" => translate(part("text"), part("to"), whole),

        /* MoonAgent itself */
        "moon.settings" => Ok(Do::Tool("open_settings", if way.is_empty() { json!({}) } else { json!({ "page": way }) })),
        "moon.talk" => Ok(Do::Fn(Box::new(|| {
            crate::cmd::speech::talk_listen();
            (t("Dinliyor", "Listening"), Ok(t("Dinliyorum.", "I'm listening.")))
        }))),
        "moon.chats" => Ok(Do::Tool("open_conversations", json!({}))),
        "moon.connect" => Ok(Do::Card("open_connections", json!({}), t("Ayarlar ▸ Bağlantılar açıldı; oradan bir hizmet bağlayabilirsin.", "Settings ▸ Connections is open; you can link a service there."))),
        "moon.forget" => Ok(Do::Tool("forget", json!({"about": stem(need("about", "Neyi unutayım?", "What should I forget?")?)}))),
        "moon.name" => {
            let n = title_case(&stem(need("name", "Sana ne diyeyim?", "What should I call you?")?));
            Ok(Do::Card("set_persona", json!({ "user_name": n }), t(&format!("Tamam, {n}."), &format!("Okay, {n}."))))
        }
        "moon.tone" if ["friendly", "professional", "playful", "calm", "direct"].contains(&way) => persona("tone", json!(way)),
        "moon.length" if ["short", "balanced", "detailed"].contains(&way) => persona("length", json!(way)),
        "moon.formal" if either("on", "off") => persona("formal", json!(on("on"))),
        "moon.language" => {
            let (code, name) = language(need("language", "Hangi dil?", "Which language?")?).ok_or(Not::Mine)?;
            let code = Some(code).filter(|c| ["tr", "en", "de", "fr", "es", "it", "pt", "ru", "ar", "ja", "zh", "hi"].contains(c));
            match code {
                Some(c) => persona("reply_language", json!(c)),
                None => persona("instruction", json!(format!("Always answer in {name}."))),
            }
        }
        // (the fact is said back to nobody: the tool's own words are for a model)
        "moon.remember" => Ok(Do::Card("remember", json!({"fact": capital(need("fact", "Neyi aklımda tutayım?", "What should I remember?")?)}), t("Aklımda tutacağım.", "I'll remember that."))),
        "moon.agent" => {
            let (who, task) = (norm(&stem(need("agent", "Hangi ajan?", "Which agent?")?)), need("task", "Ne yapsın?", "What should it do?")?);
            let all = crate::acp::installed();
            let a = all.iter().find(|a| norm(&a.name) == who || norm(&a.id) == who).or_else(|| all.iter().find(|a| norm(&a.name).split(' ').any(|w| w == who))).ok_or(Not::Mine)?;
            Ok(Do::Tool("ask_agent", json!({"agent": a.id, "task": task})))
        }

        /* what is kept on purpose */
        "day.brief" => tell(t("Günün özeti", "Your day"), move || kept::brief(tr_text)),
        "moon.recall" => {
            let q = part("about").unwrap_or("").to_string();
            tell(t("Hatırlananlar", "What I kept"), move || {
                let (r, pics) = kept::recall(&q, tr_text);
                crate::cards::kept(&pics);
                r
            })
        }
        "moon.keep_screen" => {
            let on = part("about").map(stem).unwrap_or_default();
            tell(t("Ekran saklanıyor", "Keeping the screen"), move || {
                aside();
                let (r, pics) = kept::keep_screen(&on);
                crate::cards::kept(&pics);
                r
            })
        }
        "habit.log" => {
            let (h, n) = (need("habit", "Hangi alışkanlık?", "Which habit?")?.to_string(), part("amount").unwrap_or("").to_string());
            tell(t("Alışkanlık", "Habit"), move || kept::habit_log(&h, &n, tr_text))
        }
        "habit.show" => {
            let h = part("habit").unwrap_or("").to_string();
            tell(t("Alışkanlıklar", "Habits"), move || kept::habit_show(&h, tr_text))
        }
        "spend.add" => {
            let n = need("amount", "Ne kadar?", "How much?")?.to_string();
            kept::money(&n, tr_text).ok_or_else(|| Not::Said("amount", t("Ne kadar?", "How much?")))?;
            let on = part("for").unwrap_or("").to_string();
            tell(t("Harcama", "Spending"), move || kept::spend_add(&n, &on, tr_text).unwrap_or_else(|| Err(t("Tutarı anlayamadım.", "I didn't get the amount."))))
        }
        "spend.total" => {
            let (d, on) = (part("day").unwrap_or("").to_string(), part("for").unwrap_or("").to_string());
            kept::days_asked(&d, today(), tr_text).ok_or(Not::Mine)?;
            tell(t("Harcamalar", "Spending"), move || kept::spend_total(&d, &on, tr_text).unwrap_or_else(|| Err(t("Hangi günler olduğunu anlayamadım.", "I didn't get which days."))))
        }
        "birthday.add" => {
            let (who, day) = (stem(need("who", "Kimin doğum günü?", "Whose birthday?")?), need("day", "Hangi gün?", "Which day?")?.to_string());
            kept::born_on(&day, today()).ok_or_else(|| Not::Said("day", t("Hangi gün?", "Which day?")))?;
            tell(t("Doğum günü", "Birthday"), move || kept::birthday_add(&who, &day, tr_text).unwrap_or_else(|| Err(t("Günü anlayamadım.", "I didn't get the day."))))
        }
        "birthday.next" => {
            let who = part("who").map(stem).unwrap_or_default();
            tell(t("Doğum günleri", "Birthdays"), move || kept::birthday_next(&who, tr_text))
        }

        /* files' insides, projects, the command line */
        "file.read" => {
            let p = file(need("file", "Hangi dosya?", "Which file?")?)?;
            Ok(Do::Fn(Box::new(move || {
                let (title, r) = call("read_text", json!({ "path": p }));
                // read out as far as somebody listens; the rest is in the file
                (title, r.map(|s| if s.chars().count() > 1500 { format!("{}…", s.chars().take(1500).collect::<String>().trim_end()) } else { s }))
            })))
        }
        "file.write" => Ok(Do::Tool("write_text", json!({"path": file(need("file", "Hangi dosyaya?", "Which file?")?)?, "content": format!("\n{}", need("text", "Ne yazayım?", "What should it say?")?), "append": true}))),
        "term.run" => Ok(Do::Tool("run_powershell", json!({"script": need("command", "Hangi komut?", "Which command?")?}))),
        "code.run" if ["build", "test", "check", "lint"].contains(&way) => Ok(Do::Tool("project_run", json!({"folder": folder(need("folder", "Hangi proje?", "Which project?")?)?, "action": way}))),
        "code.find" => Ok(Do::Tool("code_search", json!({"query": need("query", "Ne arayayım?", "What should I look for?")?, "folder": folder(need("folder", "Hangi proje?", "Which project?")?)?}))),
        "git.look" if ["status", "diff", "log"].contains(&way) => Ok(Do::Tool("git_inspect", json!({"folder": folder(need("folder", "Hangi proje?", "Which project?")?)?, "what": way}))),
        "git.commit" => Ok(Do::Tool("git_commit", json!({"message": need("message", "Kayıt mesajı ne olsun?", "What should the message be?")?, "folder": folder(need("folder", "Hangi proje?", "Which project?")?)?}))),
        // looked at or summed up by a model that can read; and what is said about nothing here
        "screen.look" | "calendar.read" | "calendar.add" | "web.read" | "talk.wrong" | "talk.answer" | "moon.own" => Err(Not::Mine),
        "talk.undo" => Ok(Do::Fn(Box::new(|| (t("Geri al", "Undo"), crate::undo::undo_last(true))))),
        _ => Err(Not::Mine),
    }
}

/* ---- parts ---- */

fn today() -> i64 {
    local_now().div_euclid(86_400_000)
}

/// Out of the way, so that what is done is done to the window the user was in.
fn aside() {
    if crate::fg::ours_in_front() {
        crate::fg::restore();
        std::thread::sleep(Duration::from_millis(180));
    }
}

/// How much of a hundred: "yüzde 60'a", "sıfıra", "çeyreğe", "en sona".
fn percent_of(said: &str) -> Option<u32> {
    let low = norm(said);
    let w = |l: &[&str]| low.split(|c: char| !c.is_alphanumeric()).any(|x| l.iter().any(|p| x.starts_with(p)));
    if w(&["sifir", "zero"]) {
        Some(0)
    } else if w(&["ceyreg", "ceyrek", "quarter"]) {
        Some(25)
    } else if low.contains("en son") || low.contains("sonuna") || w(&["max", "full", "all"]) {
        Some(100)
    } else {
        free::percent(said)
    }
}

fn persona(k: &str, v: Value) -> Plan {
    Ok(Do::Card("set_persona", json!({ k: v }), t("Tamam, bundan sonra öyle.", "Okay, from now on.")))
}

/// Was this said in Turkish? By its letters or its everyday words; else as the app is set.
fn turkish_words(s: &str) -> bool {
    match crate::tts::lang_of(s, "").as_str() {
        "tr" => true,
        "en" => false,
        _ => crate::tools::tr(),
    }
}

/// What was said without the ending after its mark: "Spotify'ı", "Ece'nin", "Mark's".
pub(super) fn stem(s: &str) -> String {
    let s = s.trim().trim_matches(['"', '“', '”', '.', ',', '?', '!']).replace(['’', '‘'], "'");
    match s.rsplit_once('\'') {
        Some((a, e)) if !a.is_empty() && e.chars().count() <= 5 && !e.contains(' ') => a.trim_start_matches('\'').to_string(),
        _ => s,
    }
}
/// "Ada'nın bildirimlerini", "WhatsApp notifications": whose they are.
fn owner_off(s: &str) -> String {
    let w: Vec<&str> = s.split_whitespace().filter(|w| !["bildirimlerini", "bildirimleri", "mesajlarini", "mesajlari", "notifications", "messages", "the"].contains(&norm(w).as_str())).collect();
    stem(&w.join(" "))
}

/// Words that only point at something: "bunu", "şu seçili yazıyı", "this text".
const POINTS: &[&str] = &[
    "bu", "bunu", "bunlari", "bunun", "su", "sunu", "sunlari", "o", "onu", "secili", "sectigim", "sectiklerimi", "secilen", "secilmis", "isaretledigim", "yazi", "yaziyi", "yazinin", "yazdigimi", "yazilani", "metin", "metni", "metnin", "cumle", "cumleyi", "cumlenin",
    "kelime", "kelimeyi", "kelimeleri", "kelimelerin", "sozu", "sozleri", "paragraf", "paragrafi", "parca", "parcayi", "birkac", "kopyaladigim", "kopyaladigimi", "panodaki", "panodakini", "ekrandaki", "olan", "duran", "kismi", "kismini", "mesaji", "maili", "notu", "videoyu", "video", "sayfadaki", "acik",
    "this", "that", "these", "those", "it", "the", "a", "an", "selected", "selection", "highlighted", "copied", "text", "texts", "words", "word", "sentence", "sentences", "paragraph", "piece", "bit", "short", "part", "message", "email", "note", "one", "slang", "thing", "here", "i", "ve", "my", "of", "what", "what's",
    "clipboard", "panoya", "kopyala", "copy", "atar", "at", "on", "means", "mean", "translate", "translated", "need", "cevir", "cevirir", "page", "clip",
];
fn pointed(s: &str) -> bool {
    let low = norm(s).replace('’', "'");
    low.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).all(|w| POINTS.contains(&w) || w.split('\'').next().is_some_and(|x| POINTS.contains(&x)))
}
/// The same, unless the words stand in quotes in the sentence: then they are the words themselves.
fn points(s: &str, whole: &str) -> bool {
    let quoted = [('"', '"'), ('\'', '\''), ('“', '”'), ('‘', '’'), ('«', '»')].iter().any(|(a, b)| whole.contains(&format!("{a}{}{b}", s.trim_matches(['"', '\'', '“', '”', '‘', '’']))));
    !quoted && pointed(s)
}

/// Words that are how a text is to be written, and not the text: "resmileştir", "samimi yap", "make it formal".
fn only_asks(s: &str) -> bool {
    const HOW: &[&str] = &["duzelt", "kisalt", "resmi", "samimi", "e", "posta", "eposta", "mail", "email", "cevir", "yap", "yaz", "hale", "dille", "dilde", "daha", "bir", "yanlis", "imla", "fix", "correct", "spell", "typo", "short", "formal", "casual", "friend", "make", "rewrite", "turn", "into", "more", "sound", "polite", "kibar", "getir"];
    norm(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).all(|w| POINTS.contains(&w) || HOW.iter().any(|h| if h.len() < 4 { w == *h } else { w.starts_with(h) }))
}

/// An app that is there, by the ways its name may be meant.
fn known_app(said: &str) -> Result<Vec<String>, Not> {
    use tauri::Manager;
    if pointed(said) {
        return Err(Not::Mine);
    }
    let names = free::names_in(said, said);
    let app = crate::moon::app().ok_or(Not::Mine)?;
    let apps = app.try_state::<std::sync::Arc<crate::apps::Apps>>();
    let hit = names.iter().find(|n| apps.as_ref().is_some_and(|a| a.named(n).is_some()));
    // a game goes by its name as well, and a site nobody has an app of opens in the browser
    let hit = hit.or_else(|| {
        let games = crate::games::installed();
        names.iter().find(|n| crate::games::named(&games, n).is_some())
    });
    hit.or_else(|| names.iter().find(|n| site(n).is_some())).map(|n| vec![n.clone()]).ok_or(Not::Mine)
}
/// An app that is open, or at least one that could be.
fn running(said: &str) -> Result<Vec<String>, Not> {
    if pointed(said) {
        return Err(Not::Mine);
    }
    if let Some(n) = free::names_in(said, said).into_iter().find(|n| crate::procs::running(n)) {
        return Ok(vec![n]);
    }
    known_app(said)
}

fn friend(what: &'static str, who: &str, text: &str) -> Plan {
    let Some((id, name)) = crate::pals::who(who) else {
        let who = stem(who);
        // ("annemi" may be somebody by another name)
        return Ok(Do::Fn(Box::new(move || ("MoonCall".into(), Err(t(&format!("MoonCall arkadaşların arasında “{who}” adını bulamadım."), &format!("I found no “{who}” among your friends in MoonCall.")))))));
    };
    Ok(Do::Is(Intent::Friend(crate::pals::Ask { what, id, name, text: text.into() })))
}

/// "iş masasını", "my work desk": the name alone, as a desk is called.
fn desk(said: &str) -> Result<String, Not> {
    let w: Vec<&str> = said.split_whitespace().filter(|w| !norm(w).starts_with("masa") && !["desk", "my", "the", "benim", "adli", "called", "as"].contains(&norm(w).as_str())).collect();
    let n = capital(&stem(&w.join(" ")));
    if n.is_empty() || n.split(' ').count() > 3 { Err(Not::Mine) } else { Ok(n) }
}

/// Where something is said to be; nothing when it is where the user is.
fn place_of(said: &str) -> String {
    let low = norm(said).replace('’', "'");
    let here = ["burasi", "burada", "burda", "buranin", "buradaki", "disari", "disarisi", "disarida", "disardaki", "here", "outside", "out there", "around here", "my city", "my place", "sehrim", "sehrimde", "bizim burada", "bizim orada", "memleket", "evde", "home", "at home", "otogarda", "otogar", "garda", "tren garinda", "havaalaninda", "havalimaninda", "hastanede", "en yakin hastanede", "okulda", "iste", "ofiste", "downtown", "my office", "the office", "at work", "at the airport", "the airport", "the station", "train station", "bus station", "the hospital", "in my area", "nearby", "yakinda", "cevrede"];
    if here.contains(&low.as_str()) { String::new() } else { said.to_string() }
}

fn date_of(said: &str) -> Option<i64> {
    let low = norm(said);
    // (only here is a day that is over one to be told)
    if low.starts_with("dun") || low.contains("yesterday") {
        return Some(-1);
    }
    if low.contains("evvelsi") || low.starts_with("onceki gun") || low.contains("day before yesterday") {
        return Some(-2);
    }
    // "two days ago", "üç gün önce"
    if let Some(s) = low.strip_suffix(" ago").or_else(|| low.strip_suffix(" once")).or_else(|| low.strip_suffix(" onceki")) {
        return span_of(s).map(|n| n as i64).filter(|n| n % 86_400 == 0).map(|n| -n / 86_400);
    }
    days::span(said, today()).map(|s| s.0).filter(|d| *d >= 0)
}

/// The day a sentence is about when the model did not mark one: "tell me the date, like, the day after tomorrow".
fn day_in(whole: &str) -> Option<&'static str> {
    let low = norm(whole);
    let w = |l: &[&str]| low.split(|c: char| !c.is_alphanumeric()).any(|x| l.contains(&x));
    if low.contains("day after tomorrow") || low.contains("obur gun") || w(&["oburgun"]) {
        Some("day after tomorrow")
    } else if low.contains("day before yesterday") || w(&["evvelsi"]) {
        Some("day before yesterday")
    } else if w(&["tomorrow", "yarin", "yarinki", "yarinin"]) {
        Some("tomorrow")
    } else if w(&["yesterday", "dun", "dunku", "dunun"]) {
        Some("yesterday")
    } else {
        None
    }
}

/// So many seconds: "yirmi dakika", "bir buçuk saat", "half an hour", "a week".
fn span_of(said: &str) -> Option<u64> {
    let low = norm(said);
    // "an hour and a half"
    if let Some(s) = low.trim().strip_suffix(" and a half") {
        let unit = [("minute", 60), ("hour", 3600), ("day", 86_400), ("week", 604_800)].iter().find(|(u, _)| s.split(' ').next_back().is_some_and(|w| w.trim_end_matches('s') == *u))?.1;
        return span_of(s).map(|n| n + unit / 2);
    }
    let orig = tokens(&free::spelled(&low.replace("ligine", "").replace("lugune", "")));
    if let Some((s, _)) = duration(&orig) {
        return Some(s);
    }
    let days = ["hafta", "week"].iter().any(|w| low.contains(w)).then_some(7);
    let n = crate::convert::amounts(said, turkish_words(said)).into_iter().find_map(|a| match crate::convert::find("saniye")? {
        s if crate::convert::convertible(a.thing, s) => crate::convert::value(a.v, a.thing, s).ok().map(|v| v.0),
        _ => None,
    });
    n.map(|n| n.round() as u64).or_else(|| days.map(|d| d * 86_400)).filter(|n| *n > 0)
}

/// "half past six", "quarter to nine", "six thirty": as figures, which is how the hours are read.
fn english_clock(s: &str) -> String {
    let low = norm(s).replace(['-', ','], " ").replace("p.m.", "pm").replace("a.m.", "am");
    // "8pm"
    let mut apart = String::new();
    let mut was = ' ';
    for c in low.chars() {
        if was.is_ascii_digit() && (c == 'a' || c == 'p') {
            apart.push(' ');
        }
        apart.push(c);
        was = c;
    }
    let w: Vec<&str> = apart.split_whitespace().collect();
    // ("twenty five" is one number)
    let n = |i: usize| -> Option<(u32, usize)> {
        let one = |i: usize| w.get(i).and_then(|x| num_word(x).filter(|v| v.fract() == 0.0 && !matches!(*x, "a" | "an")).or_else(|| x.parse().ok())).map(|v| v as u32);
        let a = one(i)?;
        Some(match one(i + 1).filter(|b| a >= 20 && a % 10 == 0 && *b < 10 && *b > 0) {
            Some(b) => (a + b, i + 2),
            None => (a, i + 1),
        })
    };
    let hour = |i: usize| match w.get(i) {
        Some(&"noon") => Some((12, i + 1)),
        Some(&"midnight") => Some((0, i + 1)),
        _ => n(i).filter(|(h, _)| *h <= 24),
    };
    for i in 0..w.len() {
        let part = match w[i] {
            "half" => Some((30, i + 1)),
            "quarter" => Some((15, i + 1)),
            _ => n(i).filter(|(m, _)| (1..60).contains(m)).map(|(m, j)| (m, j + usize::from(w.get(j) == Some(&"minutes")))),
        };
        let from = if i > 0 && w[i - 1] == "a" { i - 1 } else { i };
        let made = part.and_then(|(m, j)| {
            let (h, end) = hour(j + 1)?;
            match *w.get(j)? {
                "past" | "after" => Some((h, m, end)),
                "to" | "till" | "before" if w[i] != "half" => Some(((h + 23) % 24, 60 - m, end)),
                _ => None,
            }
        });
        let made = made.or_else(|| {
            let (h, j) = n(i).filter(|(h, _)| *h <= 24)?;
            // "six thirty", "seven oh five"; and not "ten minutes"
            let oh = matches!(w.get(j), Some(&"oh" | &"o"));
            let (m, end) = n(j + usize::from(oh)).filter(|(m, _)| *m < 60 && (*m >= 10 || oh))?;
            (w[i].chars().all(char::is_alphabetic) && !w.get(end).is_some_and(|x| x.starts_with("min") || x.starts_with("sec") || x.starts_with("hour"))).then_some((h, m, end))
        });
        if let Some((h, m, end)) = made {
            // before noon stays as it is: what follows says which half of the day it is
            return [&w[..from], &[format!("{h}:{m:02}").as_str()], &w[end..]].concat().join(" ");
        }
    }
    apart
}

/// The time on the clock that was said, and the day.
pub(super) fn clock_of(at: &str, day: Option<&str>, whole: &str, one: bool) -> Option<At> {
    // "akşam" may stand elsewhere in the sentence than the hour does
    let low = norm(&format!("{} {at}", day.unwrap_or_default()));
    let mut hint = String::new();
    if one {
        let all = norm(whole);
        for w in ["sabah", "aksam", "gece", "ogleden", "morning", "evening", "afternoon", "tonight", "night"] {
            if !low.contains(w) && all.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w)) {
                hint = if w == "ogleden" && all.contains("ogleden once") { "sabah ".into() } else if w == "night" { "tonight ".into() } else { format!("{w} ") };
            }
        }
    }
    let read = |s: &str| {
        let t: Vec<String> = tokens(&free::clocked(s)).iter().map(|w| norm(w)).collect();
        time_of_day(&t)
    };
    let english;
    const ENGLISH: &[&str] = &["half", "quarter", "past", "to", "am", "pm", "noon", "midnight", "oclock", "o'clock", "at", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let at = if low.split(|c: char| !(c.is_alphabetic() || c == '\'')).any(|w| ENGLISH.contains(&w)) { english = english_clock(at); &english } else { at };
    let mut a = read(&format!("{hint}{at}")).or_else(|| read(&format!("{hint}saat {at}"))).or_else(|| read(&format!("{hint}at {at}")))?;
    if let Some(d) = day {
        let (d, _) = days::span(d, today()).filter(|d| d.0 >= 0)?;
        // (today stays open: "bu akşam 8")
        (a.day, a.weekday) = (if d == 0 { None } else { Some(d) }, None);
    }
    // one gets up in the morning
    if one && ["uyandir", "kaldir", "kalk", "wake", "get up"].iter().any(|w| norm(whole).contains(w)) && (4..12).contains(&a.h) {
        a.twelve = false;
    }
    Some(a)
}
/// When something is due, unix ms; nine in the morning when only the day is said.
fn moment(day: Option<&str>, at: Option<&str>, whole: &str, one: bool) -> Option<u64> {
    match at {
        Some(at) => clock_of(at, day, whole, one).map(|a| resolve(a.day, a.weekday, a.h, a.m, a.twelve)),
        None => {
            let (d, _) = days::span(day?, today()).filter(|d| d.0 >= 0)?;
            Some(to_unix((today() + d) * 86_400_000 + if d == 0 { 20 } else { 9 } * 3_600_000))
        }
    }
}

fn address(said: &str) -> Option<String> {
    said.split_whitespace().find_map(web_address).or_else(|| free::names_in(said, said).iter().find_map(|n| site(n).map(String::from)))
}

/// The one file that is meant, in full; when it is not clear which, the big model asks.
fn file(said: &str) -> Result<String, Not> {
    let low = norm(said);
    if ["son indir", "last download", "latest download", "just downloaded", "yeni indir"].iter().any(|w| low.contains(w)) {
        return crate::tools::last_download().map(|p| p.to_string_lossy().into_owned()).ok_or(Not::Mine);
    }
    if pointed(said) {
        return Err(Not::Mine);
    }
    found(&strip_kind(&stem(said), FILE_WORDS), false)
}
const FILE_WORDS: &[&str] = &["dosyasi", "dosyasini", "dosyasinin", "dosyayi", "dosya", "dosyalari", "dosyalarini", "belgesini", "belgesi", "file", "files", "document", "the", "my", "diye", "adli"];

/// Files by a name as it is said: "vergi raporunu" finds "vergi raporu.pdf" too.
fn look_for(query: &str, within: Option<String>) -> Said {
    let title = crate::tools::describe("find_files", &json!({ "query": query })).0;
    if crate::perms::refused("find_files").is_some() {
        return (title, Err(off_note()));
    }
    crate::files::start();
    let base = within.as_deref().and_then(|w| crate::tools::path(w).ok()).map(|p| norm(&p.to_string_lossy()));
    let (head, last) = query.rsplit_once(' ').map_or((String::new(), query), |(a, b)| (format!("{a} "), b));
    let ways = std::iter::once(query.to_string()).chain(free::ending_off(last).into_iter().map(|s| format!("{head}{s}")));
    let mut hits = vec![];
    for w in ways {
        hits = crate::files::search(&w, if base.is_some() { 200 } else { 8 }).into_iter().filter(|h| base.as_ref().is_none_or(|b| norm(&h.path).starts_with(b.as_str()))).take(8).collect();
        if !hits.is_empty() {
            break;
        }
    }
    let r = if !hits.is_empty() {
        Ok(hits.iter().map(|h| if h.dir { format!("{}\\", h.path) } else { h.path.clone() }).collect::<Vec<_>>().join("\n"))
    } else if crate::files::status().ready {
        Err(t(&format!("“{query}” adında bir dosya bulamadım."), &format!("I found no file called “{query}”.")))
    } else {
        Err(t("Dosya dizini henüz hazırlanıyor; biraz sonra tekrar dene.", "The file index is still being built; try again shortly."))
    };
    (title, r)
}
fn strip_kind(s: &str, kinds: &[&str]) -> String {
    s.split_whitespace().filter(|w| !kinds.contains(&norm(w).split('\'').next().unwrap_or_default())).map(stem).collect::<Vec<_>>().join(" ")
}
/// What the file search has by this name, when it is one and only.
fn found(name: &str, dir: bool) -> Result<String, Not> {
    if name.chars().count() < 2 || crate::perms::refused("find_files").is_some() {
        return Err(Not::Mine);
    }
    if cfg!(test) {
        return Err(Not::Mine);
    }
    crate::files::start();
    let want = norm(name);
    let hits: Vec<_> = crate::files::search(name, 30).into_iter().filter(|h| h.dir == dir).collect();
    let bare = |n: &str| if dir { norm(n) } else { norm(std::path::Path::new(n).file_stem().and_then(|s| s.to_str()).unwrap_or(n)) };
    let same: Vec<_> = hits.iter().filter(|h| norm(&h.name) == want || bare(&h.name) == want).collect();
    match (same.as_slice(), hits.as_slice()) {
        ([one], _) => Ok(one.path.clone()),
        ([], [one]) => Ok(one.path.clone()),
        _ => Err(Not::Mine),
    }
}

/// One of the user's main folders by its key, however it is said.
fn main_folder(said: &str) -> Option<&'static str> {
    let low = norm(said).replace('’', "'");
    let w: Vec<&str> = low.split_whitespace().map(|w| w.split('\'').next().unwrap_or(w)).filter(|w| !w.starts_with("klasor") && !["folder", "the", "my", "dizini", "dizinini"].contains(w)).collect();
    let name = w.join(" ");
    [("downloads", &["indirilen", "indirdik", "indirme", "download"][..]), ("documents", &["belge", "dokuman", "document"]), ("pictures", &["resim", "fotograf", "picture", "photo"]), ("desktop", &["masaustu", "desktop"]), ("music", &["muzik", "muzig", "music"]), ("videos", &["video"])]
        .iter()
        .find(|(_, l)| w.len() == 1 && l.iter().any(|p| name.starts_with(p)))
        .map(|(k, _)| *k)
}
fn folder(said: &str) -> Result<String, Not> {
    if let Some(k) = main_folder(said) {
        let (a, b) = folder_names(k);
        return Ok(t(a, b));
    }
    // "D sürücüsü", "C diski", "D:"
    let low = norm(said).replace('’', "'");
    let first = low.split_whitespace().next().unwrap_or_default();
    let c = first.trim_end_matches(':').split('\'').next().unwrap_or_default();
    if c.len() == 1 && c.chars().all(|c| c.is_ascii_alphabetic()) && (first.ends_with(':') || ["disk", "surucu", "drive"].iter().any(|d| low.contains(d))) {
        return Ok(format!("{}:\\", c.to_ascii_uppercase()));
    }
    // a stick that is plugged in, when there is one and no more
    if ["flash", "usb", "harici disk", "tasinabilir", "external"].iter().any(|w| low.contains(w)) {
        let all = sticks();
        return if let [one] = &all[..] { Ok(one.clone()) } else { Err(Not::Mine) };
    }
    if pointed(said) || ["acik", "current", "this"].iter().any(|w| low.split(' ').any(|x| x == *w)) {
        return Err(Not::Mine);
    }
    let w: Vec<&str> = said.split_whitespace().filter(|w| !norm(w).starts_with("klasor") && !["folder", "the", "my"].contains(&norm(w).as_str())).collect();
    found(&stem(&w.join(" ")), true)
}
fn sticks() -> Vec<String> {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    const REMOVABLE: u32 = 2;
    ('D'..='Z').map(|c| format!("{c}:\\")).filter(|d| unsafe { GetDriveTypeW(&windows::core::HSTRING::from(d.as_str())) } == REMOVABLE && std::path::Path::new(d).exists()).collect()
}
fn is_folder(said: &str) -> Plan {
    match main_folder(said) {
        Some(k) => Ok(Do::Is(Intent::Folder(k))),
        None => Ok(Do::Tool("open_path", json!({ "path": folder(said)? }))),
    }
}
/// A name that can be a file's or a folder's, and nothing but a name.
pub(super) fn file_name(said: &str) -> Result<String, Not> {
    let n = said.trim().trim_matches(['"', '“', '”', '\'']).trim_end_matches('.');
    let ok = !n.is_empty() && n.chars().count() <= 120 && !n.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) && n != "..";
    if ok { Ok(n.into()) } else { Err(Not::Mine) }
}

pub(super) fn format_of(said: &str) -> Option<&'static str> {
    const KINDS: &[&str] = &["png", "jpg", "webp", "bmp", "gif", "ico", "tiff", "mp3", "wav", "m4a", "ogg", "flac", "mp4", "mkv", "webm", "mov", "avi"];
    let low = norm(said).replace('’', "'");
    low.split(|c: char| !c.is_alphanumeric()).find_map(|w| match w {
        "jpeg" => Some("jpg"),
        "ses" | "muzik" | "sesi" | "audio" | "sound" | "music" => Some("mp3"),
        "resim" | "resme" | "picture" | "image" => Some("png"),
        "video" | "videoya" => Some("mp4"),
        w => KINDS.iter().copied().find(|k| w == *k || w.strip_prefix(k).is_some_and(|e| ["ye", "ya", "e", "a", "s"].contains(&e))),
    })
}

/// "kontrol c", "alt tab", "esc'ye", "enter": as the keyboard is pressed here.
pub(super) fn keys_of(said: &str) -> Option<String> {
    const NAMES: &[(&str, &str)] = &[
        ("yukari ok", "up"), ("asagi ok", "down"), ("sol ok", "left"), ("sag ok", "right"), ("up arrow", "up"), ("down arrow", "down"), ("left arrow", "left"), ("right arrow", "right"), ("page up", "pageup"), ("page down", "pagedown"), ("sayfa yukari", "pageup"), ("sayfa asagi", "pagedown"), ("sayfa yukariya", "pageup"), ("sayfa asagiya", "pagedown"), ("geri", "backspace"), ("geri silme", "backspace"), ("geri tusu", "backspace"),
        ("kontrol", "ctrl"), ("control", "ctrl"), ("windows", "win"), ("escape", "esc"), ("kacis", "esc"), ("bosluk", "space"), ("space bar", "space"), ("spacebar", "space"), ("sekme", "tab"), ("silme", "delete"), ("giris", "enter"), ("return", "enter"), ("yukari", "up"), ("asagi", "down"),
    ];
    // (endings off first: "aşağı ok'a")
    let bare = norm(said).replace('’', "'").replace(['+', '-', ',', '.'], " ").split_whitespace().map(|w| w.split('\'').next().unwrap_or(w)).collect::<Vec<_>>().join(" ");
    let mut low = format!(" {bare} ");
    for (a, b) in NAMES {
        low = low.replace(&format!(" {a} "), &format!(" {b} "));
    }
    let w: Vec<&str> = low.split_whitespace().map(|w| w.split('\'').next().unwrap_or(w)).filter(|w| !["tusu", "tusuna", "tus", "key", "the", "ve", "and", "arti", "plus", "bas", "press", "button"].contains(w)).collect();
    let (last, mods) = w.split_last()?;
    let ok = mods.len() <= 3 && mods.iter().all(|m| ["ctrl", "alt", "shift", "win"].contains(m)) && crate::computer::vk_of(last).is_some();
    ok.then(|| w.join("+"))
}

/// Pages of Windows' own Settings by what they are about: (words, address, Turkish, English).
fn win_uri(low: &str) -> Option<(&'static str, &'static str, &'static str)> {
    const PAGES: &[(&[&str], &str, &str, &str)] = &[
        (&["yazici", "printer"], "ms-settings:printers", "Yazıcı", "printer"),
        (&["ucak mod", "airplane", "flight mode"], "ms-settings:network-airplanemode", "Uçak modu", "airplane mode"),
        (&["hotspot", "etkin nokta"], "ms-settings:network-mobilehotspot", "Mobil etkin nokta", "mobile hotspot"),
        (&["vpn"], "ms-settings:network-vpn", "VPN", "VPN"),
        (&["proxy", "vekil"], "ms-settings:network-proxy", "Proxy", "proxy"),
        (&["guncelle", "update"], "ms-settings:windowsupdate", "Windows Update", "Windows Update"),
        (&["depolama", "storage"], "ms-settings:storagesense", "Depolama", "storage"),
        (&["baslangic uygulama", "startup"], "ms-settings:startupapps", "Başlangıç uygulamaları", "startup apps"),
        (&["varsayilan", "default app"], "ms-settings:defaultapps", "Varsayılan uygulamalar", "default apps"),
        (&["yuklu uygulama", "uygulamalar", "installed app", "apps", "program kaldir", "uninstall"], "ms-settings:appsfeatures", "Uygulama", "app"),
        (&["duvar kagid", "arka plan", "wallpaper", "background"], "ms-settings:personalization-background", "Arka plan", "background"),
        (&["kilit ekran", "lock screen"], "ms-settings:lockscreen", "Kilit ekranı", "lock screen"),
        (&["tema", "theme"], "ms-settings:themes", "Tema", "theme"),
        (&["renk", "color", "colour"], "ms-settings:colors", "Renk", "color"),
        (&["yazi tip", "font"], "ms-settings:fonts", "Yazı tipi", "font"),
        (&["klavye", "keyboard"], "ms-settings:keyboard", "Klavye", "keyboard"),
        (&["fare", "mouse"], "ms-settings:mousetouchpad", "Fare", "mouse"),
        (&["dokunmatik", "touchpad"], "ms-settings:devices-touchpad", "Dokunmatik yüzey", "touchpad"),
        (&["saat", "tarih", "date", "time zone", "clock"], "ms-settings:dateandtime", "Tarih ve saat", "date and time"),
        (&["dil", "bolge", "language", "region"], "ms-settings:regionlanguage", "Dil", "language"),
        (&["mikrofon", "microphone"], "ms-settings:privacy-microphone", "Mikrofon izni", "microphone access"),
        (&["kamera", "camera"], "ms-settings:privacy-webcam", "Kamera izni", "camera access"),
        (&["konum", "location"], "ms-settings:privacy-location", "Konum izni", "location access"),
        (&["gizlilik", "privacy"], "ms-settings:privacy", "Gizlilik", "privacy"),
        (&["guc", "uyku", "power", "sleep"], "ms-settings:powersleep", "Güç ve uyku", "power and sleep"),
        (&["pil", "batarya", "battery"], "ms-settings:batterysaver", "Pil", "battery"),
        (&["erisilebilir", "accessib"], "ms-settings:easeofaccess", "Erişilebilirlik", "accessibility"),
        (&["bildirim", "notification"], "ms-settings:notifications", "Bildirim", "notification"),
        (&["odaklan", "focus"], "ms-settings:quiethours", "Odaklanma", "focus"),
        (&["gorev cubu", "taskbar"], "ms-settings:taskbar", "Görev çubuğu", "taskbar"),
        (&["oyun", "game"], "ms-settings:gaming-gamebar", "Oyun", "gaming"),
        (&["hesap", "account"], "ms-settings:yourinfo", "Hesap", "account"),
        (&["ag ", "internet", "ethernet", "network"], "ms-settings:network", "Ağ ve internet", "network and internet"),
        (&["hakkinda", "about"], "ms-settings:about", "Bilgisayar hakkında", "about this PC"),
        (&["kurtarma", "recovery"], "ms-settings:recovery", "Kurtarma", "recovery"),
    ];
    let low = format!("{low} ");
    // what the rules say more of (Bluetooth, Wi-Fi, brightness…) stays with them
    PAGES.iter().find(|(w, ..)| w.iter().any(|w| low.starts_with(w) || low.contains(&format!(" {w}")))).map(|(_, u, a, b)| (*u, *a, *b))
}

/* ---- sums, units and money ---- */

fn sum(part: Option<&str>, whole: &str, one: bool) -> Plan {
    let look = |s: &str| {
        let c: Vec<char> = s.chars().collect();
        moonluna::sum::find(&c).map(|r| (r.value, c[r.from..r.to].iter().collect::<String>()))
    };
    // the part first; when the model marked too little of it, the sentence
    let all = if one { look(whole) } else { None };
    let (v, said) = match (part.and_then(look), all) {
        // ("3,5 ile 2,75'yi topla" of which only "3,5 ile 2,75" was marked: the longer one is the whole sum)
        (Some(p), Some(a)) if a.1.chars().count() > p.1.chars().count() => a,
        (Some(p), _) => p,
        (None, Some(a)) => a,
        _ => return Err(Not::Mine),
    };
    let tr = crate::tools::tr();
    Ok(Do::Fn(Box::new(move || (said.clone(), sum_said(v, &said, tr)))))
}
fn sum_said(v: f64, said: &str, tr: bool) -> Result<String, String> {
    let l = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    if !v.is_finite() || v.abs() >= 1e15 {
        // a zero it is divided by, or simply too much
        let zero = [" 0", "sifir", "zero", "/0"].iter().any(|z| norm(said).contains(z));
        return Err(if !v.is_finite() && zero { l("Sıfıra bölünemez.", "You can't divide by zero.") } else { l("Bu sayı söylenemeyecek kadar büyük.", "That number is too big to say.") });
    }
    let scaled = v.abs() * 10_000.0;
    let about = (scaled - scaled.round()).abs() > (scaled * 1e-11).max(1e-6);
    let n = small_said(v, tr);
    Ok(match (about, tr) {
        (true, true) => format!("Yaklaşık {n} eder."),
        (false, true) => format!("{n} eder."),
        (true, false) => format!("That's about {n}."),
        (false, false) => format!("That's {n}."),
    })
}

/// "gallons" in "2 gallons, but how many liters is that?": what it is asked in, when the model did not mark it.
fn asked_in(whole: &str, from: crate::convert::Thing) -> Option<crate::convert::Thing> {
    let low = norm(whole);
    let w: Vec<&str> = low.split(|c: char| c.is_whitespace() || c == ',').map(|w| w.trim_matches(['?', '.', '!', '"'])).filter(|w| !w.is_empty()).collect();
    (0..w.len()).find_map(|i| {
        let after = i > 0 && matches!(w[i - 1], "kac" | "many" | "in" | "into" | "to" | "as");
        let before = w.get(i + 1).is_some_and(|n| matches!(*n, "cinsinden" | "olarak" | "cevir" | "cevirir" | "cevirsene"));
        if !(after || before) || w[i].chars().count() < 2 {
            return None;
        }
        [2, 1].iter().filter_map(|n| w.get(i..i + n)).find_map(|p| crate::convert::said(&p.join(" ")).into_iter().find(|t| crate::convert::convertible(from, *t)))
    })
}

/// "3 su bardağı kaç mililitre", "how many feet are in two metres", "250 grams in ounces": said in so many words, an amount and a unit
/// with nothing beside them, so there is nothing to be unsure of.
fn so_much(text: &str) -> Option<Plan> {
    let raw: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(['?', '!', ',', '"', '“', '”']).trim_end_matches('.')).filter(|w| !w.is_empty()).collect();
    let low: Vec<String> = raw.iter().map(|w| norm(w)).collect();
    let (mut a, mut b) = (0, low.len());
    let starts = |a: usize, b: usize, p: &[&str]| b - a > p.len() && low[a..a + p.len()].iter().zip(p).all(|(x, y)| x == y);
    while a < b && ["peki", "acaba", "ya", "bana", "soyle", "please", "convert", "so"].contains(&low[a].as_str()) {
        a += 1;
    }
    while b > a && ["eder", "yapar", "ediyor", "yapiyor", "acaba", "please", "lutfen", "var", "soyle", "olur"].contains(&low[b - 1].as_str()) {
        b -= 1;
    }
    let (from, to) = if let Some(i) = (a..b).find(|&i| low[i] == "kac") {
        ((a, i), (i + 1, b))
    } else if starts(a, b, &["how", "many"]) {
        let i = (a + 2..b).find(|&i| matches!(low[i].as_str(), "is" | "are" | "in" | "do"))?;
        let mut j = i;
        while j < b && ["is", "are", "in", "there", "do", "i", "get", "from"].contains(&low[j].as_str()) {
            j += 1;
        }
        ((j, b), (a + 2, i))
    } else {
        for p in [&["how", "much", "is"][..], &["how", "much", "are"], &["what", "is"], &["what", "are"], &["what's"], &["whats"]] {
            if starts(a, b, p) {
                a += p.len();
                break;
            }
        }
        let i = (a..b).rfind(|&i| matches!(low[i].as_str(), "in" | "to" | "into"))?;
        ((a, i), (i + 1, b))
    };
    // the number first, then the unit in a word or three; the unit asked for in no more
    let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit()) || super::num_word(w).is_some() || matches!(w, "bucuk" | "yarim" | "half" | "ceyrek" | "quarter" | "and" | "a" | "an" | "point" | "virgul");
    let units = |r: (usize, usize)| (r.0..r.1).filter(|&i| !number(&low[i])).count();
    if from.1 <= from.0 || to.1 <= to.0 || !number(&low[from.0]) || !(1..=3).contains(&units(from)) || !(1..=3).contains(&units(to)) || units(to) != to.1 - to.0 {
        return None;
    }
    let (x, y) = (raw[from.0..from.1].join(" "), raw[to.0..to.1].join(" "));
    let tr = turkish_words(text);
    let all = crate::convert::said(&y);
    let known = crate::convert::amounts(&x, tr).iter().any(|p| all.iter().any(|q| crate::convert::convertible(p.thing, *q)));
    known.then(|| convert(&x, Some(&y), text, tr))
}

fn convert(amount: &str, to: Option<&str>, whole: &str, tr_text: bool) -> Plan {
    use crate::convert::{amounts, convertible, name, said, usual};
    let from = amounts(amount, tr_text);
    let first = from.first().cloned().ok_or(Not::Mine)?;
    let tr = crate::tools::tr();
    let title = t("Çevirme", "Conversion");
    let (a, b) = match to {
        Some(to) => {
            let all = said(to);
            let to = *all.first().ok_or(Not::Mine)?;
            match from.iter().find_map(|a| all.iter().find(|b| convertible(a.thing, **b)).map(|b| (a.clone(), *b))) {
                Some(x) => x,
                None if from.iter().any(|a| all.contains(&a.thing)) => {
                    return Ok(Do::Fn(Box::new(move || (title, Ok(if tr { format!("O zaten {}.", name(to, true, tr)) } else { format!("That is in {} already.", name(to, true, tr)) })))));
                }
                None => {
                    return Ok(Do::Fn(Box::new(move || {
                        let (x, y) = (name(first.thing, true, tr), name(to, true, tr));
                        (title, Err(if tr { format!("Bunlar birbirine çevrilmez: {x} ve {y}.") } else { format!("Those can't be turned into each other: {x} and {y}.") }))
                    })))
                }
            }
        }
        None => match from.iter().find_map(|a| asked_in(whole, a.thing).map(|t| (a.clone(), t))) {
            Some(x) => x,
            None => (first.clone(), usual(first.thing, first.v).ok_or(Not::Mine)?),
        },
    };
    Ok(Do::Fn(Box::new(move || {
        let title = if matches!(a.thing, crate::convert::Thing::Money(_)) { t("Döviz", "Exchange rate") } else { title };
        (title, convert_amount(&a, b, tr))
    })))
}

/* ---- languages ---- */

/// (code, Turkish as it begins, English, what it is called itself)
const LANGUAGES: &[(&str, &str, &str, &str)] = &[
    ("tr", "turkce", "Turkish", "türkçe"), ("en", "ingilizce", "English", "english"), ("de", "almanca", "German", "deutsch"), ("fr", "fransizca", "French", "français"), ("es", "ispanyolca", "Spanish", "español"), ("it", "italyanca", "Italian", "italiano"),
    ("pt", "portekizce", "Portuguese", "português"), ("ru", "rusca", "Russian", "русский"), ("ar", "arapca", "Arabic", "العربية"), ("ja", "japonca", "Japanese", "日本語"), ("zh", "cince", "Chinese", "中文"), ("ko", "korece", "Korean", "한국어"),
    ("nl", "felemenkce", "Dutch", "nederlands"), ("nl", "hollandaca", "Dutch", "nederlands"), ("pl", "lehce", "Polish", "polski"), ("pl", "polonyaca", "Polish", "polski"), ("sv", "isvecce", "Swedish", "svenska"), ("no", "norvecce", "Norwegian", "norsk"),
    ("da", "danca", "Danish", "dansk"), ("da", "danimarkaca", "Danish", "dansk"), ("fi", "fince", "Finnish", "suomi"), ("el", "yunanca", "Greek", "ελληνικά"), ("bg", "bulgarca", "Bulgarian", "български"), ("ro", "rumence", "Romanian", "română"),
    ("hu", "macarca", "Hungarian", "magyar"), ("cs", "cekce", "Czech", "čeština"), ("sk", "slovakca", "Slovak", "slovenčina"), ("sr", "sirpca", "Serbian", "srpski"), ("hr", "hirvatca", "Croatian", "hrvatski"), ("bs", "bosnakca", "Bosnian", "bosanski"),
    ("sq", "arnavutca", "Albanian", "shqip"), ("mk", "makedonca", "Macedonian", "македонски"), ("uk", "ukraynaca", "Ukrainian", "українська"), ("az", "azerice", "Azerbaijani", "azərbaycanca"), ("az", "azerbaycanca", "Azeri", "azərbaycanca"),
    ("ku", "kurtce", "Kurdish", "kurdî"), ("fa", "farsca", "Persian", "فارسی"), ("fa", "acemce", "Farsi", "فارسی"), ("he", "ibranice", "Hebrew", "עברית"), ("hi", "hintce", "Hindi", "हिन्दी"), ("ur", "urduca", "Urdu", "اردو"), ("ka", "gurcuce", "Georgian", "ქართული"),
    ("hy", "ermenice", "Armenian", "հայերեն"), ("kk", "kazakca", "Kazakh", "қазақша"), ("uz", "ozbekce", "Uzbek", "oʻzbekcha"), ("id", "endonezce", "Indonesian", "bahasa indonesia"), ("vi", "vietnamca", "Vietnamese", "tiếng việt"), ("th", "tayca", "Thai", "ไทย"),
    ("la", "latince", "Latin", "latina"), ("ca", "katalanca", "Catalan", "català"), ("lt", "litvanca", "Lithuanian", "lietuvių"), ("lv", "letonca", "Latvian", "latviešu"), ("et", "estonca", "Estonian", "eesti"), ("eo", "esperanto", "Esperanto", "esperanto"),
];
/// The language that is named: (its code, its English name).
fn language(said: &str) -> Option<(&'static str, &'static str)> {
    let low = norm(said).replace('’', "'");
    low.split(|c: char| c.is_whitespace() || c == ',' || c == '.' || c == '?').filter(|w| w.chars().count() > 1).find_map(|w| {
        let w = w.split('\'').next().unwrap_or(w);
        LANGUAGES.iter().find(|(_, tr, en, own)| w.starts_with(tr) || w == norm(en) || w == norm(own)).map(|l| (l.0, l.2))
    })
}

/// "“good morning” cümlesini Türkçeye çevir", "teşekkür ederim Almanca ne demek", "how do you say good night in Italian": the words and
/// the language, with nothing else asked for.
fn word_for(text: &str) -> Option<Plan> {
    // what stands in quotes is one word here, whatever is in it
    let (mut body, mut held) = (text.replace('\n', " "), None);
    if let Some((a, b)) = [('"', '"'), ('“', '”'), ('«', '»'), ('‘', '’')].iter().find_map(|(x, y)| {
        let a = text.find(*x)?;
        let from = a + x.len_utf8();
        Some((from, from + text[from..].rfind(*y)?)).filter(|(a, b)| b > a)
    }) {
        held = Some(text[a..b].trim().to_string());
        let (left, right) = (text[..a].trim_end_matches(['"', '“', '«', '‘']), text[b..].trim_start_matches(['"', '”', '»', '’']));
        body = format!("{left} \u{1} {right}");
    }
    let raw: Vec<&str> = body.split_whitespace().collect();
    // ("\u{1}'i": an ending on the quotes)
    let low: Vec<String> = raw.iter().map(|w| norm(w).trim_matches(['.', ',', '?', '!', ':', ';']).replace('’', "'")).collect();
    let (mut a, mut b) = (0, low.len());
    let is = |i: usize, l: &[&str]| l.contains(&low[i].as_str());
    while a < b && is(a, &["peki", "acaba", "bana", "lutfen", "please", "hey", "ok", "okay", "so", "and", "can", "could", "you", "sey", "hadi"]) {
        a += 1;
    }
    while b > a && is(b - 1, &["lutfen", "please", "acaba", "misin", "misiniz", "ki", "bakalim", "thanks", ""]) {
        b -= 1;
    }
    let ends = |a: usize, b: usize, p: &[&str]| b - a > p.len() && low[b - p.len()..b].iter().zip(p).all(|(x, y)| x == y);
    let starts = |a: usize, b: usize, p: &[&str]| b - a > p.len() && low[a..a + p.len()].iter().zip(p).all(|(x, y)| x == y);
    let tongue = |i: usize| (low[i] != "\u{1}").then(|| language(&low[i])).flatten();
    let own = if crate::tools::tr() { ("tr", "Turkish") } else { ("en", "English") };
    let (mut from, mut to) = (a, b);
    let lang;
    if let Some(p) = [&["ne", "demek"][..], &["ne", "demektir"], &["ne", "demek", "oluyor"], &["nasil", "denir"], &["nasil", "soylenir"], &["nasil", "derim"], &["nasil", "deniyor"], &["ne", "denir"], &["ne", "anlama", "gelir"], &["ne", "anlama", "geliyor"]].iter().find(|p| ends(a, b, p)) {
        to = b - p.len();
        // (who asks in Turkish wants it in Turkish, whatever language Windows is in)
        let own = ("tr", "Turkish");
        let means = p[1].starts_with("demek") || p[1] == "anlama";
        lang = if let Some(l) = tongue(to - 1).filter(|_| to - 1 > from) {
            to -= 1;
            if means && is_tongue(&words(&raw, from, to, &held), l.0) { Some(own) } else { Some(l) }
        } else if let Some(l) = tongue(from).filter(|_| to - 1 > from) {
            from += 1;
            // "İngilizce apple ne demek" wants its meaning, "İngilizce teşekkürler ne demek" the English of it
            Some(if means && !is_tongue(&words(&raw, from, to, &held), own.0) { own } else { l })
        } else {
            // a word of one's own language is something to look up, not to translate
            let x = words(&raw, from, to, &held);
            let l = crate::tts::lang_of(&x, "");
            if !means || l.is_empty() || l == own.0 {
                return None;
            }
            Some(own)
        };
    } else if ["cevir", "cevirir", "cevirsene", "cevirebilir", "cevirin", "cevirelim"].contains(&low[b.checked_sub(1)?].as_str()) || (b > a + 1 && is(b - 1, &["et", "eder", "etsene"]) && is(b - 2, &["tercume"])) {
        to = b - if low[b - 1].starts_with("cevir") { 1 } else { 2 };
        let l = tongue(to.checked_sub(1)?)?;
        to -= 1;
        // ("Türkçeden İngilizceye")
        if to > from && low[to - 1].ends_with("den") && tongue(to - 1).is_some() || to > from && low[to - 1].ends_with("dan") && tongue(to - 1).is_some() {
            to -= 1;
        }
        lang = Some(l);
    } else if b > a + 2 && tongue(a).is_some() && is(a + 1, &["cevir"]) {
        lang = tongue(a);
        from = a + 2;
    } else if starts(a, b, &["translate"]) {
        if is(a + 1, &["to", "into"]) && b > a + 3 && raw[a + 2].ends_with(':') {
            lang = tongue(a + 2);
            from = a + 3;
        } else {
            lang = tongue(b - 1).filter(|_| b > a + 3 && is(b - 2, &["to", "into", "in"]));
            (from, to) = (a + 1, b.saturating_sub(2));
        }
    } else if starts(a, b, &["what", "does"]) || starts(a, b, &["what", "do"]) {
        from = a + 2;
        let l = tongue(b - 1).filter(|_| is(b - 2, &["in"]));
        to = if l.is_some() { b - 2 } else { b };
        if to <= from + 1 || !is(to - 1, &["mean"]) {
            return None;
        }
        to -= 1;
        let x = crate::tts::lang_of(&words(&raw, from, to, &held), "");
        lang = l.or(if x.is_empty() || x == own.0 { None } else { Some(own) });
    } else {
        // "… in Italian"
        const ASKS: &[&[&str]] = &[&["how", "do", "you", "say"], &["how", "do", "i", "say"], &["how", "would", "you", "say"], &["how", "to", "say"], &["what", "is"], &["what's"], &["whats"], &["say"]];
        let p = ASKS.iter().find(|p| starts(a, b, p))?;
        lang = tongue(b - 1).filter(|_| b > a + p.len() + 2 && is(b - 2, &["in"]));
        (from, to) = (a + p.len(), b - 2);
        // ("what is the time in Turkish" and "what is the best film in Italian" are questions of their own)
        if p[0] != "how" && held.is_none() && to.saturating_sub(from) > 3 {
            return None;
        }
    }
    let (code, _) = lang?;
    if to <= from {
        return None;
    }
    let x = words(&raw, from, to, &held);
    if x.is_empty() || held.is_none() && pointed(&x) || held.is_some() && !(from..to).any(|i| raw[i].starts_with('\u{1}')) {
        return None;
    }
    let name = LANGUAGES.iter().find(|l| l.0 == code)?.2;
    let code = LANGUAGES.iter().find(|l| l.0 == code)?.0;
    Some(Ok(Do::Fn(Box::new(move || (t("Çeviri", "Translation"), translated(Some(x), Some((code, name)), false))))))
}
fn is_tongue(x: &str, code: &str) -> bool {
    crate::tts::lang_of(x, "") == code
}
/// The words themselves: what stands in the quotes, or all of them without what they are called.
fn words(raw: &[&str], from: usize, to: usize, held: &Option<String>) -> String {
    match held {
        Some(h) if (from..to).any(|i| raw[i].starts_with('\u{1}')) => h.clone(),
        _ => only_words(&raw[from.min(to)..to].join(" ")),
    }
}
/// "good morning cümlesini" is about "good morning", and "good morning'i" too.
fn only_words(x: &str) -> String {
    const CALLED: &[&str] = &["cumlesini", "cumlesi", "cumlesinin", "kelimesini", "kelimesi", "kelimesinin", "sozunu", "sozcugunu", "sozcugu", "ifadesini", "ifadesi", "lafini", "lafi", "yazisini", "metnini", "deyimini", "deyimi", "bunu", "sunu", "diye", "demeyi", "the word", "the phrase", "the sentence"];
    let mut x = x.trim().trim_matches(['"', '“', '”', '‘', '’', '«', '»', ' ', ',', ':']);
    loop {
        let low = norm(x);
        if let Some((n, _)) = low.rsplit_once(' ').filter(|(_, l)| CALLED.contains(l)) {
            x = x.char_indices().nth(n.chars().count()).map_or(x, |(i, _)| &x[..i]).trim_end_matches(['"', '“', '”', '’', ' ', ',']);
        } else if let Some(p) = CALLED.iter().find(|p| p.starts_with("the ") && low.starts_with(**p) && low[p.len()..].starts_with(' ')) {
            x = x[p.len()..].trim_start_matches(['"', '“', '‘', ' ']);
        } else {
            break;
        }
    }
    match x.rsplit_once(['\'', '’']) {
        Some((a, e)) if !a.is_empty() && ["i", "ı", "u", "ü", "yi", "yı", "yu", "yü", "ni", "nı", "nu", "nü"].contains(&e) => a.to_string(),
        _ => x.to_string(),
    }
}

fn translate(text: Option<&str>, to: Option<&str>, whole: &str) -> Plan {
    let to = match to {
        Some(t) => Some(language(t).ok_or(Not::Mine)?),
        None => language(whole),
    };
    let said = text.filter(|x| !points(x, whole)).map(only_words).filter(|x| !x.is_empty());
    let low = norm(whole);
    let there = ["yerine yaz", "ustune yaz", "yerine koy", "yerine yapistir", "replace it", "in its place", "in place", "replace the"].iter().any(|w| low.contains(w));
    Ok(Do::Fn(Box::new(move || (t("Çeviri", "Translation"), translated(said, to, there)))))
}
fn translated(said: Option<String>, to: Option<(&'static str, &'static str)>, there: bool) -> Result<String, String> {
    let picked = said.is_none();
    let what = match said {
        Some(s) => s,
        None => {
            aside();
            crate::fg::selection().filter(|s| !s.trim().is_empty()).or_else(crate::snippets::clipboard_text).filter(|s| !s.trim().is_empty()).ok_or_else(|| {
                t("Neyi çevireyim? Yazıyı seçip yeniden söyle ya da sözü de söyle.", "Translate what? Select the text and say it again, or say the words too.")
            })?
        }
    };
    let own = if crate::tools::tr() { "tr" } else { "en" };
    let (code, name) = to.unwrap_or_else(|| {
        let is = if turkish_words(&what) { "tr" } else if crate::tts::lang_of(&what, "") == "en" { "en" } else { "" };
        if is == own { if own == "tr" { ("en", "English") } else { ("tr", "Turkish") } } else if own == "tr" { ("tr", "Turkish") } else { ("en", "English") }
    });
    let out = match code {
        "tr" | "en" => crate::moon::rewrite(code, &what, None),
        _ => crate::moon::rewrite("custom", &what, Some(&format!("Translate it into natural {name}."))),
    }?;
    let out = out.trim().to_string();
    if out.is_empty() {
        return Err(t("Model boş cevap verdi.", "The model gave an empty answer."));
    }
    // read aloud by a voice of its own language
    crate::tts::is_in(&out, code);
    if there && picked {
        if crate::settings::stored().computer_off {
            return Err(t("Bilgisayar kontrolü Ayarlar’da kapalı, o yüzden yazamıyorum.", "Computer control is turned off in Settings, so I can't type."));
        }
        aside();
        return if crate::snippets::paste(&out) { Ok(t("Çevirip yerine yazdım.", "Translated it and put it in its place.")) } else { Err(t("Pano meşgul.", "The clipboard is busy.")) };
    }
    Ok(out)
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
