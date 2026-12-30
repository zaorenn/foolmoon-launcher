//! The way of a call's sound and picture. The page speaks ordinary WebRTC to an address on this
//! very PC; what arrives there goes through the encrypted connection to the friend's PC and comes
//! out at the same kind of address there. So a call has one connection, one way through routers and
//! one place where an address could be seen, and the browser never talks to the network itself.

use bytes::{BufMut, Bytes, BytesMut};
use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::UdpSocket;

/// The longest packet a browser makes; anything longer did not come from one.
const LONGEST: usize = 1500;
/// Number of in-flight split datagrams tracked across concurrent media streams.
const HALF_SLOTS: usize = 8;

pub struct Shim {
    sock: UdpSocket,
    at: SocketAddr,
    /// Where the page's own packets come from.
    page: Mutex<Option<SocketAddr>>,
    seq: AtomicU16,
    halves: Mutex<VecDeque<(u16, u8, Bytes)>>,
}

/// This PC's address in its own network. Browsers do not send a call to 127.0.0.1. Asking for the
/// way to an address sends nothing.
pub fn own_ip() -> Option<IpAddr> {
    let s = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

impl Shim {
    pub async fn new(ip: IpAddr) -> std::io::Result<Arc<Shim>> {
        let sock = UdpSocket::bind((ip, 0)).await?;
        let at = sock.local_addr()?;
        Ok(Arc::new(Shim { sock, at, page: Mutex::new(None), seq: AtomicU16::new(0), halves: Mutex::new(VecDeque::with_capacity(HALF_SLOTS)) }))
    }

    pub fn at(&self) -> SocketAddr {
        self.at
    }

    /// The next packet the page wants to send. Only packets from this PC count: the socket can be
    /// reached by others in the same network.
    pub async fn from_page(&self) -> std::io::Result<Bytes> {
        let mut b = [0u8; LONGEST + 1];
        loop {
            match self.sock.recv_from(&mut b).await {
                Ok((n, from)) if from.ip() == self.at.ip() && n <= LONGEST => {
                    *self.page.lock().unwrap() = Some(from);
                    return Ok(Bytes::copy_from_slice(&b[..n]));
                }
                Ok(_) => {}
                // Windows reports a port nobody listens on any more as an error of the next read
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn to_page(&self, packet: &[u8]) {
        let to = *self.page.lock().unwrap();
        if let Some(to) = to {
            let _ = self.sock.send_to(packet, to).await;
        }
    }

    /// Wraps a packet for the connection, in two when it does not fit one datagram.
    pub fn wrap(&self, packet: &[u8], room: usize) -> Vec<Bytes> {
        if packet.len() < room {
            let mut b = BytesMut::with_capacity(packet.len() + 1);
            b.put_u8(0);
            b.put_slice(packet);
            return vec![b.freeze()];
        }
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        let mid = packet.len().div_ceil(2);
        if mid + 3 > room {
            return vec![];
        }
        [(1u8, &packet[..mid]), (2, &packet[mid..])]
            .into_iter()
            .map(|(part, p)| {
                let mut b = BytesMut::with_capacity(p.len() + 3);
                b.put_u8(part);
                b.put_u16(seq);
                b.put_slice(p);
                b.freeze()
            })
            .collect()
    }

    /// The packet a datagram holds, or completes.
    pub fn unwrap(&self, d: Bytes) -> Option<Bytes> {
        match *d.first()? {
            0 => Some(d.slice(1..)),
            part @ (1 | 2) if d.len() > 3 => {
                let seq = u16::from_be_bytes([d[1], d[2]]);
                let body = d.slice(3..);
                let mut halves = self.halves.lock().unwrap();
                if let Some(pos) = halves.iter().position(|(s, p, _)| *s == seq && *p != part) {
                    let (_, _, other) = halves.remove(pos).unwrap();
                    let (a, b) = if part == 1 { (body, other) } else { (other, body) };
                    let mut whole = BytesMut::with_capacity(a.len() + b.len());
                    whole.put_slice(&a);
                    whole.put_slice(&b);
                    Some(whole.freeze())
                } else {
                    if let Some(pos) = halves.iter().position(|(s, p, _)| *s == seq && *p == part) {
                        halves.remove(pos);
                    }
                    if halves.len() >= HALF_SLOTS {
                        halves.pop_front();
                    }
                    halves.push_back((seq, part, body));
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_packet_comes_out_as_it_went_in_whole_or_in_halves() {
        let s = Shim::new(IpAddr::V4(Ipv4Addr::LOCALHOST)).await.unwrap();
        let p: Vec<u8> = (0..1200).map(|i| i as u8).collect();
        for room in [1300, 1201, 1200, 1162, 700] {
            let parts = s.wrap(&p, room);
            assert_eq!(parts.len(), if room > 1200 { 1 } else { 2 });
            assert!(parts.iter().all(|d| d.len() <= room));
            let out: Vec<Bytes> = parts.into_iter().filter_map(|d| s.unwrap(d)).collect();
            assert_eq!(out, vec![Bytes::from(p.clone())]);
        }
        // halves in the wrong order, and one whose other half was lost
        let mut a = s.wrap(&p, 900);
        a.reverse();
        let lost = s.wrap(&p, 900).remove(0);
        assert_eq!(s.unwrap(lost), None);
        let out: Vec<Bytes> = a.into_iter().filter_map(|d| s.unwrap(d)).collect();
        assert_eq!(out, vec![Bytes::from(p.clone())]);
        assert_eq!(s.unwrap(Bytes::from_static(&[9, 9, 9, 9])), None);
        assert_eq!(s.unwrap(Bytes::new()), None);
        assert!(s.wrap(&[0; 1200], 500).is_empty(), "no room even for halves: dropped, as on any network");

        // interleaved split packets from concurrent streams both reassemble without loss
        let q: Vec<u8> = (0..1200).map(|i| (i * 3 + 7) as u8).collect();
        let pa = s.wrap(&p, 900);
        let pb = s.wrap(&q, 900);
        assert_eq!(s.unwrap(pa[0].clone()), None);
        assert_eq!(s.unwrap(pb[0].clone()), None);
        assert_eq!(s.unwrap(pa[1].clone()), Some(Bytes::from(p)));
        assert_eq!(s.unwrap(pb[1].clone()), Some(Bytes::from(q)));
    }

    #[tokio::test]
    async fn only_this_pc_is_listened_to_and_answers_go_back_to_it() {
        let s = Shim::new(IpAddr::V4(Ipv4Addr::LOCALHOST)).await.unwrap();
        let page = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        s.to_page(b"nobody yet").await;
        page.send_to(b"hello", s.at()).await.unwrap();
        assert_eq!(s.from_page().await.unwrap(), Bytes::from_static(b"hello"));
        s.to_page(b"back").await;
        let mut b = [0; 20];
        let (n, from) = page.recv_from(&mut b).await.unwrap();
        assert_eq!((&b[..n], from), (&b"back"[..], s.at()));
        let other = UdpSocket::bind("127.0.0.2:0").await.unwrap();
        other.send_to(b"stranger", s.at()).await.unwrap();
        page.send_to(b"friend", s.at()).await.unwrap();
        assert_eq!(s.from_page().await.unwrap(), Bytes::from_static(b"friend"));
    }
}
