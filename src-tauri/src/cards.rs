//! Cards in MoonAgent's answers, like a phone assistant's: products with their photos, prices and
//! stores, a gallery of pictures, a topic's summary with its picture, the video it put on, the
//! file it made, the pages an answer came from and two or three one-tap follow-ups.
//!
//! A tool shows a card with `show`; the notch and the conversations window draw it as it comes
//! (an `acp-update` of kind `rich_block`), and the turn's cards are kept with its answer, so they
//! are there again in the history.
//!
//! Pictures never load in the windows straight from the web: their Content-Security-Policy allows
//! none, which keeps trackers and the user's address away from every site an answer mentions.
//! `thumb` fetches a picture here instead, only from the public internet and only so big, shrinks
//! it and hands it back as a `data:` URL, kept on disk for next time.

use serde_json::{json, Value};
use std::net::{IpAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// The most a picture may weigh before it is shrunk.
const MAX_BYTES: u64 = 6 << 20;

struct Turn {
    blocks: Vec<Value>,
    /// Pages read for the answer: (address, title).
    sources: Vec<(String, String)>,
    /// Search results seen but not read: the sources when no page was read.
    hints: Vec<(String, String)>,
    tools: Vec<String>,
}

static TURN: Mutex<Turn> = Mutex::new(Turn { blocks: Vec::new(), sources: Vec::new(), hints: Vec::new(), tools: Vec::new() });

fn turn() -> std::sync::MutexGuard<'static, Turn> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new task starts with no cards.
pub fn new_turn() {
    let mut t = turn();
    t.blocks.clear();
    t.sources.clear();
    t.hints.clear();
    t.tools.clear();
}

fn emit(block: &Value) {
    crate::moon::emit("acp-update", json!({"agent": crate::moon::ID, "update": {"sessionUpdate": "rich_block", "block": block}}));
}

/// Shows a card now and keeps it with the answer. A second card of the same kind for the same
/// thing (the same search again) takes the first one's place.
pub fn show(block: Value) {
    {
        let mut t = turn();
        let same = |b: &Value| b["type"] == block["type"] && b["key"] == block["key"];
        t.blocks.retain(|b| !same(b));
        if t.blocks.len() >= 12 {
            return;
        }
        t.blocks.push(block.clone());
    }
    emit(&block);
}

/// A page the answer was built from.
pub fn source(url: &str, title: &str) {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    let mut t = turn();
    if t.sources.len() < 8 && !t.sources.iter().any(|(u, _)| u == url) {
        t.sources.push((url.to_string(), title.trim().chars().take(90).collect()));
    }
}

/// A card for a file MoonAgent made: name, size and folder, with a real thumbnail for pictures,
/// videos and documents (otherwise its icon); the card opens it, shows it in its folder or puts
/// it on the notch's shelf.
pub fn file(path: &std::path::Path) {
    let Ok(meta) = std::fs::metadata(path) else { return };
    if !meta.is_file() {
        return;
    }
    let p = path.to_string_lossy().into_owned();
    let thumb = crate::icons::render_name(&p, 96, false).map(|png| crate::icons::data_url(&png));
    show(json!({
        "type": "file",
        "key": p.to_lowercase(),
        "path": p,
        "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "folder": path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        "size": meta.len(),
        "thumb": thumb,
    }));
}

/// The pictures of what was kept from the screen (keeps.rs). Only their numbers are in the card: they stay sealed on this PC.
pub fn kept(ids: &[u64]) {
    let all = crate::keeps::all();
    let items: Vec<Value> = ids
        .iter()
        .filter_map(|id| match &all.iter().find(|k| k.id == *id)?.what {
            crate::keeps::What::Seen { app, title, about, .. } => Some(json!({"title": if about.is_empty() { title } else { about }, "image": format!("kept:{id}"), "thumb": format!("kept:{id}"), "page": "", "host": app})),
            _ => None,
        })
        .collect();
    if !items.is_empty() {
        show(json!({"type": "gallery", "key": format!("kept{ids:?}"), "query": "", "items": items}));
    }
}

/// The video MoonAgent put on, with its cover.
pub fn video(id: &str, title: &str) {
    if id.len() != 11 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return;
    }
    show(json!({
        "type": "video",
        "key": id,
        "id": id,
        "title": title,
        "url": format!("https://www.youtube.com/watch?v={id}"),
        "thumb": format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
    }));
}

