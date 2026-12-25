//! The shops as one: their lists are read page by page and laid on one shelf, where a game stands once whoever sells it, with the
//! lowest price it is known for. What the other shops ask is looked up for the games one sees (`play_fill`), many in one question.

use super::prices::{self, at_home, away, bytes, choose, country, get, gog_find, gog_price, ms_price, ms_products, once, par, shark_price, steam_items, steam_price, together, Ask, Price, SHARK, SHOPS};
use crate::games::norm;
use crate::tools::enc;
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

const HALF_HOUR: Duration = Duration::from_secs(1800);
const ART: &str = "https://shared.fastly.steamstatic.com/store_item_assets/";
const FILMS: &str = "https://video.fastly.steamstatic.com/store_trailers/";

/// One game on the shelf.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    /// What two shops' titles have in common (`base`).
    pub key: String,
    pub name: String,
    pub steam: String,
    pub art: String,
    /// The cheapest first.
    pub prices: Vec<Price>,
}

/* ---------- one game once (pure) ---------- */

/// A title without the name of its edition: "Hollow Knight: Voidheart Edition" and "HOLLOW KNIGHT™" are one game.
pub fn base(title: &str) -> String {
    let whole = norm(title);
    let edition = |s: &str| s == "edition" || s.ends_with(" edition");
    if !edition(&whole) {
        return whole;
    }
    if let Some((i, _)) = title.char_indices().rfind(|(_, c)| matches!(c, ':' | '-' | '–' | '—')) {
        let first = norm(&title[..i]);
        if !first.is_empty() && edition(&norm(&title[i..])) {
            return first;
        }
    }
    const KINDS: [&str; 22] = ["edition", "deluxe", "digital", "ultimate", "gold", "complete", "definitive", "standard", "premium", "enhanced", "special", "supporter", "anniversary", "collector", "collectors", "s", "goty", "game", "of", "the", "year", "launch"];
    let words: Vec<&str> = whole.split(' ').collect();
    let end = words.iter().rposition(|w| !KINDS.contains(w)).map_or(0, |i| i + 1);
    if end == 0 { whole } else { words[..end].join(" ") }
}
/// Two numbers of Steam are two games; else the names say it.
fn one_game(a: &Row, b: &Row) -> bool {
    if a.steam.is_empty() || b.steam.is_empty() { a.key == b.key } else { a.steam == b.steam }
}
/// Lays the shops' lists together: one of each in turn, and the same game only once, with all its prices.
fn lay(lists: Vec<Vec<Row>>) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    let mut all: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    loop {
        let mut any = false;
        for l in &mut all {
            let Some(r) = l.next() else { continue };
            any = true;
            let Some(o) = out.iter_mut().find(|o| one_game(o, &r)) else {
                out.push(r);
                continue;
            };
            if norm(&r.name).len() < norm(&o.name).len() {
                o.name = r.name;
            }
            if o.steam.is_empty() && !r.steam.is_empty() {
                // (Steam's pictures have all one shape)
                (o.steam, o.art) = (r.steam, r.art);
            }
            for p in r.prices {
                if !o.prices.iter().any(|x| x.shop == p.shop) {
                    o.prices.push(p);
                }
            }
        }
        if !any {
            break;
        }
    }
    for r in &mut out {
        prices::cheapest_first(&mut r.prices);
    }
    out
}
fn row(name: &str, steam: String, art: String, mut p: Price) -> Option<Row> {
    let n = norm(name);
    if n.is_empty() || ["soundtrack", "demo", "artbook", "ost"].iter().any(|w| n.ends_with(w)) {
        return None;
    }
    at_home(&mut p);
    if n == norm(&p.title) {
        p.title.clear();
    }
    Some(Row { key: base(name), name: name.trim().into(), steam, art, prices: vec![p] })
}

/* ---------- reading the shops' lists (pure) ---------- */

