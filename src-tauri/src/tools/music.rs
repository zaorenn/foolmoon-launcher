//! Music and video: Spotify, YouTube in the browser, and the media keys.

use super::*;

/// Opens a Spotify search in the Spotify app. Spotify starts nothing by itself from a search, so
/// the answer tells the model what is left to do (sign in, press play) instead of claiming music.
pub(super) fn spotify(query: &str) -> Result<String, String> {
    let installed = crate::moon::app().and_then(|app| app.try_state::<Arc<crate::apps::Apps>>()).is_some_and(|apps| apps.find("Spotify").is_some()) || which("spotify").is_some();
    if !installed {
        return Err(t(
            "Spotify bu bilgisayarda kurulu değil. Şarkıyı play_music ile (app=auto) kullanıcının seçtiği yerde çalabilirsin ya da Spotify’ı Microsoft Store’dan kurmayı önerebilirsin.",
            "Spotify is not installed on this PC. You can play the song with play_music (app=auto), where the user chose, or suggest installing Spotify from the Microsoft Store.",
        ));
    }
    crate::shell::open(&format!("spotify:search:{}", enc(query).replace('+', "%20")), "open")?;
    std::thread::sleep(Duration::from_secs(3));
    let title = crate::procs::windows().into_iter().find(|w| w.exe.fold().contains("spotify")).map(|w| w.title).unwrap_or_default();
    let note = if title.is_empty() { t("Spotify penceresi henüz görünmüyor.", "The Spotify window is not showing yet.") } else { t(&format!("Spotify penceresi: “{title}”."), &format!("Spotify window: “{title}”.")) };
    Ok(t(
        &format!("Spotify’da “{query}” araması açıldı, ama Spotify aramadan kendiliğinden çalmaz: henüz çalmıyor. {note} Şimdi look_at_screen ile bak. Giriş ekranı varsa wait_for_user ile kullanıcının giriş yapmasını bekle; sonra ilk şarkıya çift tıkla ve çalıp çalmadığını kontrol et. Kullanıcı istemezse play_music app=auto ile FoolMoon’un oynatıcısında çal."),
        &format!("A Spotify search for “{query}” is open, but Spotify does not play from a search by itself: nothing plays yet. {note} Look at the screen now. If it shows a sign-in page, use wait_for_user until the user has signed in; then double-click the first song and check that it plays. If the user prefers, play it in FoolMoon's player with play_music app=auto."),
    ))
}

/// The first YouTube video for a search: its id and title.
pub(crate) fn youtube_find(query: &str) -> Result<(String, String), String> {
    if query.is_empty() {
        return Err(t("Ne oynatayım?", "What should I play?"));
    }
    let html = get_text(&format!("https://www.youtube.com/results?search_query={}", enc(query)))?;
    let key = "\"videoId\":\"";
    let mut from = 0;
    let (id, at) = loop {
        let i = html[from..].find(key).map(|i| from + i + key.len()).ok_or_else(|| t("YouTube'da sonuç bulunamadı.", "No YouTube results."))?;
        let id: String = html[i..].chars().take(11).collect();
        if id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            break (id, i);
        }
        from = i;
    };
    let mut end = (at + 4000).min(html.len());
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let title = Some(&html[at..end])
        .and_then(|win| {
            let k = "\"title\":{\"runs\":[{\"text\":\"";
            let j = win.find(k)? + k.len();
            let rest = &win[j..];
            let mut close = None;
            let mut esc = false;
            for (i, c) in rest.char_indices() {
                if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { close = Some(i); break; }
            }
            serde_json::from_str::<String>(&format!("\"{}\"", &rest[..close?])).ok()
        })
        .unwrap_or_default();
    Ok((id, title))
}

/// Music in a new tab of the user's own browser, behind what they are doing: the first match with
/// YouTube's mix of similar songs after it. Whatever else plays is paused first.
pub(super) fn browser_music(query: &str, browser: &str) -> Result<String, String> {
    let (id, title) = youtube_find(query)?;
    if let Some(m) = crate::media::now().filter(|m| m.playing) {
        match crate::moon::app() {
            Some(app) if crate::player::shows(&m.app, &m.title) => {
                crate::player::control(app, "pause");
            }
            _ => {
                let _ = crate::media::control("play-pause", None);
            }
        }
    }
    let before = crate::media::front_window();
    let opened = open_in(&format!("https://www.youtube.com/watch?v={id}&list=RD{id}"), browser, false)?;
    let shown = if title.is_empty() { query } else { &title };
    if crate::media::play_behind(&title, before) {
        Ok(t(&format!("Çalıyor: {shown}. Tarayıcında yeni bir sekmede, arka planda çalıyor; benzer şarkılar arkasından gelecek."), &format!("Playing: {shown}. It plays in a new tab of the browser, in the background, with similar songs after it.")))
    } else {
        Ok(t(
            &format!("{opened}. Ama tarayıcı “{shown}” şarkısını kendiliğinden başlatmadı: kullanıcının sekmede oynat’a basması gerekiyor."),
            &format!("{opened}. But the browser did not start “{shown}” by itself: the user needs to press play in that tab."),
        ))
    }
}