/// A search result the answer may have come from: shown as a source only when no page was read.
pub fn hint(url: &str, title: &str) {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    let mut t = turn();
    if t.hints.len() < 3 && !t.hints.iter().any(|(u, _)| u == url) {
        t.hints.push((url.to_string(), title.trim().chars().take(90).collect()));
    }
}

/// A tool that ran in this task, for the follow-ups.
pub fn used(tool: &str) {
    let mut t = turn();
    if !t.tools.iter().any(|x| x == tool) {
        t.tools.push(tool.to_string());
    }
}

/// The host of an address without "www.": "https://www.example.com/a" -> "example.com".
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let h = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let h = h.rsplit_once('@').map(|x| x.1).unwrap_or(h);
    // "[::1]:8080" keeps its brackets; a name loses its port
    let h = match h.strip_prefix('[') {
        Some(rest) => &h[..rest.find(']').map_or(h.len(), |i| i + 2)],
        None => h.split(':').next().unwrap_or(h),
    };
    h.trim_start_matches("www.").to_ascii_lowercase()
}

/// At the end of a task that answered: the pages it came from and what to ask next are shown
/// too, and all of its cards come back to be kept with the answer.
pub fn finish(answered: bool) -> Vec<Value> {
    let (mut blocks, mut sources, hints, tools) = {
        let mut t = turn();
        (std::mem::take(&mut t.blocks), std::mem::take(&mut t.sources), std::mem::take(&mut t.hints), std::mem::take(&mut t.tools))
    };
    if !answered {
        return blocks;
    }
    if sources.is_empty() {
        sources = hints;
    }
    if !sources.is_empty() {
        let items: Vec<Value> = sources.iter().map(|(u, title)| json!({"url": u, "title": title, "host": host(u)})).collect();
        let b = json!({"type": "sources", "key": "sources", "items": items});
        emit(&b);
        blocks.push(b);
    }
    let next = follow_ups(&blocks, &tools, crate::tools::tr());
    if !next.is_empty() {
        let b = json!({"type": "follow", "key": "follow", "items": next});
        emit(&b);
        blocks.push(b);
    }
    blocks
}

/// Two or three things to ask next, from what the task showed and did. Only what MoonAgent can
/// really do from there.
fn follow_ups(blocks: &[Value], tools: &[String], tr: bool) -> Vec<&'static str> {
    let has = |k: &str| blocks.iter().any(|b| b["type"] == k);
    let ran = |k: &str| tools.iter().any(|t| t == k);
    let pick = |a: &[&'static str], b: &[&'static str]| if tr { a.to_vec() } else { b.to_vec() };
    if has("products") {
        let n = blocks.iter().find(|b| b["type"] == "products").and_then(|b| b["items"].as_array()).map_or(0, |a| a.len());
        let mut v = pick(&["En iyi 3'ünü karşılaştır", "Daha ucuzunu bul", "Yorumlarına bak"], &["Compare the best 3", "Find a cheaper one", "Check the reviews"]);
        if n < 2 {
            v.remove(0);
        }
        return v;
    }
    if has("gallery") {
        return pick(&["Daha fazla görsel göster", "Bunları kısaca anlat"], &["Show more pictures", "Tell me about these"]);
    }
    if has("entity") {
        return pick(&["Daha ayrıntılı anlat", "Görsellerini göster"], &["Tell me more", "Show pictures of it"]);
    }
    if ran("patch_file") || ran("project_run") {
        return pick(&["Testleri çalıştır", "Değişikliği satır satır açıkla", "Değişikliği geri al"], &["Run the tests", "Explain the change line by line", "Undo the change"]);
    }
    if has("sources") || ran("search_web") || ran("web_search") || ran("read_page") {
        return pick(&["Madde madde özetle", "Daha ayrıntılı anlat", "Görsellerini göster"], &["Sum it up in points", "Tell me more", "Show pictures of it"]);
    }
    Vec::new()
}

