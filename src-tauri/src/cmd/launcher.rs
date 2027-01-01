//! Commands the launcher calls: apps, the selection and text jobs, window layouts, snippets and
//! links, ports, volume and power, weather, timers and focus sounds.

use crate::*;
use crate::text::Fold;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn apps_list(apps: tauri::State<Arc<apps::Apps>>) -> Vec<apps::App> {
    apps.list()
}

/// Icons for many apps at once, as data URLs keyed by app id. Missing ones are skipped.
#[tauri::command]
pub async fn app_icons(apps: tauri::State<'_, Arc<apps::Apps>>, ids: Vec<String>) -> Result<std::collections::HashMap<String, String>, ()> {
    let dir = apps.icon_dir();
    Ok(tauri::async_runtime::spawn_blocking(move || {
        let _com = com::Com::sta();
        ids.into_iter().filter_map(|id| icons::get(&dir, &id).map(|p| (id, icons::data_url(&p)))).collect()
    })
    .await
    .unwrap_or_default())
}

#[tauri::command(async)]
pub fn app_launch(apps: tauri::State<Arc<apps::Apps>>, id: String, admin: Option<bool>) -> Result<(), String> {
    apps.launch(&id, admin.unwrap_or(false))
}

#[tauri::command]
pub fn apps_refresh(apps: tauri::State<Arc<apps::Apps>>) {
    let a = apps.inner().clone();
    std::thread::spawn(move || a.refresh());
}

#[tauri::command]
pub fn habits_record(query: String, key: String) {
    habits::record(&query, &key);
}

#[tauri::command]
pub fn habits_snapshot() -> habits::Snapshot {
    habits::snapshot()
}

/// Types text into the app that was in front before the launcher (used by "Paste" actions).
#[tauri::command]
pub async fn type_text(app: AppHandle, text: String) {
    launcher_hide(app);
    back_to_app().await;
    let _ = tauri::async_runtime::spawn_blocking(move || snippets::insert(&text)).await;
}

/// After the launcher hides, give focus back to the app that was in front before it opened.
pub(crate) async fn back_to_app() {
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    fg::restore();
    tokio::time::sleep(std::time::Duration::from_millis(70)).await;
}

/// The text selected in the app that was in front before the launcher opened. The launcher steps
/// aside for a moment, the app copies its selection, the clipboard is put back as it was, and the
/// launcher comes back with its search as it was.
#[tauri::command]
pub async fn sel_grab(app: AppHandle) -> Result<String, String> {
    let Some(w) = app.get_webview_window("launcher") else { return Err("no launcher".into()) };
    GRABBING.store(true, Ordering::SeqCst);
    let _ = w.hide();
    back_to_app().await;
    let got = tauri::async_runtime::spawn_blocking(fg::selection).await.unwrap_or(None);
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || {
        let _ = w2.show();
        force_foreground(&w2);
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    GRABBING.store(false, Ordering::SeqCst);
    got.ok_or_else(|| if tools::tr() { "Seçili metin yok: önce bir uygulamada metni seçin.".into() } else { "Nothing is selected: select some text in an app first.".into() })
}


/// Puts a text job's result over the selection it was made from, in the app that was in front,
/// and leaves the clipboard as it was.
#[tauri::command]
pub async fn sel_put(app: AppHandle, text: String) -> Result<(), String> {
    launcher_hide(app);
    back_to_app().await;
    let pasted = tauri::async_runtime::spawn_blocking(move || snippets::paste(&text)).await.map_err(|e| e.to_string())?;
    if pasted { Ok(()) } else { Err("clipboard busy".to_string()) }
}

/// A text job from the launcher: fix, shorten, make formal, translate, summarise, explain, or one
/// of the user's own commands (`prompt`).
#[tauri::command]
pub async fn text_task(task: String, text: String, prompt: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || moon::rewrite(&task, &text, prompt.as_deref())).await.map_err(|e| e.to_string())?
}

/// Window layout command on the window that was in front ("left-half", "center", ...).
#[tauri::command]
pub async fn wm_run(app: AppHandle, cmd: String) -> Result<(), String> {
    launcher_hide(app);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let r = wm::run(&cmd);
    fg::restore();
    r
}

#[tauri::command]
pub fn app_quit(app: AppHandle, sure: bool) -> String {
    let what = if crate::call::busy() {
        crate::tools::t("Görüşme sürüyor", "A call is going on")
    } else if crate::snap::filming() {
        crate::tools::t("Ekran kaydı sürüyor", "The screen is being recorded")
    } else if crate::meet::recording() {
        crate::tools::t("Ses kaydı sürüyor", "Sound is being recorded")
    } else if !crate::jobs::list().is_empty() {
        crate::tools::t("Bir indirme sürüyor", "A download is going on")
    } else {
        String::new()
    };
    if !sure && !what.is_empty() {
        return what;
    }
    app.exit(0);
    String::new()
}

