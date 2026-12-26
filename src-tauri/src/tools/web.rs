//! The web: fetching pages and reading their text, search addresses, and the weather.

use super::*;

pub(crate) const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

/// URL-encodes a query (spaces as +).
pub fn enc(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub(super) fn http() -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(12))).http_status_as_error(false).build().into()
}

/// A request that went nowhere, in words a person can act on (the weather panel shows it as it
/// is); the technical reason stays at the end for the logs and the model.
pub fn unreached(e: ureq::Error) -> String {
    match e {
        _ if crate::veil::closed() => crate::veil::words(),
        ureq::Error::Timeout(_) => t("Sunucu zamanında cevap vermedi. Bağlantını kontrol edip yeniden dene.", "The server didn't answer in time. Check the connection and try again."),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
            t(&format!("İnternete ulaşılamadı. Bağlantını kontrol edip yeniden dene ({e})."), &format!("Couldn't reach the internet. Check the connection and try again ({e})."))
        }
        e => e.to_string(),
    }
}

pub(super) fn get_text(url: &str) -> Result<String, String> {
    text_of(http(), url)
}
/// The same for an address someone else may have written: only what is on the public internet, wherever it redirects to.
pub(super) fn get_public(url: &str) -> Result<String, String> {
    crate::cards::allowed(url).map_err(|_| t("Bu adres internette değil (bu bilgisayar ya da ev ağı); sayfa okuma yalnız internetteki adresler için.", "That address is not on the internet (this PC or the home network); pages are read from the internet only."))?;
    text_of(crate::cards::public_agent(Duration::from_secs(12), 8), url)
}
fn text_of(agent: ureq::Agent, url: &str) -> Result<String, String> {
    let mut r = agent.get(url).header("User-Agent", UA).header("Accept-Language", if tr() { "tr-TR,tr;q=0.9,en;q=0.8" } else { "en-US,en;q=0.9" }).call().map_err(unreached)?;
    let code = r.status().as_u16();
    if code != 200 {
        return Err(refusal(code));
    }
    body_text(&mut r, 8 << 20)
}

/// A page that would not be read, in words that say what to do next. 202, 403, 429 and 503
/// are mostly a site's guard against programs (a puzzle for a person, a limit), not a page that
/// is missing: another source is read instead.
pub(super) fn refusal(code: u16) -> String {
    match code {
        202 | 403 | 429 | 503 => t(
            &format!("Bu site sayfasını programların okumasına izin vermiyor (HTTP {code}); başka bir kaynağı oku."),
            &format!("This site doesn't let programs read its pages (HTTP {code}); read another source."),
        ),
        404 | 410 => t(&format!("Sayfa bulunamadı (HTTP {code})."), &format!("The page is not there (HTTP {code}).")),
        _ => t(&format!("Sunucu isteği geri çevirdi (HTTP {code})."), &format!("The server turned the request down (HTTP {code}).")),
    }
}

/// A response's text in the charset it was sent in: its Content-Type's, else the page's own
/// `<meta charset>`. Read as UTF-8 alone, a page in windows-1254 failed to read at all.
pub(super) fn body_text(r: &mut ureq::http::Response<ureq::Body>, limit: u64) -> Result<String, String> {
    let header = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let bytes = r.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())?;
    Ok(crate::text::decode(&bytes, charset_of(&header, &bytes).as_deref()))
}

/// The charset a response names: in its Content-Type, or in a `<meta>` near the top of the page.
fn charset_of(content_type: &str, body: &[u8]) -> Option<String> {
    let after = |s: &str| {
        let low = s.to_ascii_lowercase();
        let i = low.find("charset=")? + 8;
        let v: String = low[i..].trim_start_matches(['"', '\'']).chars().take_while(|c| c.is_ascii_alphanumeric() || "-_:.".contains(*c)).collect();
        (!v.is_empty()).then_some(v)
    };
    after(content_type).or_else(|| after(&String::from_utf8_lossy(&body[..body.len().min(4096)])))
}

pub(crate) fn get_json(url: &str) -> Result<Value, String> {
    serde_json::from_str(&get_text(url)?).map_err(|e| e.to_string())
}