/* ---------- pictures ---------- */

/// An address on the public internet: not this PC, the home network, a carrier's shared range,
/// link-local or multicast. A page could otherwise make FoolMoon fetch from the router.
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_broadcast() || v.is_documentation() || v.is_unspecified() || v.is_multicast() || o[0] == 0 || (o[0] == 100 && (64..128).contains(&o[1])) || o[0] >= 240)
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return public_ip(IpAddr::V4(v4));
            }
            let s0 = v.segments()[0];
            !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (s0 & 0xfe00) == 0xfc00 || (s0 & 0xffc0) == 0xfe80)
        }
    }
}

/// The address may be fetched: http(s), a name, and every address that name has is public.
pub(crate) fn allowed(url: &str) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    let https = lower.starts_with("https://");
    if !https && !lower.starts_with("http://") {
        return Err("only http(s) pictures".into());
    }
    let h = host(url);
    let bare_name = !h.contains('.') && !h.starts_with('[');
    if h.is_empty() || bare_name || h == "localhost" || h.ends_with(".local") || h.ends_with(".localhost") || h.ends_with(".internal") || h.ends_with(".lan") || h.ends_with(".home.arpa") {
        return Err("not a public address".into());
    }
    let h = h.trim_start_matches('[').trim_end_matches(']');
    let addrs: Vec<IpAddr> = match h.parse::<IpAddr>() {
        Ok(ip) => vec![ip],
        Err(_) => (h, if https { 443 } else { 80 }).to_socket_addrs().map_err(|e| e.to_string())?.map(|a| a.ip()).collect(),
    };
    if addrs.is_empty() || !addrs.iter().all(|ip| public_ip(*ip)) {
        return Err("not a public address".into());
    }
    Ok(())
}

/// Looks names up as always and hands on only public addresses: a name that was public when it was checked may be the router's a moment later.
#[derive(Debug, Default)]
struct PublicOnly(ureq::unversioned::resolver::DefaultResolver);
impl ureq::unversioned::resolver::Resolver for PublicOnly {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, timeout: ureq::unversioned::transport::NextTimeout) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        // the way out the user set up may well be on this PC
        if config.proxy().is_some_and(|p| uri.host() == Some(p.host())) {
            return Ok(found);
        }
        let mut out = self.empty();
        for a in found.iter().filter(|a| public_ip(a.ip())) {
            out.push(*a);
        }
        if out.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(out) }
    }
}
/// A connection that reaches the public internet and nothing nearer.
pub(crate) fn public_agent(total: Duration, redirects: u32) -> ureq::Agent {
    let c = ureq::Agent::config_builder().middleware(crate::veil::gate)
        .timeout_global(Some(total))
        .http_status_as_error(false)
        .max_redirects(redirects)
        .max_redirects_will_error(false)
        .build();
    ureq::Agent::with_parts(c, ureq::unversioned::transport::DefaultConnector::default(), PublicOnly::default())
}

fn cache_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("app.foolmoon").join("thumbs")
}

/// FNV-1a: a stable name for a cached picture.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A card picture as `thumb` makes it, without the disk cache (for the live tests).
#[cfg(test)]
pub(crate) fn small(url: &str) -> Result<Vec<u8>, String> {
    fetch(url).and_then(|b| shrink(&b, 240))
}

