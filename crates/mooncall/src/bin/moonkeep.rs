//! moonkeep: keeps MoonCall backups on a machine of one's own.
//!
//!   moonkeep <folder> [--name NAME] [--room MB] [--port PORT] [--relay URL | --no-relay]

use mooncall::server::{Server, Setup};

const HOW: &str = "moonkeep keeps the sealed backups of MoonCall. It cannot read them.

  moonkeep <folder> [--name NAME] [--room MB] [--port PORT] [--relay URL | --no-relay]

  <folder>     where they are kept. Back this folder up: the server's code is in it too
  --name       what people see when they get their backup from here (default: MoonKeep)
  --room       megabytes for one person (default: 256)
  --port       a fixed UDP port, to open in a firewall (default: any)
  --relay      your own iroh relay instead of the free ones, https://...
  --no-relay   none: only for people who reach this machine directly (same network, VPN, open port)";

fn setup() -> Result<Setup, String> {
    let mut s = Setup { dir: Default::default(), name: "MoonKeep".into(), relay: None, port: 0, room: 256 << 20 };
    let mut a = std::env::args().skip(1);
    while let Some(w) = a.next() {
        let mut next = || a.next().ok_or(format!("{w} needs something after it"));
        match w.as_str() {
            "--name" => s.name = next()?,
            "--room" => s.room = next()?.parse::<u64>().ok().filter(|n| (1..=100_000).contains(n)).ok_or("--room is a number of megabytes")? << 20,
            "--port" => s.port = next()?.parse().map_err(|_| "--port is a number up to 65535")?,
            "--relay" => s.relay = Some(next()?),
            "--no-relay" => s.relay = Some(String::new()),
            d if !d.starts_with('-') && s.dir.as_os_str().is_empty() => s.dir = d.into(),
            _ => return Err(HOW.into()),
        }
    }
    if s.dir.as_os_str().is_empty() { Err(HOW.into()) } else { Ok(s) }
}

#[tokio::main]
async fn main() {
    let r = match setup() {
        Ok(s) => Server::start(s).await,
        Err(e) => Err(e),
    };
    let s = match r {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let (n, size) = s.holds();
    println!("Running. {n} backups, {} MB.\n\nThis is the code people paste into MoonCall, Settings > Backup > A server of your own.\nGive it only to those who may leave a backup here:\n\n{}\n", size >> 20, s.code());
    let _ = tokio::signal::ctrl_c().await;
    s.stop().await;
}