/// The pages of Settings, as the settings window names its tabs.
pub(super) const SETTINGS_PAGES: &[&str] = &["general", "market", "luna", "look", "notch", "dock", "widgets", "windows", "notices", "moon", "speech", "voice", "cmds", "links", "devices", "call", "keys", "search", "comps", "privacy", "account", "trophies", "guide", "about"];

/// A page of Settings as its tab is titled ("" for a page that does not exist).
pub(crate) fn page_name(page: &str, tr: bool) -> &'static str {
    let (a, b) = match page {
        "general" => ("Ana sayfa", "Home"),
        "market" => ("Keşfet", "Discover"),
        "luna" => ("Luna", "Luna"),
        "look" => ("Görünüm", "Appearance"),
        "notch" => ("Notch", "Notch"),
        "dock" => ("Görev çubuğu", "Taskbar"),
        "widgets" => ("Widget'lar", "Widgets"),
        "notices" => ("Bildirimler", "Notifications"),
        "moon" => ("MoonAgent", "MoonAgent"),
        "links" => ("Bağlantılar", "Connections"),
        "devices" => ("Cihazlar", "Devices"),
        "call" => ("MoonCall", "MoonCall"),
        "speech" => ("Konuşma", "Speech"),
        "voice" => ("Dikte", "Dictation"),
        "cmds" => ("Ses komutları", "Voice commands"),
        "comps" => ("Bileşenler", "Components"),
        "keys" => ("Kısayollar", "Shortcuts"),
        "windows" => ("Pencereler", "Windows"),
        "search" => ("Dosya arama", "File Search"),
        "privacy" => ("Gizlilik", "Privacy"),
        "account" => ("Hesap", "Account"),
        "trophies" => ("Başarımlar", "Achievements"),
        "guide" => ("Kılavuz", "Guide"),
        "about" => ("Hakkında", "About"),
        _ => ("", ""),
    };
    if tr { a } else { b }
}

/// "https://www.example.com/a/b" -> "example.com", for step titles.
pub(super) fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).trim_start_matches("www.").to_string()
}

/// The text between two markers, the first marker matched without regard to case.
pub(super) fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let low = s.to_ascii_lowercase();
    let i = low.find(from)?;
    let j = low[i..].find(to)? + i;
    Some(&s[i + from.len()..j])
}

/// The readable text of an HTML page: no scripts, styles or tags, entities decoded, one block per
/// line.
pub(super) fn page_text(html: &str) -> String {
    // ASCII lowercasing keeps every byte where it was, so indices work in both strings
    let low = html.to_ascii_lowercase();
    let b = low.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    'outer: while i < html.len() {
        if b[i] != b'<' {
            let next = low[i..].find('<').map(|k| i + k).unwrap_or(html.len());
            out.push_str(&html[i..next]);
            i = next;
            continue;
        }
        for tag in ["script", "style", "noscript", "svg", "template", "head", "nav", "footer"] {
            let after = i + 1 + tag.len();
            if low[i + 1..].starts_with(tag) && b.get(after).is_some_and(|c| c.is_ascii_whitespace() || *c == b'>') {
                let close = format!("</{tag}");
                i = match low[i..].find(&close) {
                    Some(j) => low[i + j..].find('>').map(|k| i + j + k + 1).unwrap_or(html.len()),
                    None => html.len(),
                };
                out.push('\n');
                continue 'outer;
            }
        }
        let end = low[i..].find('>').map(|k| i + k + 1).unwrap_or(html.len());
        let tag = &low[i..end];
        if ["<br", "</p", "</div", "<li", "</li", "</h1", "</h2", "</h3", "</h4", "</tr", "</section", "</article", "</ul", "</ol", "</table"].iter().any(|t| tag.starts_with(t)) {
            out.push('\n');
        } else if tag.starts_with("</td") || tag.starts_with("</th") {
            out.push(' ');
        }
        i = end;
    }
    let text = decode_entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for l in text.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() && lines.last() != Some(&l) {
            lines.push(l);
        }
    }
    lines.join("\n")
}

