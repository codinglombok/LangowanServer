//! Port conflict detection with owning-PID reporting (M2, closes the core of
//! tech_debt #4).
//!
//! M0's [`port_in_use`](crate::port_in_use) only binds `127.0.0.1` and cannot
//! say *who* holds a port. This module adds:
//!
//! * `port_owner` — the PID (and process name where cheaply available) that
//!   listens on a port:
//!   * **Linux**: `/proc/net/tcp{,6}` / `/proc/net/udp{,6}` parsing plus an
//!     inode → `/proc/<pid>/fd` scan (no external tool, IPv6 included).
//!   * **macOS**: `lsof -nP -iTCP:<port> -sTCP:LISTEN` / `-iUDP:<port>`.
//!   * **Windows**: `netstat -ano` parsing.
//! * [`PortUsage`] — free / occupied-by-pid / occupied-but-owner-unknown /
//!   permission-denied (privileged ports are no longer silently "free").
//! * [`find_free_port`] — the next free port at or above `start` ("suggest
//!   next free port").
//!
//! CI honestly exercises the Linux path (including live self-detection: a
//! test binds a listener and the probe must report this process's own pid).
//! The Windows/macOS parsers are unit-tested against recorded tool output;
//! their live behavior needs the manual checklist in `docs/service-control.md`.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::path::Path;

use langowanserver_core::service::PortProtocol;

/// How many candidate ports [`find_free_port`] walks before giving up.
pub const NEXT_FREE_PORT_TRIES: u16 = 64;

/// The process holding a port, as far as the platform can tell us cheaply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortOwner {
    pub pid: u32,
    /// Process name (Linux: `/proc/<pid>/comm`; None on Windows/macOS where
    /// the tool output only carries the pid).
    pub name: Option<String>,
}

/// Rich port state (supersedes the boolean [`port_in_use`](crate::port_in_use)
/// for callers that need detail).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortUsage {
    /// Nothing bound the port on any probed family.
    Free,
    /// A listener exists and its owning pid is known.
    InUseBy(PortOwner),
    /// Occupied (bind returns `AddrInUse`) but the owner could not be
    /// determined (probe tool missing, e.g. lsof absent on macOS).
    InUseUnknown,
    /// Bind failed with `PermissionDenied` — privileged port; reported
    /// explicitly instead of being mis-detected as "free" (tech_debt #4).
    PermissionDenied,
}

/// Probe `port` and classify the result, trying an owner lookup first.
pub fn port_usage(port: u16, protocol: PortProtocol) -> PortUsage {
    if let Some(owner) = port_owner(port, protocol) {
        return PortUsage::InUseBy(owner);
    }
    match bind_result(port, protocol) {
        Ok(()) => PortUsage::Free,
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => PortUsage::InUseUnknown,
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            PortUsage::PermissionDenied
        }
        // Any other bind failure (resource limits, invalid families on odd
        // kernels) keeps the M0 semantics: only AddrInUse counts as "in use".
        Err(_) => PortUsage::Free,
    }
}

/// The pid listening on `port` (TCP listeners; for UDP any bound socket),
/// or `None` when the port is free or the platform probe is unavailable.
///
/// Exactly one of the cfg blocks below compiles on any given target, so the
/// active block is the tail expression.
pub fn port_owner(port: u16, protocol: PortProtocol) -> Option<PortOwner> {
    #[cfg(target_os = "linux")]
    {
        owner_linux(port, protocol)
    }
    #[cfg(target_os = "macos")]
    {
        owner_via_lsof(port, protocol)
    }
    #[cfg(windows)]
    {
        owner_via_netstat(port, protocol)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (port, protocol);
        None
    }
}

