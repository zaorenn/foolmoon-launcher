//! What a file looks like, for the pane next to the search: the picture itself, the first page of
//! a PDF, the words of a document, what is in a folder or an archive, a model one can turn.
//!
//! Only what was found goes to the page; the words around it are the page's own, in its language.

use crate::text::Fold;
use crate::Lock;
use foolmoon_core::mesh::{Mesh, View};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// "text", "list", "image", "model", or "" when there is nothing to show but the icon.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    /// How many there are in all; `items` holds the first of them.
    #[serde(skip_serializing_if = "zero")]
    pub total: usize,
    /// Width and height of a picture in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixels: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "zero")]
    pub pages: usize,
    #[serde(skip_serializing_if = "zero")]
    pub faces: usize,
    /// How wide, high and deep a model is, in the file's own unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<[f32; 3]>,
}
fn zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub dir: bool,
    pub size: u64,
}

const SHOWN: usize = 200;
const TEXT: &[&str] = &["txt", "md", "json", "js", "ts", "tsx", "jsx", "rs", "py", "css", "html", "xml", "yml", "yaml", "toml", "ini", "log", "csv", "java", "c", "cpp", "h", "cs", "go", "sh", "ps1", "bat", "sql"];

pub fn of(path: &str) -> Preview {
    use std::os::windows::fs::MetadataExt;
    let p = Path::new(path);
    let Ok(meta) = std::fs::metadata(p) else { return Preview::default() };
    if meta.is_dir() {
        return folder(p).unwrap_or_default();
    }
    let ext = p.extension().map(|e| e.to_string_lossy().fold()).unwrap_or_default();
    let ext = ext.as_str();
    // a file that is only in the cloud would be downloaded just to be looked at
    if meta.file_attributes() & (0x0040_0000 | 0x1000) != 0 {
        return thumb(path);
    }
    let own = match ext {
        e if foolmoon_core::mesh::KINDS.contains(&e) => model(path),
        "docx" | "docm" | "pptx" | "xlsx" | "xlsm" | "odt" | "odp" | "ods" => words(p, ext).or_else(|| archive(p)),
        "zip" | "jar" | "apk" | "moonpack" | "epub" | "cbz" | "nupkg" | "whl" | "xpi" => archive(p),
        "pdf" => pdf(path),
        "png" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "svg" | "avif" | "ico" | "tif" | "tiff" | "heic" => image(path, ext, meta.len()),
        _ => None,
    };
    own.or_else(|| text(p, ext)).unwrap_or_else(|| thumb(path))
}

fn folder(p: &Path) -> Option<Preview> {
    let mut items: Vec<Item> = std::fs::read_dir(p).ok()?.flatten().take(20_000).filter_map(|e| {
        let m = e.metadata().ok()?;
        Some(Item { name: e.file_name().to_string_lossy().into_owned(), dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() } })
    }).collect();
    items.sort_by_cached_key(|i| (!i.dir, i.name.fold()));
    Some(list(items))
}

fn list(mut items: Vec<Item>) -> Preview {
    let total = items.len();
    items.truncate(SHOWN);
    Preview { kind: "list", items, total, ..Default::default() }
}

fn archive(p: &Path) -> Option<Preview> {
    let z = foolmoon_core::zip::Zip::open(p).ok()?;
    let n = z.entries.len();
    let items = z.entries.into_iter().filter(|e| !e.dir).map(|e| Item { name: e.name, dir: false, size: e.size }).collect::<Vec<_>>();
    (n > 0).then(|| list(items))
}

/// The words of an office document, without opening the office: `enough` of them for who asks.
pub(crate) fn words_of(p: &Path, ext: &str, enough: usize) -> Option<String> {
    read_office(p, ext, enough).map(|x| x.0)
}
fn words(p: &Path, ext: &str) -> Option<Preview> {
    read_office(p, ext, 6000).map(|(text, pages)| Preview { kind: "text", text, pages, ..Default::default() })
}
fn read_office(p: &Path, ext: &str, enough: usize) -> Option<(String, usize)> {
    const MOST: usize = 24 << 20;
    let mut z = foolmoon_core::zip::Zip::open(p).ok()?;
    let mut parts: Vec<String> = match &ext[..1] {
        "d" => vec!["word/document.xml".into()],
        "o" => vec!["content.xml".into()],
        "x" => vec!["xl/sharedStrings.xml".into()],
        _ => z.entries.iter().map(|e| e.name.clone()).filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).collect(),
    };
    // slide2 comes before slide10
    parts.sort_by_key(|n| n.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0));
    let pages = if ext == "pptx" { parts.len() } else { 0 };
    let mut out = String::new();
    for n in parts {
        let Ok(b) = z.read(&n, MOST) else { continue };
        plain(&String::from_utf8_lossy(&b), &mut out, enough);
        if out.len() >= enough {
            break;
        }
        out.push('\n');
    }
    let text = out.trim().to_string();
    (!text.is_empty()).then_some((text, pages))
}

