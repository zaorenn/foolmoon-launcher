//! Theme and pet packs. One `.moonpack` file carries a colour theme, a pet, or both, so a look
//! can be passed from one PC to another. A pack is JSON:
//!
//! ```json
//! { "moonpack": 1, "name": "Velvet", "author": "…",
//!   "theme": { "base": "blood", "colors": { "acc": "#d98aa6", "glass": "rgba(28,18,22,.82)" },
//!              "look": { "notch": "glass", "grain": true } },
//!   "pet": { "name": "Mochi", "faces": "right",
//!            "moods": { "idle": { "frames": ["data:image/svg+xml;base64,…"], "fps": 8 } } } }
//! ```
//!
//! Imported packs are checked and cleaned before they are kept in %APPDATA%\app.foolmoon\packs:
//! colours must be plain colour values (nothing that could reach outside a CSS variable), and pet
//! frames must be images given inline, which the windows only ever draw as pictures.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::Lock;

pub const EXT: &str = "moonpack";
const VERSION: u32 = 2;
const MAX_FILE: u64 = 16 << 20;
const MAX_SHARE: usize = 32 << 10;
const MAX_FRAME: usize = 2 << 20;
const MAX_FRAMES: usize = 24;
const MAX_NAME: usize = 60;

/// The theme colours a pack may set, as the CSS variables they become (`acc` is `--acc`), plus
/// `tint` (the launcher's tint) and `notch` (the notch's own black).
pub const COLORS: &[&str] = &["acc", "acc2", "rim", "glass", "glass2", "hair", "edge", "sel", "t", "t2", "t3", "ok", "bad", "tint", "notch"];
/// The pet's moods; a pack needs `idle`, the rest fall back to a close one.
pub const MOODS: &[&str] = &["idle", "walk", "sit", "hop", "yawn", "look", "sleep", "happy", "drag", "dizzy", "think", "talk", "listen", "alarm"];
/// What of a material's finish a pack may set, and how far.
const FINISH: &[(&str, f64, f64)] = &[("depth", 0., 1.), ("soft", 0., 1.), ("gloss", 0., 1.), ("grain", 0., 1.), ("clear", 0., 0.6), ("blur", 0., 60.), ("radius", 4., 22.), ("angle", 0., 360.)];
const IMAGES: &[&str] = &["data:image/png;base64,", "data:image/webp;base64,", "data:image/gif;base64,", "data:image/apng;base64,", "data:image/svg+xml;base64,", "data:image/svg+xml;utf8,", "data:image/svg+xml,"];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Pack {
    #[serde(default)]
    pub moonpack: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pet: Option<Pet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<Dock>,
}

/// The dock a look goes with. How it looks and sits, never whether it is on: that stays the user's own.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dock {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autohide: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop_always: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximized_backdrop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opaque: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_tone: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnify: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hyperisland: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_titles: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps_left: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray_compact: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_shadow: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_divider: Option<bool>,
    /// The dock's own colour as #rrggbb; empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
}

