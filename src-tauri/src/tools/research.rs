//! Looking things up for an answer, without opening a browser: a web search's results as text,
//! products with their photos, prices and stores, pictures of something, and who or what
//! something is from Wikipedia. Each shows its card in the notch and the conversations window
//! (see cards.rs); the model gets the same as text.

use super::*;

/// How FoolMoon introduces itself where a site asks programs to (Wikipedia does).
pub(crate) fn app_agent() -> String {
    format!("FoolMoon/{} (https://github.com/zaorenn/foolmoon-launcher)", env!("CARGO_PKG_VERSION"))
}

/// A page, quickly: a store that takes long is left out rather than holding the answer up.
fn page(url: &str, secs: u64) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(secs))).http_status_as_error(false).build().into();
    let mut r = agent
        .get(url)
        .header("User-Agent", UA)
        .header("Accept", "text/html,application/xhtml+xml")
        .header("Accept-Language", if tr() { "tr-TR,tr;q=0.9,en;q=0.8" } else { "en-US,en;q=0.9" })
        .call()
        .map_err(unreached)?;
    let code = r.status().as_u16();
    if code != 200 {
        return Err(format!("HTTP {code}"));
    }
    body_text(&mut r, 6 << 20)
}

/// "%C3%BC" -> "ü".
fn pct(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The value of `name="…"` in a piece of a tag.
fn attr(tag: &str, name: &str) -> Option<String> {
    let k = format!("{name}=\"");
    let i = tag.find(&k)? + k.len();
    let j = tag[i..].find('"')? + i;
    Some(decode_entities(&tag[i..j]))
}

/* ---------- web search ---------- */

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// DuckDuckGo's plain results page: each result's title, its real address (not DuckDuckGo's
/// redirect) and snippet. Ads, which go through an ad redirect instead, are left out.
pub(crate) fn parse_ddg(html: &str) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for part in html.split("class=\"result__a\"").skip(1) {
        let Some(href) = attr(part, "href") else { continue };
        let url = match href.split_once("uddg=") {
            Some((_, rest)) => pct(rest.split('&').next().unwrap_or(rest)),
            None if href.starts_with("http") && !href.contains("duckduckgo.com/y.js") => href,
            None => continue,
        };
        if !(url.starts_with("https://") || url.starts_with("http://")) || out.iter().any(|h| h.url == url) {
            continue;
        }
        let title = part.split_once('>').and_then(|(_, r)| r.split_once("</a>")).map(|(t, _)| page_text(t)).unwrap_or_default();
        let snippet = between(part, "class=\"result__snippet\"", "</a>").map(|s| page_text(s.split_once('>').map_or(s, |x| x.1))).unwrap_or_default();
        out.push(Hit { title: title.replace('\n', " "), url, snippet: snippet.replace('\n', " ") });
    }
    out
}

/// Bing's plain results page, for when DuckDuckGo turns searches away: its links go through a redirect of its own that carries
/// the real address in `u=a1…`.
pub(crate) fn parse_bing(html: &str) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for part in html.split("<li class=\"b_algo\"").skip(1) {
        let Some(head) = between(part, "<h2", "</h2>") else { continue };
        let Some(href) = attr(head, "href") else { continue };
        let url = if href.contains("bing.com/ck/") {
            let hidden = href.split(['&', '?', ';']).find_map(|p| p.strip_prefix("u=a1")).unwrap_or("");
            let plain: String = hidden.chars().map(|c| match c { '-' => '+', '_' => '/', c => c }).collect();
            match crate::packs::b64_decode(&plain).and_then(|b| String::from_utf8(b).ok()) {
                Some(u) => u,
                None => continue,
            }
        } else {
            href
        };
        if !(url.starts_with("https://") || url.starts_with("http://")) || out.iter().any(|h| h.url == url) {
            continue;
        }
        let title = head.split_once("<a").and_then(|(_, r)| r.split_once('>')).map(|(_, t)| page_text(t)).unwrap_or_default();
        let snippet = between(part, "b_lineclamp", "</p>").map(|s| page_text(s.split_once('>').map_or(s, |x| x.1))).unwrap_or_default();
        out.push(Hit { title: title.replace('\n', " "), url, snippet: snippet.replace('\n', " ") });
    }
    out
}

