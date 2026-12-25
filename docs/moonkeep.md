# MoonKeep: your own place for MoonCall's backups

MoonCall's conversations can be backed up, sealed, in a FoolMoon account, and most people need nothing else. A company, a school or anybody with
a machine that is always on can keep the backup there instead, or in both places. MoonKeep is one small program without a database or a web page.

**What it is not:** calls, messages and files still go straight from PC to PC. How PCs find each other is a setting of its own (MoonCall's
settings ▸ Connection), where a relay of your own can be named.

## Start it

Download `moonkeep-windows-x64.exe` or `moonkeep-linux-x64` from the [releases](https://github.com/zaorenn/foolmoon-launcher/releases), or build it:
`cargo build --release --bin moonkeep` in `crates/mooncall`.

```sh
chmod +x moonkeep-linux-x64
./moonkeep-linux-x64 /srv/moonkeep --name "Our company"
```

It prints a code that starts with `MOON-`. People paste it into MoonCall's settings ▸ Backup ▸ On my own server. The same code finds the
backup from a new PC, so put it where your people can still read it when theirs is gone.

| | |
| --- | --- |
| `<folder>` | where the backups are kept |
| `--name` | what people see when they get their backup from here |
| `--room` | megabytes for one person, 256 unless you say otherwise. MoonCall leaves up to 64 |
| `--port` | a fixed UDP port, to open in a firewall |
| `--relay` | your own [iroh relay](https://github.com/n0-computer/iroh/tree/main/iroh-relay) instead of the free ones |
| `--no-relay` | none at all: only for people who reach the machine directly, in the same network or over a VPN |

No port has to be opened: like two PCs, the server is reached through a relay when there is no direct way. With `--no-relay` there has to be one.

## Keep it running

As a service on Linux, `/etc/systemd/system/moonkeep.service`:

```ini
[Unit]
Description=MoonKeep
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/usr/local/bin/moonkeep /var/lib/moonkeep --name "Our company"
DynamicUser=yes
StateDirectory=moonkeep
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

`journalctl -u moonkeep` shows the code.

## What it knows

- Sealed pieces, whose they are (a public key, not a name), how large they are and when they changed. It has no key to open them, and no
  setting that would give it one.
- **Back up the folder**, `server.json` above all: the code points to the key in it. Without it everybody needs a new code.
- The code lets people leave a backup. To shut out whoever has it, stop MoonKeep, delete `server.json` and hand out the new code; the backups
  that are there stay readable for their owners, who find them with the new code.
- Somebody who leaves the company still opens their own backup with their own key. Nobody else can, not the company either.