/// #rrggbb and nothing else.
fn is_hex6(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn clean_dock(d: &mut Dock) {
    let one = |v: &mut Option<String>, of: &[&str]| {
        if v.as_deref().is_some_and(|x| !of.contains(&x)) {
            *v = None;
        }
    };
    one(&mut d.position, &["bottom", "right"]);
    one(&mut d.size, &["small", "medium", "large"]);
    one(&mut d.maximized_backdrop, &["off", "blur", "solid", "merge_bar"]);
    one(&mut d.magnify, &["off", "highlight", "subtle", "full"]);
    one(&mut d.search, &["field", "icon", "hidden"]);
    if d.tint.as_deref().is_some_and(|t| !t.is_empty() && !is_hex6(t)) {
        d.tint = None;
    }
    d.corner_radius = d.corner_radius.map(|v| v.min(28));
    d.opacity = d.opacity.map(|v| v.clamp(20, 100));
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Theme {
    /// The built-in theme it starts from: "blood" or "new".
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    pub look: Look,
}

/// The appearance settings a theme brings along; the rest stay the user's own.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Look {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grain: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// What the windows are made of (foolmoon_core::Material).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// The stone's colour, as #rrggbb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stone: Option<String>,
    /// How the material is finished, as far as it was changed: depth, gloss, the light's angle…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<BTreeMap<String, f64>>,
    /// The paper's colour, as #rrggbb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<String>,
    /// The solid notch's colour, as #rrggbb.
    #[serde(default, rename = "notchColor", skip_serializing_if = "Option::is_none")]
    pub notch_color: Option<String>,
    /// Where the notch sits: "island", "top" or "bottom".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Resting notch content: "clock", "date" or "moon".
    #[serde(default, rename = "idleShow", skip_serializing_if = "Option::is_none")]
    pub idle_show: Option<String>,
    /// Custom corner radius for the notch pill in CSS px (10–32).
    #[serde(default, rename = "notchRadius", skip_serializing_if = "Option::is_none")]
    pub notch_radius: Option<f64>,
    /// The whole notch drawn larger or smaller (0.85–1.2).
    #[serde(default, rename = "notchScale", skip_serializing_if = "Option::is_none")]
    pub notch_scale: Option<f64>,
    /// Where the open notch shows its tabs: "inside", "top" or "side".
    #[serde(default, rename = "tabsPlace", skip_serializing_if = "Option::is_none")]
    pub tabs_place: Option<String>,
    /// What the notch wears over its material (src/ui/ndress.ts): edge, glow (0–1), pattern, motion, typeface, least width at rest.
    #[serde(default, rename = "notchEdge", skip_serializing_if = "Option::is_none")]
    pub notch_edge: Option<String>,
    #[serde(default, rename = "notchGlow", skip_serializing_if = "Option::is_none")]
    pub notch_glow: Option<f64>,
    #[serde(default, rename = "notchPattern", skip_serializing_if = "Option::is_none")]
    pub notch_pattern: Option<String>,
    #[serde(default, rename = "notchSpring", skip_serializing_if = "Option::is_none")]
    pub notch_spring: Option<String>,
    #[serde(default, rename = "notchFace", skip_serializing_if = "Option::is_none")]
    pub notch_face: Option<String>,
    #[serde(default, rename = "notchWidth", skip_serializing_if = "Option::is_none")]
    pub notch_width: Option<f64>,
    #[serde(default, rename = "hoverOpen", skip_serializing_if = "Option::is_none")]
    pub hover_open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<bool>,
    #[serde(default, rename = "musicTint", skip_serializing_if = "Option::is_none")]
    pub music_tint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sys: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compact: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anim: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Pet {
    #[serde(default)]
    pub name: String,
    /// Which way the drawings look, "right" or "left"; they are mirrored to walk the other way.
    #[serde(default)]
    pub faces: String,
    pub moods: BTreeMap<String, Anim>,
    /// What a pet made in the studio is put together from (src/pet/made.ts reads it again before it draws): short words and numbers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub recipe: BTreeMap<String, serde_json::Value>,
    /// The parts of a pet drawn by hand, one picture each (src/pet/sketch.ts).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Anim {
    pub frames: Vec<String>,
    /// Frames a second when there is more than one.
    #[serde(default)]
    pub fps: f64,
}

/// A kept pack as Settings lists it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub author: String,
    pub theme: bool,
    /// The theme's accent, glass and text colours for a swatch; empty when it has no theme.
    pub swatch: Vec<String>,
    /// The pet's name and its first idle frame; empty when it has no pet.
    pub pet: String,
    pub preview: String,
}

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn dir() -> PathBuf {
    DIR.guard().clone().unwrap_or_else(|| crate::store::dir().join("packs"))
}

/// A colour value and nothing else: #rgb… or rgb()/rgba()/hsl()/hsla() with plain numbers.
fn is_color(v: &str) -> bool {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        return matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit());
    }
    let Some((f, rest)) = v.split_once('(') else { return false };
    let Some(inner) = rest.strip_suffix(')') else { return false };
    matches!(f.to_ascii_lowercase().as_str(), "rgb" | "rgba" | "hsl" | "hsla") && !inner.trim().is_empty() && inner.replace("deg", "").chars().all(|c| c.is_ascii_digit() || " ,.%/-".contains(c))
}