/// When the search service last turned this PC's searches away: after several in a row DuckDuckGo
/// may answer with a puzzle page meant for a person instead of results. It is then let be for a
/// while, and a search says so at once instead of asking again.
static REFUSED: Mutex<Option<Instant>> = Mutex::new(None);
const REST: Duration = Duration::from_secs(300);

/// Whether an answer from the search service is it turning the search away.
fn refused(got: &Result<String, String>) -> bool {
    match got {
        Err(e) => ["HTTP 202", "HTTP 403", "HTTP 429"].contains(&e.as_str()),
        Ok(html) => html.contains("anomaly-modal") || html.contains("challenge-form"),
    }
}

/// Searches made in the last few minutes and what they found: a model often searches for the
/// same words again within one task, and each search asked of the service again brought the
/// moment it turns this PC away (HTTP 202) sooner.
static RECENT: Mutex<Vec<(String, Instant, Vec<Hit>)>> = Mutex::new(Vec::new());
const KEEP: Duration = Duration::from_secs(600);

/// What to do while the service turns searches away, for the model as much as for the user.
fn turned_away() -> String {
    t(
        "Arama servisleri bu bilgisayardan gelen aramaları birkaç dakikalığına durdurdu. Bu arada bilinen bir sayfayı read_page ile, bir kişiyi, yeri ya da şeyi look_up ile okuyabilirsin; yoksa kullanıcıya birkaç dakika sonra yeniden denemesini söyle.",
        "The search services have paused searches from this PC for a few minutes. Meanwhile a known page can be read with read_page, and a person, place or thing with look_up; otherwise tell the user to try again in a few minutes.",
    )
}

pub(crate) fn web_hits(query: &str) -> Result<Vec<Hit>, String> {
    let key = crate::text::fold(query.trim());
    if let Some((_, _, hits)) = RECENT.guard().iter().find(|(q, at, _)| *q == key && at.elapsed() < KEEP) {
        return Ok(hits.clone());
    }
    let kl = if tr() { "&kl=tr-tr" } else { "" };
    let mut hits = Vec::new();
    let resting = REFUSED.guard().is_some_and(|at| at.elapsed() < REST);
    let mut why = resting.then(turned_away);
    if !resting {
        let got = page(&format!("https://html.duckduckgo.com/html/?q={}{kl}", enc(query)), 12);
        if refused(&got) {
            crate::logs::write("foolmoon", "search: DuckDuckGo turned the search away; Bing is asked for 5 minutes");
            *REFUSED.guard() = Some(Instant::now());
            why = Some(turned_away());
        } else {
            match got {
                Ok(html) => hits = parse_ddg(&html),
                Err(e) => why = Some(e),
            }
        }
    }
    // the second one only when the first gives nothing: the words go to one place, not to two
    if hits.is_empty() {
        if let Ok(html) = page(&format!("https://www.bing.com/search?q={}&setlang={}", enc(query), if tr() { "tr" } else { "en" }), 12) {
            hits = parse_bing(&html);
        }
        if let (true, Some(e)) = (hits.is_empty(), why) {
            return Err(e);
        }
    }
    if !hits.is_empty() {
        let mut recent = RECENT.guard();
        recent.retain(|(q, at, _)| at.elapsed() < KEEP && *q != key);
        if recent.len() >= 32 {
            recent.remove(0);
        }
        recent.push((key, Instant::now(), hits.clone()));
    }
    Ok(hits)
}

pub(super) fn search_web(query: &str) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err(t("Ne arayayım?", "What should I search for?"));
    }
    let hits = web_hits(q)?;
    if hits.is_empty() {
        return Err(t("Aramada sonuç çıkmadı; başka kelimelerle dene.", "The search found nothing; try other words."));
    }
    let mut out = String::new();
    for (i, h) in hits.iter().take(8).enumerate() {
        crate::cards::hint(&h.url, &h.title);
        out.push_str(&format!("{}. {}\n{}\n{}\n\n", i + 1, h.title, h.url, h.snippet));
    }
    out.push_str(&t("(Cevabı bunlardan birkaçını read_page ile okuyup ver.)", "(Read one or two of these with read_page and answer from them.)"));
    Ok(out)
}

/* ---------- products ---------- */

