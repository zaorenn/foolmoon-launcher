//! Looks and widgets that are passed on as a code, and the desktop's picture to show them on. A code is only colours, numbers and
//! choices from fixed lists, and is checked here like any other pack, so nothing in it can run or point anywhere. A widget's code is
//! only handed on: the page that draws it checks it (src/widgets/spec.ts). The store itself is cloud_store.rs.

use crate::packs::{self, Pack};

pub(crate) fn line(s: &str, max: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(max).collect()
}

const WIDGET: &str = "foolmoon://widget/";
pub(crate) fn widget_code(c: &str) -> bool {
    c.len() <= 40_000 && c.strip_prefix(WIDGET).is_some_and(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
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
    fn a_code_is_checked_before_it_is_shown() {
        let p: Pack = serde_json::from_value(serde_json::json!({ "moonpack": 2, "name": "Tide", "author": "a", "theme": { "base": "new", "colors": { "acc": "#3e8e9c", "t": "url(x)" }, "look": { "notch": "perch" } }, "dock": { "position": "right", "cornerRadius": 900 } })).unwrap();
        let code = packs::encode_share(p).unwrap();
        let got = market_peek(code).unwrap();
        let t = got.theme.as_ref().unwrap();
        assert_eq!(t.look.notch.as_deref(), Some("perch"), "the liquid glass notch survives being shared");
        assert!(!t.colors.contains_key("t"));
        assert_eq!(got.dock.as_ref().unwrap().corner_radius, Some(28));
        assert!(market_peek("foolmoon://pack/!!!".into()).is_err());
        assert!(widget_code("foolmoon://widget/eyJ2IjoxfQ") && !widget_code("foolmoon://widget/<b>"));
    }
}