pub(super) fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let ch = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn search_url(engine: &str, q: &str) -> String {
    let e = enc(q);
    match engine {
        "" | "google" => format!("https://www.google.com/search?q={e}"),
        "bing" => format!("https://www.bing.com/search?q={e}"),
        "duckduckgo" | "ddg" => format!("https://duckduckgo.com/?q={e}"),
        "youtube" => format!("https://www.youtube.com/results?search_query={e}"),
        "wikipedia" => format!("https://{}.wikipedia.org/w/index.php?search={e}", if tr() { "tr" } else { "en" }),
        "maps" => format!("https://www.google.com/maps/search/{e}"),
        other => {
            let links = crate::snippets::Store::get().links.lock().map(|l| l.clone()).unwrap_or_default();
            links
                .iter()
                .find(|l| l.url.contains("{query}") && (l.id == other || l.keyword.eq_ignore_ascii_case(other) || l.name.eq_ignore_ascii_case(other)))
                .map(|l| l.url.replace("{query}", &e))
                .unwrap_or_else(|| format!("https://www.google.com/search?q={e}"))
        }
    }
}

pub(super) fn weather_text(code: i64) -> &'static str {
    let tr = tr();
    match code {
        0 => if tr { "açık" } else { "clear" },
        1 | 2 => if tr { "parçalı bulutlu" } else { "partly cloudy" },
        3 => if tr { "kapalı" } else { "overcast" },
        45 | 48 => if tr { "sisli" } else { "foggy" },
        51..=57 => if tr { "çiseleme" } else { "drizzle" },
        61..=67 | 80..=82 => if tr { "yağmurlu" } else { "rain" },
        71..=77 | 85 | 86 => if tr { "karlı" } else { "snow" },
        95..=99 => if tr { "gök gürültülü fırtına" } else { "thunderstorm" },
        _ => "?",
    }
}

/// The ways a place's name may be meant, as it was said: "Rize'deki" is Rize, "ankarada" may be Ankara. The first is the likeliest.
pub(crate) fn places(said: &str) -> Vec<String> {
    let said = said.trim().trim_matches(['.', ',', '?', '!', '"', ' ']).replace(['’', '‘'], "'");
    let mut out: Vec<String> = vec![];
    let mut add = |s: &str| if !s.trim().is_empty() && !out.iter().any(|o| o == s.trim()) { out.push(s.trim().to_string()) };
    // an ending after an apostrophe is one; in "Xi'an" and "L'Aquila" it is the name
    if let Some((stem, end)) = said.split_once('\'') {
        let end = end.fold();
        let end = end.split(' ').next().unwrap_or_default();
        if ["da", "de", "ta", "te", "daki", "deki", "taki", "teki", "dayim", "deyim", "tayim", "teyim", "dayım", "tayım", "nin", "nun", "in", "un", "s", "ya", "ye", "a", "e", "yi", "yu", "i", "u", "dan", "den", "tan", "ten", "si"].contains(&end) {
            add(stem);
        }
    }
    add(&said);
    let low = said.fold();
    for e in ["daki", "deki", "taki", "teki", "nin", "nun", "da", "de", "ta", "te", "in", "un", "ya", "ye", "a", "e"] {
        if !said.contains('\'') && low.ends_with(e) && low.chars().count() >= e.len() + 3 {
            let stem: String = said.chars().take(said.chars().count() - e.len()).collect();
            // "Zonguldağın": the k is back
            add(&match stem.strip_suffix('ğ') {
                Some(s) => format!("{s}k"),
                None => stem,
            });
        }
    }
    out.truncate(4);
    out
}

fn people(r: &Value) -> f64 {
    r["population"].as_f64().unwrap_or(1.0).max(1.0)
}

/// The one of the places found that is meant by `p`: "Vienna" is the capital, which the service calls "Viyana" when asked in Turkish, and
/// not one of the towns called after it; "otogar" is no mountain on Sakhalin whose name only sounds like it.
fn likeliest<'a>(all: &'a [Value], p: &str) -> Option<&'a Value> {
    let same = |r: &Value| r["name"].as_str().is_some_and(|n| n.fold() == p.fold());
    let lived_in = |r: &Value| r["feature_code"].as_str().is_none_or(|c| ["PPL", "ADM", "PCL", "ISL"].iter().any(|k| c.starts_with(k)));
    let most = |a: Option<&'a Value>, b: &'a Value| if a.is_none_or(|a| people(b) > people(a)) { Some(b) } else { a };
    let exact = all.iter().filter(|r| same(r)).fold(None, most);
    // known by another name: only somewhere many people live, or anything the service hears alike would do
    let other = all.iter().filter(|r| !same(r) && lived_in(r) && people(r) >= 20_000.0).fold(None, most);
    match (exact, other) {
        (Some(e), Some(o)) if people(o) > people(e) * 20.0 => Some(o),
        (Some(e), _) => Some(e),
        (None, o) => o,
    }
}