/// "₺107.529,00", "24799", "$1,299.99", "12.590" -> the number. A lone separator followed by
/// exactly three digits groups thousands; otherwise the last separator is the decimal one.
pub(crate) fn parse_price(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let t = t.trim_matches(|c| c == '.' || c == ',');
    if t.is_empty() {
        return None;
    }
    let (c, d) = (t.rfind(','), t.rfind('.'));
    let norm = match (c, d) {
        (Some(c), Some(d)) if c > d => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(i), None) | (None, Some(i)) => {
            let sep = t.as_bytes()[i] as char;
            if t.len() - i - 1 == 3 || t.matches(sep).count() > 1 {
                t.replace(sep, "")
            } else {
                t.replace(sep, ".")
            }
        }
        (None, None) => t.to_string(),
    };
    norm.parse::<f64>().ok().filter(|p| *p > 0.0)
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|p| *p > 0.0),
        Value::String(s) => parse_price(s),
        _ => None,
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => decode_entities(s).trim().to_string(),
        Value::Object(o) => o.get("name").map(text_of).unwrap_or_default(),
        Value::Array(a) => a.first().map(text_of).unwrap_or_default(),
        _ => String::new(),
    }
}

fn first_image(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Array(a) => a.iter().find_map(first_image),
        Value::Object(o) => ["url", "contentUrl", "thumbnailUrl"].iter().find_map(|k| o.get(*k).and_then(first_image)),
        _ => None,
    }
}

fn is_product(v: &Value) -> bool {
    let is = |s: &str| s == "Product" || s == "ProductGroup" || s.ends_with("/Product");
    match &v["@type"] {
        Value::String(s) => is(s),
        Value::Array(a) => a.iter().any(|x| x.as_str().is_some_and(is)),
        _ => false,
    }
}

/// One schema.org Product as a card's item, or None when it has no name or picture.
fn product(v: &Value, page_url: &str) -> Option<Value> {
    let name = text_of(&v["name"]);
    if name.is_empty() {
        return None;
    }
    let image = crate::cards::join(page_url, &first_image(&v["image"])?)?;
    let offers: Vec<&Value> = match &v["offers"] {
        Value::Array(a) => a.iter().collect(),
        o @ Value::Object(_) => vec![o],
        _ => Vec::new(),
    };
    let offer = offers.iter().find(|o| num(&o["price"]).or(num(&o["lowPrice"])).is_some()).copied();
    let price = offer.and_then(|o| num(&o["price"]).or(num(&o["lowPrice"])));
    let currency = offer.map(|o| text_of(&o["priceCurrency"])).unwrap_or_default();
    // a list price above the price is what it used to cost
    let old = offer
        .and_then(|o| match &o["priceSpecification"] {
            Value::Array(a) => a.iter().find_map(|s| num(&s["price"])),
            s => num(&s["price"]),
        })
        .filter(|o| price.is_some_and(|p| *o > p * 1.005));
    let link = [&v["url"], offer.map_or(&Value::Null, |o| &o["url"]), &v["@id"]]
        .iter()
        .filter_map(|x| x.as_str())
        .find_map(|u| crate::cards::join(page_url, u).filter(|u| u.starts_with("http")))
        .unwrap_or_else(|| page_url.to_string());
    let rating = num(&v["aggregateRating"]["ratingValue"]).filter(|r| *r <= 5.0);
    let reviews = num(&v["aggregateRating"]["reviewCount"]).or(num(&v["aggregateRating"]["ratingCount"])).map(|n| n as u64);
    let specs: Vec<String> = v["additionalProperty"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| Some(format!("{}: {}", text_of(&p["name"]), text_of(&p["value"]))).filter(|s| s.len() > 3 && s.len() < 60)).take(3).collect())
        .unwrap_or_default();
    Some(json!({
        "name": name.chars().take(160).collect::<String>(),
        "url": link,
        "image": image,
        "price": price,
        "old": old,
        "currency": currency,
        "rating": rating,
        "reviews": reviews,
        "brand": text_of(&v["brand"]),
        "store": crate::cards::host(page_url),
        "specs": specs,
    }))
}