/// The bytes at a public address, following at most three redirects, each checked again.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    get(url, false).map(|r| r.0)
}
/// A page's first half megabyte, or a picture; with where it was in the end.
fn get(url: &str, page: bool) -> Result<(Vec<u8>, String), String> {
    let agent = public_agent(Duration::from_secs(12), 0);
    let mut url = url.to_string();
    for _ in 0..4 {
        allowed(&url)?;
        // Wikimedia wants programs to say who they are; elsewhere a browser's name is expected
        let h = host(&url);
        let who = if h.ends_with("wikimedia.org") || h.ends_with("wikipedia.org") { crate::tools::app_agent() } else { crate::tools::UA.to_string() };
        let mut r = agent
            .get(&url)
            .header("User-Agent", &who)
            // only what the app can decode: a CDN that may send AVIF (akakce) then sends WebP or JPEG
            .header("Accept", if page { "text/html,application/xhtml+xml" } else { "image/webp,image/jpeg,image/png,image/gif;q=0.9,image/x-icon;q=0.8" })
            .call()
            .map_err(|e| e.to_string())?;
        let code = r.status().as_u16();
        if (300..400).contains(&code) {
            let to = r.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            url = join(&url, &to).ok_or("a redirect to nowhere")?;
            continue;
        }
        if code != 200 {
            return Err(format!("HTTP {code}"));
        }
        if page {
            use std::io::Read;
            let html = r.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|k| k.to_ascii_lowercase().contains("html"));
            let mut b = vec![];
            r.body_mut().as_reader().take(512 << 10).read_to_end(&mut b).map_err(|e| e.to_string())?;
            return if html { Ok((b, url)) } else { Err("not a page".into()) };
        }
        return r.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map(|b| (b, url)).map_err(|e| e.to_string());
    }
    Err("too many redirects".into())
}

/// A redirect's target against the address it came from.
pub(crate) fn join(base: &str, to: &str) -> Option<String> {
    let to = to.trim();
    if to.is_empty() {
        return None;
    }
    if to.starts_with("https://") || to.starts_with("http://") {
        return Some(to.to_string());
    }
    let scheme = base.split_once("://")?.0;
    if let Some(rest) = to.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }
    let after = &base[scheme.len() + 3..];
    let origin_end = after.find('/').map_or(base.len(), |i| scheme.len() + 3 + i);
    let origin = &base[..origin_end];
    if to.starts_with('/') {
        return Some(format!("{origin}{to}"));
    }
    let dir = base[..base.rfind('/').filter(|i| *i >= origin_end).unwrap_or(origin_end)].to_string();
    Some(format!("{dir}/{to}"))
}

/// A picture from the web, at most `px` wide and high, as a JPEG `data:` URL.
pub fn thumb(url: &str, px: u32) -> Result<String, String> {
    let px = px.clamp(32, 720);
    let url = url.trim();
    // (not put into the cache, which is not sealed)
    if let Some(id) = url.strip_prefix("kept:").and_then(|n| n.parse().ok()) {
        let png = crate::keeps::picture(id).ok_or("gone")?;
        return Ok(crate::icons::data_url_as("image/jpeg", &shrink(&png, px)?));
    }
    let file = cache_dir().join(format!("{:016x}-{px}.jpg", fnv(url)));
    if let Ok(b) = std::fs::read(&file) {
        if !b.is_empty() {
            return Ok(crate::icons::data_url_as("image/jpeg", &b));
        }
    }
    let bytes = fetch(url)?;
    let jpg = shrink(&bytes, px)?;
    if std::fs::create_dir_all(cache_dir()).is_ok() {
        trim_cache();
        let _ = std::fs::write(&file, &jpg);
    }
    Ok(crate::icons::data_url_as("image/jpeg", &jpg))
}

