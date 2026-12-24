//! What a game costs in every shop, as the shops tell anybody who asks: no account, no key, nothing about the user but the country the
//! prices are for. Steam, GOG and Microsoft give the prices of that country; the rest (Epic among them) come from CheapShark, which
//! knows the shops' prices in the United States, and are marked so.

use super::{change, kept};
use crate::games::norm;
use crate::tools::{enc, t};
use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const WHO: &str = "game-price-client/1.0";
const SHARK: &str = "https://www.cheapshark.com";

/// One shop's price for a game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Price {
    pub shop: String,
    /// The shop's name for it, when it is another edition.
    pub title: String,
    pub now: f64,
    pub was: f64,
    pub off: u32,
    pub cur: String,
    /// `now` in the user's own money.
    pub here: Option<f64>,
    pub url: String,
    /// The end of the offer (Unix seconds); 0 when it is not said.
    pub until: u64,
    /// Not the price of the user's country.
    pub us: bool,
}

/// A game that is waited for.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Wish {
    pub name: String,
    pub steam: String,
    pub art: String,
    /// "Tell me at this much or less", in the user's money. None: at any new lowest price.
    pub target: Option<f64>,
    pub best: Option<Price>,
    /// The price that was told last.
    pub told: Option<f64>,
    pub at: u64,
}

/* ---------- asking ---------- */

/// One for all, so that a way to a shop that is open is used again.
fn agent() -> &'static ureq::Agent {
    static ONE: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    ONE.get_or_init(|| ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).timeout_global(Some(Duration::from_secs(12))).http_status_as_error(true).build().into())
}
pub fn bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let one = || agent().get(url).header("User-Agent", WHO).call().and_then(|mut r| r.body_mut().with_config().limit(limit).read_to_vec());
    match one() {
        // a shop that says no is not asked again; a way that did not open is tried once more
        Err(e) if !matches!(e, ureq::Error::StatusCode(_) | ureq::Error::BodyExceedsLimit(_)) => one(),
        r => r,
    }
    .map_err(|e| e.to_string())
}
fn get(url: &str) -> Result<Value, String> {
    serde_json::from_slice(&bytes(url, 8 << 20)?).map_err(|e| e.to_string())
}

fn locale(what: u32) -> Option<String> {
    let mut b = [0u16; 32];
    let n = unsafe { windows::Win32::Globalization::GetLocaleInfoEx(windows::core::PCWSTR::null(), what, Some(&mut b)) };
    (n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
}
/// The country Windows is set to, in two letters.
fn country() -> String {
    let mut b = [0u16; 8];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultGeoName(&mut b) };
    let c = if n > 1 { String::from_utf16_lossy(&b[..n as usize - 1]) } else { String::new() };
    if c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()) { c } else { "US".into() }
}
/// The money of the user's settings.
fn money() -> String {
    locale(windows::Win32::Globalization::LOCALE_SINTLSYMBOL).filter(|c| c.len() == 3).unwrap_or_else(|| "USD".into())
}
fn at_home(p: &mut Price) {
    p.here = crate::convert::change(p.now, &p.cur, &money());
}

