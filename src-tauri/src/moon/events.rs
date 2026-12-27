//! What the notch is told while MoonAgent works: its steps, its words as they come, tool calls, and
//! asking the user before a step that needs it.

use super::*;

pub(super) fn emit_update(update: Value) {
    emit("acp-update", json!({"agent": ID, "update": update}));
}

pub(super) fn status(state: &str, detail: &str) {
    emit("acp-status", json!({"agent": ID, "state": state, "detail": detail}));
}

pub(super) fn say_chunk(t: &str) {
    emit_update(json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":t}}));
}

pub(super) fn think_chunk(t: &str) {
    emit_update(json!({"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":t}}));
}

pub(crate) fn tool_start(id: &str, title: &str, kind: &str, input: &Value) {
    order::acted();
    crate::logs::write("agent", &format!("{id} [{kind}] {title}"));
    emit_update(json!({"sessionUpdate":"tool_call","toolCallId":id,"title":title,"kind":kind,"status":"in_progress","rawInput":input}));
}

pub(crate) fn tool_progress(id: &str, text: &str) {
    emit_update(json!({"sessionUpdate":"tool_call_update","toolCallId":id,"status":"in_progress","content":[{"type":"content","content":{"type":"text","text":text}}]}));
}

pub(super) fn tool_done(id: &str, ok: bool, text: &str) {
    crate::logs::write("agent", &format!("{id} {}", if ok { "done" } else { "failed" }));
    emit_update(json!({"sessionUpdate":"tool_call_update","toolCallId":id,"status": if ok {"completed"} else {"failed"},"content":[{"type":"content","content":{"type":"text","text":text}}]}));
}

/// Asks the user in the notch and waits for the answer (two minutes, then it counts as "no").
/// The whole of what a permission card asks about, for its "details" drawer: every line of a
/// script, the full address, what a file will hold, the text that will be sent or remembered.
/// The card's title is one short line, and a harmful second line must not hide behind it.
pub(crate) fn permission_detail(input: &Value) -> Option<String> {
    let s = |k: &str| input.get(k).and_then(|v| v.as_str()).filter(|v| !v.trim().is_empty());
    let cut = |t: &str, n: usize| if t.chars().count() > n { t.chars().take(n).collect::<String>() + "…" } else { t.to_string() };
    if let Some(x) = s("script") {
        return Some(cut(x, 200_000));
    }
    if let (Some(p), Some(c)) = (s("path"), s("content")) {
        return Some(format!("{p}\n\n{}", cut(c, 200_000)));
    }
    // a patch: what goes out and what comes in
    if let (Some(p), Some(old)) = (s("path"), s("old")) {
        let minus: String = cut(old, 200_000).lines().map(|l| format!("- {l}\n")).collect();
        let plus: String = cut(s("new").unwrap_or(""), 200_000).lines().map(|l| format!("+ {l}\n")).collect();
        return Some(format!("{p}\n\n{minus}{plus}"));
    }
    if let Some(m) = s("message") {
        return Some(cut(m, 200_000));
    }
    for k in ["url", "text", "agent_notes", "notes", "fact", "lesson", "task", "query"] {
        if let Some(x) = s(k) {
            return Some(cut(x, 200_000));
        }
    }
    None
}

pub(crate) fn ask_permission(call_id: &str, title: &str, kind: &str, input: &Value) -> bool {
    ask_for("", call_id, title, kind, input)
}

