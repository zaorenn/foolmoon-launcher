//! FoolMoon's own background player.
//!
//! Music plays in the user's own browser unless they turn this player on in Settings ▸ MoonAgent.
//! It plays YouTube in a hidden window of FoolMoon's own, with its own browser profile that allows
//! playback without a click and remembers a YouTube sign-in. A YouTube mix of the song keeps
//! similar songs coming. Adverts are left exactly as YouTube shows them: never muted, never
//! skipped; YouTube Premium (signed in here) is the way to have none.
//!
//! A web page cannot talk to the app (it is given no access), so the page reports what it does
//! through its title: "fm:{...}" with whether it plays, the position and the song. FoolMoon reads
//! that to say "playing" only when the song really plays.

use crate::Lock;
use serde::Deserialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const LABEL: &str = "player";

/// Runs in the player page: plays, turns down cookie walls and reports. Adverts are not touched.
const SCRIPT: &str = r#"(() => {
  if (window.__fm) return;
  const host = location.hostname;
  if (!(host === 'youtube.com' || host.endsWith('.youtube.com') || host === 'consent.google.com')) return;
  window.__fm = true;
  window.__fmHold = false;
  // held by the user, not because the friend they listen along with paused
  window.__fmHand = false;
  // one song for a friend's sake: nothing comes after it by itself
  window.__fmAlone = /[?&]fm=along/.test(location.search);
  // Pausing the video in the player window must hold it too: a pause right after a click or a
  // key press there is the user's, not YouTube's.
  let touched = 0;
  const touch = e => { if (e.isTrusted) touched = Date.now(); };
  document.addEventListener('pointerdown', touch, true);
  document.addEventListener('keydown', touch, true);
  document.addEventListener('pause', e => { if (e.target instanceof HTMLVideoElement && Date.now() - touched < 1500) window.__fmHold = window.__fmHand = true; }, true);
  document.addEventListener('play', e => { if (e.target instanceof HTMLVideoElement && Date.now() - touched < 1500) window.__fmHold = window.__fmHand = false; }, true);
  // Pausing from Windows' media controls (the notch, the flyout, a media key) must hold the
  // song: otherwise the loop below would start it again a moment later.
  const ms = navigator.mediaSession;
  if (ms && ms.setActionHandler) {
    const set = ms.setActionHandler.bind(ms);
    const hold = action => { if (action === 'pause' || action === 'stop') window.__fmHold = window.__fmHand = true; if (action === 'play') window.__fmHold = window.__fmHand = false; };
    const ours = {
      pause: () => { window.__fmHold = window.__fmHand = true; document.querySelector('video')?.pause(); },
      play: () => { window.__fmHold = window.__fmHand = false; document.querySelector('video')?.play(); },
    };
    ms.setActionHandler = (action, handler) => set(action, handler ? d => { hold(action); return handler(d); } : ours[action] || null);
    set('pause', ours.pause);
    set('play', ours.play);
  }
  // The video's own subtitles, while FoolMoon asks for them (no synced lyrics were found): the
  // hand-made ones in the language sung, else any hand-made ones, else YouTube's automatic ones,
  // read off the picture as the player shows them.
  let capTries = 0;
  const caps = () => {
    const p = document.getElementById('movie_player');
    if (!p || !p.getOption) return '';
    if (!window.__fmCaps) {
      if (window.__fmCapFor) { try { p.setOption('captions', 'track', {}); } catch (e) {} window.__fmCapFor = ''; }
      return '';
    }
    if (window.__fmCapFor !== location.href && capTries < 15) {
      capTries++;
      try { if (p.loadModule) p.loadModule('captions'); } catch (e) {}
      const list = p.getOption('captions', 'tracklist') || [];
      if (list.length) {
        const auto = list.find(t => t.kind === 'asr');
        const hand = list.filter(t => t.kind !== 'asr');
        const pick = (auto && hand.find(t => t.languageCode === auto.languageCode)) || hand[0] || auto;
        try { p.setOption('captions', 'track', pick); } catch (e) {}
        window.__fmCapFor = location.href;
        capTries = 0;
      }
    }
    return [...document.querySelectorAll('.ytp-caption-segment')].map(s => s.textContent).join(' ').replace(/\s+/g, ' ').trim();
  };
  let lastHref = location.href;
  const report = () => {
    if (location.href !== lastHref) { lastHref = location.href; capTries = 0; }
    const v = document.querySelector('video');
    const h = document.querySelector('h1.ytd-watch-metadata yt-formatted-string, h1.ytd-watch-metadata, h1.title');
    const s = {
      p: !!v && !v.paused && !v.ended && v.readyState > 2,
      t: v ? Math.floor(v.currentTime) : 0,
      t_ms: v && Number.isFinite(v.currentTime) ? Math.max(0, Math.round(v.currentTime * 1000)) : 0,
      dur_ms: v && Number.isFinite(v.duration) && v.duration > 0 ? Math.round(v.duration * 1000) : 0,
      ad: !!document.querySelector('.ad-showing'),
      title: h ? h.textContent.trim() : '',
      url: location.href,
      cap: caps(),
      hand: !!window.__fmHand,
    };
    const next = 'fm:' + JSON.stringify(s);
    if (document.title !== next) document.title = next;
  };
  // A cookie wall: the most private choice. On consent.youtube.com the refusing form is the one
  // that sets set_eom=true, whatever the page's language; elsewhere the button is found by its
  // words.
  const REJECT = /^(reject all|tümünü reddet|alle ablehnen|tout refuser|rechazar todo|rifiuta tutto|alles afwijzen|rejeitar tudo|recusar tudo|odrzuć wszystko|avvisa alla|afvis alle|avvis alle|hylkää kaikki|odmítnout vše|összes elutasítása|respinge tot|απόρριψη όλων|отклонить все|відхилити все)$/i;
  const refuse = () => {
    const form = document.querySelector('form input[name="set_eom"][value="true"]')?.form;
    const inForm = form && form.querySelector('button, input[type="submit"]');
    if (inForm) return inForm.click();
    const b = [...document.querySelectorAll('button')].find(b => REJECT.test((b.getAttribute('aria-label') || b.textContent || '').trim()));
    if (b) b.click();
  };
  setInterval(() => {
    refuse();
    const v = document.querySelector('video');
    if (window.__fmAlone && v && v.ended) document.querySelector('.ytp-autonav-endscreen-upnext-cancel-button')?.click();
    if (v && v.paused && !v.ended && !window.__fmHold && v.readyState > 1) v.play().catch(() => {});
    report();
  }, 700);
})();"#;