/// What Steam's shop says of up to fifty of its numbers.
pub fn steam_items(ids: &[String], assets: bool) -> Result<Vec<Value>, String> {
    let ids: Vec<Value> = ids.iter().filter_map(|i| i.parse::<u32>().ok()).map(|i| json!({"appid": i})).collect();
    let q = json!({"ids": ids, "context": {"language": if crate::tools::tr() { "turkish" } else { "english" }, "country_code": country()}, "data_request": {"include_assets": assets}});
    let v = get(&format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1?input_json={}", enc(&q.to_string())))?;
    v["response"]["store_items"].as_array().cloned().ok_or_else(|| "empty".into())
}

/* ---------- reading the answers (pure) ---------- */

/// "$2.99", "₺96,50", "2,99€", "1.499,00 TL": which money it is, where the shop does not say it any other way.
fn sign(s: &str) -> Option<&'static str> {
    [("TL", "TRY"), ("₺", "TRY"), ("€", "EUR"), ("£", "GBP"), ("CDN$", "CAD"), ("A$", "AUD"), ("R$", "BRL"), ("zł", "PLN"), ("₴", "UAH"), ("₹", "INR"), ("¥", "JPY"), ("₩", "KRW"), ("CHF", "CHF"), ("руб", "RUB"), ("₸", "KZT"), ("kr", "NOK"), ("$", "USD")].iter().find(|(a, _)| s.contains(a)).map(|x| x.1)
}
fn steam_price(v: &Value) -> Option<Price> {
    let id = v["appid"].as_u64()?;
    let base = Price { shop: "Steam".into(), url: format!("https://store.steampowered.com/app/{id}"), cur: "USD".into(), ..Default::default() };
    if v["is_free"] == true {
        return Some(base);
    }
    let p = &v["best_purchase_option"];
    let cents = |k: &str| p[k].as_str().and_then(|s| s.parse::<f64>().ok()).map(|c| c / 100.0);
    let now = cents("final_price_in_cents")?;
    let until = p["active_discounts"].as_array().and_then(|d| d.iter().filter_map(|d| d["discount_end_date"].as_u64()).max()).unwrap_or(0);
    Some(Price { now, was: cents("original_price_in_cents").unwrap_or(now), off: p["discount_pct"].as_u64().unwrap_or(0) as u32, cur: sign(p["formatted_final_price"].as_str()?)?.into(), until, ..base })
}
fn gog_price(p: &Value) -> Option<Price> {
    let n = |k: &str| p["price"][k]["amount"].as_str().and_then(|s| s.parse::<f64>().ok());
    let (now, was) = (n("finalMoney")?, n("baseMoney")?);
    let off = if was > 0.0 { ((1.0 - now / was) * 100.0).round() as u32 } else { 0 };
    Some(Price { shop: "GOG".into(), title: p["title"].as_str()?.into(), now, was, off, cur: p["price"]["finalMoney"]["currency"].as_str()?.into(), url: p["storeLink"].as_str()?.into(), ..Default::default() })
}
/// The price anybody pays: an offer for members only names what one has to have.
fn ms_price(p: &Value) -> Option<Price> {
    let id = p["ProductId"].as_str()?;
    let (mut now, mut was, mut cur, mut until) = (f64::MAX, 0.0, String::new(), 0);
    for d in p["DisplaySkuAvailabilities"].as_array()? {
        for a in d["Availabilities"].as_array().into_iter().flatten() {
            let can = a["Actions"].as_array().is_some_and(|x| x.iter().any(|x| x == "Purchase"));
            let member = a["Remediations"].as_array().is_some_and(|r| !r.is_empty());
            let o = &a["OrderManagementData"]["Price"];
            let (Some(l), Some(m)) = (o["ListPrice"].as_f64(), o["MSRP"].as_f64()) else { continue };
            if d["Sku"]["SkuType"] == "trial" || !can || member || l >= now {
                continue;
            }
            (now, was, cur) = (l, m, o["CurrencyCode"].as_str().unwrap_or("USD").to_string());
            until = a["Conditions"]["EndDate"].as_str().and_then(when).unwrap_or(0);
        }
    }
    let off = if was > now { ((1.0 - now / was) * 100.0).round() as u32 } else { 0 };
    let far = crate::notes::now() / 1000 + 200 * 86_400;
    (now < f64::MAX).then(|| Price { shop: "Microsoft".into(), title: p["LocalizedProperties"][0]["ProductTitle"].as_str().unwrap_or_default().into(), now, was: was.max(now), off, cur, url: format!("https://www.xbox.com/games/store/-/{id}"), until: if off > 0 && until < far { until } else { 0 }, ..Default::default() })
}
/// "2026-12-29T09:59:59.000Z" in Unix seconds.
fn when(s: &str) -> Option<u64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // (days since 1970 of a date: Howard Hinnant's way)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from(days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?).ok()
}
/// CheapShark's numbers for the shops it knows (Steam and GOG are asked themselves).
const SHOPS: [(&str, &str); 11] = [
    ("25", "Epic"), ("3", "Green Man Gaming"), ("15", "Fanatical"), ("11", "Humble"), ("13", "Ubisoft"), ("2", "GamersGate"), ("21", "WinGameStore"), ("23", "GameBillet"), ("27", "Gamesplanet"), ("30", "IndieGala"), ("35", "DreamGame"),
];
fn shark_price(d: &Value) -> Option<Price> {
    let shop = SHOPS.iter().find(|s| d["storeID"] == s.0)?.1;
    let n = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok());
    let now = n(&d["price"]).or_else(|| n(&d["salePrice"]))?;
    let was = n(&d["retailPrice"]).or_else(|| n(&d["normalPrice"])).unwrap_or(now);
    Some(Price { shop: shop.into(), now, was, off: n(&d["savings"]).unwrap_or(0.0).round() as u32, cur: "USD".into(), url: format!("{SHARK}/redirect?dealID={}", d["dealID"].as_str()?), us: true, ..Default::default() })
}
/// Whether a shop's title is the game that was looked for: the same words, or those and an edition's name.
fn same(want: &str, title: &str) -> bool {
    let (w, h) = (norm(want), norm(title));
    let edition = |r: &str| ["edition", "windows", "pc", "xbox one", "xbox series x s", "game preview"].iter().any(|e| r.ends_with(e)) && !r.contains("dlc");
    !w.is_empty() && (w == h || h.strip_prefix(&format!("{w} ")).is_some_and(edition))
}
/// The one with the very name, or else the first edition of it.
fn choose<'a>(want: &str, all: &'a [Value], title: impl Fn(&Value) -> String) -> Option<&'a Value> {
    all.iter().find(|p| norm(&title(p)) == norm(want)).or_else(|| all.iter().find(|p| same(want, &title(p))))
}

