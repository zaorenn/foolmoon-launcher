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

#[derive(Clone, Debug, serde::Serialize, PartialEq, Eq)]
pub(crate) struct YtVideo {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) channel: String,
    pub(crate) duration: String,
    pub(crate) views: String,
    pub(crate) thumb: String,
}

pub(crate) fn valid_yt_id(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn yt_text(v: &Value) -> String {
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    if let Some(runs) = v.get("runs").and_then(|x| x.as_array()) {
        return runs.iter().filter_map(|r| r.get("text").and_then(|t| t.as_str())).collect::<String>();
    }
    String::new()
}

fn collect_yt_videos(v: &Value, out: &mut Vec<YtVideo>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match v {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer").and_then(|x| x.as_object()) {
                let id = vr.get("videoId").and_then(|x| x.as_str()).unwrap_or_default();
                if valid_yt_id(id) && !out.iter().any(|x| x.id == id) {
                    let title = vr.get("title").map(yt_text).unwrap_or_default();
                    let channel = vr
                        .get("ownerText")
                        .or_else(|| vr.get("longBylineText"))
                        .or_else(|| vr.get("shortBylineText"))
                        .map(yt_text)
                        .unwrap_or_default();
                    let mut duration = vr.get("lengthText").map(yt_text).unwrap_or_default();
                    if duration.is_empty() {
                        if let Some(badges) = vr.get("badges").and_then(|x| x.as_array()) {
                            let live = badges.iter().any(|b| {
                                b.pointer("/metadataBadgeRenderer/style")
                                    .and_then(|s| s.as_str())
                                    .is_some_and(|s| s.contains("LIVE"))
                            });
                            if live {
                                duration = if tr() { "CANLI".into() } else { "LIVE".into() };
                            }
                        }
                    }
                    let views = vr
                        .get("shortViewCountText")
                        .or_else(|| vr.get("viewCountText"))
                        .map(yt_text)
                        .unwrap_or_default();
                    if !title.is_empty() {
                        out.push(YtVideo {
                            id: id.to_string(),
                            title,
                            channel,
                            duration,
                            views,
                            thumb: String::new(),
                        });
                        if out.len() >= limit {
                            return;
                        }
                    }
                }
            }
            for child in map.values() {
                collect_yt_videos(child, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_yt_videos(child, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn parse_yt_search_html(html: &str, limit: usize) -> Vec<YtVideo> {
    let mut out = Vec::new();
    for marker in ["var ytInitialData = ", "window[\"ytInitialData\"] = ", "ytInitialData = "] {
        if let Some(pos) = html.find(marker) {
            let slice = &html[pos + marker.len()..];
            let mut de = serde_json::Deserializer::from_str(slice).into_iter::<Value>();
            if let Some(Ok(data)) = de.next() {
                let root = data.pointer("/contents/twoColumnSearchResultsRenderer/primaryContents").unwrap_or(&data);
                collect_yt_videos(root, &mut out, limit);
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }
    // Fallback scanner when YouTube changes the outer wrapper format.
    let key = "\"videoId\":\"";
    let mut from = 0;
    while out.len() < limit {
        let Some(i) = html[from..].find(key).map(|k| from + k + key.len()) else { break };
        let id: String = html[i..].chars().take(11).collect();
        from = i;
        if !valid_yt_id(&id) || out.iter().any(|x| x.id == id) {
            continue;
        }
        let mut end = (i + 4000).min(html.len());
        while !html.is_char_boundary(end) {
            end -= 1;
        }
        let title = Some(&html[i..end])
            .and_then(|win| {
                let k = "\"title\":{\"runs\":[{\"text\":\"";
                let j = win.find(k)? + k.len();
                let rest = &win[j..];
                let mut close = None;
                let mut esc = false;
                for (idx, c) in rest.char_indices() {
                    if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { close = Some(idx); break; }
                }
                serde_json::from_str::<String>(&format!("\"{}\"", &rest[..close?])).ok()
            })
            .unwrap_or_default();
        if !title.is_empty() {
            out.push(YtVideo { id, title, channel: String::new(), duration: String::new(), views: String::new(), thumb: String::new() });
        }
    }
    out
}

/// Fetches up to `limit` YouTube video results for `query`, cached in memory for 5 minutes.
pub(crate) fn youtube_search_list(query: &str, limit: usize) -> Result<Vec<YtVideo>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err(t("Ne oynatayım?", "What should I play?"));
    }
    let lim = limit.clamp(1, 10);
    let cache_key = format!("{}|{lim}|{}", q.fold(), if tr() { "tr" } else { "en" });
    type Found = HashMap<String, (Instant, Vec<YtVideo>)>;
    static CACHE: OnceLock<Mutex<Found>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((at, list)) = cache.guard().get(&cache_key) {
        if at.elapsed() < Duration::from_secs(300) {
            return Ok(list.clone());
        }
    }
    let hl = if tr() { "tr" } else { "en" };
    let html = get_text(&format!("https://www.youtube.com/results?search_query={}&hl={hl}", enc(q)))?;
    let list = parse_yt_search_html(&html, lim);
    if list.is_empty() {
        return Err(t("YouTube'da sonuç bulunamadı.", "No YouTube results."));
    }
    {
        let mut c = cache.guard();
        if c.len() > 64 {
            c.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(300));
            if c.len() > 64 {
                c.clear();
            }
        }
        c.insert(cache_key, (Instant::now(), list.clone()));
    }
    Ok(list)
}

/// Downloads a YouTube video's medium thumbnail and returns it as a base64 JPEG data URL
/// (the launcher CSP allows `data:` images, not remote HTTPS hosts).
pub(crate) fn youtube_thumb_data(id: &str) -> Option<String> {
    if !valid_yt_id(id) {
        return None;
    }
    static THUMBS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let thumbs = THUMBS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = thumbs.guard().get(id) {
        return Some(hit.clone());
    }
    let url = format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
    let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate)
        .timeout_global(Some(Duration::from_secs(4)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut r = agent.get(&url).header("User-Agent", UA).call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    let bytes = r.body_mut().with_config().limit(256 * 1024).read_to_vec().ok()?;
    if bytes.is_empty() {
        return None;
    }
    let data = crate::icons::data_url_as("image/jpeg", &bytes);
    let mut t = thumbs.guard();
    if t.len() > 120 {
        t.clear();
    }
    t.insert(id.to_string(), data.clone());
    Some(data)
}

/// The first YouTube video for a search: its id and title.
pub(crate) fn youtube_find(query: &str) -> Result<(String, String), String> {
    let first = youtube_search_list(query, 1)?
        .into_iter()
        .next()
        .ok_or_else(|| t("YouTube'da sonuç bulunamadı.", "No YouTube results."))?;
    Ok((first.id, first.title))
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

/// Lists where the sound can come out, or moves it to the one asked for.
pub(super) fn outputs(want: Option<&str>) -> Result<String, String> {
    let all = crate::outputs::list()?;
    let names = all.iter().map(|o| if o.on { format!("- {} {}", o.name, t("(şu an buradan)", "(in use now)")) } else { format!("- {}", o.name) }).collect::<Vec<_>>().join("\n");
    let Some(want) = want else { return Ok(format!("{}\n{names}", t("Ses çıkışları:", "Sound outputs:"))) };
    let Some(o) = crate::outputs::meant(&all, want) else {
        return Err(format!("{}\n{names}", t(&format!("“{want}” diye bir ses çıkışı yok. Olanlar:"), &format!("There is no sound output called “{want}”. These are here:"))));
    };
    crate::outputs::choose(&o.id)?;
    Ok(t(&format!("Ses artık buradan geliyor: {}.", o.name), &format!("The sound now comes from {}.", o.name)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yt_initial_data_results() {
        let sample = r#"<script>var ytInitialData = {"contents":{"twoColumnSearchResultsRenderer":{"primaryContents":{"sectionListRenderer":{"contents":[{"itemSectionRenderer":{"contents":[{"videoRenderer":{"videoId":"dQw4w9WgXcQ","title":{"runs":[{"text":"Test "},{"text":"Şarkı"}]},"ownerText":{"runs":[{"text":"Sanatçı"}]},"lengthText":{"simpleText":"3:32"},"shortViewCountText":{"simpleText":"1,2 Mn görüntüleme"}}}]}}]}}}}};</script>"#;
        let list = parse_yt_search_html(sample, 5);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "dQw4w9WgXcQ");
        assert_eq!(list[0].title, "Test Şarkı");
        assert_eq!(list[0].channel, "Sanatçı");
        assert_eq!(list[0].duration, "3:32");
        assert_eq!(list[0].views, "1,2 Mn görüntüleme");
    }

    #[test]
    fn falls_back_to_video_id_scanner() {
        let sample = r#"{"videoId":"abcdefghijk","title":{"runs":[{"text":"Yedek Başlık"}]}}"#;
        let list = parse_yt_search_html(sample, 5);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "abcdefghijk");
        assert_eq!(list[0].title, "Yedek Başlık");
    }
}