fn is_image(v: &str) -> bool {
    if v.len() > MAX_FRAME {
        return false;
    }
    let Some(head) = IMAGES.iter().find(|h| v.starts_with(**h)) else { return false };
    let body = &v[head.len()..];
    !body.is_empty() && (!head.ends_with("base64,") || body.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c)))
}

pub(crate) fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in s.trim_end_matches('=').as_bytes() {
        acc = (acc << 6) | val(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

pub(crate) fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// A drawing that could run code or reach the network if it were ever shown as a page rather
/// than a picture: scripts, event handlers, embedded pages, links to elsewhere.
fn svg_runs_code(svg: &str) -> bool {
    let low = svg.to_ascii_lowercase();
    if ["<script", "javascript:", "<foreignobject", "<iframe", "<embed", "<object", "<!entity", "data:text"].iter().any(|p| low.contains(p)) {
        return true;
    }
    let b = low.as_bytes();
    // on…= attributes (onload, onclick)
    for (k, _) in low.match_indices("on") {
        let before = if k == 0 { b' ' } else { b[k - 1] };
        if !(before.is_ascii_whitespace() || before == b'/' || before == b'"' || before == b'\'') {
            continue;
        }
        let rest = &b[k + 2..];
        let n = rest.iter().take_while(|c| c.is_ascii_alphabetic()).count();
        if n > 0 && rest[n..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'=') {
            return true;
        }
    }
    // only the SVG namespaces may name another address
    low.match_indices("http").any(|(k, _)| !low[k..].starts_with("http://www.w3.org/"))
}

/// A frame as it is kept: an SVG given as plain text is checked and stored as base64 like every
/// other picture; a raster picture must really be the kind it says it is.
pub fn clean_frame(f: &str) -> Option<String> {
    if !is_image(f) {
        return None;
    }
    if let Some(body) = f.strip_prefix("data:image/svg+xml;base64,") {
        let svg = String::from_utf8_lossy(&b64_decode(body)?).into_owned();
        return (!svg_runs_code(&svg)).then(|| f.to_string());
    }
    if let Some(body) = f.strip_prefix("data:image/svg+xml;utf8,").or_else(|| f.strip_prefix("data:image/svg+xml,")) {
        let svg = String::from_utf8_lossy(&percent_decode(body)).into_owned();
        return (!svg_runs_code(&svg)).then(|| crate::icons::data_url_as("image/svg+xml", svg.as_bytes()));
    }
    let (_, body) = f.split_once(";base64,")?;
    let head = b64_decode(&body[..body.len().min(32) / 4 * 4])?;
    let magic = |m: &[u8]| head.starts_with(m);
    let ok = if f.starts_with("data:image/png") || f.starts_with("data:image/apng") {
        magic(b"\x89PNG")
    } else if f.starts_with("data:image/gif") {
        magic(b"GIF8")
    } else {
        head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP"
    };
    ok.then(|| f.to_string())
}

/// Checks a pack and keeps only what FoolMoon understands.
pub fn clean(mut p: Pack) -> Result<Pack, String> {
    let tr = crate::tools::tr();
    if p.moonpack == 0 || p.moonpack > VERSION {
        return Err(if tr { "Bu bir FoolMoon paketi değil ya da daha yeni bir sürümle yapılmış." } else { "This isn't a FoolMoon pack, or it was made by a newer version." }.into());
    }
    p.moonpack = VERSION;
    p.name = p.name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    p.author = p.author.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    if p.name.is_empty() {
        return Err(if tr { "Paketin adı yok." } else { "The pack has no name." }.into());
    }
    if let Some(t) = &mut p.theme {
        if t.base != "new" {
            t.base = "blood".into();
        }
        t.colors.retain(|k, v| COLORS.contains(&k.as_str()) && is_color(v));
        for v in t.colors.values_mut() {
            *v = v.trim().to_string();
        }
        if !matches!(t.look.notch.as_deref(), None | Some("card" | "pill" | "glass" | "frost" | "paper" | "minimal" | "perch")) {
            t.look.notch = None;
        }
        t.look.material = t.look.material.take().filter(|m| foolmoon_core::Material::of(m).is_some());
        if let Some(f) = &mut t.look.finish {
            f.retain(|k, v| v.is_finite() && FINISH.iter().any(|(n, _, _)| n == k));
            for (k, v) in f.iter_mut() {
                if let Some((_, lo, hi)) = FINISH.iter().find(|(n, _, _)| n == k) {
                    *v = v.clamp(*lo, *hi);
                }
            }
        }
        // the look takes these as plain #rrggbb, nothing a stylesheet could be talked into
        let hex6 = |v: &Option<String>| v.as_deref().is_some_and(is_hex6);
        if !hex6(&t.look.paper) {
            t.look.paper = None;
        }
        if !hex6(&t.look.stone) {
            t.look.stone = None;
        }
        if !hex6(&t.look.notch_color) {
            t.look.notch_color = None;
        }
        t.look.opacity = t.look.opacity.filter(|o| o.is_finite()).map(|o| o.clamp(0.4, 1.0));
        if !matches!(t.look.place.as_deref(), None | Some("island" | "top" | "bottom")) {
            t.look.place = None;
        }
        if !matches!(t.look.idle_show.as_deref(), None | Some("clock" | "date" | "moon")) {
            t.look.idle_show = None;
        }
        if !matches!(t.look.anim.as_deref(), None | Some("full" | "reduced" | "off")) {
            t.look.anim = None;
        }
        if !matches!(t.look.tabs_place.as_deref(), None | Some("inside" | "top" | "side")) {
            t.look.tabs_place = None;
        }
        let one = |v: &mut Option<String>, of: &[&str]| {
            if v.as_deref().is_some_and(|x| !of.contains(&x)) {
                *v = None;
            }
        };
        one(&mut t.look.notch_edge, &["line", "accent", "duo", "double", "under"]);
        one(&mut t.look.notch_pattern, &["none", "stars", "aurora", "dawn", "waves", "dots", "grid", "carbon", "scan"]);
        one(&mut t.look.notch_spring, &["normal", "calm", "springy", "snap"]);
        one(&mut t.look.notch_face, &["", "mono", "serif", "tech", "soft"]);
        t.look.notch_glow = t.look.notch_glow.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
        t.look.notch_width = t.look.notch_width.filter(|v| v.is_finite()).map(|v| if v < 90.0 { 0.0 } else { v.min(360.0).round() });
        t.look.notch_scale = t.look.notch_scale.filter(|v| v.is_finite()).map(|v| v.clamp(0.85, 1.2));
        t.look.notch_radius = t.look.notch_radius.filter(|v| v.is_finite()).map(|v| v.clamp(10.0, 32.0).round());
        t.look.width = t.look.width.filter(|v| v.is_finite()).map(|v| v.clamp(600.0, 1000.0).round());
        t.look.font = t.look.font.filter(|v| v.is_finite()).map(|v| v.clamp(85.0, 125.0).round());
    }
    if let Some(pet) = &mut p.pet {
        pet.name = pet.name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
        if pet.faces != "left" {
            pet.faces = "right".into();
        }
        pet.moods.retain(|k, _| MOODS.contains(&k.as_str()));
        pet.recipe.retain(|k, v| k.len() <= 12 && (v.is_number() || v.as_str().is_some_and(|s| s.len() <= 12)));
        pet.layers.retain(|k, v| ["body", "el", "er", "al", "ar", "fl", "fr", "tail"].contains(&k.as_str()) && !v.starts_with("data:image/svg") && clean_frame(v).is_some());
        if pet.recipe.len() > 40 {
            pet.recipe.clear();
        }
        for a in pet.moods.values_mut() {
            a.frames = a.frames.iter().filter_map(|f| clean_frame(f)).collect();
            a.frames.truncate(MAX_FRAMES);
            a.fps = if a.fps.is_finite() { a.fps.clamp(1.0, 30.0) } else { 8.0 };
        }
        pet.moods.retain(|_, a| !a.frames.is_empty());
        if !pet.moods.contains_key("idle") {
            return Err(if tr { "Petin bekleme (idle) çizimi yok ya da resimleri okunamadı." } else { "The pet has no idle drawing, or its images couldn't be read." }.into());
        }
    }
    if let Some(d) = &mut p.dock {
        clean_dock(d);
    }
    if p.theme.is_none() && p.pet.is_none() {
        return Err(if tr { "Pakette ne tema ne de pet var." } else { "The pack has neither a theme nor a pet." }.into());
    }
    Ok(p)
}

/// The file name a pack is kept under: its name in plain lower-case letters.
pub fn id_of(name: &str) -> String {
    let mut id = String::new();
    // folded first: a lower-cased "İ" leaves a combining dot that would turn into a dash
    for c in crate::text::fold(name).chars() {
        let c = match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            'â' | 'à' | 'á' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'í' | 'ï' => 'i',
            'ô' | 'ó' => 'o',
            'û' | 'ú' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-').chars().take(40).collect::<String>();
    if id.is_empty() {
        "pack".into()
    } else {
        id
    }
}

fn info(id: String, p: &Pack) -> Info {
    let swatch = p.theme.as_ref().map(|t| ["acc", "glass2", "t"].iter().filter_map(|k| t.colors.get(*k).cloned()).collect()).unwrap_or_default();
    let (pet, preview) = p.pet.as_ref().map(|x| (if x.name.is_empty() { p.name.clone() } else { x.name.clone() }, x.moods.get("idle").and_then(|a| a.frames.first()).cloned().unwrap_or_default())).unwrap_or_default();
    Info { id, name: p.name.clone(), author: p.author.clone(), theme: p.theme.is_some(), swatch, pet, preview }
}

fn read(path: &Path) -> Result<Pack, String> {
    let tr = crate::tools::tr();
    let open = |e: std::io::Error| if tr { format!("Dosya açılamadı: {e}") } else { format!("The file couldn't be opened: {e}") };
    let len = std::fs::metadata(path).map_err(open)?.len();
    if len > MAX_FILE {
        return Err(if tr { "Paket çok büyük (en fazla 16 MB)." } else { "The pack is too big (16 MB at most)." }.into());
    }
    let bytes = std::fs::read(path).map_err(open)?;
    let p: Pack = serde_json::from_slice(&bytes).map_err(|_| if tr { "Dosya okunamadı; bozuk ya da bir FoolMoon paketi değil." } else { "The file couldn't be read; it is damaged or not a FoolMoon pack." }.to_string())?;
    clean(p)
}

/// Checks the pack at `path` and keeps a clean copy; a pack with the same name is replaced.
pub fn import(path: &Path) -> Result<Info, String> {
    keep_clean(read(path)?)
}

/// Checks a pack built in Settings/Studio and keeps a clean copy in the packs directory.
pub fn save_pack(p: Pack) -> Result<Info, String> {
    keep_clean(clean(p)?)
}

fn keep_clean(p: Pack) -> Result<Info, String> {
    let id = id_of(&p.name);
    let d = dir();
    let keep = |e: std::io::Error| if crate::tools::tr() { format!("Paket saklanamadı: {e}") } else { format!("The pack couldn't be kept: {e}") };
    std::fs::create_dir_all(&d).map_err(keep)?;
    let file = d.join(format!("{id}.{EXT}"));
    let tmp = file.with_extension("tmp");
    let bytes = serde_json::to_vec(&p).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, bytes).map_err(keep)?;
    std::fs::rename(&tmp, &file).map_err(keep)?;
    Ok(info(id, &p))
}

/// The ordinary base64, with its "=" at the end.
pub(crate) fn b64(data: &[u8]) -> String {
    let mut s = b64url_encode(data).replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    s
}
pub(crate) fn b64url_encode(data: &[u8]) -> String {
    const TAB: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TAB[((n >> 18) & 63) as usize] as char);
        out.push(TAB[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TAB[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TAB[(n & 63) as usize] as char);
        }
    }
    out
}

pub(crate) fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let std = s.trim().replace('-', "+").replace('_', "/");
    b64_decode(&std)
}

