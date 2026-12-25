//! The market: looks and widgets people made, in one public list anyone can add to.
//!
//! The list is a plain file (market/index.json in this repository); each entry carries a share code, the same one that is
//! pasted by hand (packs.rs). A code is only colours, numbers and choices from fixed lists, and is checked
//! here like any other pack, so nothing from the market can run or point anywhere. A widget's code is only handed on: the page that
//! draws it checks it (src/widgets/spec.ts).

use crate::packs::{self, Pack};
use serde::{Deserialize, Serialize};

const LIST: &str = "https://raw.githubusercontent.com/zaorenn/foolmoon-launcher/main/market/index.json";
const MAX: u64 = 4 << 20;
const MAX_ITEMS: usize = 1000;

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    items: Vec<RawItem>,
}
#[derive(Deserialize)]
struct RawItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    code: String,
    /// Who made it; a look's code says so itself.
    #[serde(default)]
    by: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub tags: Vec<String>,
    pub pack: Pack,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Widget {
    pub id: String,
    pub by: String,
    pub about: String,
    pub code: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Market {
    pub items: Vec<Item>,
    pub widgets: Vec<Widget>,
    /// "" as fetched now; "offline" from the copy kept last time; "closed" when there is no list yet.
    pub state: String,
}

pub(crate) fn line(s: &str, max: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(max).collect()
}

const WIDGET: &str = "foolmoon://widget/";
pub(crate) fn widget_code(c: &str) -> bool {
    c.len() <= 40_000 && c.strip_prefix(WIDGET).is_some_and(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

/// The entries that are whole; a spoilt one is passed over, not the list with it.
fn parse(bytes: &[u8]) -> Option<(Vec<Item>, Vec<Widget>)> {
    let raw: Raw = serde_json::from_slice(bytes).ok()?;
    let mut seen = std::collections::HashSet::new();
    let (widgets, looks): (Vec<_>, Vec<_>) = raw.items.into_iter().take(MAX_ITEMS).partition(|r| r.code.starts_with(WIDGET));
    let widgets = widgets.into_iter().filter(|r| widget_code(&r.code)).map(|r| Widget { id: packs::id_of(&r.id), by: line(&r.by, 60), about: line(&r.about, 140), code: r.code }).collect();
    Some((
        looks
            .into_iter()
            .filter_map(|r| {
                let pack = packs::decode_share(&r.code).ok()?;
                let id = packs::id_of(if r.id.is_empty() { &pack.name } else { &r.id });
                seen.insert(id.clone()).then(|| Item { id, name: pack.name.clone(), author: pack.author.clone(), about: line(&r.about, 140), tags: r.tags.iter().take(6).map(|x| line(x, 20).to_lowercase()).filter(|x| !x.is_empty()).collect(), pack })
            })
            .collect(),
        widgets,
    ))
}

fn kept() -> std::path::PathBuf {
    crate::store::dir().join("market.json")
}

pub fn list() -> Market {
    let got = crate::components::agent().get(LIST).header("User-Agent", "FoolMoon").call();
    let mut state = "offline";
    if let Ok(mut r) = got {
        match r.status().as_u16() {
            200 => {
                if let Ok(b) = r.body_mut().with_config().limit(MAX).read_to_vec() {
                    if let Some((items, widgets)) = parse(&b) {
                        let _ = std::fs::create_dir_all(crate::store::dir());
                        let _ = std::fs::write(kept(), &b);
                        return Market { items, widgets, state: String::new() };
                    }
                }
            }
            404 => state = "closed",
            _ => {}
        }
    }
    let (items, widgets) = std::fs::read(kept()).ok().and_then(|b| parse(&b)).unwrap_or_default();
    Market { items, widgets, state: state.into() }
}

#[tauri::command]
pub async fn market_list() -> Market {
    tauri::async_runtime::spawn_blocking(list).await.unwrap_or_default()
}

/// What a pasted code holds, checked, to be looked at before anything is kept.
#[tauri::command]
pub fn market_peek(code: String) -> Result<Pack, String> {
    packs::decode_share(&code)
}

/// A picture made small enough for a preview, as a JPEG.
fn thumb(bytes: &[u8]) -> Option<Vec<u8>> {
    let small = image::load_from_memory(bytes).ok()?.thumbnail(960, 960).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&small).ok()?;
    Some(out)
}

/// The desktop's own picture, small, for the previews. None on a plain colour, or when it cannot be read.
#[tauri::command]
pub async fn wallpaper_thumb() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| {
        let named = crate::winshell::read_reg_string("Control Panel\\Desktop", "WallPaper").filter(|p| !p.is_empty())?;
        // Windows' own copy first: it is there even when the picture itself has been moved away
        let copy = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
        [copy, named.into()].iter().find_map(|p| thumb(&std::fs::read(p).ok()?)).map(|j| crate::icons::data_url_as("image/jpeg", &j))
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wallpaper_is_made_small_and_junk_is_no_picture() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(1920, 1080, image::Rgba([40, 60, 90, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let small = image::load_from_memory(&thumb(png.get_ref()).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (960, 540));
        assert!(thumb(b"not a picture").is_none());
    }

    #[test]
    fn spoilt_entries_are_passed_over_and_the_rest_are_checked() {
        let p: Pack = serde_json::from_value(serde_json::json!({ "moonpack": 2, "name": "Tide", "author": "a", "theme": { "base": "new", "colors": { "acc": "#3e8e9c", "t": "url(x)" }, "look": { "notch": "perch" } }, "dock": { "position": "right", "cornerRadius": 900 } })).unwrap();
        let code = packs::encode_share(p).unwrap();
        let list = serde_json::json!({ "v": 1, "items": [
            { "id": "tide", "about": " calm\n sea ", "tags": ["Glass", ""], "code": code },
            { "id": "tide", "code": code },
            { "id": "bad", "code": "foolmoon://pack/!!!" },
            { "id": "none" },
            { "id": "dial", "by": "Ada", "about": "Noon", "code": "foolmoon://widget/eyJ2IjoxfQ" },
            { "id": "odd", "code": "foolmoon://widget/<b>" }
        ] });
        let (v, w) = parse(list.to_string().as_bytes()).unwrap();
        assert_eq!(w, [Widget { id: "dial".into(), by: "Ada".into(), about: "Noon".into(), code: "foolmoon://widget/eyJ2IjoxfQ".into() }]);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].id.as_str(), v[0].about.as_str(), v[0].tags.clone()), ("tide", "calm sea", vec!["glass".to_string()]));
        let t = v[0].pack.theme.as_ref().unwrap();
        assert_eq!(t.look.notch.as_deref(), Some("perch"), "the liquid glass notch survives being shared");
        assert!(!t.colors.contains_key("t"));
        assert_eq!(v[0].pack.dock.as_ref().unwrap().corner_radius, Some(28));
        assert!(parse(b"not json").is_none());
    }
}