#[tauri::command]
pub fn app_find(apps: tauri::State<Arc<apps::Apps>>, name: String) -> Option<apps::App> {
    apps.find(&name)
}

#[tauri::command(async)]
pub fn open_target(target: String) -> Result<(), String> {
    if !openable(&target) {
        return Err("not something FoolMoon opens".into());
    }
    shell::open_web(&target)
}

/// What the words typed mean to Windows' own Run box (winrun.rs).
#[tauri::command(async)]
pub fn win_read(text: String) -> Option<crate::winrun::Ran> {
    crate::winrun::read(&text)
}

/// Opens it. Only the launcher's own page may ask: programs are run with it.
#[tauri::command(async)]
pub fn win_run(window: tauri::WebviewWindow, text: String, admin: bool) -> Result<(), String> {
    if window.label() != "launcher" {
        return Err("only the launcher runs this".into());
    }
    crate::winrun::run(&text, admin)
}

/// What the windows may hand to Windows to open: web and mail addresses, a Settings page, or a
/// file on this PC. Other protocols (ms-msdt:, search-ms:, file://) and network shares are not
/// opened: a handler for one of them can run code.
fn openable(target: &str) -> bool {
    let t = target.trim();
    let low = t.to_ascii_lowercase();
    if ["http://", "https://", "mailto:", "ms-settings:"].iter().any(|p| low.starts_with(p)) {
        return true;
    }
    let b = t.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// A link in one of MoonAgent's answers. What it writes can come from a page it read, so only web
/// and mail addresses open, or a file on this PC that does not run anything when opened.
#[tauri::command(async)]
pub fn open_link(target: String) -> Result<(), String> {
    let low = target.trim().to_ascii_lowercase();
    let web = ["http://", "https://", "mailto:"].iter().any(|p| low.starts_with(p));
    let p = std::path::Path::new(target.trim());
    if !web && !(openable(&target) && p.exists() && tools::only_shown(p)) {
        return Err("this link is not opened from a conversation".into());
    }
    shell::open_web(target.trim())
}

#[tauri::command]
pub fn launcher_hide(app: AppHandle) {
    if let Some(w) = app.get_webview_window("launcher") {
        hide_launcher(&w);
    }
}

#[tauri::command]
pub fn launcher_look(app: AppHandle, width: f64) {
    let Some(w) = app.get_webview_window("launcher") else { return };
    let width = width.clamp(600.0, 1000.0);
    if LAUNCHER_W.swap(width as u32, Ordering::Relaxed) != width as u32 {
        size_launcher(&w);
    }
}

/// The launcher is the search bar alone until something is typed; then its results open below it. The window keeps its top,
/// so the bar stays where it is.
#[tauri::command]
pub fn launcher_fit(app: AppHandle, open: bool) {
    let Some(w) = app.get_webview_window("launcher") else { return };
    if LAUNCHER_OPEN.swap(open, Ordering::Relaxed) != open {
        size_launcher(&w);
    }
}

#[derive(serde::Serialize)]
pub struct Frame {
    room: u32,
    /// Liquid glass is on its way under the page (liquid.rs); the event `liquid` tells when it is there.
    liquid: bool,
}

/// The frame of the window that asks follows what it is made of: its edge, its title bar, dark or
/// light, and whether Windows blurs the desktop behind it. Stone that is not clear needs no blur,
/// and Windows then has nothing to work out for it. Gives back the clear room the page has to leave
/// around what it draws, for its shadow (only the launcher does: style_launcher).
/// `glass` is given when the window is to be liquid glass, `radius` how round the look is.
#[tauri::command]
pub fn frame_look(window: tauri::WebviewWindow, light: bool, clear: bool, caption: String, border: String, glass: Option<foolmoon_core::theme::Glass>, radius: f64) -> Frame {
    use tauri::utils::config::WindowEffectsConfig;
    let color = |s: &str| foolmoon_core::Color::parse(s).map(|c| c.colorref());
    let _ = window.set_theme(Some(if light { tauri::Theme::Light } else { tauri::Theme::Dark }));
    let mut room = 0;
    let own = window.label() == "launcher";
    if window.label() == crate::call::LABEL {
        crate::panes::whole(&window);
    }
    let glass = glass.filter(|_| crate::liquid::can() && matches!(window.label(), "launcher" | "settings" | "chat" | "call" | "play"));
    let clear = clear && glass.is_none();
    if own {
        room = style_launcher(&window, clear);
    } else if let (Some(b), Some(c)) = (color(&border), color(&caption)) {
        crate::frame_corner(&window, b, c, radius);
    }
    let effect = match window.label() {
        "launcher" => tauri::window::Effect::Acrylic,
        "settings" | "chat" | "call" | "play" => backdrop(),
        _ => return Frame { room, liquid: false },
    };
    let _ = window.set_effects(clear.then(|| WindowEffectsConfig { effects: vec![effect], ..Default::default() }));
    let liquid = match glass {
        Some(g) => {
            let lie = if own { crate::liquid::Lie::Inside(room as f64, radius) } else { crate::liquid::Lie::Whole(radius) };
            crate::liquid::put(&window, &g, !light, lie)
        }
        None => {
            crate::liquid::take(&window);
            false
        }
    };
    Frame { room, liquid }
}

/// Whether the battery is being saved; a change later comes as the "power" event.
#[tauri::command]
pub fn battery_saver() -> bool {
    foolmoon_core::system::battery_saver()
}

/// System command from the launcher (see system::run). The launcher hides first so lock and
/// sleep do not leave it open.
#[tauri::command]
pub async fn system_run(app: AppHandle, action: String) -> Result<(), String> {
    launcher_hide(app);
    tauri::async_runtime::spawn_blocking(move || system::run(&action)).await.map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
pub(crate) struct SysState {
    volume: u32,
    muted: bool,
    dark: bool,
}

#[tauri::command]
pub async fn system_state() -> SysState {
    tauri::async_runtime::spawn_blocking(|| {
        let (volume, muted) = system::volume().unwrap_or((0, false));
        SysState { volume, muted, dark: system::dark_mode() }
    })
    .await
    .unwrap_or(SysState { volume: 0, muted: false, dark: true })
}

/// Turns the system volume up or down by `delta` percent (the mouse wheel over the notch).
#[tauri::command]
pub async fn volume_step(delta: i32) -> Result<SysState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (v, muted) = system::volume()?;
        let next = (v as i32 + delta).clamp(0, 100) as u32;
        system::set_volume(next)?;
        // turning it up means wanting to hear it
        if muted && delta > 0 {
            system::set_mute(false)?;
        }
        Ok(SysState { volume: next, muted: muted && delta <= 0, dark: system::dark_mode() })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sets the system volume to `percent` (dragging the volume bar in the notch).
#[tauri::command]
pub async fn volume_set(percent: u32) -> Result<SysState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = percent.min(100);
        system::set_volume(v)?;
        let (_, muted) = system::volume()?;
        Ok(SysState { volume: v, muted, dark: system::dark_mode() })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The forecast for the notch's weather panel.
#[tauri::command]
pub async fn weather_now(place: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // the city the panel shows is the one "hava nasıl" means
        tools::remember_place(&place);
        tools::weather_card(&place)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn timers_list() -> Vec<system::Timer> {
    system::timers()
}

/// Starts a countdown from text like "5m", "90s" or "1h30m".
#[tauri::command]
pub fn timer_start(app: AppHandle, duration: String, label: String) -> Result<system::Timer, String> {
    let secs = system::parse_duration(&duration).ok_or("bad-duration")?;
    if matches!(label.as_str(), "Odak" | "Focus") {
        crate::routine::focus();
    }
    Ok(system::start_timer(&app, secs, &label))
}

#[tauri::command]
pub fn timer_cancel(app: AppHandle, id: u64) {
    system::cancel_timer(&app, id);
}

#[tauri::command]
pub fn timer_extend(app: AppHandle, id: u64, secs: u64) -> Option<system::Timer> {
    system::extend_timer(&app, id, secs)
}

#[tauri::command]
pub fn focus_default_sites() -> Vec<String> {
    foolmoon_core::focus::BLOCK.iter().map(|s| s.to_string()).collect()
}

/// A soft cue sound (dictation, a question, the shelf, an answer done), when the look has them on.
#[tauri::command]
pub fn play_cue(cue: String) {
    cues::play(&cue);
}

/// The same as a file, for MoonCall's window: a call has speakers of its own choice.
#[tauri::command]
pub fn cue_file(cue: String) -> Result<tauri::ipc::Response, String> {
    cues::made(&cue).map(|b| tauri::ipc::Response::new(b.to_vec())).ok_or_else(|| "cue".to_string())
}

/// Soft brown noise for a focus session: on (until `timer` ends, when given) or off.
#[tauri::command]
pub async fn focus_noise(on: bool, timer: Option<u64>) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || focus::noise(on, timer.unwrap_or(0))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn focus_playing() -> bool {
    focus::playing()
}

/// Who is listening on a TCP port, for the launcher's "port 3000".
#[tauri::command]
pub async fn port_owner(port: u16) -> Option<ports::Owner> {
    tauri::async_runtime::spawn_blocking(move || ports::owner(port)).await.ok().flatten()
}

/// Ends the program that holds a port, after the launcher asked.
#[tauri::command]
pub fn port_kill(pid: u32) -> Result<(), String> {
    ports::kill(pid, tools::tr())
}

fn store() -> &'static snippets::Store {
    snippets::Store::get()
}

#[tauri::command]
pub fn snippets_list() -> Vec<snippets::Snippet> {
    store().snippets.guard().clone()
}

#[tauri::command]
pub fn snippet_save(mut snippet: snippets::Snippet) -> Result<snippets::Snippet, String> {
    let st = store();
    {
        let mut list = st.snippets.guard();
        snippet.keyword = snippet.keyword.trim().to_string();
        // the launcher matches keywords without case or accents, so "Imza" and "imza" are one
        if !snippet.keyword.is_empty() && list.iter().any(|s| s.keyword.fold() == snippet.keyword.fold() && s.id != snippet.id) {
            return Err("keyword-taken".into());
        }
        if snippet.id.is_empty() {
            snippet.id = format!("s{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
        }
        match list.iter_mut().find(|s| s.id == snippet.id) {
            Some(s) => *s = snippet.clone(),
            None => list.push(snippet.clone()),
        }
    }
    st.save();
    Ok(snippet)
}

#[tauri::command]
pub fn snippet_delete(id: String) {
    store().snippets.guard().retain(|s| s.id != id);
    store().save();
}

/// Pastes a snippet into the app that was in front before the launcher opened.
#[tauri::command]
pub async fn snippet_paste(app: AppHandle, id: String) {
    launcher_hide(app);
    let text = store().snippets.guard().iter().find(|s| s.id == id).map(|s| s.text.clone());
    if let Some(t) = text {
        back_to_app().await;
        tauri::async_runtime::spawn_blocking(move || snippets::insert(&t)).await.ok();
        if let Some(s) = store().snippets.guard().iter_mut().find(|s| s.id == id) {
            s.uses += 1;
        }
        store().save();
    }
}

#[tauri::command]
pub fn snippet_preview(text: String) -> String {
    snippets::expand(&text).0
}

#[tauri::command]
pub fn links_list() -> Vec<snippets::Quicklink> {
    store().links.guard().clone()
}

#[tauri::command]
pub fn link_save(mut link: snippets::Quicklink) -> Result<snippets::Quicklink, String> {
    link.keyword = link.keyword.trim().to_string();
    // two links on one keyword would leave the second one unreachable
    if !link.keyword.is_empty() && store().links.guard().iter().any(|l| l.keyword.fold() == link.keyword.fold() && l.id != link.id) {
        return Err("keyword-taken".into());
    }
    if link.id.is_empty() {
        link.id = format!("q{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
    }
    {
        let mut list = store().links.guard();
        match list.iter_mut().find(|l| l.id == link.id) {
            Some(l) => *l = link.clone(),
            None => list.push(link.clone()),
        }
    }
    store().save();
    Ok(link)
}

#[tauri::command]
pub fn link_delete(id: String) {
    store().links.guard().retain(|l| l.id != id);
    store().save();
}

/// A quick link's address with the search, and the clipboard for {clipboard}, filled in: the same
/// for opening it and for copying it. A web address takes them encoded; spotify:, obsidian:// and
/// the like are the user's own and take the words as they are. The clipboard is read only when the
/// link asks for it.
fn link_address(url: &str, query: &str, clipboard: impl FnOnce() -> Option<String>) -> String {
    let fill = |s: &str| if url.starts_with("http") { tools::enc(s) } else { s.to_string() };
    let out = url.replace("{query}", &fill(query));
    if out.contains("{clipboard}") {
        out.replace("{clipboard}", &clipboard().map(|c| fill(&c)).unwrap_or_default())
    } else {
        out
    }
}

#[tauri::command(async)]
pub fn link_open(app: AppHandle, id: String, query: String) -> Result<(), String> {
    let url = {
        let mut list = store().links.guard();
        let l = list.iter_mut().find(|l| l.id == id).ok_or("no-link")?;
        l.uses += 1;
        link_address(&l.url, &query, snippets::clipboard_text)
    };
    store().save();
    launcher_hide(app);
    shell::open_web(&url)
}

#[derive(serde::Serialize, Default)]
pub struct BrowserTab {
    id: i64,
    title: String,
    url: String,
    active: bool,
}

#[derive(serde::Serialize, Default)]
pub struct BrowserVisited {
    title: String,
    url: String,
    at: u64,
}

#[derive(serde::Serialize, Default)]
pub struct BrowserSearch {
    running: bool,
    tabs: Vec<BrowserTab>,
    visited: Vec<BrowserVisited>,
}

/// Queries MoonBrowser's bridge pipe for open tabs and recently visited pages matching `query`.
/// Calls are kept sequential on one blocking thread because the pipe server handles one request at a time.
#[tauri::command]
pub async fn browser_search(query: String) -> BrowserSearch {
    let q = query.trim().replace(['\t', '\r', '\n'], " ");
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = BrowserSearch::default();
        let timeout = std::time::Duration::from_millis(180);
        let Ok(raw_tabs) = shell::browser_ask(&format!("tabs\t8\t{q}"), timeout) else {
            return out;
        };
        out.running = true;
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_tabs) {
            if let Some(arr) = v.get("tabs").and_then(|x| x.as_array()).or_else(|| v.as_array()) {
                for t in arr {
                    let Some(id) = t.get("id").and_then(|x| x.as_i64()) else { continue };
                    let url = t.get("url").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                    let title = t.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                    let active = t.get("active").and_then(|x| x.as_bool()).unwrap_or(false);
                    if !url.is_empty() || !title.is_empty() {
                        out.tabs.push(BrowserTab { id, title, url, active });
                    }
                }
            }
        }
        if !q.is_empty() {
            if let Ok(raw_vis) = shell::browser_ask(&format!("visited\t6\t{q}"), timeout) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_vis) {
                    if let Some(arr) = v.get("items").or_else(|| v.get("visited")).and_then(|x| x.as_array()).or_else(|| v.as_array()) {
                        for h in arr {
                            let url = h.get("url").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                            let title = h.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                            let at = h.get("at").or_else(|| h.get("time")).and_then(|x| x.as_u64()).unwrap_or(0);
                            if !url.is_empty() {
                                out.visited.push(BrowserVisited { title, url, at });
                            }
                        }
                    }
                }
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

/// Switches to an open tab in MoonBrowser and hides the launcher.
#[tauri::command]
pub async fn browser_tab_go(app: AppHandle, id: i64) -> bool {
    launcher_hide(app);
    tauri::async_runtime::spawn_blocking(move || {
        shell::browser_ask(&format!("go\t{id}"), std::time::Duration::from_millis(260))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .is_some_and(|v| v.as_bool().unwrap_or(false) || v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false))
    })
    .await
    .unwrap_or(false)
}

/// Closes an open tab in MoonBrowser.
#[tauri::command]
pub async fn browser_tab_close(id: i64) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        shell::browser_ask(&format!("close\t{id}"), std::time::Duration::from_millis(260))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .is_some_and(|v| v.as_bool().unwrap_or(false) || v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false))
    })
    .await
    .unwrap_or(false)
}