/// `since`: only what came out after this moment (Unix seconds).
fn steam_rows(items: &[Value], since: u64) -> Vec<Row> {
    items
        .iter()
        .filter(|v| !v["content_descriptorids"].as_array().into_iter().flatten().any(|c| matches!(c.as_u64(), Some(3 | 4))))
        .filter(|v| v["type"].as_u64() == Some(0) && (since == 0 || v["release"]["steam_release_date"].as_u64().is_some_and(|d| d > since)))
        .filter_map(|v| {
            let a = &v["assets"];
            let art = a["header"].as_str().and_then(|h| Some(format!("{ART}{}", a["asset_url_format"].as_str()?.replace("${FILENAME}", h)))).unwrap_or_default();
            row(v["name"].as_str()?, v["appid"].to_string(), art, steam_price(v)?)
        })
        .collect()
}
fn gog_rows(items: &[Value]) -> Vec<Row> {
    items.iter().filter_map(|p| row(p["title"].as_str()?, String::new(), p["coverHorizontal"].as_str().unwrap_or_default().into(), gog_price(p)?)).collect()
}
fn shark_rows(items: &[Value]) -> Vec<Row> {
    items
        .iter()
        .filter_map(|d| {
            row(d["title"].as_str()?, d["steamAppID"].as_str().unwrap_or_default().into(), d["thumb"].as_str().unwrap_or_default().into(), shark_price(d)?)
        })
        .collect()
}
fn ms_rows(items: &[Value]) -> Vec<Row> {
    items
        .iter()
        .filter_map(|p| {
            let l = &p["LocalizedProperties"][0];
            let pic = |k: &str| l["Images"].as_array().into_iter().flatten().find(|i| i["ImagePurpose"] == k).and_then(|i| i["Uri"].as_str()).map(|u| format!("https:{u}?w=460&h=259"));
            row(l["ProductTitle"].as_str()?, String::new(), pic("TitledHeroArt").or_else(|| pic("SuperHeroArt")).unwrap_or_default(), ms_price(p)?)
        })
        .collect()
}

/// What Steam says of the games that came from another shop's list: its price and its better picture. Those it calls no game, or one
/// only for grown-ups, go. Pure.
fn with_steam(rows: Vec<Row>, items: &[Value]) -> Vec<Row> {
    let mut of: std::collections::HashMap<String, Row> = steam_rows(items, 0).into_iter().map(|r| (r.steam.clone(), r)).collect();
    let told: std::collections::HashSet<String> = items.iter().filter(|v| v["success"].as_u64() == Some(1) && !v["best_purchase_option"].is_null()).map(|v| v["appid"].to_string()).collect();
    rows.into_iter()
        .filter_map(|mut r| {
            if r.steam.is_empty() || r.prices.iter().any(|p| p.shop == "Steam") {
                return Some(r);
            }
            match of.remove(&r.steam) {
                Some(s) => {
                    r.art = if s.art.is_empty() { r.art } else { s.art };
                    r.prices.extend(s.prices);
                    prices::cheapest_first(&mut r.prices);
                    Some(r)
                }
                // (one that Steam does not sell any more is still sold elsewhere)
                None => (!told.contains(&r.steam)).then_some(r),
            }
        })
        .collect()
}

/* ---------- asking ---------- */