/// A country as it is called every day.
fn country(r: &Value) -> Option<String> {
    Some(match r["country"].as_str().filter(|c| !c.is_empty())? {
        "Türkiye Cumhuriyeti" => "Türkiye",
        "Amerika Birleşik Devletleri" => "ABD",
        c => c,
    }.to_string())
}

/// The place that is meant, as the forecast's own service knows it.
fn find_place(said: &str) -> Result<Value, String> {
    let lang = if tr() { "tr" } else { "en" };
    let mut best: Option<(f64, Value)> = None;
    for (i, p) in places(said).iter().enumerate() {
        let g = get_json(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={lang}&format=json", enc(p)))?;
        let Some(r) = likeliest(g["results"].as_array().map(Vec::as_slice).unwrap_or_default(), p) else { continue };
        let same = |r: &Value| r["name"].as_str().is_some_and(|n| n.fold() == p.fold());
        let people = people(r);
        // a name that is there just as it was said needs no guessing, unless its end may be an ending ("Vanda", "Granada")
        let sure = same(r) && !["da", "de", "ta", "te"].iter().any(|e| p.fold().ends_with(e));
        // (one that only begins alike is worth less, and so is a guess)
        let worth = people * if same(r) { 1.0 } else { 0.1 } * if i == 0 { 10.0 } else { 1.0 };
        if best.as_ref().is_none_or(|b| worth > b.0) {
            best = Some((worth, r.clone()));
        }
        if sure {
            break;
        }
    }
    best.map(|b| b.1).ok_or_else(|| t(&format!("\"{said}\" bulunamadı."), &format!("\"{said}\" was not found.")))
}

/// How many days the notch's panel shows, and how many there are at most.
const PANEL_DAYS: usize = 4;
pub const ALL_DAYS: usize = 16;

/// The place's name and Open-Meteo's forecast for it (current conditions and the days). Kept
/// for ten minutes, so the notch and the agent asking again don't fetch it again.
pub(super) fn forecast(place: &str, days: usize) -> Result<(String, Value), String> {
    static CACHE: Mutex<Option<(String, std::time::Instant, String, Value)>> = Mutex::new(None);
    if place.is_empty() {
        return Err(t("Hangi şehir?", "Which city?"));
    }
    let key = place.fold();
    if let Some((k, at, name, w)) = CACHE.guard().as_ref() {
        if *k == key && at.elapsed() < std::time::Duration::from_secs(600) && w["daily"]["time"].as_array().is_some_and(|d| d.len() >= days) {
            return Ok((name.clone(), w.clone()));
        }
    }
    let r = find_place(place)?;
    let (lat, lon) = (r["latitude"].as_f64().unwrap_or(0.0), r["longitude"].as_f64().unwrap_or(0.0));
    let name = format!("{}{}", r["name"].as_str().unwrap_or(place), country(&r).map(|c| format!(", {c}")).unwrap_or_default());
    let w = get_json(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset&timezone=auto&forecast_days={days}"
    ))?;
    *CACHE.guard() = Some((key, std::time::Instant::now(), name.clone(), w.clone()));
    Ok((name, w))
}

/// A place's name and how many seconds its clock is from the world's, wherever it is.
pub fn clock_at(place: &str) -> Result<(String, i64), String> {
    let (name, w) = forecast(place, PANEL_DAYS)?;
    let off = w["utc_offset_seconds"].as_i64().ok_or_else(|| t("O şehrin saati bulunamadı.", "Couldn't find the time there."))?;
    Ok((name.split(',').next().unwrap_or(&name).to_string(), off))
}