/// Encodes a pack's theme & full Notch look into a compact 1-click share link (`foolmoon://pack/...`).
/// Heavy pet sprites are omitted so the link stays short enough for chat and social posts.
pub fn encode_share(mut p: Pack) -> Result<String, String> {
    p.pet = None;
    let p = clean(p)?;
    let bytes = serde_json::to_vec(&p).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_SHARE {
        return Err(if crate::tools::tr() { "Paylaşım kodu çok büyük." } else { "The share code is too large." }.into());
    }
    Ok(format!("foolmoon://pack/{}", b64url_encode(&bytes)))
}

/// Decodes and validates a `foolmoon://pack/...` or `fmpack1:...` share code.
pub fn decode_share(code: &str) -> Result<Pack, String> {
    let tr = crate::tools::tr();
    let bad = || if tr { "Geçersiz FoolMoon paylaşım kodu." } else { "Invalid FoolMoon share code." }.to_string();
    let raw = code.trim();
    let body = raw
        .strip_prefix("foolmoon://pack/")
        .or_else(|| raw.strip_prefix("fmpack1:"))
        .or_else(|| raw.strip_prefix("fmpack2:"))
        .unwrap_or(raw)
        .trim();
    if body.is_empty() || body.len() > MAX_SHARE * 2 {
        return Err(bad());
    }
    let bytes = b64url_decode(body).ok_or_else(bad)?;
    if bytes.len() > MAX_SHARE {
        return Err(bad());
    }
    let p: Pack = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    clean(p)
}

