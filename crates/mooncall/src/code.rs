//! The invite code: who to reach (their key), a secret that works once, how long it lasts and where
//! to look for them. It is what two people read out, paste or send to each other, so it is written
//! in letters and digits that are hard to mix up.

use std::net::SocketAddr;

/// No I, L, O or U: they are read as 1, 1, 0 and V.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const VERSION: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub id: [u8; 32],
    pub secret: [u8; 16],
    /// Seconds since 1970 after which it opens nothing.
    pub until: u32,
    /// The helper server of the one who invites, when it is not the usual ones.
    pub relay: Option<String>,
    pub addrs: Vec<SocketAddr>,
}

pub(crate) fn letters(bytes: &[u8]) -> String {
    let (mut out, mut acc, mut bits) = (String::new(), 0u32, 0);
    for b in bytes {
        acc = (acc << 8) | *b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(LETTERS[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(LETTERS[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

pub(crate) fn bytes(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.chars() {
        let c = match c.to_ascii_uppercase() {
            // spaces, dashes and line breaks a chat app may have put in
            c if c.is_whitespace() || c == '-' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            'U' => 'V',
            c => c,
        };
        let v = LETTERS.iter().position(|l| *l as char == c)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

impl Code {
    pub fn write(&self) -> String {
        let mut b = vec![VERSION];
        b.extend(self.id);
        b.extend(self.secret);
        b.extend(self.until.to_be_bytes());
        let relay = self.relay.as_deref().unwrap_or("").as_bytes();
        let relay = &relay[..relay.len().min(200)];
        b.push(relay.len() as u8);
        b.extend(relay);
        for a in self.addrs.iter().take(6) {
            match a {
                SocketAddr::V4(a) => {
                    b.push(4);
                    b.extend(a.ip().octets());
                    b.extend(a.port().to_be_bytes());
                }
                SocketAddr::V6(a) => {
                    b.push(6);
                    b.extend(a.ip().octets());
                    b.extend(a.port().to_be_bytes());
                }
            }
        }
        // a slip while typing it is noticed at once
        let sum = blake3::hash(&b);
        b.extend(&sum.as_bytes()[..3]);
        let s = letters(&b);
        let groups: Vec<&str> = (0..s.len()).step_by(6).map(|i| &s[i..(i + 6).min(s.len())]).collect();
        format!("MOON-{}", groups.join("-"))
    }

    /// None for anything that is not a whole, unspoiled code.
    pub fn read(text: &str) -> Option<Code> {
        let t = text.trim();
        if t.len() > 1200 {
            return None;
        }
        let at = t.to_ascii_uppercase().find("MOON-")?;
        let b = bytes(t.get(at + 5..)?)?;
        let (b, sum) = b.split_at_checked(b.len().checked_sub(3)?)?;
        if blake3::hash(b).as_bytes()[..3] != *sum {
            return None;
        }
        let (head, mut rest) = b.split_at_checked(1 + 32 + 16 + 4 + 1)?;
        if head[0] != VERSION {
            return None;
        }
        let n = head[53] as usize;
        let relay = std::str::from_utf8(rest.get(..n)?).ok()?.to_string();
        rest = &rest[n..];
        let mut addrs = vec![];
        while let Some((kind, r)) = rest.split_first() {
            let n = match kind {
                4 => 4,
                6 => 16,
                _ => return None,
            };
            let (ip, port) = (r.get(..n)?, r.get(n..n + 2)?);
            let ip: std::net::IpAddr = if n == 4 { <[u8; 4]>::try_from(ip).ok()?.into() } else { <[u8; 16]>::try_from(ip).ok()?.into() };
            addrs.push(SocketAddr::new(ip, u16::from_be_bytes([port[0], port[1]])));
            rest = &r[n + 2..];
        }
        Some(Code {
            id: head[1..33].try_into().ok()?,
            secret: head[33..49].try_into().ok()?,
            until: u32::from_be_bytes(head[49..53].try_into().ok()?),
            relay: (!relay.is_empty()).then_some(relay),
            addrs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Code {
        Code { id: [7; 32], secret: [9; 16], until: 1_800_000_000, relay: None, addrs: vec!["192.168.0.10:5000".parse().unwrap(), "[2001:db8::1]:443".parse().unwrap()] }
    }

    #[test]
    fn a_code_reads_back_as_it_was_written() {
        for c in [one(), Code { relay: Some("https://relay.example.net/".into()), addrs: vec![], ..one() }] {
            assert_eq!(Code::read(&c.write()), Some(c));
        }
    }

    #[test]
    fn what_a_chat_app_or_a_hand_does_to_it_is_forgiven() {
        let c = one();
        let s = c.write();
        assert_eq!(Code::read(&s.to_lowercase()), Some(c.clone()));
        assert_eq!(Code::read(&format!("  here: {}\n", s.replace('-', "- ").replacen("- ", "-", 1))), Some(c.clone()));
        assert_eq!(Code::read(&s.replacen('0', "O", 3).replace('1', "l")), Some(c));
    }

    #[test]
    fn a_wrong_letter_or_a_missing_end_is_noticed() {
        let s = one().write();
        for i in 6..s.len() {
            let was = s.as_bytes()[i];
            if was == b'-' {
                continue;
            }
            let to = if was == b'7' { '8' } else { '7' };
            let mut t = s.clone();
            t.replace_range(i..i + 1, &to.to_string());
            // the very last letter holds padding too, so only a change of what it says counts
            if i + 1 < s.len() {
                assert_eq!(Code::read(&t), None, "letter {i}");
            }
        }
        assert_eq!(Code::read(&s[..s.len() - 7]), None);
        for bad in ["", "MOON-", "MOON-1", "hello", "MOON-ğ", "MOON-!!!"] {
            assert_eq!(Code::read(bad), None, "{bad}");
        }
    }
}