#[derive(Deserialize, Default, Clone, Debug)]
struct Report {
    #[serde(default)]
    p: bool,
    #[serde(default)]
    t: u64,
    #[serde(default)]
    t_ms: u64,
    #[serde(default)]
    dur_ms: u64,
    #[serde(default)]
    ad: bool,
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    /// The subtitle shown on the video now, when FoolMoon asked for subtitles.
    #[serde(default)]
    cap: String,
    /// The user paused it themselves.
    #[serde(default)]
    hand: bool,
}

/// What the player does this moment, for listening along with a friend.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Here {
    pub id: String,
    pub playing: bool,
    pub pos: u64,
    pub dur: u64,
    pub ad: bool,
    pub held: bool,
}

pub fn here() -> Option<Here> {
    let guard = STATE.guard();
    // a page that stands still has nothing new to say, and says nothing
    let (r, at) = guard.as_ref().filter(|(r, at)| !r.p || at.elapsed() < Duration::from_secs(5))?;
    let id = r.url.parse::<tauri::Url>().ok().and_then(|u| u.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string())).unwrap_or_default();
    let gone = if r.p { at.elapsed().as_millis() as u64 } else { 0 };
    Some(Here { id, playing: r.p, pos: r.t_ms + gone, dur: r.dur_ms, ad: r.ad, held: r.hand })
}

