//! Who MoonAgent asks, in the user's order (Settings ▸ MoonAgent): the models on this PC, a service
//! added by address, or another agent. The next one is asked when the one before does not answer,
//! as long as nothing was done yet: a job half done is never begun again by somebody else.

use super::*;

/// The models on this PC (FoolMoon's engine, LM Studio, Ollama) in the order.
pub const PC: &str = "pc";

/// Something was done in this turn, by a tool or by the agent asked.
static ACTED: AtomicBool = AtomicBool::new(false);
/// The agent being asked for MoonAgent now: what it says and does is shown as MoonAgent's.
static FOR_MOON: Mutex<String> = Mutex::new(String::new());

pub(crate) fn acted() {
    ACTED.store(true, Ordering::SeqCst);
}

/// Whose words these are for the notch and the chat.
pub(crate) fn shown_as(agent: &str) -> String {
    if FOR_MOON.guard().as_str() == agent { ID.to_string() } else { agent.to_string() }
}

/// Whether `agent` is asked for MoonAgent now: when it ends early, that is not the end of the turn.
pub(crate) fn stands_in(agent: &str) -> bool {
    !agent.is_empty() && FOR_MOON.guard().as_str() == agent
}

struct Standing;

impl Standing {
    fn begin(agent: &str) -> Self {
        *FOR_MOON.guard() = agent.to_string();
        Standing
    }
}

impl Drop for Standing {
    fn drop(&mut self) {
        FOR_MOON.guard().clear();
    }
}

/// The model of one entry: a service's own, or the one that suits this PC. None for an agent, and
/// for a server that is not there.
pub(super) fn model_of(who: &str, s: &crate::settings::Settings, providers: &[Provider]) -> Option<(String, String)> {
    if who == PC {
        let mine: Vec<Provider> = providers.iter().filter(|p| !crate::servers::is_custom(&p.kind)).cloned().collect();
        let own = !crate::servers::is_custom(&s.moon_provider);
        return pick_from(&mine, if own { &s.moon_provider } else { "" }, if own { &s.moon_model } else { "" });
    }
    let p = providers.iter().find(|p| p.kind == who && crate::servers::is_custom(who) && p.running && !p.models.is_empty())?;
    let m = if s.moon_provider == who && p.models.contains(&s.moon_model) { &s.moon_model } else { &p.models[0] };
    Some((p.base.clone(), m.clone()))
}

/// What an entry is called.
fn name_of(who: &str, providers: &[Provider]) -> String {
    if who == PC {
        return crate::tools::t("Bu bilgisayardaki model", "The model on this PC");
    }
    providers.iter().find(|p| p.kind == who).map(|p| p.name.clone()).unwrap_or_else(|| crate::tools::agent_name(who))
}

/// Asks one after the other until one answers. `ask` does the asking of an entry; it is given
/// its name for what is shown.
pub(super) fn in_turn(order: &[String], name: impl Fn(&str) -> String, ask: impl Fn(&str) -> Result<String, String>) -> Result<String, String> {
    let mut why: Vec<String> = Vec::new();
    for (i, who) in order.iter().enumerate() {
        if cancelled() {
            return Ok("cancelled".into());
        }
        ACTED.store(false, Ordering::SeqCst);
        let e = match ask(who) {
            Ok(end) => return Ok(end),
            Err(e) => e,
        };
        if cancelled() {
            return Ok("cancelled".into());
        }
        if ACTED.load(Ordering::SeqCst) {
            return Err(e);
        }
        crate::logs::write("agent", &format!("{who} did not answer: {e}"));
        why.push(format!("{}: {e}", name(who)));
        // what it began to say is taken back
        emit_update(json!({"sessionUpdate":"agent_message_reset"}));
        if let Some(next) = order.get(i + 1) {
            let (a, b) = (name(who), name(next));
            status("starting", &crate::tools::t(&format!("{a} yanıt vermedi, {b} soruluyor"), &format!("{a} did not answer, asking {b}")));
        }
    }
    Err(if why.len() == 1 { why.remove(0) } else { format!("{}\n{}", crate::tools::t("Hiçbiri yanıt vermedi:", "None of them answered:"), why.join("\n")) })
}

/// One message, asked in the user's order.
pub(super) fn run(order: &[String], text: &str) -> Result<String, String> {
    status("starting", "");
    let providers = detect();
    // a picture given with the message goes to whoever answers it
    let picture = take_attached();
    in_turn(order, |w| name_of(w, &providers), |who| {
        if let Some((url, read)) = &picture {
            attach(url.clone(), read.clone());
        }
        let r = if who == PC || crate::servers::is_custom(who) { ask_model(who, text) } else { ask_agent(who, text) };
        let _ = take_attached();
        r
    })
}

fn ask_model(who: &str, text: &str) -> Result<String, String> {
    let mut providers = detect();
    let s = crate::settings::stored();
    if who == PC {
        let kind = if crate::servers::is_custom(&s.moon_provider) { "" } else { s.moon_provider.as_str() };
        if start_these(kind, &providers, model_of(PC, &s, &providers).is_some()) {
            providers = detect();
        }
    }
    if who == PC {
        providers = whole_list(providers);
    }
    let Some((base, model)) = model_of(who, &s, &providers) else {
        return Err(if who == PC {
            crate::tools::t("çalışan bir model yok.", "no model runs.")
        } else {
            let why = crate::servers::problem(who.trim_start_matches("custom:"));
            if why.is_empty() { crate::tools::t("ulaşılamadı.", "could not be reached.") } else { why }
        });
    };
    answer_with(&base, &model, text)
}

