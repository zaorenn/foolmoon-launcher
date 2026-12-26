//! The profile others can find: MoonCall's own, put where somebody who types the whole @name sees it. Off until it is switched on.
//!
//! - Nobody is listed or suggested. Asking to be a friend needs a profile of one's own, and what a yes hands over is a MoonCall code:
//!   messages and calls still go from PC to PC, between friends alone. The rules are kept by the server (cloud/schema.sql).
//! - Changed in MoonCall, it changes there too, with its two pictures: a moving one as its first moment when it is large.

use super::*;
use mooncall::look::{fine, tidy, Look};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};

/// How often it is looked whether somebody asked, while the profile is on.
const LOOK: Duration = Duration::from_secs(180);
/// The most of a picture the server takes, as base64.
const MOST: [usize; 2] = [160_000, 320_000];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Person {
    /// The server was asked since this sign-in.
    known: bool,
    handle: String,
    asks: bool,
    /// What was last sent, to leave out what did not change.
    hash: String,
    pics: [String; 2],
    /// Codes of those who said yes, until MoonCall has taken them.
    codes: Vec<String>,
    /// Which answers those codes came with, until the server knows that they are here.
    got: Vec<String>,
    /// Asks the user was told about.
    told: Vec<String>,
    /// The MoonCall the server was told of, in case the maker's tag is this account's.
    print: String,
    /// The name whose profile was taken away for privacy, and comes back with the full moon.
    rests: String,
}

/// What a page may know of it.
#[derive(Serialize)]
pub struct Me {
    /// Signed in, and nothing is missing for it.
    account: bool,
    /// MoonCall runs here: the profile is made in it.
    call: bool,
    handle: String,
    asks: bool,
    /// The privacy level keeps it off the server; `handle` is then the name that waits.
    quiet: bool,
}
fn me(st: &State) -> Me {
    Me { account: !st.user_id.is_empty() && !st.again, call: crate::call::engine().is_some(), handle: if quiet() && st.person.handle.is_empty() { st.person.rests.clone() } else { st.person.handle.clone() }, asks: st.person.asks, quiet: quiet() }
}

pub(super) fn quiet() -> bool {
    crate::veil::level() >= crate::veil::Level::Half
}

/// The profile goes with the privacy level: off the server from the half moon on, there again with the full moon.
pub fn follow(to: crate::veil::Level) -> Result<(), String> {
    let _turn = TURN.guard();
    let mut st = load();
    if base().is_empty() || st.user_id.is_empty() {
        return Ok(());
    }
    rest(&mut st, to >= crate::veil::Level::Half)
}
fn rest(st: &mut State, away: bool) -> Result<(), String> {
    if away {
        meet(st)?;
        if !st.person.handle.is_empty() {
            rpc(st, "profile_off", json!({}))?;
            st.person = Person { known: true, asks: st.person.asks, rests: std::mem::take(&mut st.person.handle), codes: std::mem::take(&mut st.person.codes), ..Person::default() };
            save(st)?;
        }
    } else if !st.person.rests.is_empty() && crate::call::engine().is_some() {
        let (name, asks) = (st.person.rests.clone(), st.person.asks);
        let said = publish(st, &name, asks)?;
        // (taken meanwhile, or no name any more: it is chosen anew)
        if said == "ok" || said == "taken" {
            st.person.rests.clear();
            save(st)?;
        }
    }
    Ok(())
}

pub(super) fn rpc(st: &mut State, name: &str, body: Value) -> Result<Value, String> {
    let tok = token(st)?;
    ask("POST", &format!("/rest/v1/rpc/{name}"), &tok, &body)
}
/// Which profile this account has, asked once after a sign-in.
fn meet(st: &mut State) -> Result<(), String> {
    if st.person.known || st.user_id.is_empty() {
        return Ok(());
    }
    let v = rpc(st, "profile_mine", json!({}))?;
    st.person.known = true;
    st.person.handle = v["handle"].as_str().unwrap_or_default().into();
    st.person.asks = v["asks"].as_bool().unwrap_or(true);
    save(st)
}

/// A picture as it may lie there: as it is, or its first moment as a small JPEG.
fn still(b: &[u8], most: usize) -> Option<String> {
    let whole = b64(b);
    if whole.len() <= most {
        return Some(whole);
    }
    let img = image::load_from_memory(b).ok()?.into_rgb8();
    [85, 70, 50, 30].into_iter().find_map(|q| {
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&img).ok()?;
        Some(b64(&out)).filter(|s| s.len() <= most)
    })
}