/// The page's latest report and when it came. Kept until the player closes or opens another page:
/// a page left paused in the hidden window may report rarely, and still is FoolMoon's.
static STATE: Mutex<Option<(Report, Instant)>> = Mutex::new(None);
/// The subtitle last passed on to the notch.
static CAP: Mutex<String> = Mutex::new(String::new());

/// A subtitle as a lyric line: sound notes ("[Müzik]", "[Music]", "♪") taken out, so a stretch
/// with no words shows nothing rather than a label.
pub(crate) fn caption_line(raw: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in raw.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            '♪' | '♫' | '♬' => {}
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tr() -> bool {
    crate::tools::tr()
}
fn t(a: &str, b: &str) -> String {
    if tr() { a.into() } else { b.into() }
}

/// The page's latest report, if it is recent: whether it plays, where, and if an advert shows.
fn report() -> Option<Report> {
    STATE.guard().as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(5)).map(|(r, _)| r.clone())
}

/// Real playback position, total video duration and timestamp (all in ms) from FoolMoon's own
/// player, when a fresh non-ad report with a known duration is available.
pub(crate) fn timing() -> Option<(u64, u64, u64)> {
    let guard = STATE.guard();
    let (r, at) = guard.as_ref()?;
    if r.ad || at.elapsed() >= Duration::from_secs(5) || r.dur_ms == 0 {
        return None;
    }
    let pos = if r.t_ms > 0 { r.t_ms } else { r.t * 1000 }.min(r.dur_ms);
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let at_unix = now_unix.saturating_sub(at.elapsed().as_millis() as u64);
    Some((pos, r.dur_ms, at_unix))
}

/// The page's latest report however old, while the player is open: which song it holds.
fn last() -> Option<Report> {
    STATE.guard().as_ref().map(|(r, _)| r.clone())
}

/// Takes the page's report. Returns the subtitle when it changed, for the notch.
fn on_title(title: &str) -> Option<String> {
    let r = title.strip_prefix("fm:").and_then(|j| serde_json::from_str::<Report>(j).ok())?;
    let cap = if r.ad { String::new() } else { caption_line(&r.cap) };
    *STATE.guard() = Some((r, Instant::now()));
    let mut last = CAP.guard();
    (*last != cap).then(|| {
        *last = cap.clone();
        cap
    })
}

/// Shows the video's subtitles (in the player and as lyrics in the notch), or stops showing them.
pub fn captions(app: &AppHandle, on: bool) -> bool {
    let Some(w) = window(app) else { return false };
    w.eval(format!("window.__fmCaps={on}")).is_ok()
}