/* ---------- one game ---------- */

fn gog_find(q: &str, n: u32) -> Result<Vec<Value>, String> {
    let v = get(&format!("https://catalog.gog.com/v1/catalog?limit={n}&query=like:{}&countryCode={}&currencyCode=USD&locale=en-US&productType=in:game,pack", enc(q).replace('+', "%20"), country()))?;
    Ok(v["products"].as_array().cloned().unwrap_or_default())
}
fn ms_find(q: &str) -> Result<Vec<Value>, String> {
    let v = get(&format!("https://displaycatalog.mp.microsoft.com/v7.0/productFamilies/autosuggest?market={}&languages={}&productFamilyNames=Games&query={}", country(), lang(), enc(q)))?;
    Ok(v["Results"].as_array().into_iter().flatten().flat_map(|r| r["Products"].as_array().cloned().unwrap_or_default()).collect())
}
fn lang() -> &'static str {
    if crate::tools::tr() { "tr-TR" } else { "en-US" }
}
fn ms_products(ids: &[String]) -> Result<Vec<Value>, String> {
    let v = get(&format!("https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={}&languages={}&MS-CV=a.1", ids.join(","), country(), lang()))?;
    Ok(v["Products"].as_array().cloned().unwrap_or_default())
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Found {
    /// The cheapest first.
    prices: Vec<Price>,
    /// The lowest it ever cost in the United States, and when (Unix seconds).
    low: Option<(f64, u64)>,
    /// The shops that did not answer.
    silent: Vec<&'static str>,
    money: String,
}

type Part = Result<(Vec<Price>, Option<(f64, u64)>), String>;
/// Asks every shop at the same time.
fn everywhere(name: &str, steam: &str) -> Found {
    let ask = |shop: &str| -> Part {
        let one = |p: Option<Price>| Ok((p.into_iter().collect(), None));
        match shop {
            "Steam" if steam.is_empty() => {
                let v = get(&format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={}", enc(name), country()))?;
                let all = v["items"].as_array().cloned().unwrap_or_default();
                let Some(id) = choose(name, &all, |p| p["name"].as_str().unwrap_or_default().into()).and_then(|p| p["id"].as_u64()) else { return one(None) };
                one(steam_items(&[id.to_string()], false)?.first().and_then(steam_price))
            }
            "Steam" => one(steam_items(&[steam.to_string()], false)?.first().and_then(steam_price)),
            "GOG" => one(choose(name, &gog_find(name, 12)?, |p| p["title"].as_str().unwrap_or_default().into()).and_then(gog_price)),
            "Microsoft" => {
                let l = ms_find(name)?;
                let Some(id) = choose(name, &l, |p| p["Title"].as_str().unwrap_or_default().into()).and_then(|p| p["ProductId"].as_str()) else { return one(None) };
                one(ms_products(&[id.to_string()])?.first().and_then(ms_price))
            }
            _ => {
                let l = match steam.is_empty() {
                    false => get(&format!("{SHARK}/api/1.0/games?steamAppID={}", enc(steam)))?,
                    true => get(&format!("{SHARK}/api/1.0/games?title={}&limit=20", enc(name)))?,
                };
                let all = l.as_array().cloned().unwrap_or_default();
                let g = if steam.is_empty() { choose(name, &all, |p| p["external"].as_str().unwrap_or_default().into()) } else { all.first() };
                let Some(id) = g.and_then(|g| g["gameID"].as_str()) else { return one(None) };
                let v = get(&format!("{SHARK}/api/1.0/games?id={}", enc(id)))?;
                let low = v["cheapestPriceEver"]["price"].as_str().and_then(|p| p.parse().ok()).zip(v["cheapestPriceEver"]["date"].as_u64());
                Ok((v["deals"].as_array().into_iter().flatten().filter_map(shark_price).collect(), low))
            }
        }
    };
    let mut f = Found { money: money(), ..Default::default() };
    std::thread::scope(|s| {
        let all: Vec<_> = ["Steam", "GOG", "Microsoft", "CheapShark"].map(|n| (n, s.spawn(move || ask(n)))).into_iter().collect();
        for (n, h) in all {
            match h.join().unwrap_or_else(|_| Err("stopped".into())) {
                Ok((p, low)) => {
                    f.prices.extend(p);
                    f.low = f.low.or(low);
                }
                Err(_) => f.silent.push(n),
            }
        }
    });
    for p in &mut f.prices {
        at_home(p);
        if norm(&p.title) == norm(name) {
            p.title.clear();
        }
    }
    f.prices.sort_by(|a, b| a.here.unwrap_or(f64::MAX).total_cmp(&b.here.unwrap_or(f64::MAX)));
    f
}

static SEEN: Mutex<Option<HashMap<String, (Instant, Value)>>> = Mutex::new(None);
/// An answer is good for a while: the shops are not asked again for each look.
fn once(key: String, long: Duration, f: impl FnOnce() -> Result<(Value, bool), String>) -> Result<Value, String> {
    if let Some((at, v)) = SEEN.guard().get_or_insert_default().get(&key) {
        if at.elapsed() < long {
            return Ok(v.clone());
        }
    }
    let (v, whole) = f()?;
    if whole {
        let mut s = SEEN.guard();
        let m = s.get_or_insert_default();
        m.retain(|_, x| x.0.elapsed() < Duration::from_secs(3600));
        m.insert(key, (Instant::now(), v.clone()));
    }
    Ok(v)
}
async fn away<R: Send + 'static>(f: impl FnOnce() -> Result<R, String> + Send + 'static) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}
fn offline() -> String {
    t("Mağazalara ulaşılamadı; internet bağlantısını kontrol et.", "The shops could not be reached; check the internet connection.")
}
fn told(f: &Found) -> Value {
    json!({"prices": f.prices, "low": f.low.map(|l| json!({"now": l.0, "at": l.1, "here": crate::convert::change(l.0, "USD", &f.money)})), "silent": f.silent, "money": f.money})
}

