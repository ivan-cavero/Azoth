//! Which process holds which local port, from Windows' own tables: nothing is connected to.
use crate::client::Result;
use std::collections::BTreeSet;
use std::ffi::c_void;
use windows::Win32::{
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, TCP_TABLE_OWNER_PID_LISTENER, UDP_TABLE_OWNER_PID,
    },
    Networking::WinSock::AF_INET,
};

/// A local port and the process that holds it.
pub(crate) type Held = (u16, u32);

/// The rows of a table: a count, then `N` words each. Without a buffer, `read` reports its size.
fn rows<const N: usize>(
    read: impl Fn(Option<*mut c_void>, *mut u32) -> u32,
) -> Result<Vec<[u32; N]>> {
    let mut size = 0;
    read(None, &raw mut size);
    // Room for ports that open between the two calls.
    let mut words = vec![0_u32; size as usize / 4 + 256];
    size = words.len() as u32 * 4;
    let status = read(Some(words.as_mut_ptr().cast()), &raw mut size);
    if status != 0 {
        return Err(format!("Windows did not list the local ports: error {status}").into());
    }
    let count = words[0] as usize;
    let rows = words[1..].as_chunks::<N>().0;
    Ok(rows.iter().take(count).copied().collect())
}

/// Ports are in network order.
fn held(port: u32, pid: u32) -> Held {
    (u16::from_be(port as u16), pid)
}

pub(crate) fn udp() -> Result<Vec<Held>> {
    let rows = rows(|table, size| {
        // SAFETY: `rows` passes no buffer, or one of the size it says.
        unsafe { GetExtendedUdpTable(table, size, false, AF_INET.0.into(), UDP_TABLE_OWNER_PID, 0) }
    })?;
    Ok(rows
        .into_iter()
        .map(|[_address, port, pid]| held(port, pid))
        .collect())
}

/// TCP ports that take connections.
pub(crate) fn tcp() -> Result<Vec<Held>> {
    let rows = rows(|table, size| {
        // SAFETY: `rows` passes no buffer, or one of the size it says.
        unsafe {
            GetExtendedTcpTable(
                table,
                size,
                false,
                AF_INET.0.into(),
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        }
    })?;
    Ok(rows
        .into_iter()
        .map(|[_state, _address, port, _peer, _peer_port, pid]| held(port, pid))
        .collect())
}

/// The game opens its own socket (local port 27000 and up) when it starts entering a world.
/// The world server sees the same port, which is how its log lines are matched to a client.
pub(crate) fn game(pid: u32) -> Result<Option<u16>> {
    let mut ports = udp()?.into_iter();
    let found = ports.find(|(port, owner)| *owner == pid && (27000..27100).contains(port));
    Ok(found.map(|(port, _)| port))
}

/// The single game port owned only by `pid`, or `None` when it is missing or ambiguous.
pub(crate) fn game_exclusive(pid: u32) -> Result<Option<u16>> {
    Ok(exclusive_game(&udp()?, pid))
}

fn exclusive_game(rows: &[Held], pid: u32) -> Option<u16> {
    let ports: BTreeSet<u16> = rows
        .iter()
        .filter(|(port, owner)| *owner == pid && (27000..27100).contains(port))
        .map(|(port, _)| *port)
        .collect();
    let mut unique = ports.iter();
    let &port = unique.next()?;
    if unique.next().is_some() {
        return None;
    }
    let owners: BTreeSet<u32> = rows
        .iter()
        .filter(|(candidate, _)| *candidate == port)
        .map(|(_, owner)| *owner)
        .collect();
    (owners.len() == 1 && owners.contains(&pid)).then_some(port)
}

#[test]
fn only_a_single_unshared_game_port_is_associated() {
    let rows = [(27001, 10), (27001, 11), (27002, 10), (27003, 10)];
    assert_eq!(exclusive_game(&rows, 10), None, "shared and multiple ports");
    assert_eq!(exclusive_game(&[(27002, 10), (9000, 10)], 10), Some(27002));
    assert_eq!(exclusive_game(&[(9000, 10)], 10), None);
    assert_eq!(exclusive_game(&[(27002, 11)], 10), None);
}

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn an_open_port_is_listed_with_its_process() -> Result<()> {
    use std::net::{Ipv4Addr, TcpListener, UdpSocket};
    let me = std::process::id();
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    assert!(udp()?.contains(&(socket.local_addr()?.port(), me)));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    assert!(tcp()?.contains(&(port, me)));
    drop(listener);
    assert!(!tcp()?.contains(&(port, me)));
    Ok(())
}