/// The pages the player may show: YouTube and the consent pages in front of it.
fn allowed(url: &tauri::Url) -> bool {
    if url.scheme() == "about" || url.scheme() == "blob" {
        return true;
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    // Google's sign-in goes through accounts.google.<country> and a few account pages too
    let account = host.starts_with("accounts.google.") || host == "myaccount.google.com" || host == "gds.google.com" || (host == "www.google.com" && url.path().starts_with("/accounts"));
    url.scheme() == "https" && (host == "youtube.com" || host.ends_with(".youtube.com") || host == "consent.google.com" || account)
}

/// A link that leads away from YouTube opens in the user's browser, and only while they are
/// looking at the player: an advert clicked by a script in the hidden window opens nothing.
fn outside(url: &tauri::Url) {
    let shown = VISIBLE.load(std::sync::atomic::Ordering::Relaxed);
    if shown && (url.scheme() == "https" || url.scheme() == "http") {
        let _ = crate::shell::open_web(url.as_str());
    }
}

static VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Opens `url` in the player, making the hidden window the first time.
fn open(app: &AppHandle, url: &str) -> Result<(), String> {
    crate::veil::shut()?;
    let parsed: tauri::Url = url.parse().map_err(|e| format!("{e}"))?;
    *STATE.guard() = None;
    if let Some(w) = window(app) {
        return w.navigate(parsed).map_err(|e| e.to_string());
    }
    // its own profile, so its cookies and the no-click playback stay apart from the app's pages
    let data = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("player");
    tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::External(parsed))
        .title("FoolMoon Player")
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .inner_size(960.0, 600.0)
        .data_directory(data)
        // a hidden page's timers are slowed to once a minute, so a paused song would stop
        // reporting and no longer be known as FoolMoon's
        .additional_browser_args("--autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding --disable-features=msWebOOUI,msPdfOOUI")
        .initialization_script(SCRIPT)
        .on_navigation(|url| {
            let ok = allowed(url);
            if !ok {
                outside(url);
            }
            ok
        })
        .on_new_window(|url, _| {
            outside(&url);
            tauri::webview::NewWindowResponse::Deny
        })
        .on_document_title_changed(|w, title| {
            if let Some(cap) = on_title(&title) {
                use tauri::Emitter;
                let _ = w.emit("media-caption", cap);
            }
        })
        .build()
        .map(|w| {
            // Closing the window the user opened to look at it hides it again; the music plays on.
            let w2 = w.clone();
            w.on_window_event(move |e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    VISIBLE.store(false, std::sync::atomic::Ordering::Relaxed);
                    let _ = w2.hide();
                    let _ = w2.set_skip_taskbar(true);
                }
            });
        })
        .map_err(|e| e.to_string())
}

/// Shows the background player's window, so the user can see the video, pick another song or
/// another mix there. Closing it hides it again and the music keeps playing.
pub fn show(app: &AppHandle) -> bool {
    let Some(w) = window(app) else { return false };
    VISIBLE.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = w.set_skip_taskbar(false);
    let _ = w.unminimize();
    let _ = w.center();
    let _ = w.show();
    let _ = w.set_focus();
    true
}

/// Starts a specific YouTube video id in FoolMoon's own background player (with radio mix when `music`).
pub fn start_id(app: &AppHandle, id: &str, music: bool) -> Result<(), String> {
    if crate::media::now().is_some_and(|m| m.playing && !is_ours(&m.app)) {
        let _ = crate::media::control("play-pause", None);
    }
    let url = if music {
        format!("https://www.youtube.com/watch?v={id}&list=RD{id}")
    } else {
        format!("https://www.youtube.com/watch?v={id}")
    };
    open(app, &url)
}

/// Opens a video at a place in it, with nothing after it, for listening along with a friend.
pub fn start_at(app: &AppHandle, id: &str, secs: u64) -> Result<(), String> {
    if crate::media::now().is_some_and(|m| m.playing && !is_ours(&m.app)) {
        let _ = crate::media::control("play-pause", None);
    }
    open(app, &format!("https://www.youtube.com/watch?v={id}&t={secs}s&fm=along"))
}

/// Pauses or goes on because the friend did; a pause of the user's own stays theirs.
pub fn still(app: &AppHandle, on: bool) -> bool {
    let Some(w) = window(app) else { return false };
    let act = if on { "pause()" } else { "play()?.catch(()=>{})" };
    w.eval(format!("window.__fmHold={on};window.__fmHand=false;document.querySelector('video')?.{act}")).is_ok()
}

/// A little faster or slower until it is level with the friend's; 1.0 is as it was made.
pub fn rate(app: &AppHandle, r: f64) -> bool {
    let Some(w) = window(app) else { return false };
    w.eval(format!("(()=>{{const v=document.querySelector('video');if(v)v.playbackRate={r}}})()")).is_ok()
}

/// The friend is not followed any more: the player is the user's own again.
pub fn own(app: &AppHandle) -> bool {
    window(app).is_some_and(|w| w.eval("window.__fmAlone=false;(()=>{const v=document.querySelector('video');if(v)v.playbackRate=1})()").is_ok())
}