/// The city "hava nasıl" is about: the one the notch's weather panel last showed, else a guess
/// from the PC's time zone ("Europe/Istanbul"), as the panel guesses when none was typed.
pub fn home_place() -> String {
    let saved: Option<String> = crate::store::read(&home_file());
    if let Some(p) = saved.filter(|p| !p.trim().is_empty()) {
        return p;
    }
    windows::Globalization::Calendar::new()
        .and_then(|c| c.GetTimeZone())
        .ok()
        .map(|z| z.to_string())
        .filter(|z| !z.starts_with("Etc/"))
        .and_then(|z| z.rsplit_once('/').map(|(_, city)| city.replace('_', " ")))
        .unwrap_or_default()
}

fn home_file() -> std::path::PathBuf {
    crate::store::dir().join("weather_place.json")
}

/// Kept as the city "hava nasıl" means when the panel shows another one.
pub fn remember_place(place: &str) {
    let p = place.trim();
    let saved: Option<String> = crate::store::read(&home_file());
    if !p.is_empty() && saved.as_deref() != Some(p) {
        let _ = crate::store::write(&home_file(), &serde_json::to_vec(p).unwrap_or_default());
    }
}

/// The weather as MoonAgent says it after "hava nasıl": now and today, or tomorrow. An empty
/// place is the user's own city (home_place).
pub fn weather_said(place: &str, tomorrow: bool) -> Result<String, String> {
    let home = if place.trim().is_empty() { home_place() } else { place.trim().to_string() };
    let (name, w) = forecast(&home, PANEL_DAYS)?;
    let d = &w["daily"];
    let i = usize::from(tomorrow);
    // (never "-0")
    let num = |v: &Value| v.as_f64().map(|x| format!("{:.0}", x.round() + 0.0)).unwrap_or_else(|| "?".into());
    let (lo, hi, rain) = (num(&d["temperature_2m_min"][i]), num(&d["temperature_2m_max"][i]), num(&d["precipitation_probability_max"][i]));
    let sky = weather_text(d["weather_code"][i].as_i64().unwrap_or(-1));
    let c = &w["current"];
    Ok(match (tomorrow, tr()) {
        (true, true) => format!("{name}, yarın: {sky}, {lo} ile {hi} derece arası, yağış ihtimali %{rain}."),
        (true, false) => format!("{name} tomorrow: {sky}, {lo} to {hi}°C, {rain}% chance of rain."),
        (false, true) => format!("{name}: şu an {} derece, {}. Bugün {lo} ile {hi} derece arası, yağış ihtimali %{rain}.", num(&c["temperature_2m"]), weather_text(c["weather_code"].as_i64().unwrap_or(-1))),
        (false, false) => format!("{name}: {}°C now, {}. Today {lo} to {hi}°C, {rain}% chance of rain.", num(&c["temperature_2m"]), weather_text(c["weather_code"].as_i64().unwrap_or(-1))),
    })
}

/// The weather of some days ahead, from the `from`th to the `to`th (0 is today), as it is said.
pub fn weather_days(place: &str, from: i64, to: i64) -> Result<String, String> {
    let to = to.min(ALL_DAYS as i64 - 1);
    if from < 0 {
        return Err(t("Geçmiş günlerin havasını bilmiyorum; bugünü ve sonrasını söyleyebilirim.", "I can't look at days that are over; I know today's weather and what comes after."));
    }
    if from > to {
        return Err(t(&format!("O kadar ilerisi henüz bilinmiyor; en çok {ALL_DAYS} gün sonrasına bakabiliyorum."), &format!("Nobody knows that far ahead yet; I can look {ALL_DAYS} days ahead at most.")));
    }
    if (from, to) == (0, 0) {
        return weather_said(place, false);
    }
    let home = if place.trim().is_empty() { home_place() } else { place.trim().to_string() };
    let (name, w) = forecast(&home, if (to as usize) < PANEL_DAYS { PANEL_DAYS } else { ALL_DAYS })?;
    Ok(days_text(&name, &w["daily"], from as usize, to as usize, tr()))
}