fn steam_list(kind: &str, page: u32) -> Result<(Vec<Row>, bool), String> {
    // (what is new is looked for among what sells: the list by date is full of what nobody wants)
    let n = if kind == "new" { 100 } else { 40 };
    let price = match kind {
        "deal" => json!({"min_discount_percent": 1}),
        "free" => json!({"only_free_items": true}),
        _ => json!({}),
    };
    let q = json!({"query": {"start": page * n, "count": n, "sort": 10, "filters": {"released_only": true, "type_filters": {"include_games": true}, "price_filters": price}},
        "context": {"language": if crate::tools::tr() { "turkish" } else { "english" }, "country_code": country()}, "data_request": {"include_assets": true, "include_release": kind == "new"}});
    let v = get(&format!("https://api.steampowered.com/IStoreQueryService/Query/v1?input_json={}", enc(&q.to_string())))?;
    let r = &v["response"];
    let items = r["store_items"].as_array().cloned().unwrap_or_default();
    let more = r["metadata"]["total_matching_records"].as_u64().unwrap_or(0) > u64::from((page + 1) * n);
    Ok((steam_rows(&items, if kind == "new" { (crate::notes::now() / 1000).saturating_sub(120 * 86_400) } else { 0 }), more))
}
fn gog_list(kind: &str, page: u32) -> Result<(Vec<Row>, bool), String> {
    let how = match kind {
        "deal" => "order=desc:trending&discounted=eq:true",
        "new" => "order=desc:storeReleaseDate",
        "free" => return Ok((vec![], false)), // (only demos cost nothing there)
        _ => "order=desc:bestselling",
    };
    let v = get(&format!("https://catalog.gog.com/v1/catalog?limit=30&page={}&{how}&countryCode={}&currencyCode=USD&locale=en-US&productType=in:game,pack", page + 1, country()))?;
    Ok((gog_rows(v["products"].as_array().map_or(&[], |a| a)), v["pages"].as_u64().unwrap_or(0) > u64::from(page) + 1))
}
fn shark_list(kind: &str, stores: &str, page: u32) -> Result<(Vec<Row>, bool), String> {
    let how = match kind {
        "deal" => "onSale=1&sortBy=DealRating",
        "new" => "sortBy=Release",
        "free" => "upperPrice=0",
        _ => "sortBy=Reviews",
    };
    let v = get(&format!("{SHARK}/api/1.0/deals?storeID={stores}&pageSize=40&pageNumber={page}&{how}"))?;
    let l = v.as_array().cloned().unwrap_or_default();
    Ok((shark_rows(&l), l.len() == 40))
}
/// Microsoft tells no list of what it sells but that of the PC Game Pass.
fn ms_list(page: u32) -> Result<(Vec<Row>, bool), String> {
    let v = once("pass".into(), HALF_HOUR * 2, || Ok((get(&format!("https://catalog.gamepass.com/sigls/v2?id=fdd9e2a7-0fee-49f6-ad69-4354098401ff&language=en-US&market={}", country()))?, true)))?;
    let ids: Vec<String> = v.as_array().into_iter().flatten().filter_map(|x| Some(x["id"].as_str()?.to_string())).collect();
    let from = page as usize * 20;
    let some = ids.get(from..(from + 20).min(ids.len())).unwrap_or_default();
    Ok((if some.is_empty() { vec![] } else { ms_rows(&ms_products(some)?) }, ids.len() > from + 20))
}

/// A page of what the shops have. `kind`: "deal", "top", "new" or "free"; `shop`: one of them, or none for all.
#[tauri::command]
pub async fn play_shelf(kind: String, shop: String, page: u32) -> Result<Value, String> {
    away(move || {
        let page = page.min(200);
        once(format!("shelf|{kind}|{shop}|{page}"), HALF_HOUR, || {
            let all: Vec<&str> = match shop.as_str() {
                "" if kind == "deal" => vec!["Steam", "GOG", "CheapShark"],
                "" => vec!["Steam", "GOG"],
                s => vec![s],
            };
            let got = par(&all, |s| match *s {
                "Steam" => steam_list(&kind, page),
                "GOG" => gog_list(&kind, page),
                "Microsoft" => ms_list(page),
                "CheapShark" => shark_list(&kind, &SHOPS.map(|s| s.0).join(","), page),
                s => SHOPS.iter().find(|x| x.1 == s).map_or(Err("shop".into()), |x| shark_list(&kind, x.0, page)),
            });
            let silent: Vec<&str> = got.iter().zip(&all).filter(|(g, _)| g.is_err()).map(|(_, s)| *s).collect();
            if silent.len() == all.len() {
                return Err(prices::offline());
            }
            let whole = silent.is_empty();
            let more = got.iter().flatten().any(|g| g.1);
            let mut list = lay(got.into_iter().flatten().map(|g| g.0).collect());
            let far: Vec<String> = list.iter().filter(|r| !r.steam.is_empty() && !r.prices.iter().any(|p| p.shop == "Steam")).map(|r| r.steam.clone()).take(50).collect();
            if !far.is_empty() {
                list = with_steam(list, &steam_items(&far, true).unwrap_or_default());
            }
            Ok((json!({"list": list, "more": more, "silent": silent, "money": prices::money()}), whole))
        })
    })
    .await
}