/// What a game costs in every shop. `steam` is its number there, when it is known.
#[tauri::command]
pub async fn play_prices(name: String, steam: String) -> Result<Value, String> {
    away(move || {
        once(format!("one|{steam}|{}", norm(&name)), Duration::from_secs(1800), || {
            let f = everywhere(&name, &steam);
            if f.silent.len() == 4 {
                return Err(offline());
            }
            Ok((told(&f), f.silent.is_empty()))
        })
    })
    .await
}

/// Games of this name in all shops: one line for each, whoever sells it.
#[tauri::command]
pub async fn play_search(q: String) -> Result<Value, String> {
    away(move || {
        let q = q.trim().chars().take(80).collect::<String>();
        if norm(&q).len() < 2 {
            return Ok(json!([]));
        }
        once(format!("find|{}", norm(&q)), Duration::from_secs(1800), || {
            let (steam, gog, ms) = std::thread::scope(|s| {
                let a = s.spawn(|| get(&format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={}", enc(&q), country())));
                let b = s.spawn(|| gog_find(&q, 12));
                let c = s.spawn(|| ms_find(&q));
                (a.join().unwrap_or_else(|_| Err(String::new())), b.join().unwrap_or_else(|_| Err(String::new())), c.join().unwrap_or_else(|_| Err(String::new())))
            });
            if steam.is_err() && gog.is_err() && ms.is_err() {
                return Err(offline());
            }
            let whole = steam.is_ok() && gog.is_ok() && ms.is_ok();
            let mut out: Vec<Value> = vec![];
            let mut put = |name: &str, id: String, art: String| {
                if !name.is_empty() && !norm(name).ends_with("soundtrack") && !out.iter().any(|o| norm(o["name"].as_str().unwrap_or_default()) == norm(name)) {
                    out.push(json!({"name": name, "steam": id, "art": art}));
                }
            };
            for i in steam.ok().and_then(|v| v["items"].as_array().cloned()).unwrap_or_default() {
                put(i["name"].as_str().unwrap_or_default(), i["id"].to_string(), i["tiny_image"].as_str().unwrap_or_default().into());
            }
            for i in gog.unwrap_or_default() {
                put(i["title"].as_str().unwrap_or_default(), String::new(), i["coverHorizontal"].as_str().unwrap_or_default().into());
            }
            for i in ms.unwrap_or_default() {
                put(i["Title"].as_str().unwrap_or_default(), String::new(), i["Icon"].as_str().map(|u| format!("https:{u}?w=231&h=231")).unwrap_or_default());
            }
            Ok((json!(out), whole))
        })
    })
    .await
}

/* ---------- what is cheaper now ---------- */

/// Epic's games that cost nothing for a while; the ones of next week too. Pure.
fn free(v: &Value, tr: bool) -> Vec<Value> {
    v["data"]["Catalog"]["searchStore"]["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let of = |k: &str| e["promotions"][k].as_array().into_iter().flatten().flat_map(|o| o["promotionalOffers"].as_array().into_iter().flatten()).find(|o| o["discountSetting"]["discountPercentage"].as_u64() == Some(0)).cloned();
            let (o, soon) = of("promotionalOffers").map(|o| (o, false)).or_else(|| of("upcomingPromotionalOffers").map(|o| (o, true)))?;
            let slug = [&e["offerMappings"][0]["pageSlug"], &e["catalogNs"]["mappings"][0]["pageSlug"], &e["productSlug"]].into_iter().filter_map(|s| s.as_str()).map(|s| s.trim_end_matches("/home").to_string()).find(|s| !s.is_empty() && s != "[]");
            let l = if tr { "tr" } else { "en-US" };
            let art = e["keyImages"].as_array().into_iter().flatten().find(|i| ["OfferImageWide", "DieselStoreFrontWide", "Thumbnail"].contains(&i["type"].as_str().unwrap_or_default())).and_then(|i| i["url"].as_str()).unwrap_or_default();
            Some(json!({"name": e["title"], "art": art, "soon": soon, "from": o["startDate"].as_str().and_then(when), "until": o["endDate"].as_str().and_then(when), "url": slug.map_or(format!("https://store.epicgames.com/{l}/free-games"), |s| format!("https://store.epicgames.com/{l}/p/{s}"))}))
        })
        .collect()
}

fn deal(name: &str, steam: String, art: &str, mut p: Price) -> Value {
    at_home(&mut p);
    p.title.clear();
    json!({"name": name, "steam": steam, "art": art, "price": p})
}

fn deals_of(shop: &str) -> Result<Vec<Value>, String> {
    let mut out: Vec<Value> = vec![];
    match shop {
        "steam" => {
            let v = get(&format!("https://store.steampowered.com/api/featuredcategories?cc={}&l=english", country()))?;
            for i in ["specials", "top_sellers", "new_releases"].iter().flat_map(|k| v[k]["items"].as_array().cloned().unwrap_or_default()) {
                let id = i["id"].to_string();
                let (Some(now), Some(was), Some(name)) = (i["final_price"].as_f64(), i["original_price"].as_f64(), i["name"].as_str()) else { continue };
                if i["discounted"] != true || i["type"].as_u64() != Some(0) || out.iter().any(|o| o["steam"] == id.as_str()) {
                    continue;
                }
                let p = Price { shop: "Steam".into(), now: now / 100.0, was: was / 100.0, off: i["discount_percent"].as_u64().unwrap_or(0) as u32, cur: i["currency"].as_str().unwrap_or("USD").into(), url: format!("https://store.steampowered.com/app/{id}"), until: i["discount_expiration"].as_u64().unwrap_or(0), ..Default::default() };
                out.push(deal(name, id, i["header_image"].as_str().unwrap_or_default(), p));
            }
        }
        "gog" => {
            let v = get(&format!("https://catalog.gog.com/v1/catalog?limit=30&discounted=eq:true&order=desc:trending&countryCode={}&currencyCode=USD&locale=en-US&productType=in:game,pack", country()))?;
            for p in v["products"].as_array().into_iter().flatten() {
                if let Some(x) = gog_price(p) {
                    out.push(deal(p["title"].as_str().unwrap_or_default(), String::new(), p["coverHorizontal"].as_str().unwrap_or_default(), x));
                }
            }
        }
        _ => {
            let ids: Vec<&str> = SHOPS.iter().map(|s| s.0).collect();
            let v = get(&format!("{SHARK}/api/1.0/deals?storeID={}&onSale=1&pageSize=60&sortBy=DealRating", ids.join(",")))?;
            for d in v.as_array().into_iter().flatten() {
                let name = d["title"].as_str().unwrap_or_default();
                // (the same game in the next shop: the first is the better offer)
                if out.iter().any(|o| norm(o["name"].as_str().unwrap_or_default()) == norm(name)) {
                    continue;
                }
                if let Some(x) = shark_price(d) {
                    out.push(deal(name, d["steamAppID"].as_str().unwrap_or_default().into(), d["thumb"].as_str().unwrap_or_default(), x));
                }
            }
        }
    }
    Ok(out)
}

/// The offers of the shops, and Epic's free games. (Microsoft has no list of its offers to ask for; its price stands with each game.)
#[tauri::command]
pub async fn play_deals() -> Result<Value, String> {
    away(|| {
        once("deals".into(), Duration::from_secs(1800), || {
            const FROM: [(&str, &str); 3] = [("steam", "Steam"), ("gog", "GOG"), ("others", "CheapShark")];
            let (parts, gifts) = std::thread::scope(|s| {
                let all: Vec<_> = FROM.iter().map(|f| s.spawn(|| deals_of(f.0))).collect();
                let e = s.spawn(|| get(&format!("https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale={}&country={}", if crate::tools::tr() { "tr" } else { "en-US" }, country())));
                (all.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(String::new()))).collect::<Vec<_>>(), e.join().unwrap_or_else(|_| Err(String::new())))
            });
            let mut silent: Vec<&str> = parts.iter().zip(FROM).filter(|(p, _)| p.is_err()).map(|(_, f)| f.1).collect();
            if gifts.is_err() {
                silent.push("Epic");
            }
            if silent.len() == 4 {
                return Err(offline());
            }
            let list: Vec<Value> = parts.into_iter().flatten().flatten().collect();
            Ok((json!({"list": list, "free": gifts.map(|g| free(&g, crate::tools::tr())).unwrap_or_default(), "silent": silent, "money": money()}), silent.is_empty()))
        })
    })
    .await
}

