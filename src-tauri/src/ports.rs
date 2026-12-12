//! Which program is listening on a TCP port, and ending it: the launcher's "port 3000", for the
//! dev server that was left running and now holds the port.

use serde::Serialize;
use std::ffi::c_void;
use windows::Win32::Foundation::{CloseHandle, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Owner {
    pub pid: u32,
    /// The program's file name ("node.exe"), or "System" for Windows itself.
    pub name: String,
    pub path: String,
}

/// The port as a number: the table keeps it in network byte order in the low 16 bits.
fn port_of(raw: u32) -> u16 {
    u16::from_be((raw & 0xffff) as u16)
}

/// (port, pid) of every listening socket of one address family.
fn listening(family: u16) -> Vec<(u16, u32)> {
    unsafe {
        let mut size = 0u32;
        let _ = GetExtendedTcpTable(None, &mut size, false, family as u32, TCP_TABLE_OWNER_PID_LISTENER, 0);
        // the table can grow between the two calls: a little room, and one more try
        for _ in 0..2 {
            if size == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u32; (size as usize).div_ceil(4) + 64];
            size = (buf.len() * 4) as u32;
            let r = GetExtendedTcpTable(Some(buf.as_mut_ptr() as *mut c_void), &mut size, false, family as u32, TCP_TABLE_OWNER_PID_LISTENER, 0);
            if r != NO_ERROR.0 {
                continue;
            }
            let n = buf[0] as usize;
            let rows = buf.as_ptr().add(1) as *const u8;
            return if family == AF_INET.0 {
                let rows = std::slice::from_raw_parts(rows as *const MIB_TCPROW_OWNER_PID, n);
                rows.iter().map(|r| (port_of(r.dwLocalPort), r.dwOwningPid)).collect()
            } else {
                let rows = std::slice::from_raw_parts(rows as *const MIB_TCP6ROW_OWNER_PID, n);
                rows.iter().map(|r| (port_of(r.dwLocalPort), r.dwOwningPid)).collect()
            };
        }
        Vec::new()
    }
}

fn exe(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    }
}

/// Who is listening on `port`, if anyone.
pub fn owner(port: u16) -> Option<Owner> {
    let pid = listening(AF_INET.0).into_iter().chain(listening(AF_INET6.0)).find(|(p, _)| *p == port)?.1;
    let path = exe(pid).unwrap_or_default();
    let name = match std::path::Path::new(&path).file_name() {
        Some(f) => f.to_string_lossy().into_owned(),
        None if pid <= 4 => "System".into(),
        None => format!("PID {pid}"),
    };
    Some(Owner { pid, name, path })
}

/// Ends the program with process id `pid`. Windows itself and FoolMoon are left alone.
pub fn kill(pid: u32, tr: bool) -> Result<(), String> {
    if pid <= 4 || pid == std::process::id() {
        return Err(if tr { "Bu süreç kapatılamaz.".into() } else { "That process can't be ended.".into() });
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|_| if tr { "Süreç açılamadı (yönetici olarak çalışıyor olabilir).".to_string() } else { "Could not open the process (it may run as administrator).".to_string() })?;
        let r = TerminateProcess(h, 1);
        let _ = CloseHandle(h);
        r.map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ports_in_network_order() {
        // 3000 is 0x0BB8, stored as B8 0B
        assert_eq!(port_of(0xB80B), 3000);
        assert_eq!(port_of(0xFFFF_5000), 80);
    }

    #[test]
    fn finds_a_listener_it_opened() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let o = owner(port).expect("listener found");
        assert_eq!(o.pid, std::process::id());
        assert!(o.name.to_lowercase().ends_with(".exe"), "{}", o.name);
        drop(l);
    }

    #[test]
    fn will_not_end_itself_or_windows() {
        assert!(kill(4, false).is_err());
        assert!(kill(std::process::id(), false).is_err());
    }
}
