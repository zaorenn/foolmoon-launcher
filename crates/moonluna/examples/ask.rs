//! Tries a pack: cargo run --release --example ask -- <pack> <questions.jsonl> [answers.jsonl]
//! Each question {id, say, before}; each answer as model/answer.py writes it, so the same marks can be worked out of both.
//! Without a file of questions it answers what is typed.
use moonluna::{Job, Model, Part};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::time::Instant;

fn job(v: &Value) -> Job {
    let parts = v["parts"].as_object().into_iter().flatten().filter_map(|(n, p)| Some((n.clone(), Part::Said(p.as_str()?.to_string())))).collect();
    Job { id: v["job"].as_str().unwrap_or_default().into(), parts }
}
fn tell(j: &Job) -> Value {
    let parts: serde_json::Map<_, _> = j.parts.iter().map(|(n, p)| (n.clone(), match p { Part::Said(s) => json!(s), Part::Ref(s) => json!({ "ref": s }) })).collect();
    json!({ "job": j.id, "parts": parts })
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let m = Model::open(a.first().expect("which pack?").as_ref()).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("opened in {} ms, knows {} jobs", t.elapsed().as_millis(), m.knows().len());
    let Some(file) = a.get(1) else {
        let mut before: Vec<Job> = Vec::new();
        for say in std::io::stdin().lock().lines().map_while(Result::ok) {
            let t = Instant::now();
            let r = m.ask(&say, &before);
            println!("{:.2} {} ({} ms)", r.sure, Value::Array(r.jobs.iter().map(tell).collect()), t.elapsed().as_millis());
            if r.sure >= moonluna::SURE && !r.jobs.is_empty() {
                before = r.jobs;
            }
        }
        return;
    };
    assert!(!file.contains("closed") || std::env::var("LAST_DAY").as_deref() == Ok("yes"), "the closed half is for the last day");
    let mut out = a.get(2).map(|f| std::fs::File::create(f).expect("cannot write"));
    let mut took = Vec::new();
    for l in std::fs::read_to_string(file).expect("no questions").lines().filter(|l| !l.is_empty()) {
        let q: Value = serde_json::from_str(l).expect("no question");
        let before: Vec<Job> = q["before"].as_array().into_iter().flatten().map(job).collect();
        let t = Instant::now();
        let r = m.ask(q["say"].as_str().unwrap_or_default(), &before);
        took.push(t.elapsed().as_secs_f64() * 1000.0);
        if let Some(o) = &mut out {
            writeln!(o, "{}", json!({ "id": q["id"], "jobs": r.jobs.iter().map(tell).collect::<Vec<_>>(), "sure": r.sure })).expect("cannot write");
        }
    }
    took.sort_by(f64::total_cmp);
    let at = |p: f64| took[((took.len() - 1) as f64 * p) as usize];
    eprintln!("{} answered; half in {:.0} ms, 95 of 100 in {:.0} ms, the slowest in {:.0} ms", took.len(), at(0.5), at(0.95), at(1.0));
}