/* ---------- waiting for a price ---------- */

/// Whether this price is to be told: at or under the wished one, or, without one, lower than any before. A price that was told is not
/// told again until it falls further. Pure.
fn news(w: &Wish, was: Option<f64>, now: f64) -> bool {
    let further = w.told.is_none_or(|t| now < t * 0.99);
    match w.target {
        Some(t) => now <= t && further,
        None => was.is_some_and(|b| now < b * 0.98) && further,
    }
}

/// Adds a game to the ones waited for (or changes the price it is waited at); `off` takes it out.
#[tauri::command]
pub async fn play_wish(app: AppHandle, name: String, steam: String, art: String, target: Option<f64>, off: bool) -> Result<(), String> {
    away(move || {
        let is = |w: &Wish| if steam.is_empty() { norm(&w.name) == norm(&name) } else { w.steam == steam };
        if off {
            change(|k| k.wish.retain(|w| !is(w)));
            return Ok(());
        }
        let target = target.filter(|t| t.is_finite() && *t >= 0.0);
        let new = Wish { name: name.clone(), steam: steam.clone(), art: if known_host(&art) { art } else { String::new() }, target, ..Default::default() };
        let look_now = change(|k| {
            if let Some(w) = k.wish.iter_mut().find(|w| is(w)) {
                (w.target, w.told) = (target, None);
                return false;
            }
            if k.wish.len() < 200 {
                k.wish.push(new.clone());
            }
            true
        });
        if look_now {
            std::thread::spawn(move || look(&app, &new));
        }
        Ok(())
    })
    .await
}