/// The same for a tool by its name: a dangerous one wants its own sentence in place of a yes (see phrase.rs).
pub(crate) fn ask_for(tool: &str, call_id: &str, title: &str, kind: &str, input: &Value) -> bool {
    let key = format!("moon-{}", SEQ.fetch_add(1, Ordering::Relaxed));
    let (tx, rx) = channel();
    PERMS.guard().get_or_insert_with(HashMap::new).insert(key.clone(), tx);
    let tr = crate::tools::tr();
    #[cfg(test)]
    if APP.get().is_none() {
        let next = ANSWERS.guard().pop_front();
        return next.unwrap_or_else(|| AUTO_ALLOW.load(Ordering::Relaxed));
    }
    let phrase = crate::phrase::of(tool, input);
    if let Some(p) = &phrase {
        crate::phrase::put(&key, p.clone());
    }
    emit(
        "acp-permission",
        json!({"agent": ID, "id": key, "phrase": phrase.as_ref().map(|p| &p.say), "hold": phrase.as_ref().is_some_and(|p| p.hold), "toolCall": {"toolCallId": call_id, "title": title, "kind": kind, "rawInput": input, "detail": permission_detail(input)},
               "options": [{"optionId":"allow","name": if tr {"İzin ver"} else {"Allow"},"kind":"allow_once"},{"optionId":"reject","name": if tr {"Reddet"} else {"Deny"},"kind":"reject_once"}]}),
    );
    let ok = rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false);
    crate::phrase::over(&key);
    PERMS.guard().as_mut().map(|m| m.remove(&key));
    // unanswered or called off, the card goes: a late "yes" would do nothing
    emit("acp-permission-done", json!({"agent": ID, "id": key}));
    ok
}

/// Pauses the task until the user has done something only they can do: signing in, a code sent
/// to their phone, a captcha. A card in the notch says what to do; the task goes on when they
/// press Continue, or by itself once `done_when` shows up in the window title or on screen.
/// Ten minutes at most.
pub(crate) fn wait_for(call_id: &str, what: &str, done_when: &str) -> Result<String, String> {
    let tr = crate::tools::tr();
    #[cfg(test)]
    if APP.get().is_none() {
        return Ok("The user says it is done.".into());
    }
    let key = format!("moon-{}", SEQ.fetch_add(1, Ordering::Relaxed));
    let (tx, rx) = channel();
    PERMS.guard().get_or_insert_with(HashMap::new).insert(key.clone(), tx);
    emit(
        "acp-permission",
        json!({"agent": ID, "id": key, "wait": true, "toolCall": {"toolCallId": call_id, "title": what, "kind": "other", "rawInput": {}},
               "options": [{"optionId":"allow","name": if tr {"Devam et"} else {"Continue"},"kind":"allow_once"},{"optionId":"reject","name": if tr {"Vazgeç"} else {"Cancel"},"kind":"reject_once"}]}),
    );
    let want = done_when.trim().fold();
    let start = std::time::Instant::now();
    let mut looked = std::time::Instant::now();
    let seen = |want: &str| -> bool {
        if crate::procs::active_text().unwrap_or_default().fold().contains(want) {
            return true;
        }
        crate::computer::capture_task().and_then(|s| crate::computer::ocr(&s)).map(|l| crate::computer::ocr_text(&l, 400).fold().contains(want)).unwrap_or(false)
    };
    // Some(true): the user pressed Continue; Some(false): it showed up on screen
    let outcome = loop {
        match rx.recv_timeout(Duration::from_millis(1500)) {
            Ok(ok) => break ok.then_some(true),
            Err(RecvTimeoutError::Disconnected) => break None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if cancelled() || start.elapsed() > Duration::from_secs(600) {
            break None;
        }
        if !want.is_empty() && looked.elapsed() > Duration::from_secs(3) {
            looked = std::time::Instant::now();
            if seen(&want) {
                break Some(false);
            }
        }
    };
    PERMS.guard().as_mut().map(|m| m.remove(&key));
    emit("acp-permission-done", json!({"agent": ID, "id": key}));
    match outcome {
        Some(true) => Ok(if tr { "Kullanıcı bitti diyor; ekrana bakıp devam et.".into() } else { "The user says it is done; check the screen and carry on.".into() }),
        Some(false) => Ok(if tr { format!("Tamamlandı (“{done_when}” göründü); devam et.") } else { format!("Done (“{done_when}” appeared); carry on.") }),
        None => Err(if tr { "Kullanıcı bunu tamamlamadı (vazgeçti ya da 10 dakika geçti).".into() } else { "The user did not finish it (cancelled, or ten minutes passed).".into() }),
    }
}

pub fn permission(id: &Value, option: Option<String>) {
    let key = id.as_str().unwrap_or_default().to_string();
    if let Some(tx) = PERMS.guard().as_mut().and_then(|m| m.remove(&key)) {
        let _ = tx.send(option.as_deref() == Some("allow"));
    }
}