/// Sends the profile if it is not there as it is here. The server's word: "ok", or why not.
fn publish(st: &mut State, handle: &str, asks: bool) -> Result<String, String> {
    let e = crate::call::engine().ok_or_else(|| t("Önce MoonCall'ı aç: profilin orada duruyor.", "Turn MoonCall on first: your profile is made there."))?;
    send(st, &e.snapshot()["me"], |id| e.picture(id).and_then(|p| unb64(&p)), handle, asks)
}
fn send(st: &mut State, mine: &Value, picture: impl Fn(&str) -> Option<Vec<u8>>, handle: &str, asks: bool) -> Result<String, String> {
    let look: Look = serde_json::from_value(mine["look"].clone()).unwrap_or_default();
    let mut body = json!({"handle_": handle, "name_": mine["name"], "about_": look.about, "asks_": asks,
        "look_": {"hue": mine["hue"], "hue2": look.hue2, "cover": look.cover, "edge": look.edge, "effect": look.effect, "ink": look.ink, "tags": look.tags, "moon": look.moon}});
    let ids = [look.pic, look.back];
    let hash = blake3::hash(format!("{body}{ids:?}").as_bytes()).to_hex().to_string();
    if hash == st.person.hash && !st.person.handle.is_empty() {
        return Ok("ok".into());
    }
    for (i, id) in ids.iter().enumerate() {
        if st.person.handle.is_empty() || st.person.hash.is_empty() || *id != st.person.pics[i] {
            let b = picture(id).and_then(|b| still(&b, MOST[i])).unwrap_or_default();
            body[["pic_", "back_"][i]] = json!(b);
        }
    }
    let said = rpc(st, "profile_save", body)?.as_str().unwrap_or_default().to_string();
    if said == "ok" {
        st.person = Person { known: true, handle: handle.into(), asks, hash, pics: ids, ..std::mem::take(&mut st.person) };
        save(st)?;
    }
    Ok(said)
}