/// Opens a shop's page. Only the shops' own.
#[tauri::command]
pub async fn play_shop(url: String) -> Result<(), String> {
    away(move || if known_host(&url) { crate::shell::open_web(&url) } else { Err("address".into()) }).await
}
/// The shops' addresses and those of their pictures.
pub fn known_host(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ["steampowered.com", "steamstatic.com", "gog.com", "gog-statics.com", "epicgames.com", "microsoft.com", "s-microsoft.com", "xbox.com", "cheapshark.com", "itch.io", "itch.zone"].iter().any(|h| host == *h || host.strip_suffix(h).is_some_and(|r| r.ends_with('.')))
}

/// Looks after the games that are waited for, four times a day while there are any.
pub fn watch(app: AppHandle) {
    let _ = std::thread::Builder::new().name("play prices".into()).spawn(move || loop {
        let due: Vec<Wish> = kept(|k| k.wish.clone()).into_iter().filter(|w| crate::notes::now().saturating_sub(w.at) > 6 * 3_600_000).collect();
        for w in due {
            look(&app, &w);
            std::thread::sleep(Duration::from_secs(4));
        }
        std::thread::sleep(Duration::from_secs(900));
    });
}
fn look(app: &AppHandle, w: &Wish) {
    let f = everywhere(&w.name, &w.steam);
    let Some(best) = f.prices.first().filter(|p| p.here.is_some()).cloned() else { return };
    // (a shop that did not answer could be the cheaper one: what it had stays until it answers)
    if !f.silent.is_empty() && w.best.as_ref().is_some_and(|b| b.here < best.here) {
        return;
    }
    let (now, tell) = (best.here.unwrap_or(0.0), news(w, w.best.as_ref().and_then(|b| b.here), best.here.unwrap_or(0.0)));
    change(|k| {
        if let Some(x) = k.wish.iter_mut().find(|x| x.name == w.name && x.steam == w.steam) {
            (x.best, x.at) = (Some(best.clone()), crate::notes::now());
            if tell {
                x.told = Some(now);
            }
        }
    });
    let _ = app.emit("play", json!({"t": "wish"}));
    if tell {
        let p = format!("{now:.2} {}", f.money);
        crate::messages::own(app, &w.name, &t(&format!("{} mağazasında {p}{}", best.shop, if best.off > 0 { format!(" (%{} indirim)", best.off) } else { String::new() }), &format!("{p} at {}{}", best.shop, if best.off > 0 { format!(" ({}% off)", best.off) } else { String::new() })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shops_title_is_the_game_or_an_edition_of_it() {
        assert!(same("Hollow Knight", "Hollow Knight: Voidheart Edition"));
        assert!(same("Hollow Knight", "HOLLOW KNIGHT™"));
        for no in ["Hollow Knight: Silksong", "Hollow Knight and Soundtracks", "Hollow"] {
            assert!(!same("Hollow Knight", no), "{no}");
        }
        assert!(!same("", "x"));
    }

    #[test]
    fn each_shops_answer_is_read() {
        let s = json!({"appid": 367520, "best_purchase_option": {"final_price_in_cents": "299", "original_price_in_cents": "599", "formatted_final_price": "$2.99", "discount_pct": 50, "active_discounts": [{"discount_end_date": 1799085600}]}});
        let p = steam_price(&s).unwrap();
        assert_eq!((p.now, p.was, p.off, p.cur.as_str(), p.until), (2.99, 5.99, 50, "USD", 1_799_085_600));
        assert_eq!(steam_price(&json!({"appid": 1, "is_free": true})).unwrap().now, 0.0);
        assert!(steam_price(&json!({"appid": 1})).is_none(), "not sold");
        let g = json!({"title": "X", "storeLink": "https://www.gog.com/en/game/x", "price": {"finalMoney": {"amount": "5.99", "currency": "USD"}, "baseMoney": {"amount": "7.99", "currency": "USD"}}});
        assert_eq!(gog_price(&g).unwrap().off, 25);
        let a = |l: f64, m: f64, act: &str, rem: Value| json!({"Actions": ["Details", act], "OrderManagementData": {"Price": {"CurrencyCode": "TRY", "ListPrice": l, "MSRP": m}}, "Conditions": {"EndDate": "2026-12-29T09:59:59.0000000Z"}, "Remediations": rem});
        let m = json!({"ProductId": "9M", "LocalizedProperties": [{"ProductTitle": "Hollow Knight: Voidheart Edition"}], "DisplaySkuAvailabilities": [{"Sku": {"SkuType": "full"}, "Availabilities": [a(48.25, 96.5, "Purchase", Value::Null), a(0.0, 0.0, "Purchase", json!([{"Type": "Upsell"}])), a(0.0, 0.0, "License", Value::Null)]}, {"Sku": {"SkuType": "trial"}, "Availabilities": [a(0.0, 0.0, "Purchase", Value::Null)]}]});
        let p = ms_price(&m).unwrap();
        assert_eq!((p.now, p.was, p.off, p.cur.as_str()), (48.25, 96.5, 50, "TRY"), "what members pay is not everybody's price");
        let c = shark_price(&json!({"storeID": "25", "dealID": "a%3D", "price": "9.99", "retailPrice": "39.99", "savings": "75.01"})).unwrap();
        assert_eq!((c.shop.as_str(), c.off, c.us, c.url.as_str()), ("Epic", 75, true, "https://www.cheapshark.com/redirect?dealID=a%3D"));
        assert!(shark_price(&json!({"storeID": "1", "dealID": "a", "price": "1"})).is_none(), "Steam is asked itself");
    }

    #[test]
    fn a_date_is_read() {
        assert_eq!(when("1970-01-02T00:00:01.000Z"), Some(86_401));
        assert_eq!(when("2026-12-25T16:00:00.000Z"), Some(1_798_214_400));
        assert_eq!((when("soon"), when("1601-01-01T00:00:00Z")), (None, None));
    }

    #[test]
    fn a_price_is_told_once() {
        let mut w = Wish::default();
        assert!(!news(&w, None, 5.0), "the first look has nothing to compare with");
        assert!(news(&w, Some(10.0), 5.0));
        w.told = Some(5.0);
        assert!(!news(&w, Some(10.0), 5.0) && news(&w, Some(5.0), 4.0));
        let w = Wish { target: Some(100.0), ..Default::default() };
        assert!(news(&w, None, 90.0) && !news(&w, Some(200.0), 120.0));
    }

    #[test]
    fn only_the_shops_are_opened() {
        for ok in ["https://store.steampowered.com/app/1", "https://www.cheapshark.com/redirect?dealID=1", "https://gog.com"] {
            assert!(known_host(ok), "{ok}");
        }
        for no in ["http://gog.com", "https://notgog.com", "https://evil.example/gog.com", "https://gog.com.evil.example", "https://gog.com@evil.example/", "file:///c:/x"] {
            assert!(!known_host(no), "{no}");
        }
    }

    #[test]
    fn epics_gifts_are_told_from_its_offers() {
        let o = |p: u32| json!([{"promotionalOffers": [{"startDate": "2026-12-24T16:00:00.000Z", "endDate": "2026-12-25T16:00:00.000Z", "discountSetting": {"discountPercentage": p}}]}]);
        let v = json!({"data": {"Catalog": {"searchStore": {"elements": [
            {"title": "A", "productSlug": "a/home", "offerMappings": [], "promotions": {"promotionalOffers": o(0), "upcomingPromotionalOffers": []}},
            {"title": "B", "productSlug": "[]", "promotions": {"promotionalOffers": [], "upcomingPromotionalOffers": o(0)}},
            {"title": "C", "promotions": {"promotionalOffers": o(60), "upcomingPromotionalOffers": []}},
            {"title": "D", "promotions": null}]}}}});
        let f = free(&v, true);
        assert_eq!(f.len(), 2);
        assert_eq!((f[0]["url"].as_str().unwrap(), f[0]["soon"].as_bool()), ("https://store.epicgames.com/tr/p/a", Some(false)));
        assert_eq!((f[1]["url"].as_str().unwrap(), f[1]["soon"].as_bool()), ("https://store.epicgames.com/tr/free-games", Some(true)));
    }

    /// The shops as they answer today (`--ignored`): goes out to them.
    #[test]
    #[ignore]
    fn ask_them() {
        for (n, s) in [("Hollow Knight", "367520"), ("Alan Wake 2", ""), ("Hades II", "")] {
            println!("{n}: {:#?}", everywhere(n, s));
        }
        for s in ["steam", "gog", "others"] {
            println!("{s}: {:?}", deals_of(s).map(|l| (l.len(), l.first().cloned())));
        }
    }
}