fn walk(v: &Value, page_url: &str, out: &mut Vec<Value>, depth: u32) {
    if depth > 8 || out.len() >= 40 {
        return;
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| walk(x, page_url, out, depth + 1)),
        Value::Object(o) => {
            if is_product(v) {
                if let Some(p) = product(v, page_url) {
                    out.push(p);
                }
                return;
            }
            for k in ["@graph", "itemListElement", "item", "mainEntity", "hasVariant"] {
                if let Some(x) = o.get(k) {
                    walk(x, page_url, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// The products a page describes for search engines (schema.org JSON-LD): name, photo, price,
/// rating and link, as most stores put them in for Google.
pub(crate) fn page_products(html: &str, page_url: &str) -> Vec<Value> {
    let low = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = low[from..].find("application/ld+json").map(|i| from + i) {
        let Some(start) = low[i..].find('>').map(|k| i + k + 1) else { break };
        let Some(end) = low[start..].find("</script").map(|k| start + k) else { break };
        from = end;
        let raw = html[start..end].trim().trim_start_matches("<!--").trim_end_matches("-->");
        // stray control characters in descriptions are what usually breaks these
        let clean: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if let Ok(v) = serde_json::from_str::<Value>(clean.trim()) {
            walk(&v, page_url, &mut out, 0);
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p["name"].as_str().unwrap_or("").to_lowercase()));
    out
}

/// Stores that turn programs away; asking them only costs time.
const CLOSED: &[&str] = &["amazon.", "hepsiburada.com", "cimri.com", "ebay.", "newegg.com", "bestbuy.com", "bhphotovideo.com", "walmart.com", "youtube.com", "wikipedia.org", "reddit.com", "eksisozluk.com", "sikayetvar.com", "quora.com", "facebook.com", "instagram.com", "tiktok.com", "x.com", "twitter.com"];

pub(super) fn find_products(query: &str, count: usize) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err(t("Hangi ürüne bakayım?", "Which product should I look up?"));
    }
    let count = count.clamp(3, 12);
    let mut pages: Vec<String> = Vec::new();
    if tr() {
        pages.push(format!("https://www.n11.com/arama?q={}", enc(q)));
        pages.push(format!("https://www.akakce.com/arama/?q={}", enc(q)));
    }
    let search = format!("{q} {}", if tr() { "fiyat" } else { "price" });
    if let Ok(hits) = web_hits(&search) {
        for h in hits {
            if pages.len() >= 8 {
                break;
            }
            let host = crate::cards::host(&h.url);
            if !CLOSED.iter().any(|c| host.contains(c)) && !pages.iter().any(|p| crate::cards::host(p) == host) {
                pages.push(h.url);
            }
        }
    }
    // every store at once; the slow ones are left behind
    let found: Vec<(String, Vec<Value>)> = std::thread::scope(|s| {
        let jobs: Vec<_> = pages.iter().map(|u| s.spawn(move || (u.clone(), page(u, 8).map(|h| page_products(&h, u)).unwrap_or_default()))).collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    // turn by turn from each store, so one shop does not fill the row
    let mut items: Vec<Value> = Vec::new();
    let mut names = std::collections::HashSet::new();
    for round in 0..4 {
        for (u, list) in &found {
            if let Some(p) = list.get(round) {
                if items.len() < count && names.insert(p["name"].as_str().unwrap_or("").to_lowercase()) {
                    if round == 0 {
                        crate::cards::source(u, p["store"].as_str().unwrap_or(""));
                    }
                    items.push(p.clone());
                }
            }
        }
    }
    if items.is_empty() {
        return Err(t(
            "Mağaza sayfalarında okunabilir ürün bulunamadı. search_web ile arayıp read_page ile bir mağaza sayfasını oku.",
            "No readable products were found on store pages. Search with search_web and read a store page with read_page.",
        ));
    }
    crate::cards::show(json!({"type": "products", "key": q.to_lowercase(), "query": q, "items": items}));
    let mut out = t(
        "Bulunan ürünler (kullanıcı bunları notch'ta fotoğrafları, fiyatları ve mağazalarıyla kart olarak görüyor; en uygun iki üçünü bir iki cümleyle söyle, bağlantı ya da uzun liste okuma):\n",
        "Products found (the user sees them in the notch as cards with their photos, prices and stores; name the two or three best in a sentence or two, without reading out links or the whole list):\n",
    );
    let tr = tr();
    for (i, p) in items.iter().enumerate() {
        let price = p["price"].as_f64().map(|v| format!(" — {} {}", grouped(v, tr), p["currency"].as_str().unwrap_or(""))).unwrap_or_default();
        let old = p["old"].as_f64().map(|v| if tr { format!(" (önceki fiyat {})", grouped(v, tr)) } else { format!(" (was {})", grouped(v, tr)) }).unwrap_or_default();
        let rating = p["rating"].as_f64().map(|r| format!(" — {r:.1}★{}", p["reviews"].as_u64().map(|n| format!(" ({n})")).unwrap_or_default())).unwrap_or_default();
        let specs = p["specs"].as_array().filter(|a| !a.is_empty()).map(|a| format!(" — {}", a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("; "))).unwrap_or_default();
        out.push_str(&format!("{}. {}{price}{old} — {}{rating}{specs}\n   {}\n", i + 1, p["name"].as_str().unwrap_or(""), p["store"].as_str().unwrap_or(""), p["url"].as_str().unwrap_or("")));
    }
    Ok(out)
}

/// 24799.0 -> "24.799" (Turkish) or "24,799"; cents only when there are some.
fn grouped(v: f64, tr: bool) -> String {
    let whole = v.trunc() as u64;
    let cents = (((v - v.trunc()) * 100.0).round() as u64).min(99);
    let (th, dec) = if tr { ('.', ',') } else { (',', '.') };
    let s = whole.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(th);
        }
        out.push(c);
    }
    if cents > 0 {
        out.push_str(&format!("{dec}{cents:02}"));
    }
    out
}

/* ---------- pictures ---------- */

/// Bing's picture results: each one's title, the picture, a small copy Bing keeps, and the page
/// it is on.
pub(crate) fn parse_bing_images(html: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for part in html.split("class=\"iusc\"").skip(1) {
        let Some(m) = attr(part, " m") else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&m) else { continue };
        let (Some(full), Some(page_url)) = (v["murl"].as_str(), v["purl"].as_str()) else { continue };
        if !full.starts_with("http") || out.iter().any(|x| x["image"] == full) {
            continue;
        }
        out.push(json!({
            "title": text_of(&v["t"]),
            "image": full,
            "thumb": v["turl"].as_str().unwrap_or(full),
            "page": page_url,
            "host": crate::cards::host(page_url),
        }));
    }
    out
}

pub(super) fn find_images(query: &str, count: usize) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err(t("Neyin görsellerine bakayım?", "Pictures of what?"));
    }
    let lang = if tr() { "&setlang=tr" } else { "&setlang=en" };
    let html = page(&format!("https://www.bing.com/images/search?q={}&form=HDRSC2{lang}", enc(q)), 12)?;
    let mut items = parse_bing_images(&html);
    items.truncate(count.clamp(4, 16));
    if items.is_empty() {
        return Err(t("Görsel bulunamadı.", "No pictures were found."));
    }
    crate::cards::show(json!({"type": "gallery", "key": q.to_lowercase(), "query": q, "items": items}));
    let list: Vec<String> = items.iter().enumerate().map(|(i, x)| format!("{}. {} ({})", i + 1, x["title"].as_str().unwrap_or(""), x["host"].as_str().unwrap_or(""))).collect();
    Ok(format!(
        "{}\n{}",
        t("Görseller kullanıcıya notch'ta galeri olarak gösterildi (tıklayınca büyüyor). Kısaca ne olduklarını söyle:", "The pictures are shown to the user in the notch as a gallery (a click enlarges one). Say briefly what they show:"),
        list.join("\n")
    ))
}

