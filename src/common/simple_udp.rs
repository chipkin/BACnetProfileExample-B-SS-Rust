// SPDX-License-Identifier: CC0-1.0
// Public-domain example code (CC0) - see ../../LICENSE.

//! simple_udp.rs
//! =========================================================================
//! A minimal UDP wrapper for the BACnet examples - the Rust edition of the
//! C++ examples' `common/SimpleUDP.{h,cpp}`, with the same responsibilities:
//!
//!   - own ONE datagram socket bound to the BACnet/IP port (broadcast on),
//!   - let the stack PULL inbound datagrams one at a time (`receive()`) from
//!     its receive callback (the stack never touches the socket - the
//!     application does),
//!   - send outbound datagrams where the stack's send callback points.
//!
//! Poll-based, not queue-based: `receive()` calls the OS socket's
//! `recv_from` directly, non-blocking, once per stack tick. That keeps this
//! single-threaded, like the C++ helper - there must not be a background
//! thread touching this socket (the CAS BACnet Stack is single-threaded by
//! contract - see AGENTS.md).
//!
//! This struct never sees a BACnet "connection string" - it deals in
//! ip/port pairs. Packing the 6-byte connection string (4 IP octets + 2 port
//! bytes, port BIG-endian) is `cas_example_helper`'s job, exactly as in the
//! C++ edition.
//! =========================================================================

use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};

/// An application-owned, non-blocking UDP socket.
pub struct SimpleUdp {
    socket: Option<UdpSocket>,
    /// One receive buffer, allocated once: big enough for any UDP datagram, so
    /// a datagram is never lost to a short buffer (Windows refuses a
    /// `recv_from` whose buffer is smaller than the datagram).
    buffer: Vec<u8>,
}

impl SimpleUdp {
    pub const fn new() -> Self {
        SimpleUdp { socket: None, buffer: Vec::new() }
    }

    /// Bind the socket on every interface. Returns `Err` on bind failure (for
    /// example: another BACnet device already owns the port).
    pub fn connect(&mut self, port: u16) -> std::io::Result<()> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_broadcast(true)?;
        // Non-blocking: receive() returns immediately (None if nothing is
        // waiting) so BACnetStack_Tick() is never delayed by a socket read.
        socket.set_nonblocking(true)?;
        self.socket = Some(socket);
        self.buffer = vec![0u8; 65536];
        Ok(())
    }

    /// Copy the next queued inbound datagram into `message` - truncated to
    /// its length, as the C++ helper does (the stack then fails to decode an
    /// over-length frame and ignores it) - and return (bytes copied, sender
    /// address, sender port). `None` when nothing is waiting.
    pub fn receive(&mut self, message: &mut [u8]) -> Option<(usize, Ipv4Addr, u16)> {
        let socket = self.socket.as_ref()?;
        match socket.recv_from(&mut self.buffer) {
            Ok((length, SocketAddr::V4(from))) => {
                let copied = length.min(message.len());
                message[..copied].copy_from_slice(&self.buffer[..copied]);
                Some((copied, *from.ip(), from.port()))
            }
            Ok((_, SocketAddr::V6(_))) => None, // this example is IPv4-only
            Err(ref error) if error.kind() == ErrorKind::WouldBlock => None, // nothing waiting
            // Windows reports an ICMP "port unreachable" from an earlier send
            // as an error on the next receive; it is not a datagram.
            Err(ref error) if error.kind() == ErrorKind::ConnectionReset => None,
            Err(error) => {
                println!("Error: UDP receive failed: {error}");
                None
            }
        }
    }

    /// Send one datagram; returns the number of bytes sent (0 on failure).
    /// UDP gives no delivery guarantee anyway, so a send error is reported
    /// on the console, not propagated - as the C++ `SimpleUDP::Send` does.
    pub fn send(&self, to_ip: Ipv4Addr, to_port: u16, message: &[u8]) -> usize {
        match &self.socket {
            Some(socket) => match socket.send_to(message, SocketAddrV4::new(to_ip, to_port)) {
                Ok(sent) => sent,
                Err(error) => {
                    println!("Error: UDP send to {to_ip}:{to_port} failed: {error}");
                    0
                }
            },
            None => 0,
        }
    }

    /// Close the socket (dropping the `UdpSocket` does this).
    pub fn disconnect(&mut self) {
        self.socket = None;
    }
}