/// What a page says it is about: its title, a line, and the address of its picture.
fn head(html: &str) -> (String, String, String) {
    // (lower case of the same length, so a place in one is a place in the other)
    let low = html.to_ascii_lowercase();
    let of = |tag: &str, k: &str| {
        let l = tag.to_ascii_lowercase();
        let at = l.match_indices(k).map(|m| m.0 + k.len()).find(|i| l[..i - k.len()].ends_with(|c: char| c.is_ascii_whitespace() || c == '/') && l[*i..].trim_start().starts_with('='))?;
        let v = tag[at..].trim_start()[1..].trim_start();
        let v = match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?,
            _ => v.split(|c: char| c.is_whitespace() || c == '>').next()?,
        };
        Some(crate::wpn::unescape(v))
    };
    let mut found: std::collections::HashMap<String, String> = Default::default();
    for (i, _) in low.match_indices("<meta") {
        let tag = &html[i..low[i..].find('>').map_or(html.len(), |e| i + e)];
        if let (Some(k), Some(v)) = (of(tag, "property").or_else(|| of(tag, "name")), of(tag, "content")) {
            found.entry(k.to_ascii_lowercase()).or_insert(v);
        }
    }
    let title = low.find("<title").and_then(|i| Some(i + low[i..].find('>')? + 1)).and_then(|i| Some(crate::wpn::unescape(&html[i..i + low[i..].find("</title")?])));
    let mut first = |ks: [&str; 2]| ks.iter().find_map(|k| found.remove(*k).filter(|v| !v.trim().is_empty())).unwrap_or_default();
    let (t, about, pic) = (first(["og:title", "twitter:title"]), first(["og:description", "description"]), first(["og:image", "twitter:image"]));
    (if t.is_empty() { title.unwrap_or_default().trim().into() } else { t }, about, pic)
}

/// An address as MoonCall shows it: title, a line, and a small picture (base64) of at most `most` letters.
pub fn page_head(url: &str, most: usize) -> Result<(String, String, String), String> {
    let (b, at) = get(url, true)?;
    let (title, about, pic) = head(&String::from_utf8_lossy(&b));
    let pic = join(&at, &pic).and_then(|p| fetch(&p).ok()).and_then(|b| {
        [360, 240, 140].into_iter().find_map(|px| shrink(&b, px).ok().map(|j| mooncall::look::b64(&j)).filter(|s| s.len() <= most))
    });
    Ok((title, about, pic.unwrap_or_default()))
}