/// Plays the first YouTube match for `query`, followed by a mix of similar songs, and waits until
/// it really plays. Whatever else was playing is paused first.
pub fn play(app: &AppHandle, query: &str) -> Result<String, String> {
    let (id, title) = crate::tools::youtube_find(query)?;
    if crate::media::now().is_some_and(|m| m.playing && !is_ours(&m.app)) {
        let _ = crate::media::control("play-pause", None);
    }
    open(app, &format!("https://www.youtube.com/watch?v={id}&list=RD{id}"))?;
    let t0 = Instant::now();
    let mut ad: Option<Instant> = None;
    let mut nudged = false;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if crate::moon::cancelled() {
            stop(app);
            return Err(t("Durduruldu.", "Stopped."));
        }
        let r = report();
        if let Some(r) = r.as_ref().filter(|r| r.url.contains(&id)) {
            if r.p && !r.ad && r.t >= 1 {
                let shown = if r.title.is_empty() { &title } else { &r.title };
                return Ok(t(&format!("Çalıyor: {shown}. FoolMoon’un kendi oynatıcısında arka planda çalıyor; benzer şarkılar arkasından gelecek."), &format!("Playing: {shown}. It plays in FoolMoon's own background player, with similar songs after it.")));
            }
            if r.ad && r.p {
                // an advert plays first: say so honestly instead of waiting it out
                let since = *ad.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(6) {
                    return Ok(t(&format!("“{title}” sırada: önce YouTube reklamı oynuyor. Reklam bitince şarkı kendiliğinden başlayacak; tıklamaya gerek yok."), &format!("“{title}” is queued: a YouTube advert plays first. The song starts by itself once it ends; no click needed.")));
                }
            }
            if !r.p && !r.ad && !nudged && t0.elapsed() > Duration::from_secs(6) {
                nudged = true;
                control(app, "play");
            }
        }
        if t0.elapsed() > Duration::from_secs(25) {
            return Err(if r.is_none() {
                t("Oynatıcı sayfası açılmadı (internet bağlantısını kontrol et).", "The player page did not open (check the internet connection).")
            } else {
                t(&format!("“{title}” açıldı ama çalmaya başlamadı."), &format!("“{title}” opened but did not start playing."))
            }
            .to_string());
        }
    }
}

/// Is the background player showing an advert? (It is not a song the user chose.)
pub fn in_ad() -> bool {
    report().is_some_and(|r| r.ad)
}

/// The song waiting behind an advert, while one plays.
pub fn ad_song() -> Option<String> {
    report().filter(|r| r.ad && !r.title.is_empty()).map(|r| r.title)
}

/// Opens the player on YouTube's sign-in page, for the user to sign in once. The player keeps
/// its own browser profile, so the sign-in stays (no adverts with Premium, their own mixes).
pub fn sign_in(app: &AppHandle) -> Result<(), String> {
    open(app, "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F")?;
    show(app);
    Ok(())
}

/// Is this media session FoolMoon's own player? (WebView2 plays under the app's process.) Other
/// apps are built on WebView2 too, so a WebView2 session counts only while the player runs.
pub fn is_ours(app: &str) -> bool {
    let a = app.to_lowercase();
    a.contains("foolmoon") || (a.contains("webview") && last().is_some())
}

/// Is this track, as Windows' media controls show it, the one in the background player? Its
/// session can carry a hashed app id, so the song's title is compared too.
pub fn shows(app: &str, title: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    is_ours(app)
        || last().is_some_and(|r| {
            let (a, b) = (norm(&r.title), norm(title));
            !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
        })
}

