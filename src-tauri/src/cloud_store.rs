//! The store: looks and widgets people made, and telling us of what does not belong there (or of somebody in MoonCall).
//! Everybody can look, signed in or not. What comes is only a code of colours, numbers and choices, checked here once more.

use super::*;
use crate::market;

/// The items of a page, with a look's code already unpacked. One that is spoilt is left out.
fn shelf(v: &Value) -> Vec<Value> {
    v.as_array().into_iter().flatten().filter_map(|g| {
        let s = |k: &str, n: usize| market::line(g[k].as_str().unwrap_or_default(), n);
        let code = g["code"].as_str()?;
        let look = g["kind"] == "look";
        let mut out = json!({"id": g["id"].as_str().filter(|i| i.len() == 36)?, "kind": if look { "look" } else { "widget" }, "name": s("name", 48), "about": s("about", 140), "by": s("by", 20), "code": code,
            "tags": g["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).take(4).map(|t| market::line(t, 20).to_lowercase()).collect::<Vec<_>>(),
            "likes": g["likes"].as_u64().unwrap_or(0), "uses": g["uses"].as_u64().unwrap_or(0), "liked": g["liked"] == true, "mine": g["mine"] == true, "hidden": g["hidden"] == true, "waits": g["appeal"] == "wait", "asked": g["appeal"] == "again"});
        if look {
            out["pack"] = json!(crate::packs::decode_share(code).ok()?);
        } else if !market::widget_code(code) {
            return None;
        }
        Some(out)
    })
    .collect()
}

/// `order`: liked, used, new, mine.
#[tauri::command]
pub async fn store_list(kind: String, order: String, words: String, skip: u32) -> Result<Vec<Value>, String> {
    work(move || {
        let mut st = load();
        let tok = if st.user_id.is_empty() || st.again { String::new() } else { token(&mut st).unwrap_or_default() };
        let body = json!({"kind_": kind, "order_": order, "words_": words, "skip_": skip});
        Ok(shelf(&ask("POST", "/rest/v1/rpc/goods_list", &tok, &body)?))
    })
    .await
}
/// "ok", or why not: "account", "profile", "often", "there" (somebody has put the same one in), "barred" (it was taken out after reports), "form".
#[tauri::command]
pub async fn store_put(kind: String, name: String, about: String, tags: Vec<String>, code: String) -> Result<Value, String> {
    if people::quiet() {
        return Ok(json!("quiet"));
    }
    work(move || {
        let mut st = load();
        if st.user_id.is_empty() || st.again {
            return Ok(json!("account"));
        }
        let fine = if kind == "look" { crate::packs::decode_share(&code).is_ok() } else { market::widget_code(&code) };
        if !fine {
            return Ok(json!("form"));
        }
        people::rpc(&mut st, "goods_put", json!({"kind_": kind, "name_": market::line(&name, 48), "about_": market::line(&about, 140), "tags_": tags, "code_": code}))
    })
    .await
}
#[tauri::command]
pub async fn store_drop(id: String) -> Result<(), String> {
    work(move || people::rpc(&mut load(), "goods_drop", json!({"id_": id})).map(drop)).await
}
/// Its maker asks to look again at what was hidden after reports: "ok" (it is shown again), "wait" (somebody looks at it first), "often".
#[tauri::command]
pub async fn store_again(id: String) -> Result<Value, String> {
    work(move || people::rpc(&mut load(), "goods_again", json!({"id_": id}))).await
}
/// `what`: like, use.
#[tauri::command]
pub async fn store_mark(id: String, what: String, on: bool) -> Result<bool, String> {
    work(move || {
        let mut st = load();
        if st.user_id.is_empty() || st.again {
            return Ok(false);
        }
        people::rpc(&mut st, "goods_mark", json!({"id_": id, "what_": what, "on_": on})).map(|_| true)
    })
    .await
}
/// Tells us of somebody or of something in the store. "ok", or why not. `proof`: the messages one chose to send along.
#[tauri::command]
pub async fn store_report(kind: String, about: String, why: String, words: String, proof: Value) -> Result<Value, String> {
    work(move || {
        let mut st = load();
        if st.user_id.is_empty() || st.again {
            return Ok(json!("account"));
        }
        people::rpc(&mut st, "report", json!({"kind_": kind, "about_": about, "why_": why, "words_": words.chars().take(1000).collect::<String>(), "proof_": proof}))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_things_are_on_the_shelf() {
        let id = "0".repeat(36);
        let w = "foolmoon://widget/abc_-9";
        let v = json!([
            {"id": id, "kind": "widget", "name": " My\n clock ", "code": w, "by": "ay", "likes": 3, "tags": ["Dark", 4]},
            {"id": id, "kind": "widget", "name": "x", "code": "https://x"},
            {"id": id, "kind": "look", "name": "x", "code": "foolmoon://pack/!!"},
            {"id": "1", "kind": "widget", "name": "x", "code": w},
        ]);
        let s = shelf(&v);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0]["name"].as_str(), s[0]["likes"].as_u64(), &s[0]["tags"], &s[0]["liked"]), (Some("My clock"), Some(3), &json!(["dark"]), &json!(false)));
    }
}