/// The picture at most `px` on its longer side, as a JPEG.
pub(crate) fn shrink(bytes: &[u8], px: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a picture: {e}"))?;
    let img = if img.width() > px || img.height() > px { img.thumbnail(px, px) } else { img };
    // transparent parts on white, as a page shows a product photo
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (d, s) in rgb.pixels_mut().zip(rgba.pixels()) {
        let a = s[3] as u32;
        *d = image::Rgb([0, 1, 2].map(|i| ((s[i] as u32 * a + 255 * (255 - a)) / 255) as u8));
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84).encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The cache holds the newest few thousand pictures.
fn trim_cache() {
    let Ok(rd) = std::fs::read_dir(cache_dir()) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if files.len() < 3000 {
        return;
    }
    files.sort();
    for (_, p) in files.iter().take(files.len() - 2500) {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_public_internet_is_fetched() {
        for bad in ["http://127.0.0.1/a.png", "http://localhost/x.jpg", "http://192.168.1.1/logo.png", "http://10.0.0.5/a", "http://[::1]/a", "http://169.254.169.254/latest", "file:///C:/Windows/win.ini", "http://router/a.png", "http://printer.local/a.png", "http://100.64.0.1/a"] {
            assert!(allowed(bad).is_err(), "{bad}");
        }
        assert!(public_ip("93.184.216.34".parse().unwrap()));
        assert!(public_ip("2606:2800:220:1::1".parse().unwrap()));
        assert!(!public_ip("::ffff:192.168.0.1".parse().unwrap()));
        assert!(!public_ip("fd00::1".parse().unwrap()));
    }

    #[test]
    fn a_page_says_what_it_is_about() {
        let h = r#"<html><head><TITLE lang=tr>Ay &amp; Yıldız </title><meta name="description" content='uzun söz'><meta content="https://a.com/x.jpg?a=1&amp;b=2" property="og:image"/></head>"#;
        assert_eq!(head(h), ("Ay & Yıldız".into(), "uzun söz".into(), "https://a.com/x.jpg?a=1&b=2".into()));
        let h = "<meta property=og:title content=\"İstanbul\"><meta property=\"og:description\" content=\"\"><title>x";
        assert_eq!(head(h), ("İstanbul".into(), String::new(), String::new()));
        assert_eq!(head("<meta<title><meta content="), Default::default());
    }

    #[test]
    fn a_redirect_is_followed_against_where_it_came_from() {
        assert_eq!(join("https://a.com/x/y.png", "/z.png").as_deref(), Some("https://a.com/z.png"));
        assert_eq!(join("https://a.com/x/y.png", "z.png").as_deref(), Some("https://a.com/x/z.png"));
        assert_eq!(join("https://a.com", "z.png").as_deref(), Some("https://a.com/z.png"));
        assert_eq!(join("https://a.com/x", "//cdn.b.com/q.jpg").as_deref(), Some("https://cdn.b.com/q.jpg"));
        assert_eq!(join("https://a.com/x", "http://127.0.0.1/").as_deref(), Some("http://127.0.0.1/"));
        assert_eq!(join("https://a.com/x", " "), None);
    }

    #[test]
    fn a_picture_comes_back_small_and_on_white() {
        let mut img = image::RgbaImage::new(1200, 600);
        for p in img.pixels_mut() {
            *p = image::Rgba([200, 30, 30, 0]);
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let jpg = shrink(&png, 240).unwrap();
        let back = image::load_from_memory(&jpg).unwrap().to_rgb8();
        assert_eq!((back.width(), back.height()), (240, 120));
        assert!(back.get_pixel(5, 5)[0] > 240 && back.get_pixel(5, 5)[1] > 240);
        assert!(shrink(b"<html>not a picture</html>", 240).is_err());
    }

    #[test]
    fn a_task_keeps_its_cards_and_ends_with_sources_and_what_to_ask_next() {
        new_turn();
        show(json!({"type": "products", "key": "laptop", "items": [{"name": "A"}, {"name": "B"}, {"name": "C"}]}));
        // the same search again replaces its card
        show(json!({"type": "products", "key": "laptop", "items": [{"name": "A"}, {"name": "B"}]}));
        source("https://www.example.com/laptops", "Laptops");
        source("https://www.example.com/laptops", "Laptops");
        source("javascript:alert(1)", "x");
        used("find_products");
        let b = finish(true);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0]["items"].as_array().unwrap().len(), 2);
        assert_eq!(b[1]["type"], "sources");
        assert_eq!(b[1]["items"][0]["host"], "example.com");
        assert_eq!(b[1]["items"].as_array().unwrap().len(), 1);
        assert_eq!(b[2]["type"], "follow");
        assert_eq!(b[2]["items"].as_array().unwrap().len(), 3);
        // a task that failed keeps what it showed, with nothing more
        show(json!({"type": "gallery", "key": "fjords", "items": []}));
        source("https://example.org/", "");
        assert_eq!(finish(false).len(), 1);
        assert!(finish(true).is_empty());
    }

    #[test]
    fn follow_ups_fit_what_was_done() {
        let tr = follow_ups(&[json!({"type": "products", "items": [{}]})], &[], true);
        assert_eq!(tr, vec!["Daha ucuzunu bul", "Yorumlarına bak"]);
        assert_eq!(follow_ups(&[], &["patch_file".into()], false)[0], "Run the tests");
        assert!(follow_ups(&[], &["open_app".into()], false).is_empty());
    }

    #[test]
    fn hosts_are_shown_short() {
        assert_eq!(host("https://www.Trendyol.com/laptop?x=1"), "trendyol.com");
        assert_eq!(host("http://user@shop.example.co.uk:8080/a"), "shop.example.co.uk");
    }

    /// The stores' and search engines' picture servers, by hand: `cargo test live_pictures -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_pictures_come_from_the_stores_and_search_engines() {
        for url in [
            "https://n11scdn.akamaized.net/a1/640/02/34/21/79/IMG-7923299420363808693.jpg",
            "https://assets.mmsrg.com/isr/166325/c1/-/ASSET_MMS_171260577",
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            "https://icons.duckduckgo.com/ip3/n11.com.ico",
        ] {
            let got = fetch(url).and_then(|b| shrink(&b, 240));
            println!("{url}: {:?}", got.as_ref().map(|j| j.len()));
            assert!(got.is_ok_and(|j| j.starts_with(&[0xFF, 0xD8])), "{url}");
        }
    }
}