/// Somebody else's program may have made it: what is not known is left out, and a picture is a picture or nothing.
fn card(v: &Value) -> Value {
    let hue = |k: &str| v["look"][k].as_u64().map(|h| (h % 360) as u16);
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let l = |k: &str| v["look"][k].as_str().unwrap_or_default().to_string();
    let k = tidy(Look { hue2: hue("hue2"), cover: l("cover"), edge: l("edge"), effect: l("effect"), ink: l("ink"), moon: v["look"]["moon"].as_u64().map(|m| m.min(255) as u8),
        // (the maker's tag stands there when the server says so, not when the look does)
        tags: v["look"]["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).filter(|t| *t != mooncall::look::MAKER || v["maker"] == true).map(String::from).collect(), about: s("about"), ..Look::default() });
    let pic = |k: &str| v[k].as_str().filter(|p| unb64(p).is_some_and(|b| fine(&b))).unwrap_or_default().to_string();
    json!({"id": s("id"), "handle": s("handle"), "name": mooncall::wire::name(&s("name")), "hue": hue("hue").unwrap_or(224), "look": k, "pic": pic("pic"), "back": pic("back"),
        "me": v["me"] == true, "asks": v["asks"] != false, "asked": v["asked"] == true, "blocked": v["blocked"] == true})
}

/// Hands MoonCall the codes of those who said yes. What it cannot take now stays for later.
fn join(st: &mut State) -> bool {
    let Some(e) = crate::call::engine().filter(|_| !st.person.codes.is_empty()) else { return false };
    let n = st.person.codes.len();
    st.person.codes.retain(|c| e.join(c).is_err_and(|w| w == "many"));
    st.person.codes.len() != n
}
/// Who asked. Those who said yes meanwhile become friends.
fn news(st: &mut State) -> Result<Vec<Value>, String> {
    let v = rpc(st, "friend_news", json!({}))?;
    let mut ids = vec![];
    for y in v["yes"].as_array().into_iter().flatten() {
        let (Some(id), Some(code)) = (y["id"].as_str(), y["invite"].as_str()) else { continue };
        if !st.person.got.iter().any(|g| g == id) {
            st.person.codes.push(code.into());
        }
        ids.push(id.to_string());
    }
    // (the server keeps a code until it is told that it is on this disk; until then it comes again, and is not taken twice)
    st.person.got = ids;
    save(st)?;
    if !st.person.got.is_empty() && rpc(st, "friend_got", json!({"ids_": st.person.got.clone()})).is_ok() {
        st.person.got.clear();
        save(st)?;
    }
    if join(st) {
        save(st)?;
    }
    Ok(v["came"].as_array().into_iter().flatten().map(card).collect())
}

/// Who may wear the maker's tag, as the server last said it: prints, no names.
static MAKERS: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
fn makers_file() -> std::path::PathBuf {
    crate::store::dir().join("makers.json")
}
/// Asked once a day at most, and only while a friend says to wear it; nothing of who asks or about whom goes along.
fn makers() {
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    let now = crate::chats::now_ms() / 1000;
    if MAKERS.guard().is_none() {
        *MAKERS.guard() = Some(crate::store::read(&makers_file()).unwrap_or_default());
    }
    if now > ASKED.load(Relaxed) && crate::call::engine().is_some_and(|e| e.claims_maker()) {
        // (one that did not answer is asked again in an hour)
        ASKED.store(now + 3600, Relaxed);
        if let Ok(list) = fetch_makers() {
            *MAKERS.guard() = Some(list);
            ASKED.store(now + 86_400, Relaxed);
        }
    }
    if let (Some(e), Some(m)) = (crate::call::engine(), MAKERS.guard().clone()) {
        e.set_makers(m);
    }
}
/// This PC's own MoonCall may wear it.
pub fn am_maker() -> bool {
    crate::call::engine().is_some_and(|e| MAKERS.guard().as_ref().is_some_and(|m| m.contains(&e.my_print())))
}
/// Whether the server's list is here at all.
pub fn knows_makers() -> bool {
    MAKERS.guard().as_ref().is_some_and(|m| !m.is_empty())
}
/// Is this MoonCall key the maker's? From the list that is kept, and when it is not in there, asked of the server, without saying which.
pub fn is_maker(key: &str) -> Result<bool, String> {
    let print = mooncall::look::print_of(key);
    if MAKERS.guard().get_or_insert_with(|| crate::store::read(&makers_file()).unwrap_or_default()).contains(&print) {
        return Ok(true);
    }
    let list = fetch_makers()?;
    let is = list.contains(&print);
    *MAKERS.guard() = Some(list);
    Ok(is)
}
fn fetch_makers() -> Result<std::collections::HashSet<String>, String> {
    let v = ask("POST", "/rest/v1/rpc/makers", "", &json!({}))?;
    let list: std::collections::HashSet<String> = v.as_array().into_iter().flatten().filter_map(|w| w.as_str()).filter(|w| w.len() == 64).take(100).map(String::from).collect();
    let _ = crate::store::write(&makers_file(), &serde_json::to_vec(&list).unwrap_or_default());
    Ok(list)
}
/// Whose account the tag was given to says once which MoonCall is theirs.
fn claim(st: &mut State) {
    let Some(print) = crate::call::engine().map(|e| e.my_print()) else { return };
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = crate::chats::now_ms() / 1000;
    if st.person.print == print || now < NEXT.swap(now + 3600, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Ok(v) = rpc(st, "maker_claim", json!({"who_": print})) {
        // (it may still be given to this account: asked again tomorrow)
        NEXT.store(now + 86_400, std::sync::atomic::Ordering::Relaxed);
        if v == true {
            st.person.print = print.clone();
            let _ = save(st);
            let list = {
                let mut m = MAKERS.guard();
                let list = m.get_or_insert_with(Default::default);
                list.insert(print);
                serde_json::to_vec(list).unwrap_or_default()
            };
            let _ = crate::store::write(&makers_file(), &list);
            makers();
        }
    }
}

static LOOP: OnceLock<std::thread::Thread> = OnceLock::new();
/// The profile was changed in MoonCall.
pub fn changed() {
    if let Some(t) = LOOP.get() {
        t.unpark();
    }
}
pub fn start(app: AppHandle) {
    if base().is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let _ = LOOP.set(std::thread::current());
        std::thread::sleep(Duration::from_secs(20));
        loop {
            {
                if !quiet() {
                    makers();
                }
                let _turn = TURN.guard();
                let mut st = load();
                if !st.user_id.is_empty() && !st.again && !crate::veil::closed() {
                    if !quiet() {
                        claim(&mut st);
                    }
                    // (what could not be done when the level was chosen is done now)
                    let _ = rest(&mut st, quiet());
                    if !quiet() && crate::call::engine().is_some() {
                        round(&app, &mut st);
                    }
                }
            }
            std::thread::park_timeout(LOOK);
            // (several changes in a row are sent as one)
            std::thread::sleep(Duration::from_secs(4));
        }
    });
}
/// With MoonCall on several PCs of one account, the profile is the one of the PC MoonCall lives on, or else of the one that sent it.
fn here(st: &State) -> bool {
    if st.call { st.home } else { !st.person.hash.is_empty() }
}
fn round(app: &AppHandle, st: &mut State) {
    if meet(st).is_err() || st.person.handle.is_empty() || !here(st) {
        return;
    }
    let (handle, asks) = (st.person.handle.clone(), st.person.asks);
    if let Err(e) = publish(st, &handle, asks) {
        return crate::logs::write("foolmoon", &format!("profile: {e}"));
    }
    let Ok(came) = news(st) else { return };
    let ids: Vec<String> = came.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect();
    for c in came.iter().filter(|c| !st.person.told.iter().any(|i| c["id"] == i.as_str())) {
        crate::messages::own(app, "MoonCall", &t(&format!("{} (@{}) arkadaşın olmak istiyor.", c["name"].as_str().unwrap_or_default(), c["handle"].as_str().unwrap_or_default()), &format!("{} (@{}) wants to be your friend.", c["name"].as_str().unwrap_or_default(), c["handle"].as_str().unwrap_or_default())));
    }
    if st.person.told != ids {
        st.person.told = ids;
        let _ = save(st);
        let _ = app.emit("people", ());
    }
}

#[tauri::command]
pub async fn people_me() -> Result<Me, String> {
    work(|| {
        let mut st = load();
        if me(&st).account {
            meet(&mut st)?;
        }
        Ok(me(&st))
    })
    .await
}
/// "ok", or why not: "form", "taken", "soon", "often".
#[tauri::command]
pub async fn people_save(handle: String, asks: bool) -> Result<String, String> {
    if quiet() {
        return Ok("quiet".into());
    }
    work(move || publish(&mut load(), handle.trim().trim_start_matches('@').to_lowercase().as_str(), asks)).await
}
#[tauri::command]
pub async fn people_off() -> Result<(), String> {
    work(|| {
        let mut st = load();
        rpc(&mut st, "profile_off", json!({}))?;
        st.person = Person { known: true, asks: true, codes: std::mem::take(&mut st.person.codes), ..Person::default() };
        save(&st)
    })
    .await
}
/// Whoever has exactly this name, or nobody.
#[tauri::command]
pub async fn people_find(handle: String) -> Result<Value, String> {
    work(move || {
        let v = rpc(&mut load(), "profile_find", json!({"handle_": handle.trim().trim_start_matches('@')}))?;
        Ok(if v["often"] == true { v } else if v["handle"].is_string() { card(&v) } else { Value::Null })
    })
    .await
}
/// "ok", or why not: "profile", "often", "none", "closed".
#[tauri::command]
pub async fn people_ask(handle: String) -> Result<Value, String> {
    if quiet() {
        return Ok(json!("quiet"));
    }
    work(move || rpc(&mut load(), "friend_ask", json!({"handle_": handle}))).await
}
#[tauri::command]
pub async fn people_asks() -> Result<Vec<Value>, String> {
    work(|| {
        let mut st = load();
        if !me(&st).account || crate::call::engine().is_none() {
            return Ok(vec![]);
        }
        meet(&mut st)?;
        if st.person.handle.is_empty() || !here(&st) { Ok(vec![]) } else { news(&mut st) }
    })
    .await
}
/// `answer`: "yes", "no" or "block". False when the ask is no longer there.
#[tauri::command]
pub async fn people_answer(id: String, answer: String) -> Result<bool, String> {
    work(move || {
        let e = crate::call::engine();
        let code = match &e {
            Some(e) if answer == "yes" => e.invite_answer().map_err(|_| t("Şu an çok fazla davetin açık. Birkaçını kapatıp yeniden dene.", "Too many of your invites are open. Close a few and try again."))?,
            None if answer == "yes" => return Err(t("Önce MoonCall'ı aç.", "Turn MoonCall on first.")),
            _ => String::new(),
        };
        let r = rpc(&mut load(), "friend_answer", json!({"ask_": id, "answer_": answer, "invite_": code}));
        if let (Some(e), false, false) = (&e, code.is_empty(), matches!(r, Ok(Value::Bool(true)))) {
            e.invite_cancel(&code);
        }
        Ok(r? == true)
    })
    .await
}
#[tauri::command]
pub async fn people_block(handle: String, on: bool) -> Result<(), String> {
    work(move || rpc(&mut load(), "profile_block", json!({"handle_": handle, "on_": on})).map(drop)).await
}
#[tauri::command]
pub async fn people_blocked() -> Result<Value, String> {
    work(|| rpc(&mut load(), "profile_blocked", json!({}))).await
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Part of the account's own test, for there is one server for all of them.
    pub fn a_profile_others_can_find(st: &mut State, seen: impl Fn() -> String) {
        let gif = [b"GIF89a".as_slice(), &[1, 0, 1, 0, 0, 0, 0]].concat();
        let pic = |id: &str| (id == "p1").then(|| gif.clone());
        let mut mine = json!({"name": "Ay", "hue": 224, "look": {"about": "Gece", "effect": "snow", "pic": "p1"}});
        meet(st).unwrap();
        assert!(st.person.known && st.person.handle.is_empty());
        assert_eq!((send(st, &mine, pic, "elif", true).unwrap().as_str(), st.person.handle.as_str()), ("taken", ""));
        assert_eq!(send(st, &mine, pic, "ay", true).unwrap(), "ok");
        assert_eq!((load().person.handle.as_str(), here(st), seen().matches(&b64(&gif)).count()), ("ay", true, 2));
        // what did not change is not sent again, and neither is a picture that stayed
        let n = seen().len();
        send(st, &mine, pic, "ay", true).unwrap();
        assert_eq!(seen().len(), n);
        mine["hue"] = json!(90);
        send(st, &mine, pic, "ay", true).unwrap();
        assert!(seen().len() > n && seen().matches(&b64(&gif)).count() == 2);
        // the code of a yes waits on the disk until MoonCall takes it
        assert_eq!(news(st).unwrap()[0]["handle"], "elif");
        assert_eq!((load().person.codes, load().person.got), (vec!["MOON-x".to_string()], vec!["y1".to_string()]));
        // the word that it is here was lost: it comes once more and is not taken twice
        news(st).unwrap();
        news(st).unwrap();
        assert_eq!((load().person.codes.len(), load().person.got.len()), (1, 0));
        // away for privacy: off the server, and the name is remembered here
        let mut away = st.clone();
        rest(&mut away, true).unwrap();
        assert_eq!((away.person.handle.as_str(), away.person.rests.as_str(), away.person.hash.as_str()), ("", "ay", ""));
        save(st).unwrap();
        // signing out leaves nothing of it here
        let mut gone = st.clone();
        out(&mut gone);
        assert!(gone.person.handle.is_empty() && gone.person.codes.is_empty());
    }

    #[test]
    fn a_card_from_outside_is_only_what_is_known() {
        let gif = b64(&[b"GIF89a".as_slice(), &[1, 0, 1, 0, 0, 0, 0]].concat());
        let c = card(&json!({"handle": "elif", "name": "E\u{202e}lif".repeat(20), "about": "x".repeat(900), "pic": gif, "back": "PHN2Zz4=", "look": {"hue": 725, "hue2": -4, "cover": "url(x)", "edge": "crown", "effect": "snow"}, "extra": "<b>"}));
        assert_eq!((c["hue"].as_u64(), c["look"]["edge"].as_str(), c["look"]["effect"].as_str()), (Some(5), Some("crown"), Some("snow")));
        assert!(c["look"]["cover"].is_null() && c["look"]["hue2"].is_null() && c["extra"].is_null());
        assert_eq!((c["pic"].as_str(), c["back"].as_str()), (Some(gif.as_str()), Some("")));
        assert!(c["name"].as_str().unwrap().chars().count() <= 32 && !c["name"].as_str().unwrap().contains('\u{202e}'));
        assert_eq!(c["look"]["about"].as_str().unwrap().len(), 190);
    }

    #[test]
    fn a_large_picture_goes_as_its_first_moment() {
        let mut rough = image::RgbImage::new(480, 180);
        for (i, p) in rough.pixels_mut().enumerate() {
            let n = (i as u32).wrapping_mul(2_654_435_761);
            *p = image::Rgb([n as u8, (n >> 8) as u8, (n >> 16) as u8]);
        }
        let mut b = vec![];
        rough.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Gif).unwrap();
        let most = b64(&b).len() - 1;
        let s = still(&b, most).unwrap();
        assert!(s.len() <= most && fine(&unb64(&s).unwrap()));
        assert!(still(b"no picture", 4).is_none());
    }
}
