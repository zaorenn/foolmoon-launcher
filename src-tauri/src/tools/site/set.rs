//! What the user sets by hand on the page itself, one part at a time: the size of its words, its corners, where it stands, how its
//! buttons lie and how much room it has. Kept as names and numbers, never as CSS that came from outside.

use serde_json::Value;
use std::collections::BTreeMap;

/// part -> what -> how much.
pub(super) type Sets = BTreeMap<String, BTreeMap<String, String>>;

/// The numbers there are, the least and the most of each; sizes and room are in percent, corners in px.
const NUMBERS: &[(&str, i64, i64)] = &[("head", 50, 180), ("text", 70, 180), ("round", 0, 60), ("space", 20, 250)];
const WORDS: &[(&str, &[&str])] = &[("align", &["left", "center", "right"]), ("go", &["left", "center", "right"]), ("stack", &["row", "column"]), ("pic", &["none"])];

/// Takes over what `a` names; an empty value, or `reset`, gives it back to the design.
pub(super) fn put(sets: &mut Sets, a: &Value) -> Result<(), String> {
    let part = a["part"].as_str().unwrap_or("");
    if part.is_empty() || part.len() > 120 || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("part".into());
    }
    let mut here = if a["reset"] == true { BTreeMap::new() } else { sets.get(part).cloned().unwrap_or_default() };
    for (k, v) in a.as_object().into_iter().flatten().filter(|x| !matches!(x.0.as_str(), "part" | "reset")) {
        if v.is_null() {
            here.remove(k);
            continue;
        }
        let v = if let Some((_, lo, hi)) = NUMBERS.iter().find(|n| n.0 == k) {
            v.as_i64().ok_or_else(|| k.clone())?.clamp(*lo, *hi).to_string()
        } else {
            WORDS.iter().find(|w| w.0 == k).and_then(|w| w.1.iter().find(|x| v == **x)).ok_or_else(|| k.clone())?.to_string()
        };
        here.insert(k.clone(), v);
    }
    if here.is_empty() { sets.remove(part) } else { sets.insert(part.to_string(), here) };
    Ok(())
}

/// The rules these stand for. A site.json somebody wrote is no way in: what is not in the lists above is left out.
pub(super) fn css(sets: &Sets, own: bool) -> String {
    let mut out = String::new();
    for (part, all) in sets {
        if !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let p = match part.as_str() { "top" | "bar" | "foot" => format!(".{part}"), id if id.starts_with(|c: char| c.is_ascii_digit()) => format!("[data-part=\"{id}\"]"), id => format!("#{id}") };
        let n = |k: &str| all.get(k).and_then(|v| v.parse::<i64>().ok()).and_then(|v| NUMBERS.iter().find(|x| x.0 == k).map(|x| v.clamp(x.1, x.2)));
        let w = |k: &str| all.get(k).and_then(|v| WORDS.iter().find(|x| x.0 == k)?.1.iter().find(|x| *x == v)).copied();
        if w("pic").is_some() {
            out.push_str(&if part == "top" { ".top .art{display:none}\n.top{display:block;min-height:0}\n.top .in{margin-top:0;padding-block:clamp(40px,9vh,120px)}\n.top h1{margin-top:0;background:none}\n".to_string() } else { format!("{p}{{display:none}}\n") });
        }
        if let Some(v) = n("head") {
            out.push_str(&format!("body {p} :is(h1,h2,.name){{zoom:{}}}\n", v as f64 / 100.));
        }
        if let Some(v) = n("text") {
            out.push_str(&format!("body {p} :is(.lead,.say,.items,blockquote,.ways,nav,header>p,.go){{zoom:{}}}\n", v as f64 / 100.));
        }
        if let Some(v) = n("round") {
            if own { out.push_str(&format!("body {p}{{--r:{v}px}}\n")) }
            out.push_str(&format!("body {p} :is(.btn,figure img{}){{border-radius:{v}px}}\n", if own { "" } else { ",.art" }));
        }
        if let Some(v) = n("space") {
            // (percent of the design's own is not to be had in CSS: of what most of them have)
            let inside = if part == "top" { " .in" } else { "" };
            out.push_str(&format!("body {p}{inside}{{padding-block:calc(clamp(40px,8vh,110px)*{})}}\n", v as f64 / 100.));
        }
        if let Some(v) = w("align") {
            let (l, r, j) = match v { "center" => ("auto", "auto", "center"), "right" => ("auto", "0", "end"), _ => ("0", "auto", "start") };
            out.push_str(&format!("body {p}{{text-align:{v}}}\nbody {p} header{{justify-items:{j}}}\nbody {p} :is(.lead,.say,blockquote,h1,.items p){{text-align:{v};margin-left:{l};margin-right:{r}}}\n"));
        }
        let column = w("stack") == Some("column");
        if column {
            out.push_str(&format!("body {p} .go{{flex-direction:column;align-items:start}}\n"));
        }
        if let Some(v) = w("go") {
            let j = match v { "center" => "center", "right" => "flex-end", _ => "flex-start" };
            out.push_str(&format!("body {p} .go{{justify-self:stretch;{}:{j}}}\n", if column { "align-items" } else { "justify-content" }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_is_known_is_set() {
        let mut s = Sets::new();
        put(&mut s, &json!({"part": "top", "head": 900, "round": 12, "go": "center", "stack": "column"})).unwrap();
        let c = css(&s, true);
        assert!(c.contains(".top :is(h1,h2,.name){zoom:1.8}") && c.contains("--r:12px") && c.contains("align-items:center"), "{c}");
        for bad in [json!({"part": "a}b", "head": 90}), json!({"part": "top", "head": "90"}), json!({"part": "top", "go": "x;y"}), json!({"part": "top", "url": "x"}), json!({})] {
            assert!(put(&mut s, &bad).is_err(), "{bad}");
        }
        put(&mut s, &json!({"part": "top", "head": null, "round": null})).unwrap();
        assert!(!css(&s, true).contains("zoom") && !css(&s, true).contains("--r"));
        put(&mut s, &json!({"part": "top", "reset": true})).unwrap();
        assert!(s.is_empty());
        s.insert("x{}".into(), BTreeMap::from([("head".into(), "90".into())]));
        s.insert("menu".into(), BTreeMap::from([("head".into(), "1}*{".into()), ("align".into(), "x".into())]));
        assert_eq!(css(&s, true), "");
    }
}