/// A video found for the user without opening it: shown in the chat, where they can play it.
pub(super) fn youtube_found(query: &str) -> Result<String, String> {
    let (id, title) = youtube_find(query)?;
    let url = format!("https://www.youtube.com/watch?v={id}");
    crate::cards::video(&id, &title);
    Ok(t(&format!("YouTube'da bulundu (tarayıcıda açılmadı; kullanıcı izlemek istemedi): {title} {url}"), &format!("Found on YouTube (not opened in the browser; the user did not ask to watch it): {title} {url}")))
}

pub(super) fn youtube(query: &str, browser: &str, private: bool) -> Result<String, String> {
    let (id, title) = youtube_find(query)?;
    let url = format!("https://www.youtube.com/watch?v={id}");
    open_in(&url, browser, private)?;
    crate::cards::video(&id, &title);
    if title.is_empty() {
        return Ok(t(&format!("Açıldı: {url}"), &format!("Opened {url}")));
    }
    // Opening is not playing: browsers block autoplay, so check it really started.
    if crate::media::ensure_playing(&title) {
        Ok(t(&format!("Oynatılıyor: {title}"), &format!("Playing: {title}")))
    } else {
        Ok(t(
            &format!("YouTube'da açıldı ama tarayıcı kendiliğinden başlatmadı: {title}. Kullanıcının oynat'a basması gerekiyor."),
            &format!("Opened on YouTube, but the browser did not start it by itself: {title}. The user needs to press play."),
        ))
    }
}

pub(crate) fn media(action: &str, percent: Option<f64>) -> Result<String, String> {
    match action {
        "set-volume" => {
            let p = percent.ok_or_else(|| t("Yüzde gerekli.", "A percentage is needed."))?.clamp(0.0, 100.0) as u32;
            crate::system::set_volume(p)?;
            Ok(t(&format!("Ses %{p}."), &format!("Volume {p}%.")))
        }
        "get-volume" => {
            let (v, m) = crate::system::volume()?;
            Ok(if m { t(&format!("Ses kapalı (seviye %{v})."), &format!("Muted (level {v}%).")) } else { t(&format!("Ses %{v}."), &format!("Volume {v}%.")) })
        }
        "mute" => crate::system::set_mute(true).map(|_| t("Ses kapatıldı.", "Muted.")),
        "unmute" => crate::system::set_mute(false).map(|_| t("Ses açıldı.", "Unmuted.")),
        "volume-up" | "volume-down" => {
            let (v, _) = crate::system::volume()?;
            let step = percent.unwrap_or(10.0).clamp(1.0, 100.0) as i64;
            let nv = (v as i64 + if action == "volume-up" { step } else { -step }).clamp(0, 100) as u32;
            crate::system::set_volume(nv)?;
            Ok(t(&format!("Ses %{nv}."), &format!("Volume {nv}%.")))
        }
        // Through Windows' media controls, so it reaches a browser tab too, and never a toggle:
        // with nothing playing, the play/pause key would start something.
        "pause" | "stop" => {
            let paused = crate::media::pause_playing();
            if paused.is_empty() {
                return Ok(t("Çalan bir şey yok; hiçbir şey durdurulmadı.", "Nothing is playing, so nothing was paused."));
            }
            let list = paused.join(", ");
            Ok(t(&format!("Duraklatıldı: {list}. Başka bir şey başlatılmadı."), &format!("Paused: {list}. Nothing else was started.")))
        }
        "play" => {
            if crate::media::now().is_some_and(|m| crate::player::shows(&m.app, &m.title)) && crate::moon::app().is_some_and(|app| crate::player::control(app, "play")) {
                return Ok(t("Devam ediyor.", "Playing again."));
            }
            crate::media::control("play", None).map(|_| t("Devam ediyor.", "Playing again."))
        }
        // FoolMoon's own player takes the keys while it is what plays
        "play-pause" | "next" | "previous" if crate::media::now().is_none_or(|m| crate::player::shows(&m.app, &m.title)) && crate::moon::app().is_some_and(|app| crate::player::control(app, action)) => Ok(t("Tamam.", "Done.")),
        other => crate::system::media_key(other).map(|_| t("Tamam.", "Done.")),
    }
}
