//! Where the time goes: cargo run --release --example time -- <pack> [helpers…]
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut m = moonluna::Model::open(a[0].as_ref()).expect("no pack");
    for say in ["sesi kıs", "spotify'ı aç ve sesi biraz kısar mısın", "Hey, could you move yesterday's pdf into the school folder and then tell Ece that I will be late for dinner tonight?"] {
        for h in [1, 2, 4, 8] {
            m.hands = h;
            let mut t: Vec<f64> = (0..12).map(|_| { let t = Instant::now(); std::hint::black_box(m.ask(say, &[])); t.elapsed().as_secs_f64() * 1000.0 }).collect();
            t.sort_by(f64::total_cmp);
            print!("{h}: {:.0} ms (best {:.0})  ", t[6], t[0]);
        }
        println!("| {say}");
    }
}