/* ---------- who or what something is ---------- */

fn wiki_json(url: &str) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into();
    let mut r = agent.get(url).header("User-Agent", &app_agent()).call().map_err(unreached)?;
    if r.status().as_u16() != 200 {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    r.body_mut().read_json::<Value>().map_err(|e| e.to_string())
}

/// The summary of the Wikipedia article that best matches `topic` in one language.
fn wiki(topic: &str, lang: &str) -> Option<Value> {
    let found = wiki_json(&format!("https://{lang}.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&srlimit=1&format=json&utf8=1", enc(topic))).ok()?;
    let title = found["query"]["search"][0]["title"].as_str()?.replace(' ', "_");
    let s = wiki_json(&format!("https://{lang}.wikipedia.org/api/rest_v1/page/summary/{}", enc(&title).replace('+', "_"))).ok()?;
    (s["type"] != "disambiguation" && s["extract"].as_str().is_some_and(|e| !e.is_empty())).then_some(s)
}

pub(super) fn look_up(topic: &str) -> Result<String, String> {
    let q = topic.trim();
    if q.is_empty() {
        return Err(t("Neye bakayım?", "Look up what?"));
    }
    let first = if tr() { "tr" } else { "en" };
    let s = wiki(q, first).or_else(|| if first == "tr" { wiki(q, "en") } else { None }).ok_or_else(|| t("Bununla ilgili bir ansiklopedi maddesi bulunamadı; search_web ile ara.", "No encyclopedia article was found for that; try search_web."))?;
    let title = text_of(&s["title"]);
    let url = s["content_urls"]["desktop"]["page"].as_str().unwrap_or("").to_string();
    let extract = text_of(&s["extract"]);
    // the small copy is always a photo or a PNG; the original may be a drawing (SVG) no card can show
    let image = s["thumbnail"]["source"].as_str().or(s["originalimage"]["source"].as_str().filter(|u| !u.to_ascii_lowercase().contains(".svg"))).unwrap_or("");
    crate::cards::source(&url, &format!("{title} — Wikipedia"));
    crate::cards::show(json!({
        "type": "entity",
        "key": title.to_lowercase(),
        "title": title,
        "description": text_of(&s["description"]),
        "summary": extract.chars().take(600).collect::<String>(),
        "image": image,
        "url": url,
        "host": crate::cards::host(&url),
    }));
    Ok(format!("{title}\n{}\n{url}\n\n{extract}", text_of(&s["description"])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_search_page_gives_the_real_addresses() {
        let html = r#"<li class="b_algo" data-id><div><a class="tilk" href="https://www.bing.com/ck/a?!&amp;&amp;p=x&amp;u=a1aHR0cHM6Ly9vdGhlci5leGFtcGxlLw&amp;ntb=1">x</a></div><h2><a target="_blank" href="https://www.bing.com/ck/a?!&amp;&amp;p=a5&amp;ptn=3&amp;u=a1aHR0cHM6Ly93d3cubWdtLmdvdi50ci8_aWw9MQ&amp;ntb=1" h="ID=SERP,5144.2"><strong>İstanbul</strong> hava</a></h2><p class="b_lineclamp2" data-x="">3 g&#252;nl&#252;k tahmin</p></li>
            <li class="b_algo"><h2><a href="https://plain.example/">Plain</a></h2></li><li class="b_algo"><h2><a href="https://www.bing.com/ck/a?u=a1%%">Broken</a></h2></li>"#;
        let hits = parse_bing(html);
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert_eq!((hits[0].url.as_str(), hits[0].title.as_str(), hits[0].snippet.as_str()), ("https://www.mgm.gov.tr/?il=1", "İstanbul hava", "3 günlük tahmin"));
        assert_eq!(hits[1].url, "https://plain.example/");
    }

    /// A model searched for the same words again within one task, and every search sent brought
    /// DuckDuckGo turning the PC away sooner.
    #[test]
    fn the_same_search_again_within_minutes_is_not_sent_again() {
        let hit = Hit { title: "Rust".into(), url: "https://rust-lang.org/".into(), snippet: String::new() };
        RECENT.guard().push((crate::text::fold("rust dili nedir"), Instant::now(), vec![hit.clone()]));
        // asked again in other letters: answered from before, with nothing sent
        assert_eq!(web_hits("  Rust dili NEDİR ").unwrap(), vec![hit]);
        // a page a site will not let programs read says to read another one
        assert!(super::web::refusal(202).contains("202") && super::web::refusal(202) != super::web::refusal(500));
    }

    #[test]
    fn a_search_turned_away_is_told_apart_from_one_that_found_nothing() {
        assert!(refused(&Err("HTTP 202".into())));
        assert!(refused(&Ok(r#"<form id="challenge-form" action="//duckduckgo.com/anomaly.js">"#.into())));
        assert!(!refused(&Ok(r#"<div class="no-results">No results.</div>"#.into())));
        assert!(!refused(&Err("Could not connect".into())));
    }

    #[test]
    fn search_results_come_with_their_real_addresses_and_without_ads() {
        let html = r#"<div class="result results_links"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.n11.com%2Farama%3Fq%3Dlaptop%26x%3D%C3%BC&amp;rut=abc">Laptop &amp; Fiyatları</a>
            <a class="result__snippet" href="//duckduckgo.com/l/?uddg=x">En iyi <b>laptop</b> burada</a></div>
            <div class="result result--ad"><a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=shop.example&amp;u3=x">Ad</a></div>
            <div class="result"><a class="result__a" href="https://example.org/direct">Direct</a></div>"#;
        let hits = parse_ddg(html);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].url, "https://www.n11.com/arama?q=laptop&x=ü");
        assert_eq!(hits[0].title, "Laptop & Fiyatları");
        assert_eq!(hits[0].snippet, "En iyi laptop burada");
        assert_eq!(hits[1].url, "https://example.org/direct");
    }

    #[test]
    fn prices_are_read_the_way_each_store_writes_them() {
        assert_eq!(parse_price("₺107.529,00"), Some(107529.0));
        assert_eq!(parse_price("$1,299.99"), Some(1299.99));
        assert_eq!(parse_price("24799"), Some(24799.0));
        assert_eq!(parse_price("12590.35"), Some(12590.35));
        assert_eq!(parse_price("12.590"), Some(12590.0));
        assert_eq!(parse_price("1.299.000"), Some(1299000.0));
        assert_eq!(parse_price("19,9"), Some(19.9));
        assert_eq!(parse_price("free"), None);
        assert_eq!(parse_price("0"), None);
    }

    #[test]
    fn products_come_from_a_pages_search_engine_data() {
        let html = r#"<html><script type="application/ld+json">{"@context":"https://schema.org","@type":"ItemList","itemListElement":[
            {"@type":"ListItem","position":1,"item":{"@type":"Product","name":"Lenovo Ideapad Slim 3","url":"/urun/lenovo-1","image":["https://cdn.example.com/a.png"],"brand":{"@type":"Brand","name":"Lenovo"},
              "offers":{"@type":"Offer","priceCurrency":"TRY","price":"24799","priceSpecification":{"@type":"UnitPriceSpecification","priceType":"https://schema.org/ListPrice","price":"29999"}},
              "aggregateRating":{"ratingValue":"4.6","reviewCount":"120"},"additionalProperty":[{"name":"RAM","value":"8 GB"},{"name":"SSD","value":"512 GB"}]}},
            {"@type":"ListItem","position":2,"item":{"@type":"Product","name":"No picture","offers":{"price":10}}},
            {"@type":"ListItem","position":3,"item":{"@type":"Product","name":"Lenovo Ideapad Slim 3","image":"https://cdn.example.com/b.png"}}]}</script>
            <script type='application/ld+json'>{"@graph":[{"@type":["Product"],"name":"Asus TUF &amp; F15","image":{"url":"//img.example.com/t.jpg"},"offers":[{"@type":"AggregateOffer","lowPrice":31999.5,"priceCurrency":"TRY"}]}]}</script>
            <script type="application/ld+json">{ broken</script></html>"#;
        let p = page_products(html, "https://www.n11.com/arama?q=laptop");
        assert_eq!(p.len(), 2, "{p:?}");
        assert_eq!(p[0]["name"], "Lenovo Ideapad Slim 3");
        assert_eq!(p[0]["url"], "https://www.n11.com/urun/lenovo-1");
        assert_eq!(p[0]["price"], 24799.0);
        assert_eq!(p[0]["old"], 29999.0);
        assert_eq!(p[0]["currency"], "TRY");
        assert_eq!(p[0]["rating"], 4.6);
        assert_eq!(p[0]["reviews"], 120);
        assert_eq!(p[0]["brand"], "Lenovo");
        assert_eq!(p[0]["store"], "n11.com");
        assert_eq!(p[0]["specs"], json!(["RAM: 8 GB", "SSD: 512 GB"]));
        assert_eq!(p[1]["name"], "Asus TUF & F15");
        assert_eq!(p[1]["image"], "https://img.example.com/t.jpg");
        assert_eq!(p[1]["price"], 31999.5);
        assert_eq!(p[1]["old"], Value::Null);
    }

    #[test]
    fn picture_results_keep_the_picture_its_small_copy_and_its_page() {
        let html = r#"<a class="iusc" style="h" m="{&quot;purl&quot;:&quot;https://www.example.com/fjords/&quot;,&quot;murl&quot;:&quot;https://img.example.com/f.jpg&quot;,&quot;turl&quot;:&quot;https://tse1.mm.bing.net/th?id=OIP.x&amp;pid=15.1&quot;,&quot;t&quot;:&quot;Norwegian Fjords&quot;}" href="/x">
            <a class="iusc" m="{&quot;purl&quot;:&quot;https://www.example.com/fjords/&quot;,&quot;murl&quot;:&quot;https://img.example.com/f.jpg&quot;}">
            <a class="iusc" m="not json">"#;
        let g = parse_bing_images(html);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0]["title"], "Norwegian Fjords");
        assert_eq!(g[0]["thumb"], "https://tse1.mm.bing.net/th?id=OIP.x&pid=15.1");
        assert_eq!(g[0]["host"], "example.com");
    }

    #[test]
    fn prices_are_written_with_the_languages_grouping() {
        assert_eq!(grouped(24799.0, true), "24.799");
        assert_eq!(grouped(1299.5, true), "1.299,50");
        assert_eq!(grouped(1299.99, false), "1,299.99");
        assert_eq!(grouped(999.0, false), "999");
        assert_eq!(pct("a%2Fb+c%C3%BC%zz%4"), "a/b cü%zz%4");
    }

    /// The real search and a page from it, by hand: `cargo test live_search -- --ignored --nocapture`.
    /// Several searches in a row, as one task makes them, each with results, and the first
    /// result's page read as text.
    #[test]
    #[ignore]
    fn live_search_finds_and_reads_pages() {
        let mut first = String::new();
        for q in ["dolar kuru bugün", "Rust programming language", "İstanbul hava durumu", "en iyi kablosuz kulaklık 2026", "Kapadokya balon turu fiyat", "Windows 11 notification settings"] {
            // a few seconds apart, as one person searching would
            std::thread::sleep(Duration::from_secs(3));
            let t = std::time::Instant::now();
            let hits = web_hits(q).unwrap_or_default();
            println!("{q}: {} results in {:?}", hits.len(), t.elapsed());
            for h in hits.iter().take(2) {
                println!("  {} | {}", h.title, h.url);
            }
            assert!(hits.len() >= 3, "too few results for {q}");
            if first.is_empty() {
                first = hits[0].url.clone();
            }
        }
        let t = std::time::Instant::now();
        let page = super::run("t", "read_page", &json!({"url": first}));
        println!("read {first}: {:?} chars in {:?}", page.as_ref().map(|p| p.len()), t.elapsed());
        assert!(page.is_ok_and(|p| p.len() > 300));
    }

    /// The real sites, by hand: `cargo test live_sites -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_sites_still_give_products_pictures_and_topics() {
        let cards = |kind: &str| {
            crate::moon::EVENTS.guard().iter().filter(|e| e["payload"]["update"]["block"]["type"] == kind).map(|e| e["payload"]["update"]["block"].clone()).collect::<Vec<_>>()
        };
        for q in ["oyuncu laptop", "kablosuz kulaklık"] {
            let said = find_products(q, 8);
            println!("{q}: {said:?}");
            assert!(said.is_ok());
        }
        let products = cards("products");
        for p in products.iter().flat_map(|b| b["items"].as_array().cloned().unwrap_or_default()) {
            println!("  {} | {} {} | {} | {}", p["name"], p["price"], p["currency"], p["store"], p["image"]);
            assert!(p["image"].as_str().is_some_and(|i| i.starts_with("http")));
        }
        assert!(products.iter().all(|b| b["items"].as_array().is_some_and(|i| i.len() >= 3)), "too few products: {products:?}");
        println!("{:?}", find_images("Kapadokya", 8));
        assert!(cards("gallery").first().and_then(|b| b["items"].as_array().map(|i| i.len())).unwrap_or(0) >= 4);
        println!("{:?}", look_up("Kapadokya"));
        assert!(cards("entity").first().is_some_and(|b| b["summary"].as_str().is_some_and(|s| s.len() > 40)));
        // every store's photo, the gallery's small copies and big pictures, and the topic's picture come through
        let mut pics: Vec<String> = Vec::new();
        let mut stores = std::collections::HashSet::new();
        for p in products.iter().flat_map(|b| b["items"].as_array().cloned().unwrap_or_default()) {
            if stores.insert(p["store"].to_string()) {
                pics.push(p["image"].as_str().unwrap_or_default().to_string());
            }
        }
        for g in cards("gallery")[0]["items"].as_array().unwrap().iter().take(3) {
            pics.push(g["thumb"].as_str().unwrap_or_default().to_string());
            pics.push(g["image"].as_str().unwrap_or_default().to_string());
        }
        pics.extend(cards("entity")[0]["image"].as_str().map(str::to_string));
        let mut failed = 0;
        for u in &pics {
            let got = crate::cards::small(u);
            println!("  {u}: {:?}", got.as_ref().map(|j| j.len()));
            failed += got.is_err() as usize;
        }
        assert!(failed * 3 <= pics.len(), "{failed} of {} pictures failed", pics.len());
        println!("{:?}", search_web("rust programming language release"));
    }
}