/// The text between tags; a paragraph, a cell or a table row ends a line.
fn plain(xml: &str, out: &mut String, enough: usize) {
    for tag in xml.split('<').skip(1) {
        let (t, after) = tag.split_once('>').unwrap_or((tag, ""));
        let name = t.trim_start_matches('/').split([' ', '/', '\t', '\r', '\n']).next().unwrap_or("");
        match name {
            "w:p" | "a:p" | "text:p" | "text:h" | "si" if t.starts_with('/') => {
                if !out.ends_with("\n\n") {
                    out.push('\n');
                }
            }
            "w:tab" | "text:tab" => out.push('\t'),
            "w:br" | "a:br" | "text:line-break" => out.push('\n'),
            // a change that was taken back, and the code of a field, are not part of the text
            "w:delText" | "w:instrText" => continue,
            _ => {}
        }
        // only what is written inside something is text; spaces between the tags are not
        if !after.trim().is_empty() || (name.ends_with(":t") && !t.starts_with('/')) {
            let s = after.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
            out.push_str(&s);
        }
        if out.len() >= enough {
            return;
        }
    }
}

fn text(p: &Path, ext: &str) -> Option<Preview> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(p).ok()?.take(6000).read_to_end(&mut buf).ok()?;
    if buf.is_empty() || !(TEXT.contains(&ext) || looks_like_text(&buf)) {
        return None;
    }
    Some(Preview { kind: "text", text: crate::text::decode(&buf, None), ..Default::default() })
}

fn looks_like_text(buf: &[u8]) -> bool {
    if buf.windows(2).any(|w| w == [0, 0]) {
        return false;
    }
    if buf.starts_with(&[0xFF, 0xFE]) || buf.starts_with(&[0xFE, 0xFF]) {
        return true;
    }
    buf.iter().filter(|b| **b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C | 0x1B)).count() * 20 <= buf.len()
}

/// What Windows itself shows for the file: a frame of a video, the cover of a song, or its icon.
fn thumb(path: &str) -> Preview {
    match crate::icons::render_name(path, 512, false) {
        Some(png) => Preview { kind: "image", image: crate::icons::data_url(&png), ..Default::default() },
        None => Preview::default(),
    }
}

/// A small picture goes as it is, so it stays sharp and a GIF moves. A large one is made smaller
/// by Windows, which keeps such pictures ready: a 60 megapixel photo would take 240 MB in the page.
fn image(path: &str, ext: &str, len: u64) -> Option<Preview> {
    let pixels = image::ImageReader::open(path).ok().and_then(|r| r.with_guessed_format().ok()?.into_dimensions().ok()).map(|(w, h)| [w, h]);
    let mime = match ext {
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        _ => "",
    };
    let small = pixels.is_none_or(|[w, h]| w as u64 * h as u64 <= 2_500_000) && len <= if ext == "gif" { 12 << 20 } else { 3 << 20 };
    let image = if small && !mime.is_empty() { crate::icons::data_url_as(mime, &std::fs::read(path).ok()?) } else { crate::icons::data_url(&crate::icons::render_name(path, 960, false)?) };
    Some(Preview { kind: "image", image, pixels, ..Default::default() })
}

