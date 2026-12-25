//! A friend to try MoonCall with: an engine of its own that takes a line of JSON for everything it
//! should do and writes a line for everything it hears. `cargo run --example friend -- <folder> <name>`,
//! then for example `{"do":"join","code":"MOON-…"}`. What it keeps is plain, in that folder.

use mooncall::store::Disk;
use mooncall::{Config, Engine};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};

async fn does(e: &Arc<Engine>, v: &Value) -> Result<Value, String> {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    Ok(match v["do"].as_str().unwrap_or_default() {
        "state" => e.snapshot(),
        "invite" => json!(e.invite()?),
        "join" => json!(e.join(&s("code"))?),
        "check" => json!(e.check_words(&s("id"))),
        "say" => json!(e.say(&s("conv"), &s("text"), None)?),
        "offer" => json!(e.offer(&s("conv"), &s("path"))?),
        "take" => json!(e.take(&s("conv"), &s("id"))?),
        "page" => json!(e.page(&s("conv"), None)),
        "read" => json!(e.read(&s("conv"))),
        "room-new" => json!(e.room_new(&s("name"), &v["with"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(Into::into)).collect::<Vec<String>>())?),
        "room-answer" => json!(e.room_answer(&s("id"), v["yes"].as_bool().unwrap_or(false))),
        "start" => json!(e.call_start(&s("conv"))?),
        "answer" => json!(e.call_answer(v["yes"].as_bool().unwrap_or(false))?),
        "leave" => json!(e.call_leave()),
        "rtc" => json!(e.rtc(&s("peer"), v["data"].clone())?),
        "media" => json!(e.media(&s("peer")).await?),
        _ => return Err("unknown".into()),
    })
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("a folder to keep things in"));
    let name = args.next().unwrap_or_else(|| "Friend".into());
    std::fs::create_dir_all(&dir).expect("the folder can be made");
    let disk = Disk { dir: dir.clone(), read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) };
    let e = Engine::start(Config { hide: false, disk, downloads: dir.join("down"), name, sink: Box::new(|v| println!("{v}")) }).await.expect("the engine starts");
    println!("{}", json!({"t": "ready", "id": e.id()}));
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(l)) = lines.next_line().await {
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        let r = does(&e, &v).await;
        println!("{}", json!({"t": "answer", "n": v["n"], "ok": r.as_ref().ok(), "err": r.err()}));
    }
    e.stop().await;
}
