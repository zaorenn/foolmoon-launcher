//! What the calculator makes of sentences, one on each line: … | cargo run --release --example sums
use std::io::BufRead;
fn main() {
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let c: Vec<char> = l.chars().collect();
        match moonluna::sum::find(&c) {
            Some(s) => println!("{} = {} | {l}", c[s.from..s.to].iter().collect::<String>(), s.value),
            None => println!("- | {l}"),
        }
    }
}