/// The first page of a PDF, drawn by Windows' own reader.
fn pdf(path: &str) -> Option<Preview> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::{StorageFile, Streams::{DataReader, InMemoryRandomAccessStream}};
    let draw = || -> windows::core::Result<(Vec<u8>, u32)> {
        let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
        let d = PdfDocument::LoadFromFileAsync(&f)?.get()?;
        let page = d.GetPage(0)?;
        let o = PdfPageRenderOptions::new()?;
        o.SetDestinationWidth(720)?;
        let s = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&s, &o)?.get()?;
        let n = s.Size()? as u32;
        let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
        r.LoadAsync(n)?.get()?;
        let mut b = vec![0; n as usize];
        r.ReadBytes(&mut b)?;
        Ok((b, d.PageCount()?))
    };
    let (png, pages) = draw().ok()?;
    Some(Preview { kind: "image", image: crate::icons::data_url(&png), pages: pages as usize, ..Default::default() })
}

/* ---- models ---- */

/// The model being looked at, kept while it is turned. Let go when the launcher hides.
static MODEL: Mutex<Option<(String, Arc<Mesh>)>> = Mutex::new(None);

pub fn forget() {
    *MODEL.guard() = None;
}

fn mesh(path: &str) -> Option<Arc<Mesh>> {
    if let Some((p, m)) = &*MODEL.guard() {
        if p == path {
            return Some(m.clone());
        }
    }
    let m = Arc::new(foolmoon_core::mesh::load(Path::new(path))?);
    *MODEL.guard() = Some((path.into(), m.clone()));
    Some(m)
}

fn model(path: &str) -> Option<Preview> {
    let m = mesh(path)?;
    Some(Preview { kind: "model", faces: m.faces.len(), span: Some(m.size), ..Default::default() })
}

/// The model as seen from one side: `w` × `h` pixels, four bytes each.
pub fn turn(path: &str, yaw: f32, pitch: f32, zoom: f32, w: u32, h: u32, color: &str) -> Option<Vec<u8>> {
    let color = foolmoon_core::Color::parse(color).unwrap_or(foolmoon_core::Color(0x9AA0_AAFF));
    Some(mesh(path)?.render(w.min(2000) as usize, h.min(2000) as usize, View { yaw, pitch, zoom }, color))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("foolmoon-preview-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Alt klasör")).unwrap();
        d
    }
    fn at(name: &str, b: &[u8]) -> String {
        let p = dir().join(name);
        std::fs::write(&p, b).unwrap();
        p.display().to_string()
    }

    #[test]
    fn text_folders_and_models_are_told_apart() {
        let t = of(&at("not.md", "# Şubat\nay ışığı".as_bytes()));
        assert_eq!((t.kind, t.text.as_str()), ("text", "# Şubat\nay ışığı"));
        // no known ending, but plainly text
        assert_eq!(of(&at("LICENSE", b"MIT License\n")).kind, "text");
        assert_eq!(of(&at("k.obj", b"v 0 0 0\nv 1 0 0\nv 0 2 0\nf 1 2 3\n")), Preview { kind: "model", faces: 1, span: Some([1., 2., 0.]), ..Default::default() });
        let pic = turn(&dir().join("k.obj").display().to_string(), 0., 0., 1., 64, 48, "#888888").unwrap();
        assert!(pic.len() == 64 * 48 * 4 && pic.chunks(4).any(|p| p[3] == 255));
        forget();
        assert!(MODEL.guard().is_none());
        let f = of(&dir().display().to_string());
        assert_eq!((f.kind, f.items[0].name.as_str(), f.items[0].dir), ("list", "Alt klasör", true));
        assert_eq!(of(r"C:\nowhere\at all.txt"), Preview::default());
    }

    #[test]
    fn a_small_picture_stays_as_it_is_and_says_how_large_it_is() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(7, 5, image::Rgba([9, 9, 9, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let p = of(&at("a.png", &png));
        assert_eq!((p.kind, p.pixels), ("image", Some([7, 5])));
        assert_eq!(p.image, crate::icons::data_url(&png));
    }

    #[test]
    fn the_words_of_a_document_come_out_as_they_are_read() {
        let mut out = String::new();
        plain("<w:document><w:body> <w:p><w:r><w:t xml:space=\"preserve\">Ay </w:t></w:r><w:r><w:t>&amp; G&lt;üneş</w:t></w:r><w:del><w:delText>eski</w:delText></w:del></w:p>\r\n<w:p><w:r><w:t>iki</w:t><w:tab/><w:t>üç</w:t></w:r></w:p></w:body></w:document>", &mut out, 1000);
        assert_eq!(out.trim(), "Ay & G<üneş\niki\tüç");
    }
}