/// Imports a pack directly from a 1-click share code and saves it into the user's packs folder.
pub fn import_share(code: &str) -> Result<Info, String> {
    keep_clean(decode_share(code)?)
}

/// The kept packs, by name.
pub fn list() -> Vec<Info> {
    let mut v: Vec<Info> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some(EXT) {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_string();
            read(&path).ok().map(|p| info(id, &p))
        })
        .collect();
    v.sort_by_key(|i| i.name.to_lowercase());
    v
}

fn safe(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A kept pack in full.
pub fn get(id: &str) -> Option<Pack> {
    safe(id).then(|| read(&dir().join(format!("{id}.{EXT}"))).ok()).flatten()
}

/// Forgets a kept pack (the file it was imported from stays where it was).
pub fn remove(id: &str) {
    if safe(id) {
        let _ = std::fs::remove_file(dir().join(format!("{id}.{EXT}")));
    }
}

/// Checks a pack put together in Settings and writes it to `path`.
pub fn export(path: &Path, p: Pack) -> Result<(), String> {
    let p = clean(p)?;
    let bytes = serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| if crate::tools::tr() { format!("Paket kaydedilemedi: {e}") } else { format!("The pack couldn't be saved: {e}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnLz4=";

    #[test]
    fn colours_are_only_colours() {
        for ok in ["#fff", "#d98aa6", "#d98aa6cc", "rgba(28, 18, 22, .82)", "rgb(255 220 214 / 8%)", "hsl(330deg 40% 60%)"] {
            assert!(is_color(ok), "{ok}");
        }
        for bad in ["red;}body{display:none", "url(https://x.y/a.png)", "#ggg", "rgb()", "rgba(1,2,3", "var(--acc)", "expression(alert(1))", "#fff;"] {
            assert!(!is_color(bad), "{bad}");
        }
        assert!(is_image(DOT));
        assert!(!is_image("https://example.com/cat.png"));
        assert!(!is_image("data:text/html;base64,PHNjcmlwdD4="));
        assert!(!is_image("data:image/png;base64,abc\"onerror=alert(1)"));
    }

    #[test]
    fn drawings_that_could_run_code_are_refused() {
        assert_eq!(clean_frame(DOT).as_deref(), Some(DOT));
        // plain-text SVG is kept as base64 like every other picture
        let plain = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg'><circle r='4'/></svg>";
        assert!(clean_frame(plain).is_some_and(|f| f.starts_with("data:image/svg+xml;base64,")));
        let encoded = "data:image/svg+xml,%3Csvg%20xmlns%3D%27http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%27%2F%3E";
        assert!(clean_frame(encoded).is_some());
        for bad in [
            "data:image/svg+xml;utf8,<svg onload='alert(1)'/>",
            "data:image/svg+xml,<svg><script>alert(1)</script></svg>",
            "data:image/svg+xml,%3Csvg%20onload%3Dalert(1)%3E",
            "data:image/svg+xml;utf8,<svg><a href='javascript:x'/></svg>",
            "data:image/svg+xml;utf8,<svg><image href='https://tracker.example/p.png'/></svg>",
        ] {
            assert!(clean_frame(bad).is_none(), "{bad}");
        }
        let b64 = |s: &str| crate::icons::data_url_as("image/svg+xml", s.as_bytes());
        assert!(clean_frame(&b64("<svg onload=alert(1)/>")).is_none());
        // a "PNG" that is not one
        assert!(clean_frame("data:image/png;base64,PHN2ZyBvbmxvYWQ9YWxlcnQoMSk+").is_none());
        assert!(clean_frame("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==").is_some());
    }

    /// Pictures as the pet's studio makes them (src/pet/made.ts): put together, doing a trick, and drawn by hand.
    #[test]
    fn a_pet_from_the_studio_is_kept() {
        let made: Vec<String> = serde_json::from_str(include_str!("testdata-pet.json")).unwrap();
        for (i, f) in made.iter().enumerate() {
            assert!(clean_frame(f).is_some(), "picture {i}");
        }
    }

    #[test]
    fn cleans_imports_lists_and_removes_packs() {
        let d = std::env::temp_dir().join(format!("foolmoon-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        *DIR.guard() = Some(d.join("kept"));

        let raw = serde_json::json!({
            "moonpack": 1, "name": "  Pembe   Kadife ", "extra": true,
            "theme": { "base": "weird", "colors": { "acc": "#d98aa6", "t": "red;}*{x:y", "font": "#fff" }, "look": { "notch": "glass", "opacity": 3.0, "width": 9000, "material": "paper", "paper": "#f1e2df", "notchColor": "red;}" } },
            "pet": { "name": "Mochi", "faces": "up", "moods": {
                "idle": { "frames": [DOT, "https://x.y/z.png"], "fps": 99 },
                "dance": { "frames": [DOT] },
                "walk": { "frames": ["nope"] }
            } }
        });
        let file = d.join("in.moonpack");
        std::fs::write(&file, raw.to_string()).unwrap();
        let i = import(&file).unwrap();
        assert_eq!(i.id, "pembe-kadife");
        assert_eq!(i.name, "Pembe Kadife");
        assert!(i.theme);
        assert_eq!(i.swatch, vec!["#d98aa6"]);
        assert_eq!((i.pet.as_str(), i.preview.as_str()), ("Mochi", DOT));

        let p = get("pembe-kadife").unwrap();
        let t = p.theme.unwrap();
        assert_eq!(t.base, "blood");
        assert_eq!(t.colors.len(), 1);
        assert_eq!((t.look.notch.as_deref(), t.look.opacity), (Some("glass"), Some(1.0)));
        assert_eq!((t.look.material.as_deref(), t.look.paper.as_deref(), t.look.notch_color.as_deref()), (Some("paper"), Some("#f1e2df"), None));
        let pet = p.pet.unwrap();
        assert_eq!(pet.faces, "right");
        assert_eq!(pet.moods.keys().collect::<Vec<_>>(), vec!["idle"]);
        assert_eq!((pet.moods["idle"].frames.len(), pet.moods["idle"].fps), (1, 30.0));
        assert_eq!(list().len(), 1);

        // exporting writes a pack that imports again as the same thing
        let out = d.join("out.moonpack");
        export(&out, get("pembe-kadife").unwrap()).unwrap();
        assert_eq!(import(&out).unwrap(), i);
        assert_eq!(list().len(), 1);

        // a pet without an idle drawing, an empty pack and a stranger's JSON are refused
        let bad = |v: serde_json::Value| {
            std::fs::write(&file, v.to_string()).unwrap();
            import(&file).is_err()
        };
        assert!(bad(serde_json::json!({ "moonpack": 1, "name": "x", "pet": { "moods": { "walk": { "frames": [DOT] } } } })));
        assert!(bad(serde_json::json!({ "moonpack": 1, "name": "x" })));
        assert!(bad(serde_json::json!({ "name": "x", "theme": {} })));
        assert!(bad(serde_json::json!({ "moonpack": 1, "name": " ", "theme": {} })));
        assert!(get("../in").is_none());

        remove("pembe-kadife");
        assert!(list().is_empty());
        assert_eq!(id_of("Çılgın Gece Şöleni!"), "cilgin-gece-soleni");
        assert_eq!(id_of("???"), "pack");
        assert_eq!(id_of("İzmir Gecesi"), "izmir-gecesi");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn share_code_roundtrips_and_sanitizes() {
        let mut colors = BTreeMap::new();
        colors.insert("acc".into(), "#d98aa6".into());
        colors.insert("bad_inject".into(), "url(https://evil.test)".into());
        let p = Pack {
            moonpack: 2,
            name: "Nebula Glass".into(),
            author: "zaorenn".into(),
            theme: Some(Theme {
                base: "new".into(),
                colors,
                look: Look {
                    notch: Some("glass".into()),
                    place: Some("island".into()),
                    idle_show: Some("clock".into()),
                    notch_radius: Some(26.0),
                    notch_pattern: Some("aurora".into()),
                    notch_edge: Some("url(x)".into()),
                    notch_glow: Some(9.0),
                    material: Some("frost".into()),
                    opacity: Some(0.82),
                    music: Some(true),
                    sys: Some(true),
                    ..Default::default()
                },
            }),
            pet: None,
            dock: None,
        };
        let code = encode_share(p).unwrap();
        assert!(code.starts_with("foolmoon://pack/"));
        let decoded = decode_share(&code).unwrap();
        assert_eq!(decoded.name, "Nebula Glass");
        let t = decoded.theme.unwrap();
        assert_eq!(t.base, "new");
        assert_eq!(t.colors.len(), 1);
        assert_eq!(t.look.notch_radius, Some(26.0));
        assert_eq!((t.look.notch_pattern.as_deref(), t.look.notch_edge.as_deref(), t.look.notch_glow), (Some("aurora"), None, Some(1.0)));
        assert_eq!(t.look.place.as_deref(), Some("island"));
        assert!(decode_share("foolmoon://pack/not-valid-json").is_err());
    }
}