/// Games of this name in all shops, each once.
#[tauri::command]
pub async fn play_search(q: String) -> Result<Value, String> {
    away(move || {
        let q = q.trim().chars().take(80).collect::<String>();
        if norm(&q).len() < 2 {
            return Ok(json!({"list": [], "more": false, "silent": [], "money": prices::money()}));
        }
        once(format!("find|{}", norm(&q)), HALF_HOUR, || {
            const FROM: [&str; 3] = ["Steam", "GOG", "Microsoft"];
            let got = par(&FROM, |s| match *s {
                "Steam" => {
                    let v = get(&format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={}", enc(&q), country()))?;
                    let ids: Vec<String> = v["items"].as_array().into_iter().flatten().map(|i| i["id"].to_string()).collect();
                    if ids.is_empty() { Ok(vec![]) } else { Ok(steam_rows(&steam_items(&ids, true)?, 0)) }
                }
                "GOG" => Ok(gog_rows(&gog_find(&q, 20)?)),
                _ => {
                    let ids: Vec<String> = prices::ms_find(&q)?.iter().filter_map(|p| Some(p["ProductId"].as_str()?.to_string())).take(20).collect();
                    if ids.is_empty() { Ok(vec![]) } else { Ok(ms_rows(&ms_products(&ids)?)) }
                }
            });
            let silent: Vec<&str> = got.iter().zip(FROM).filter(|(g, _): &(&Result<Vec<Row>, String>, _)| g.is_err()).map(|(_, s)| s).collect();
            if silent.len() == FROM.len() {
                return Err(prices::offline());
            }
            let whole = silent.is_empty();
            Ok((json!({"list": lay(got.into_iter().flatten().collect()), "more": false, "silent": silent, "money": prices::money()}), whole))
        })
    })
    .await
}

/// What these games cost in every shop. The answers are kept, so the page of one of them opens with the very same prices.
#[tauri::command]
pub async fn play_fill(games: Vec<Ask>) -> Result<Vec<Value>, String> {
    away(move || {
        let games: Vec<Ask> = games.into_iter().take(24).collect();
        let mut out: Vec<Option<Value>> = games.iter().map(prices::known).collect();
        let open: Vec<usize> = (0..games.len()).filter(|i| out[*i].is_none()).collect();
        let asks: Vec<Ask> = open.iter().map(|i| games[*i].clone()).collect();
        if !asks.is_empty() {
            for (i, f) in open.into_iter().zip(together(&asks)) {
                out[i] = Some(prices::keep(&games[i], &f));
            }
        }
        Ok(out.into_iter().flatten().collect())
    })
    .await
}

/* ---------- a look at a game ---------- */

/// Steam's short film of a game and its pictures. Pure.
fn glance(v: &Value) -> (Option<String>, Vec<String>) {
    let films = |k: &str| v["trailers"][k].as_array().into_iter().flatten();
    let film = films("highlights").chain(films("other_trailers")).filter(|t| t["all_ages"] != false).flat_map(|t| t["microtrailer"].as_array().into_iter().flatten()).find(|m| m["type"] == "video/webm").and_then(|m| Some(format!("{FILMS}{}", m["filename"].as_str()?)));
    let shots = v["screenshots"]["all_ages_screenshots"].as_array().into_iter().flatten().filter_map(|s| {
        let (name, rest) = s["filename"].as_str()?.split_once(".jpg")?;
        Some(format!("{ART}{name}.600x338.jpg{rest}"))
    });
    (film, shots.take(5).collect())
}
/// Steam's number for a game by its very name.
pub fn steam_number(name: &str) -> Result<Option<String>, String> {
    let v = once(format!("number|{}", norm(name)), HALF_HOUR * 2, || Ok((get(&format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={}", enc(name), country()))?, true)))?;
    let all = v["items"].as_array().cloned().unwrap_or_default();
    Ok(choose(name, &all, |p| p["name"].as_str().unwrap_or_default().into()).and_then(|p| p["id"].as_u64()).map(|n| n.to_string()))
}
/// What to show while the pointer rests on a game: a film without sound, or its pictures.
#[tauri::command]
pub async fn play_glance(name: String, steam: String) -> Result<Value, String> {
    away(move || {
        once(format!("glance|{steam}|{}", norm(&name)), HALF_HOUR * 2, || {
            let id = if steam.is_empty() { steam_number(&name)? } else { Some(steam.clone()) };
            let (mut film, mut shots) = match id {
                Some(id) => glance(&prices::steam_seen(&id)?),
                None => (None, vec![]),
            };
            if film.is_none() && shots.is_empty() {
                let l = gog_find(&name, 12)?;
                if let Some(p) = choose(&name, &l, |p| p["title"].as_str().unwrap_or_default().into()) {
                    shots = p["screenshots"].as_array().into_iter().flatten().filter_map(|s| Some(s.as_str()?.replace("{formatter}", "product_card_v2_mobile_slider_639"))).take(5).collect();
                }
            }
            film = film.filter(|f| film_of_steam(f));
            Ok((json!({"film": film, "shots": shots}), true))
        })
    })
    .await
}
fn film_of_steam(url: &str) -> bool {
    url.starts_with(FILMS) && url.ends_with("/microtrailer.webm") && !url.contains("..")
}
/// The film itself, a few seconds long; it is not written to the disk.
#[tauri::command]
pub async fn play_film(url: String) -> Result<tauri::ipc::Response, String> {
    away(move || if film_of_steam(&url) { bytes(&url, 16 << 20).map(tauri::ipc::Response::new) } else { Err("address".into()) }).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(shop: &str, here: f64) -> Price {
        Price { shop: shop.into(), now: here, was: here, cur: "USD".into(), here: Some(here), ..Default::default() }
    }
    fn r(name: &str, steam: &str, shop: &str, here: f64) -> Row {
        Row { key: base(name), name: name.into(), steam: steam.into(), art: format!("{shop} art"), prices: vec![p(shop, here)] }
    }

    #[test]
    fn an_edition_is_the_same_game() {
        for (a, b) in [("Hollow Knight: Voidheart Edition", "HOLLOW KNIGHT™"), ("Dying Light 2 Stay Human: Reloaded Edition", "Dying Light 2 Stay Human"), ("Fallout 4: Game of the Year Edition", "Fallout 4"), ("The Witcher: Enhanced Edition", "The Witcher"), ("Echo Weaver - Deluxe Edition", "Echo Weaver"), ("Control Ultimate Edition", "Control")] {
            assert_eq!(base(a), base(b), "{a}");
        }
        for (a, b) in [("Hades", "Hades II"), ("Hollow Knight", "Hollow Knight: Silksong"), ("Portal", "Portal 2"), ("Spider-Man", "Spider-Man 2")] {
            assert_ne!(base(a), base(b), "{a}");
        }
        assert_eq!(base("Special Edition"), "special edition", "nothing else is left of it");
    }

    #[test]
    fn a_game_stands_once_with_its_lowest_price() {
        let l = lay(vec![vec![r("Hades", "1", "Steam", 9.0), r("Celeste", "2", "Steam", 5.0)], vec![r("HADES: Deluxe Edition", "", "GOG", 4.0), r("Tunic", "", "GOG", 7.0)], vec![r("Tunic", "7", "Epic", 3.0), r("Hades", "1", "Epic", 6.0), r("Hades", "1", "Epic", 8.0)]]);
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Hades", "Tunic", "Celeste"]);
        assert_eq!(l[0].prices.iter().map(|p| (p.shop.as_str(), p.now)).collect::<Vec<_>>(), [("GOG", 4.0), ("Epic", 6.0), ("Steam", 9.0)]);
        assert_eq!((l[1].steam.as_str(), l[1].art.as_str()), ("7", "Epic art"), "the one with a number brings its picture");
        let two = lay(vec![vec![r("Prey", "3970", "Steam", 9.0), r("Prey", "480490", "Steam", 5.0)]]);
        assert_eq!(two.len(), 2, "two games of one name");
    }

    #[test]
    fn steams_list_is_read() {
        let i = |id: u32, name: &str, more: Value| {
            let mut v = json!({"appid": id, "type": 0, "name": name, "assets": {"asset_url_format": format!("steam/apps/{id}/${{FILENAME}}?t=1"), "header": "ab/header.jpg"}, "release": {"steam_release_date": id}, "best_purchase_option": {"final_price_in_cents": "299", "formatted_final_price": "$2.99"}});
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v
        };
        let all = [i(10, "A", json!({})), i(20, "Only for grown-ups", json!({"content_descriptorids": [1, 3]})), i(30, "A tool", json!({"type": 6})), i(40, "B Soundtrack", json!({})), i(50, "C", json!({"content_descriptorids": [2, 5]}))];
        let l = steam_rows(&all, 0);
        assert_eq!(l.iter().map(|r| r.steam.as_str()).collect::<Vec<_>>(), ["10", "50"]);
        assert_eq!(l[0].art, "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/10/ab/header.jpg?t=1");
        assert_eq!(steam_rows(&all, 10).len(), 1, "only the newer one");
    }

    #[test]
    fn steam_adds_its_price_to_the_others() {
        let i = |id: u32, kind: u32| json!({"appid": id, "success": 1, "type": kind, "name": "X", "assets": {"asset_url_format": "a/${FILENAME}", "header": "h.jpg"}, "best_purchase_option": {"final_price_in_cents": "299", "formatted_final_price": "$2.99"}});
        let l = with_steam(vec![r("X", "1", "Epic", 5.0), r("An add-on", "2", "Epic", 1.0), r("Gone from Steam", "3", "Epic", 2.0), r("Y", "", "GOG", 3.0)], &[i(1, 0), i(2, 4), json!({"appid": 3, "success": 15})]);
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["X", "Gone from Steam", "Y"]);
        assert_eq!((l[0].prices.len(), l[0].art.ends_with("a/h.jpg")), (2, true));
    }

    #[test]
    fn a_look_at_a_game() {
        let v = json!({"trailers": {"highlights": [{"all_ages": true, "microtrailer": [{"filename": "1/2/microtrailer.mp4", "type": "video/mp4"}, {"filename": "1/2/microtrailer.webm", "type": "video/webm"}]}]}, "screenshots": {"all_ages_screenshots": [{"filename": "steam/apps/1/ss_a.jpg?t=5"}]}});
        let (film, shots) = glance(&v);
        assert_eq!(film.as_deref(), Some("https://video.fastly.steamstatic.com/store_trailers/1/2/microtrailer.webm"));
        assert!(film_of_steam(&film.unwrap()));
        assert_eq!(shots, ["https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1/ss_a.600x338.jpg?t=5"]);
        assert_eq!(glance(&json!({})), (None, vec![]));
        for no in ["https://evil.example/store_trailers/microtrailer.webm", "https://video.fastly.steamstatic.com/store_trailers/../x/microtrailer.webm", "https://video.fastly.steamstatic.com/store_trailers/1/film.webm"] {
            assert!(!film_of_steam(no), "{no}");
        }
    }

    /// The shops as they answer today (`--ignored`): goes out to them.
    #[test]
    #[ignore]
    fn ask_them() {
        let go = |k: &str, s: &str, p: u32| {
            let t = std::time::Instant::now();
            let Ok(v) = tauri::async_runtime::block_on(play_shelf(k.into(), s.into(), p)) else {
                println!("{k}/{s}/{p}: no answer {:?}", t.elapsed());
                return Value::Null;
            };
            let l = v["list"].as_array().unwrap();
            println!("{k}/{s}/{p}: {} more={} silent={} {:?}: {}", l.len(), v["more"], v["silent"], t.elapsed(), l.iter().take(14).map(|r| format!("{} {}@{}", r["name"].as_str().unwrap(), r["prices"][0]["here"], r["prices"][0]["shop"].as_str().unwrap())).collect::<Vec<_>>().join(" | "));
            v
        };
        for (k, s, p) in [("top", "", 0), ("new", "", 0), ("free", "", 0), ("deal", "Epic", 0), ("top", "Epic", 0), ("top", "Microsoft", 1), ("deal", "Fanatical", 0), ("deal", "", 1)] {
            go(k, s, p);
        }
        let v = go("deal", "", 0);
        let l: Vec<Ask> = v["list"].as_array().unwrap().iter().map(|r| Ask { name: r["name"].as_str().unwrap().into(), steam: r["steam"].as_str().unwrap().into() }).collect();
        for some in l.chunks(12).take(5) {
            let t = std::time::Instant::now();
            for (a, f) in some.iter().zip(tauri::async_runtime::block_on(play_fill(some.to_vec())).unwrap()) {
                println!("  {} [{}] silent={}: {}", a.name, a.steam, f["silent"], f["prices"].as_array().unwrap().iter().map(|p| format!("{} {}{}", p["shop"].as_str().unwrap(), p["here"], if p["us"] == true { "*" } else { "" })).collect::<Vec<_>>().join(", "));
            }
            println!("filled {} in {:?}", some.len(), t.elapsed());
        }
        for (n, s) in [("Hades", "1145360"), ("Cyberpunk 2077", ""), ("Heroes of Might and Magic 3: Complete", "")] {
            println!("{n}: {}", tauri::async_runtime::block_on(play_glance(n.into(), s.into())).unwrap());
        }
        let v = tauri::async_runtime::block_on(play_search("witcher".into())).unwrap();
        println!("witcher: {}", v["list"].as_array().unwrap().iter().map(|r| format!("{} {:?}", r["name"], r["prices"].as_array().unwrap().iter().map(|p| p["shop"].as_str().unwrap()).collect::<Vec<_>>())).collect::<Vec<_>>().join(" | "));
    }
}