fn days_text(name: &str, d: &Value, from: usize, to: usize, tr: bool) -> String {
    let num = |k: &str, i: usize| d[k][i].as_f64();
    let sky = |i: usize| d["weather_code"][i].as_i64().unwrap_or(-1);
    let wet = |i: usize| matches!(sky(i), 51..=99) || num("precipitation_probability_max", i).is_some_and(|p| p >= 60.0);
    let label = |i: usize| crate::intent::day_label(d["time"][i].as_str().unwrap_or_default(), i as i64, tr);
    let days: Vec<usize> = (from..=to).filter(|&i| num("temperature_2m_max", i).is_some()).collect();
    if days.len() > 3 {
        let lo = days.iter().filter_map(|&i| num("temperature_2m_min", i)).fold(f64::MAX, f64::min);
        let hi = days.iter().filter_map(|&i| num("temperature_2m_max", i)).fold(f64::MIN, f64::max);
        let rain: Vec<String> = days.iter().filter(|&&i| wet(i)).map(|&i| label(i)).collect();
        let (a, b) = (label(days[0]), label(days[days.len() - 1]));
        let rest = match (rain.len(), tr) {
            (0, true) => "Yağış beklenmiyor.".to_string(),
            (0, false) => "No rain or snow is expected.".into(),
            (n, true) if n == days.len() => "Her gün yağış olabilir.".into(),
            (n, false) if n == days.len() => "Rain or snow may come every day.".into(),
            (_, true) => format!("Yağış beklenen günler: {}.", rain.join(", ")),
            (_, false) => format!("Rain or snow is expected on {}.", rain.join(", ")),
        };
        return if tr { format!("{name}, {a} ile {b} arası: en düşük {lo:.0}, en yüksek {hi:.0} derece. {rest}") } else { format!("{name}, {a} to {b}: between {lo:.0} and {hi:.0}°C. {rest}") };
    }
    let one = |i: usize| {
        let (lo, hi) = (num("temperature_2m_min", i).unwrap_or_default(), num("temperature_2m_max", i).unwrap_or_default());
        let rain = num("precipitation_probability_max", i).map(|p| if tr { format!(", yağış ihtimali %{p:.0}") } else { format!(", {p:.0}% chance of rain") }).unwrap_or_default();
        let what = weather_text(sky(i));
        if tr { format!("{}: {what}, {lo:.0} ile {hi:.0} derece arası{rain}.", label(i)) } else { format!("{}: {what}, {lo:.0} to {hi:.0}°C{rain}.", label(i)) }
    };
    // (each after the first begins a sentence)
    format!("{name}, {}", days.iter().enumerate().map(|(n, &i)| if n == 0 { one(i) } else { crate::intent::capital(&one(i)) }).collect::<Vec<_>>().join(" "))
}

/// The forecast as the notch's weather panel shows it.
pub fn weather_card(place: &str) -> Result<Value, String> {
    let (name, w) = forecast(place.trim(), PANEL_DAYS)?;
    let c = &w["current"];
    let d = &w["daily"];
    let days: Vec<Value> = (0..d["time"].as_array().map(|a| a.len().min(PANEL_DAYS)).unwrap_or(0))
        .map(|i| {
            let code = d["weather_code"][i].as_i64().unwrap_or(-1);
            json!({
                "date": d["time"][i].as_str().unwrap_or(""),
                "code": code,
                "text": weather_text(code),
                "max": d["temperature_2m_max"][i].as_f64(),
                "min": d["temperature_2m_min"][i].as_f64(),
                "rain": d["precipitation_probability_max"][i].as_f64(),
            })
        })
        .collect();
    let code = c["weather_code"].as_i64().unwrap_or(-1);
    Ok(json!({
        "place": name,
        "temp": c["temperature_2m"].as_f64(),
        "feels": c["apparent_temperature"].as_f64(),
        "humidity": c["relative_humidity_2m"].as_f64(),
        "wind": c["wind_speed_10m"].as_f64(),
        "code": code,
        "text": weather_text(code),
        "day": c["is_day"].as_i64().unwrap_or(1) == 1,
        "days": days,
        // today's, in the place's own time: the look for the day changes over then
        "sun": [d["sunrise"][0], d["sunset"][0]],
    }))
}