fn ask_agent(who: &str, text: &str) -> Result<String, String> {
    if !crate::acp::installed().iter().any(|a| a.id == who) {
        return Err(crate::tools::t("bu bilgisayarda kurulu değil.", "is not installed on this PC."));
    }
    let app = APP.get().ok_or("no app")?;
    let acp = tauri::Manager::state::<std::sync::Arc<crate::acp::Acp>>(app).inner().clone();
    let _standing = Standing::begin(who);
    outside::think(who, text, |t| tauri::async_runtime::block_on(acp.prompt(who, t)))
}

/// Whether somebody in the order could answer without a model of ours.
pub(super) fn has_agent(order: &[String]) -> bool {
    let there = if order.iter().any(|w| w != PC && !crate::servers::is_custom(w)) { crate::acp::installed() } else { Vec::new() };
    there.iter().any(|a| order.contains(&a.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn p(kind: &str, models: &[&str], running: bool) -> Provider {
        Provider { kind: kind.into(), name: kind.into(), base: format!("http://{kind}/v1"), models: models.iter().map(|m| m.to_string()).collect(), running, installed: true }
    }

    fn order(w: &[&str]) -> Vec<String> {
        w.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn the_next_is_asked_only_when_nothing_was_done() {
        let _l = FAIL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CANCEL.store(false, Ordering::Relaxed);
        let asked = RefCell::new(Vec::new());
        let go = |bad: &'static [&'static str], act: bool| {
            asked.borrow_mut().clear();
            in_turn(&order(&["custom:or", "pc", "hermes"]), |w| w.to_uppercase(), |w| {
                asked.borrow_mut().push(w.to_string());
                if act {
                    acted();
                }
                if bad.contains(&w) { Err(format!("{w} is down")) } else { Ok("end_turn".into()) }
            })
        };
        assert_eq!(go(&[], false), Ok("end_turn".into()));
        assert_eq!(*asked.borrow(), ["custom:or"]);
        assert_eq!(go(&["custom:or", "pc"], false), Ok("end_turn".into()));
        assert_eq!(*asked.borrow(), ["custom:or", "pc", "hermes"]);
        let e = go(&["custom:or", "pc", "hermes"], false).unwrap_err();
        assert!(e.contains("CUSTOM:OR: custom:or is down") && e.contains("HERMES: hermes is down"), "{e}");
        // a tool ran: nobody else begins the job again
        assert_eq!(go(&["custom:or"], true), Err("custom:or is down".into()));
        assert_eq!(*asked.borrow(), ["custom:or"]);
    }

    #[test]
    fn stopping_asks_nobody_else() {
        let _l = FAIL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CANCEL.store(false, Ordering::Relaxed);
        let n = RefCell::new(0);
        let r = in_turn(&order(&["pc", "hermes"]), |w| w.into(), |_| {
            *n.borrow_mut() += 1;
            CANCEL.store(true, Ordering::Relaxed);
            Err("stopped".into())
        });
        CANCEL.store(false, Ordering::Relaxed);
        assert_eq!((r, *n.borrow()), (Ok("cancelled".into()), 1));
    }

    #[test]
    fn each_entry_has_its_own_model() {
        let list = [p("lmstudio", &["qwen3.5-9b", "gemma-3"], true), p("custom:or", &["glm-latest:free", "big"], true), p("custom:off", &["x"], false)];
        let mut s = crate::settings::Settings { moon_provider: "lmstudio".into(), moon_model: "gemma-3".into(), ..Default::default() };
        let m = |w: &str, s: &crate::settings::Settings| model_of(w, s, &list).map(|m| m.1);
        assert_eq!(m("pc", &s).as_deref(), Some("gemma-3"));
        assert_eq!(m("custom:or", &s).as_deref(), Some("glm-latest:free"));
        assert_eq!(m("custom:off", &s), None);
        assert_eq!(m("hermes", &s), None);
        // the service is the chosen one: its chosen model, and the PC's is found by itself
        s.moon_provider = "custom:or".into();
        s.moon_model = "big".into();
        assert_eq!(m("custom:or", &s).as_deref(), Some("big"));
        assert_eq!(m("pc", &s).as_deref(), Some("qwen3.5-9b"));
        // only this PC's models count as this PC's
        assert_eq!(model_of("pc", &s, &list[1..]), None);
    }

    #[test]
    fn an_agent_asked_for_moonagent_is_shown_as_it() {
        assert_eq!(shown_as("opencode"), "opencode");
        {
            let _s = Standing::begin("opencode");
            assert_eq!(shown_as("opencode"), ID);
            assert_eq!(shown_as("hermes"), "hermes");
            assert!(stands_in("opencode") && !stands_in("hermes"));
        }
        assert_eq!(shown_as("opencode"), "opencode");
        assert!(!stands_in(""));
    }
}