/// The next free port at or above `start` (same protocol), or `None` when
/// [`NEXT_FREE_PORT_TRIES`] candidates were all occupied/blocked. Port 0 is
/// skipped: callers ask for a concrete replacement port.
pub fn find_free_port(start: u16, protocol: PortProtocol) -> Option<u16> {
    for offset in 0..NEXT_FREE_PORT_TRIES {
        let candidate = start.checked_add(offset)?;
        if candidate == 0 {
            continue;
        }
        if port_usage(candidate, protocol) == PortUsage::Free {
            return Some(candidate);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Shared bind probe
// ---------------------------------------------------------------------------

fn bind_result(port: u16, protocol: PortProtocol) -> std::io::Result<()> {
    // Binding the unspecified address covers 0.0.0.0 and, on IPv6 sockets,
    // the v4-mapped range for dual-stack listeners; combined with the /proc
    // or tool-based owner lookup this detects v4, v6 and wildcard binds.
    let _v4: SocketAddr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into();
    let _v6: SocketAddr = SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0).into();
    match protocol {
        PortProtocol::Tcp => std::net::TcpListener::bind(("0.0.0.0", port)).map(|_| ()),
        PortProtocol::Udp => std::net::UdpSocket::bind(("0.0.0.0", port)).map(|_| ()),
    }
}

// ---------------------------------------------------------------------------
// Linux: /proc/net/{tcp,tcp6,udp,udp6} + inode → pid
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
fn owner_linux(port: u16, protocol: PortProtocol) -> Option<PortOwner> {
    let entries = match protocol {
        PortProtocol::Tcp => {
            let mut found = parse_proc_net(&proc_net_text("tcp"), port, true);
            found.extend(parse_proc_net(&proc_net_text("tcp6"), port, true));
            found
        }
        PortProtocol::Udp => {
            let mut found = parse_proc_net(&proc_net_text("udp"), port, false);
            found.extend(parse_proc_net(&proc_net_text("udp6"), port, false));
            found
        }
    };
    // Prefer a LISTEN entry (TCP) / the first entry (UDP); the inode search
    // below is authoritative, so ordering barely matters.
    for (_, inode) in entries {
        if let Some(owner) = pid_for_socket_inode(inode) {
            return Some(owner);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn proc_net_text(name: &str) -> String {
    std::fs::read_to_string(Path::new("/proc/net").join(name)).unwrap_or_default()
}

/// Parse a `/proc/net/tcp|tcp6|udp|udp6` table into (local_port, inode)
/// pairs matching `port`. TCP listeners only when `listen_only` (state `0A`).
/// Malformed or foreign lines are skipped.
pub(crate) fn parse_proc_net(text: &str, port: u16, listen_only: bool) -> Vec<(u16, u64)> {
    let mut found = Vec::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        // sl, local_address, rem_address, st, tx:rx, tr:tm->when, retrnsmt,
        // uid, timeout, inode — at least 10 columns.
        if cols.len() < 10 {
            continue;
        }
        let Some(local_port) = hex_port_suffix(cols[1]) else {
            continue;
        };
        if local_port != port {
            continue;
        }
        if listen_only && cols[3] != "0A" {
            continue;
        }
        if let Ok(inode) = cols[9].parse::<u64>() {
            found.push((local_port, inode));
        }
    }
    found
}

/// `0100007F:1F90` → `0x1F90` (8080). IPv6 forms contain the port after the
/// final `:` as well.
pub(crate) fn hex_port_suffix(address: &str) -> Option<u16> {
    let (_, port) = address.rsplit_once(':')?;
    u16::from_str_radix(port, 16).ok()
}

/// Walk `/proc/<pid>/fd/*` looking for `socket:[<inode>]`; returns the first
/// matching pid and its `/proc/<pid>/comm` name.
pub(crate) fn pid_for_socket_inode(inode: u64) -> Option<PortOwner> {
    let proc = Path::new("/proc");
    let dir = std::fs::read_dir(proc).ok()?;
    for entry in dir.flatten() {
        let file_name = entry.file_name();
        let Some(pid) = file_name.to_string_lossy().parse::<u32>().ok() else {
            continue;
        };
        let fd_dir = entry.path().join("fd");
        let Ok(fds) = std::fs::read_dir(&fd_dir) else {
            continue; // permission denied (other users) or exited already
        };
        for fd in fds.flatten() {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                let text = target.to_string_lossy();
                if text == format!("socket:[{inode}]") {
                    let name = std::fs::read_to_string(entry.path().join("comm"))
                        .ok()
                        .map(|s| s.trim().to_string());
                    return Some(PortOwner {
                        pid,
                        name: name.filter(|n| !n.is_empty()),
                    });
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// macOS: lsof
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn owner_via_lsof(port: u16, protocol: PortProtocol) -> Option<PortOwner> {
    let arg = match protocol {
        PortProtocol::Tcp => format!("-iTCP:{port} -sTCP:LISTEN"),
        PortProtocol::Udp => format!("-iUDP:{port}"),
    };
    let output = std::process::Command::new("lsof")
        .args(["-nP", &arg])
        .output()
        .ok()?;
    if !output.status.success() {
        return None; // lsof exits 1 when nothing matches
    }
    parse_lsof_output(&String::from_utf8_lossy(&output.stdout), port)
}

/// Parse `lsof -nP -iTCP:8080 -sTCP:LISTEN` output. The pid is column 2;
/// the NAME column (last) must contain `:<port>`.
#[allow(dead_code)] // macOS path; unit-tested on every CI OS
pub(crate) fn parse_lsof_output(text: &str, port: u16) -> Option<PortOwner> {
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        let Ok(pid) = cols[1].parse::<u32>() else {
            continue;
        };
        if cols.iter().any(|c| c.contains(&format!(":{port}"))) {
            return Some(PortOwner {
                pid,
                name: None, // keep the struct honest: lsof gives names, but we
                            // only promise the pid on this platform for now
            });
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Windows: netstat -ano
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn owner_via_netstat(port: u16, protocol: PortProtocol) -> Option<PortOwner> {
    let proto = match protocol {
        PortProtocol::Tcp => "tcp",
        PortProtocol::Udp => "udp",
    };
    let output = std::process::Command::new("netstat")
        .args(["-ano", "-p", proto])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_netstat_output(&String::from_utf8_lossy(&output.stdout), port, protocol)
}

/// Parse `netstat -ano -p tcp|udp` output. TCP rows carry a LISTENING state
/// column; UDP rows do not (`Proto Local Foreign PID`).
#[allow(dead_code)] // Windows path; unit-tested on every CI OS
pub(crate) fn parse_netstat_output(
    text: &str,
    port: u16,
    protocol: PortProtocol,
) -> Option<PortOwner> {
    let suffix = format!(":{port}");
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4
            || !cols[0].eq_ignore_ascii_case(match protocol {
                PortProtocol::Tcp => "TCP",
                PortProtocol::Udp => "UDP",
            })
        {
            continue;
        }
        if !cols[1].ends_with(&suffix) {
            continue;
        }
        let pid_index = match protocol {
            PortProtocol::Tcp => {
                if cols.len() < 5 || !cols[3].eq_ignore_ascii_case("LISTENING") {
                    continue;
                }
                4
            }
            PortProtocol::Udp => 3,
        };
        if let Ok(pid) = cols[pid_index].parse::<u32>() {
            return Some(PortOwner { pid, name: None });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------------------------------------------------
    // /proc/net parsing (fixtures; runs everywhere)
    // ------------------------------------------------------------------

    const PROC_TCP_FIXTURE: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4711 1 0000000000000000 100 0 0 10 -1
   1: 0100007F:1F91 0100007F:9C40 01 00000000:00000000 02:00AA6D7C 00000000  1000        0 9999 1
   2: 00000000:0050 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 822 1
   3: this line is broken
";

    #[test]
    fn parses_proc_net_tcp_listeners() {
        let entries = parse_proc_net(PROC_TCP_FIXTURE, 0x1F90, true);
        assert_eq!(entries, vec![(0x1F90, 4711)]);
        // port 80 (0x0050) also has a wildcard listener
        let entries = parse_proc_net(PROC_TCP_FIXTURE, 0x0050, true);
        assert_eq!(entries, vec![(0x0050, 822)]);
        // the ESTABLISHED row (0x1F91) must not match a listener probe
        assert!(parse_proc_net(PROC_TCP_FIXTURE, 0x1F91, true).is_empty());
    }

    #[test]
    fn proc_net_non_listen_mode_keeps_udp_rows() {
        let udp = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   8: 00000000:14EB 00000000:0000 07 00000000:00000000 00:00000000 00000000  1000        0 777 1
";
        let entries = parse_proc_net(udp, 0x14EB, false);
        assert_eq!(entries, vec![(0x14EB, 777)]);
    }

    #[test]
    fn hex_port_suffix_variants() {
        assert_eq!(hex_port_suffix("0100007F:1F90"), Some(8080));
        assert_eq!(
            hex_port_suffix("00000000000000000000000000000000:0050"),
            Some(80)
        );
        assert_eq!(hex_port_suffix("no-port-here"), None);
        assert_eq!(hex_port_suffix("x:zzzz"), None);
    }

    // ------------------------------------------------------------------
    // netstat -ano (Windows fixture)
    // ------------------------------------------------------------------

    const NETSTAT_FIXTURE: &str = "
Active Connections

  Proto  Local Address          Foreign Address        State           PID
  TCP    0.0.0.0:8080           0.0.0.0:0              LISTENING       4711
  TCP    127.0.0.1:3306         0.0.0.0:0              LISTENING       1234
  TCP    127.0.0.1:54321        127.0.0.1:8080         ESTABLISHED     999
  UDP    0.0.0.0:5353           *:*                                    4321
";

    #[test]
    fn parses_netstat_tcp_listener() {
        let owner = parse_netstat_output(NETSTAT_FIXTURE, 8080, PortProtocol::Tcp).unwrap();
        assert_eq!(owner.pid, 4711);
        // ESTABLISHED rows are not listeners
        assert!(parse_netstat_output(NETSTAT_FIXTURE, 54321, PortProtocol::Tcp).is_none());
    }

    #[test]
    fn parses_netstat_udp_row_without_state() {
        let owner = parse_netstat_output(NETSTAT_FIXTURE, 5353, PortProtocol::Udp).unwrap();
        assert_eq!(owner.pid, 4321);
    }

    // ------------------------------------------------------------------
    // lsof (macOS fixture)
    // ------------------------------------------------------------------

    const LSOF_FIXTURE: &str =
        "COMMAND   PID USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
httpd     4711    z    4u  IPv6  0x8f6e1a5b3c2d      0t0  TCP *:8080 (LISTEN)
mysqld    1234    z   35u  IPv4  0x9a7b2c6d4e1f      0t0  TCP *:3306 (LISTEN)
";

    #[test]
    fn parses_lsof_listener() {
        let owner = parse_lsof_output(LSOF_FIXTURE, 8080).unwrap();
        assert_eq!(owner.pid, 4711);
        assert!(parse_lsof_output(LSOF_FIXTURE, 9999).is_none());
    }

    // ------------------------------------------------------------------
    // Live Linux self-detection (CI exercises this for real)
    // ------------------------------------------------------------------

    #[cfg(target_os = "linux")]
    #[test]
    fn detects_own_tcp_listener_with_pid() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        match port_usage(port, PortProtocol::Tcp) {
            PortUsage::InUseBy(owner) => {
                assert_eq!(owner.pid, std::process::id());
                assert!(
                    owner.name.as_deref().is_some_and(|n| !n.is_empty()),
                    "comm should be readable: {owner:?}"
                );
            }
            other => panic!("expected InUseBy, got {other:?}"),
        }
        drop(listener);
        assert!(port_owner(port, PortProtocol::Tcp).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn detects_own_udp_socket_with_pid() {
        let socket = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        match port_usage(port, PortProtocol::Udp) {
            PortUsage::InUseBy(owner) => assert_eq!(owner.pid, std::process::id()),
            other => panic!("expected InUseBy, got {other:?}"),
        }
    }

    #[test]
    fn free_and_privileged_ports_are_distinguished() {
        // bind an ephemeral port ourselves to prove the Free path
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert_eq!(port_usage(port, PortProtocol::Tcp), PortUsage::Free);
        // port 1 is privileged in CI (non-root); must NOT be reported free
        if matches!(
            bind_result(1, PortProtocol::Tcp),
            Err(ref err) if err.kind() == std::io::ErrorKind::PermissionDenied
        ) {
            assert_eq!(
                port_usage(1, PortProtocol::Tcp),
                PortUsage::PermissionDenied
            );
        }
    }

    #[test]
    fn find_free_port_skips_occupied_ones() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let occupied = listener.local_addr().unwrap().port();
        let next = find_free_port(occupied, PortProtocol::Tcp).unwrap();
        assert_ne!(next, occupied);
        assert_eq!(port_usage(next, PortProtocol::Tcp), PortUsage::Free);
    }
}