pub(super) fn weather(place: &str) -> Result<String, String> {
    let (name, w) = forecast(place, PANEL_DAYS)?;
    let c = &w["current"];
    let mut out = if tr() {
        format!(
            "{name}: şu an {:.0}°C ({:.0}°C hissedilen), {}, nem %{:.0}, rüzgar {:.0} km/s.",
            c["temperature_2m"].as_f64().unwrap_or(0.0),
            c["apparent_temperature"].as_f64().unwrap_or(0.0),
            weather_text(c["weather_code"].as_i64().unwrap_or(-1)),
            c["relative_humidity_2m"].as_f64().unwrap_or(0.0),
            c["wind_speed_10m"].as_f64().unwrap_or(0.0)
        )
    } else {
        format!(
            "{name}: now {:.0}°C (feels {:.0}°C), {}, humidity {:.0}%, wind {:.0} km/h.",
            c["temperature_2m"].as_f64().unwrap_or(0.0),
            c["apparent_temperature"].as_f64().unwrap_or(0.0),
            weather_text(c["weather_code"].as_i64().unwrap_or(-1)),
            c["relative_humidity_2m"].as_f64().unwrap_or(0.0),
            c["wind_speed_10m"].as_f64().unwrap_or(0.0)
        )
    };
    let d = &w["daily"];
    for i in 0..3 {
        let day = d["time"][i].as_str().unwrap_or("");
        out.push_str(&format!(
            "\n{day}: {}, {:.0}…{:.0}°C, {}{:.0}%",
            weather_text(d["weather_code"][i].as_i64().unwrap_or(-1)),
            d["temperature_2m_min"][i].as_f64().unwrap_or(0.0),
            d["temperature_2m_max"][i].as_f64().unwrap_or(0.0),
            if tr() { "yağış " } else { "rain " },
            d["precipitation_probability_max"][i].as_f64().unwrap_or(0.0)
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod page_tests {
    use super::*;

    /// The Voice commands tab was added to the window but not here, so MoonAgent could not open
    /// it: every tab the window has must have a name and be one the model may ask for.
    #[test]
    fn every_settings_tab_can_be_opened_by_name() {
        let src = include_str!("../../../src/settings/main.tsx");
        let line = src.lines().find(|l| l.starts_with("type Tab =")).expect("the Tab type");
        let tabs: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        assert!(tabs.len() >= 10, "{tabs:?}");
        for tab in &tabs {
            assert!(SETTINGS_PAGES.contains(tab), "{tab} is not in SETTINGS_PAGES");
            assert!(!page_name(tab, true).is_empty() && !page_name(tab, false).is_empty(), "{tab} has no name");
        }
        assert_eq!(SETTINGS_PAGES.len(), tabs.len());
    }
}

#[cfg(test)]
mod charset_tests {
    use super::*;

    #[test]
    fn a_page_says_its_charset_in_the_header_or_a_meta() {
        assert_eq!(charset_of("text/html; charset=ISO-8859-9", b"").as_deref(), Some("iso-8859-9"));
        assert_eq!(charset_of("text/html", b"<html><head><meta charset=\"windows-1254\"><title>").as_deref(), Some("windows-1254"));
        assert_eq!(charset_of("", b"<meta http-equiv=\"Content-Type\" content=\"text/html; charset=iso-8859-9\">").as_deref(), Some("iso-8859-9"));
        assert_eq!(charset_of("text/html", b"<html><body>no charset</body>"), None);
    }

    #[test]
    fn the_city_that_is_meant_is_found() {
        let r = |name: &str, people: u64, code: &str| serde_json::json!({"name": name, "population": people, "feature_code": code});
        let vienna = [r("Viyana", 1_691_468, "PPLC"), r("Vienna", 3777, "PPLA2"), r("Vienna", 16_522, "PPL")];
        assert_eq!(likeliest(&vienna, "Vienna").unwrap()["name"], "Viyana");
        // the bigger of two of one name
        let two = [r("Konya", 500, "PPL"), r("Konya", 1_390_051, "PPLA")];
        assert_eq!(likeliest(&two, "Konya").unwrap()["population"], 1_390_051);
        // a small place that is called just so
        assert!(likeliest(&[r("Akyaka", 2000, "PPL")], "Akyaka").is_some());
        // only something that sounds like it
        assert!(likeliest(&[r("Gora Leninskaya", 0, "MT")], "otogar").is_none());
        assert!(likeliest(&[], "x").is_none());
    }
}