/// The address "Copy URL" puts on the clipboard: the one opening the link would go to.
#[tauri::command]
pub fn link_url(id: String, query: String) -> Result<String, String> {
    let url = store().links.guard().iter().find(|l| l.id == id).map(|l| l.url.clone()).ok_or("no-link")?;
    Ok(link_address(&url, &query, snippets::clipboard_text))
}

/// What was typed while the launcher was opening, for its search box (keys flow normally after).
#[tauri::command]
pub fn launcher_typed() -> String {
    winkey::take_typed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_link_is_filled_in_the_same_way_to_open_and_to_copy() {
        let none = || -> Option<String> { panic!("the clipboard is read only for {{clipboard}}") };
        assert_eq!(link_address("https://www.google.com/search?q={query}&oq={query}", "çay & simit", none), "https://www.google.com/search?q=%C3%A7ay+%26+simit&oq=%C3%A7ay+%26+simit");
        assert_eq!(link_address("spotify:search:{query}", "Tarkan Kuzu Kuzu", none), "spotify:search:Tarkan Kuzu Kuzu");
        assert_eq!(link_address("https://translate.google.com/?text={clipboard}", "", || Some("a b".into())), "https://translate.google.com/?text=a+b");
        assert_eq!(link_address("https://translate.google.com/?text={clipboard}", "", || None), "https://translate.google.com/?text=");
    }
}