/// Play, pause, next or stop the background player.
pub fn control(app: &AppHandle, action: &str) -> bool {
    let Some(w) = window(app) else { return false };
    let js = match action {
        "play" => "window.__fmHold=window.__fmHand=false;document.querySelector('video')?.play()",
        "pause" => "window.__fmHold=window.__fmHand=true;document.querySelector('video')?.pause()",
        "play-pause" => "(()=>{const v=document.querySelector('video');if(!v)return;window.__fmHold=window.__fmHand=!v.paused;v.paused?v.play():v.pause()})()",
        "next" => "document.querySelector('.ytp-next-button')?.click()",
        "previous" => "(()=>{const b=document.querySelector('.ytp-prev-button');b&&b.offsetParent?b.click():history.back()})()",
        "stop" => {
            stop(app);
            return true;
        }
        _ => return false,
    };
    w.eval(js).is_ok()
}

/// Jumps to `ms` in the background player's song (a lyric line or the progress bar was clicked).
pub fn seek(app: &AppHandle, ms: u64) -> bool {
    let Some(w) = window(app) else { return false };
    w.eval(format!("(()=>{{const v=document.querySelector('video');if(v)v.currentTime={}}})()", ms as f64 / 1000.0)).is_ok()
}

/// Closes the player (and its memory) altogether.
pub fn stop(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.destroy();
    }
    VISIBLE.store(false, std::sync::atomic::Ordering::Relaxed);
    *STATE.guard() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_page_report() {
        let _ = on_title("Some song - YouTube");
        let _ = on_title(r#"fm:{"p":true,"t":12,"d":200,"ad":false,"title":"Şarkı","url":"https://www.youtube.com/watch?v=abc"}"#);
        let r = report().unwrap();
        assert!(r.p && r.t == 12 && r.title == "Şarkı");
        assert!(is_ours("msedgewebview2.exe") && !is_ours("Spotify.exe"));
        a_paused_song_stays_known_as_the_players_own();
    }

    /// The report is one for the whole app, so this runs in the same test as the reading.
    fn a_paused_song_stays_known_as_the_players_own() {
        let _ = on_title(r#"fm:{"p":false,"t":80,"ad":false,"title":"Gel Gör Beni Aşk Neyledi","url":"https://www.youtube.com/watch?v=xyz"}"#);
        if let Some((_, at)) = STATE.guard().as_mut() {
            *at = Instant::now() - Duration::from_secs(120);
        }
        assert!(report().is_none(), "too old to say whether it plays");
        assert!(shows("308046B0AF4A39CB", "Gel Gör Beni Aşk Neyledi"), "but still the player's song");
        assert!(!shows("Spotify.exe", "Another Song"));
    }

    #[test]
    fn the_page_says_which_song_and_where() {
        // not through STATE: the report is one for the whole app and other tests use it
        let r: Report = serde_json::from_str(r#"{"p":true,"t_ms":12500,"dur_ms":200000,"url":"https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3s&fm=along","hand":true}"#).unwrap();
        assert!(r.hand && r.t_ms == 12_500);
        assert!(SCRIPT.contains("hand: !!window.__fmHand") && SCRIPT.contains("fm=along"));
    }

    #[test]
    fn subtitles_become_lyric_lines() {
        assert_eq!(caption_line("[Müzik]"), "");
        assert_eq!(caption_line("♪ Gel gör beni ♪"), "Gel gör beni");
        assert_eq!(caption_line("[Music]  hello   there (laughs)"), "hello there");
    }

    #[test]
    fn stays_on_youtube() {
        let ok = |u: &str| allowed(&u.parse().unwrap());
        assert!(ok("https://www.youtube.com/watch?v=abc"));
        assert!(ok("https://consent.youtube.com/m?continue=x"));
        assert!(ok("https://consent.google.com/ml"));
        assert!(!ok("https://evil.example/youtube.com"));
        assert!(!ok("https://youtube.com.evil.example/"));
        assert!(!ok("http://www.youtube.com/"));
        assert!(!ok("file:///C:/Windows/notepad.exe"));
    }
}
