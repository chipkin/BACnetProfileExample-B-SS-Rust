// SPDX-License-Identifier: CC0-1.0
// Public-domain example code (CC0) - see ../../LICENSE.

//! cas_example_helper.rs
//! =========================================================================
//! Shared plumbing for the BACnet examples - the Rust edition of the C++
//! examples' `common/CASExampleHelper.{h,cpp}`. It follows the C++ helper's
//! conventions (C++ `common/` 3.4.0, BACnetProfileExample-B-SS-CPP v1.3.0):
//! the same `--help` / `--version` text, the same `--port` / `--deviceID`
//! parsing (an invalid value prints a warning and the default is used), the
//! same one-line `RX` / `TX` console summary of every BACnet frame, and the
//! same broadcast rules in the send callback.
//!
//!   - `setup_udp()` / `shutdown_udp()` - the one BACnet/IP socket.
//!   - `set_network_port_instance()` - which Network Port object owns it.
//!   - `register_common_callbacks()` - the three transport/time callbacks
//!     every example needs (receive, send, system time). This is where the
//!     6-byte IPv4 connection string lives: 4 IP octets then the port in
//!     BIG-endian byte order - written here ONCE so no example re-derives
//!     it.
//!   - `send_i_am()` - the unsolicited I-Am every example sends on start-up.
//!   - `get_local_ipv4()` - the primary interface's address and netmask (what
//!     the Network Port object reports).
//!   - the command line and the console: `handle_help_and_version_args()`
//!     (and `handle_help_and_version_args_with_options()`),
//!     `parse_port_arg()`, `parse_device_id_arg()`, `parse_device_name_arg()`
//!     (`--deviceName`), `print_version()`, `print_help()`, `poll_key()`.
//!
//! The stack PULLS datagrams: its receive callback asks for one queued
//! datagram per call and the stack never touches the socket. The
//! application (`SimpleUdp`) owns the socket - keep that split in your own
//! project.
//!
//! PLAIN FUNCTION POINTERS, NOT CLOSURES. `BACnetStack_RegisterCallback*`
//! takes `Option<extern "C" fn(...)>` - a bare, non-capturing function
//! pointer. The three callbacks below are therefore free-standing
//! `extern "C" fn` items, and they reach the socket, the bound port and the
//! Network Port instance through the module-level statics below - the same
//! pattern `device_state.rs` documents for the property callbacks.
//!
//! PANIC SAFETY. Each callback wraps its body in `catch_unwind` and returns
//! the "did nothing" value (0) on a caught panic, rather than letting it
//! unwind across the `extern "C"` boundary into the native stack - undefined
//! behaviour otherwise. See AGENTS.md.
//! =========================================================================

use std::io::Read;
use std::net::Ipv4Addr;
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;

use once_cell::sync::{Lazy, OnceCell};

use crate::cas_bacnet_stack_adapters as bacnet;
use crate::common::simple_udp::SimpleUdp;

/// The version of the vendored `common/` helper itself (NOT the example's
/// own version). Bump it whenever anything in `common/` changes, and record
/// the change in `common/CHANGELOG.md`. Printed by `print_version()`.
pub const COMMON_VERSION: &str = "1.2.0";

/// The one UDP socket this example owns.
static UDP: Lazy<Mutex<SimpleUdp>> = Lazy::new(|| Mutex::new(SimpleUdp::new()));
/// The UDP port `UDP` is bound to (0 = not bound).
static BOUND_PORT: AtomicU16 = AtomicU16::new(0);
/// The Network Port object that owns the socket. The stack identifies a link
/// by its Network Port INSTANCE, so the transport callbacks and the start-up
/// I-Am have to name it. The default matches the series convention of one
/// Network Port at instance 1.
static NETWORK_PORT_INSTANCE: AtomicU32 = AtomicU32::new(1);
/// The last peer that sent to this socket from a UDP port other than the bound
/// one (for example a test tool on this same PC, which cannot share our port).
/// See `on_send_message`.
static PEER: Mutex<Option<(Ipv4Addr, u16)>> = Mutex::new(None);

fn udp() -> std::sync::MutexGuard<'static, SimpleUdp> {
    UDP.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Name the Network Port object that owns the socket `setup_udp()` binds.
pub fn set_network_port_instance(network_port_instance: u32) {
    NETWORK_PORT_INSTANCE.store(network_port_instance, Ordering::SeqCst);
}

/// Bind the BACnet/IP socket on `port`. Prints the C++ helper's FYI / Error
/// line and returns false if the port cannot be bound.
pub fn setup_udp(port: u16) -> bool {
    let network_port_instance = NETWORK_PORT_INSTANCE.load(Ordering::SeqCst);
    if udp().connect(port).is_err() {
        println!("Error: Failed to bind UDP port {port} (Network Port {network_port_instance}).");
        return false;
    }
    BOUND_PORT.store(port, Ordering::SeqCst);
    println!("FYI: Listening for BACnet/IP on UDP port {port} (Network Port {network_port_instance}).");
    true
}

/// Close the socket.
pub fn shutdown_udp() {
    udp().disconnect();
    BOUND_PORT.store(0, Ordering::SeqCst);
}

// -----------------------------------------------------------------------------
// The primary IPv4 interface
// -----------------------------------------------------------------------------

/// The primary IPv4 interface's address and subnet mask, or `None`.
///
/// "Primary" is the interface the OS would route a packet to the internet
/// through: a UDP socket is "connected" to a public address (no packet is
/// sent - a UDP connect only asks the OS to pick a source address), and the
/// netmask is then read from the interface that owns that address. (The C++
/// helper takes the first non-loopback IPv4 adapter instead; on a host with
/// one network the two agree.) If no interface reports the address, a /24
/// mask is assumed. Looked up once and kept: the C++ helper asks the OS on
/// every broadcast, but the answer does not change while the example runs.
fn primary_ipv4() -> Option<([u8; 4], [u8; 4])> {
    static PRIMARY: OnceCell<Option<([u8; 4], [u8; 4])>> = OnceCell::new();
    *PRIMARY.get_or_init(|| {
        let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        probe.connect(("8.8.8.8", 80)).ok()?;
        let address = match probe.local_addr().ok()?.ip() {
            std::net::IpAddr::V4(address) => address,
            std::net::IpAddr::V6(_) => return None,
        };
        if address.is_unspecified() || address.is_loopback() {
            return None;
        }
        let mut netmask = Ipv4Addr::new(255, 255, 255, 0);
        if let Ok(interfaces) = if_addrs::get_if_addrs() {
            for interface in interfaces {
                if let if_addrs::IfAddr::V4(v4) = interface.addr {
                    if v4.ip == address {
                        netmask = v4.netmask;
                    }
                }
            }
        }
        Some((address.octets(), netmask.octets()))
    })
}

/// Fill `ip_address` / `subnet_mask` with the primary IPv4 interface's
/// addressing (what the Network Port object reports). Returns false, leaving
/// both untouched, if there is none.
pub fn get_local_ipv4(ip_address: &mut [u8; 4], subnet_mask: &mut [u8; 4]) -> bool {
    match primary_ipv4() {
        Some((address, netmask)) => {
            *ip_address = address;
            *subnet_mask = netmask;
            true
        }
        None => false,
    }
}

/// The local subnet broadcast of the primary IPv4 interface, ip | ~mask -
/// the network the Network Port is on. The limited broadcast
/// 255.255.255.255 if there is no interface (the C++ helper's fallback).
fn local_broadcast_ipv4() -> [u8; 4] {
    match primary_ipv4() {
        Some((address, netmask)) => {
            let mut broadcast = [0u8; 4];
            for octet in 0..4 {
                broadcast[octet] = address[octet] | !netmask[octet];
            }
            broadcast
        }
        None => [255, 255, 255, 255],
    }
}

// -----------------------------------------------------------------------------
// The three common callbacks
// -----------------------------------------------------------------------------

/// The stack calls this to RECEIVE a BACnet message. Pull one datagram off
/// the socket; if one arrived, copy it into the stack's buffer and report
/// who sent it as a 6-octet connection string (IP[4] + port[2], big-endian).
/// Returning 0 means "nothing to process this tick".
extern "C" fn on_receive_message(
    message: *mut u8,
    max_message_length: u16,
    source_connection_string: *mut u8,
    source_connection_string_length: *mut u8,
    _destination_connection_string: *mut u8,
    _destination_connection_string_length: *mut u8,
    max_connection_string_length: u8,
    network_port_instance: *mut u32,
) -> u16 {
    catch_unwind(|| {
        if max_connection_string_length < 6 || BOUND_PORT.load(Ordering::SeqCst) == 0 {
            return 0;
        }
        // SAFETY: the stack supplies a writable buffer of max_message_length
        // bytes and the out-parameters for the duration of this call.
        let buffer = unsafe { std::slice::from_raw_parts_mut(message, max_message_length as usize) };
        let Some((length, from_ip, from_port)) = udp().receive(buffer) else {
            return 0; // nothing waiting this tick
        };
        let instance = NETWORK_PORT_INSTANCE.load(Ordering::SeqCst);
        let octets = from_ip.octets();
        // A BACnet/IP broadcast reaches only the bound UDP port, so a tool on
        // this host on another port would never hear the answer to its Who-Is.
        // Remember the last such peer; the send callback also unicasts to it.
        if from_port != BOUND_PORT.load(Ordering::SeqCst) {
            *PEER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((from_ip, from_port));
        }
        println!(
            "RX {length} bytes from {from_ip}:{from_port} (Network Port {instance}) - {}",
            summarize_bacnet_frame(&buffer[..length])
        );
        unsafe {
            let source = std::slice::from_raw_parts_mut(source_connection_string, 6);
            source[..4].copy_from_slice(&octets);
            source[4] = (from_port >> 8) as u8;
            source[5] = (from_port & 0xFF) as u8;
            *source_connection_string_length = 6;
            // Which Network Port object the datagram arrived on: this
            // device's one.
            *network_port_instance = instance;
        }
        length as u16
    })
    .unwrap_or(0)
}

/// The stack calls this to SEND a BACnet message to a connection string
/// (IP[4] + port[2]), unicast or broadcast alike (the socket has broadcast
/// enabled). The C++ helper's rules:
///   - No connection string (null / length 0): the stack means "broadcast on
///     this data link" - send to the local subnet broadcast on the bound
///     port (C++ `common/` 3.2.0).
///   - 1..5 octets: not a BACnet/IP address - refused (return 0).
///   - `broadcast` = true with THIS socket's own address: the stack means
///     "this subnet" (stack issue #3933) - send to the local subnet
///     broadcast (C++ `common/` 3.4.0). Every other address is sent to as
///     given.
///
/// THE RETURN IS A FLAG, NOT A COUNT - the stack only tests it against zero.
extern "C" fn on_send_message(
    message: *const u8,
    message_length: u16,
    connection_string: *const u8,
    connection_string_length: u8,
    network_port_instance: u32,
    broadcast: bool,
) -> u16 {
    catch_unwind(|| {
        let bound_port = BOUND_PORT.load(Ordering::SeqCst);
        if bound_port == 0 || network_port_instance != NETWORK_PORT_INSTANCE.load(Ordering::SeqCst) {
            return 0; // not a port this device has a socket for
        }
        let mut is_broadcast = broadcast;
        let stringless = connection_string.is_null() || connection_string_length == 0;
        let (to_ip, to_port) = if connection_string.is_null() || connection_string_length == 0 {
            is_broadcast = true;
            (local_broadcast_ipv4(), bound_port)
        } else if connection_string_length < 6 {
            return 0;
        } else {
            // SAFETY: the stack guarantees connection_string_length octets.
            let octets = unsafe { std::slice::from_raw_parts(connection_string, 6) };
            let mut ip = [octets[0], octets[1], octets[2], octets[3]];
            let port = ((octets[4] as u16) << 8) | octets[5] as u16;
            if broadcast && port == bound_port {
                if let Some((own_ip, _)) = primary_ipv4() {
                    if ip == own_ip {
                        // A broadcast addressed to this socket itself: the
                        // stack means this subnet (see above).
                        ip = local_broadcast_ipv4();
                    }
                }
            }
            (ip, port)
        };
        // SAFETY: the stack guarantees message_length readable octets.
        let frame = unsafe { std::slice::from_raw_parts(message, message_length as usize) };
        let destination = Ipv4Addr::from(to_ip);
        let sent = udp().send(destination, to_port, frame);
        println!(
            "TX {sent} bytes to {destination}:{to_port}{} (Network Port {network_port_instance}) - {}",
            if is_broadcast { " (broadcast)" } else { "" },
            summarize_bacnet_frame(frame)
        );
        // Stack 6.x (1e7dffe2b) leaves the address of a broadcast it chooses
        // itself (the I-Am answering a Who-Is, I-Have, I-Am-Router-To-Network,
        // Network-Number-Is) to the host, and it went to the subnet broadcast
        // above. That reaches only the bound UDP port, so also send the same
        // frame unicast to the last peer that was on another port.
        if stringless {
            let peer = *PEER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some((peer_ip, peer_port)) = peer {
                let peer_sent = udp().send(peer_ip, peer_port, frame);
                println!(
                    "TX {peer_sent} bytes to {peer_ip}:{peer_port} (peer on another port) (Network Port {network_port_instance}) - {}",
                    summarize_bacnet_frame(frame)
                );
            }
        }
        sent as u16
    })
    .unwrap_or(0)
}

/// The current time as CASBACnetTime: int64 seconds since the UNIX epoch.
extern "C" fn on_get_system_time() -> i64 {
    catch_unwind(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or(0)
    })
    .unwrap_or(0)
}

/// Register the receive / send / system-time callbacks. Call once, after the
/// CAS BACnet Stack has loaded and before `BACnetStack_AddDevice`.
pub fn register_common_callbacks() -> bool {
    bacnet::BACnetStack_RegisterCallbackReceiveMessageForPort(Some(on_receive_message)).is_ok()
        && bacnet::BACnetStack_RegisterCallbackSendMessageForPort(Some(on_send_message)).is_ok()
        && bacnet::BACnetStack_RegisterCallbackGetSystemTime(Some(on_get_system_time)).is_ok()
}

/// Broadcast an unsolicited I-Am announcing this device - every example sends
/// one on start-up. Targets the LOCAL subnet broadcast (the device's own
/// network, ip | ~mask) on the bound port rather than the global
/// 255.255.255.255 / network 0xFFFF.
pub fn send_i_am(device_instance: u32) -> bool {
    let broadcast = local_broadcast_ipv4();
    let port = BOUND_PORT.load(Ordering::SeqCst);
    let connection_string: [u8; 6] =
        [broadcast[0], broadcast[1], broadcast[2], broadcast[3], (port >> 8) as u8, (port & 0xFF) as u8];
    bacnet::BACnetStack_SendIAm(
        device_instance,
        connection_string.as_ptr(),
        6,
        NETWORK_PORT_INSTANCE.load(Ordering::SeqCst),
        true, // broadcast
        0,    // destinationNetwork: the local network only
        std::ptr::null(),
        0,
    )
    .unwrap_or(false)
}

// -----------------------------------------------------------------------------
// Version, help and the command line
// -----------------------------------------------------------------------------

/// Whether main() has loaded the CAS BACnet Stack. Until it has, no binding
/// may be called: the stack's Rust adapter opens the library only once, at its
/// first call, so a call before main() has chosen the file would fix the load
/// to the adapter's default path.
static STACK_LOADED: AtomicBool = AtomicBool::new(false);

/// Record that the CAS BACnet Stack library is loaded (main() calls this).
pub fn set_stack_loaded() {
    STACK_LOADED.store(true, Ordering::SeqCst);
}

/// The loaded CAS BACnet Stack's version, "major.minor.patch.build", or a note
/// that it is not loaded (--help / --version work without the library).
pub fn stack_version() -> String {
    if !STACK_LOADED.load(Ordering::SeqCst) {
        return "not loaded (the CAS BACnet Stack library was not found)".to_string();
    }
    format!(
        "{}.{}.{}.{}",
        bacnet::BACnetStack_GetAPIMajorVersion().unwrap_or(0),
        bacnet::BACnetStack_GetAPIMinorVersion().unwrap_or(0),
        bacnet::BACnetStack_GetAPIPatchVersion().unwrap_or(0),
        bacnet::BACnetStack_GetAPIBuildVersion().unwrap_or(0)
    )
}

/// The three version lines every example in the series prints: this example,
/// the CAS BACnet Stack it loaded, and this `common/`.
pub fn print_version(app_name: &str, app_version: &str) {
    println!("{app_name} v{app_version}");
    println!("CAS BACnet Stack version: {}", stack_version());
    println!("Common helper (common/) version: {COMMON_VERSION}");
}

/// The interactive commands (no version banner). See `poll_key()` for why a
/// key is followed by Enter on a terminal.
fn print_interactive_commands() {
    println!("Commands (on a terminal, press the key, then Enter):");
    println!("  h     - show this help (version + commands)");
    println!("  q     - quit");
    println!("  u     - increase Analog Input 1 by 1.1 (up)");
    println!("  d     - decrease Analog Input 1 by 1.1 (down)");
}

/// The 'h' command: the version banner, then the commands.
pub fn print_help(app_name: &str, app_version: &str) {
    print_version(app_name, app_version);
    print_interactive_commands();
}

/// Print `--help` (also `-h`, `/?`) or `--version` and return true when the
/// program should exit (with 0) without starting the device. Prints exactly
/// what 1.1.0 printed: `--deviceName` is not listed (see
/// `handle_help_and_version_args_with_options()`). Kept for an example that
/// does not read `--deviceName`; this one does, so it is unused here.
#[allow(dead_code)]
pub fn handle_help_and_version_args(arguments: &[String], app_name: &str, app_version: &str) -> bool {
    handle_help_and_version_args_with_options(arguments, app_name, app_version, false)
}

/// `handle_help_and_version_args()` with the optional help lines:
/// `show_device_name_cli_option` lists `--deviceName`, for an example that
/// reads it (`parse_device_name_arg()`; added in 1.2.0, the Rust edition of
/// the C++ `common/` 3.5.0 `showDeviceNameCliOption`).
pub fn handle_help_and_version_args_with_options(
    arguments: &[String],
    app_name: &str,
    app_version: &str,
    show_device_name_cli_option: bool,
) -> bool {
    for argument in arguments.iter().skip(1) {
        match argument.as_str() {
            "--help" | "-h" | "/?" => {
                print_version(app_name, app_version);
                println!();
                println!("Usage: <executable> [options]");
                println!();
                println!("Options:");
                println!("  --help, -h        Show this help and exit.");
                println!("  --version         Show version information and exit.");
                println!("  --deviceID <n>    BACnet device instance (0..4194302). Each example in");
                println!("                    this series has its own default so several can run on");
                println!("                    one subnet at once.");
                if show_device_name_cli_option {
                    println!("  --deviceName <text>");
                    println!(
                        "                    The Device object's Object_Name (1..{MAX_DEVICE_NAME_LENGTH} bytes, no"
                    );
                    println!("                    control characters). It must be unique across the BACnet");
                    println!("                    internetwork, so give every unit its own. Default: this");
                    println!("                    example's own name.");
                }
                println!("  --port <n>        BACnet/IP UDP port (1..65535). Default 47808 (0xBAC0).");
                println!("                    Use a non-default port to avoid clashing with another");
                println!("                    BACnet device already on 47808 on this host.");
                println!();
                print_interactive_commands();
                return true;
            }
            "--version" => {
                print_version(app_name, app_version);
                return true;
            }
            _ => {}
        }
    }
    false
}

/// A whole token of decimal digits only - "12abc", "", "-1" and overflow are
/// all rejected, so a typo is reported instead of silently becoming another
/// number.
fn parse_whole_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|character| character.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok()
}

/// `--port <n>` (1..65535). An invalid value prints a warning and the
/// default is used.
pub fn parse_port_arg(arguments: &[String], default_port: u16) -> u16 {
    for index in 1..arguments.len() {
        if index + 1 >= arguments.len() {
            break;
        }
        if arguments[index] == "--port" {
            match parse_whole_number(&arguments[index + 1]) {
                Some(port) if (1..=65535).contains(&port) => return port as u16,
                _ => println!(
                    "Warning: ignoring invalid --port \"{}\" (want 1..65535); using {default_port}.",
                    arguments[index + 1]
                ),
            }
        }
    }
    default_port
}

/// `--deviceID <n>` (0..4194302 - 4194303 is the "unconfigured" wildcard,
/// not a usable instance). An invalid value prints a warning and the default
/// is used.
pub fn parse_device_id_arg(arguments: &[String], default_device_id: u32) -> u32 {
    for index in 1..arguments.len() {
        if index + 1 >= arguments.len() {
            break;
        }
        if arguments[index] == "--deviceID" {
            match parse_whole_number(&arguments[index + 1]) {
                Some(device_id) if device_id < 4194303 => return device_id as u32,
                _ => println!(
                    "Warning: ignoring invalid --deviceID \"{}\" (want 0..4194302); using {default_device_id}.",
                    arguments[index + 1]
                ),
            }
        }
    }
    default_device_id
}

/// The longest Device Object_Name `--deviceName` accepts, in UTF-8 bytes.
pub const MAX_DEVICE_NAME_LENGTH: usize = 255;

/// `--deviceName <text>`: the Device object's Object_Name. Object_Name must be
/// unique across the BACnet internetwork (cl. 12.1.1.4, 12.11), so two units
/// that share a compile-time name are non-conformant the moment both are
/// installed; this makes it per-unit configurable at start-up, the way
/// `--deviceID` makes the instance configurable. Valid = 1..
/// `MAX_DEVICE_NAME_LENGTH` bytes of UTF-8 and no control characters (a name
/// must be printable); anything else prints a warning and the default is
/// used. The same rules as the C++ edition's `ParseDeviceNameArg()`.
pub fn parse_device_name_arg(arguments: &[String], default_device_name: &str) -> String {
    for index in 1..arguments.len() {
        if index + 1 >= arguments.len() {
            break;
        }
        if arguments[index] == "--deviceName" {
            let name = &arguments[index + 1];
            let printable = !name.is_empty()
                && name.len() <= MAX_DEVICE_NAME_LENGTH
                && !name.chars().any(|character| (character as u32) < 0x20 || character as u32 == 0x7F);
            if printable {
                return name.clone();
            }
            println!(
                "Warning: ignoring invalid --deviceName (want 1..{MAX_DEVICE_NAME_LENGTH} bytes, no control characters); using \"{default_device_name}\"."
            );
        }
    }
    default_device_name.to_string()
}

// -----------------------------------------------------------------------------
// Interactive keys
// -----------------------------------------------------------------------------

/// What a key press asks for (the C++ helper's `KeyCommand`, the subset
/// this example uses).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyCommand {
    None,
    Help,
    Quit,
    ArrowUp,
    ArrowDown,
}

/// The key reader: a background thread reads stdin one byte at a time and
/// hands each command to the main loop over a channel. It never touches the
/// stack.
static KEYS: Lazy<Mutex<mpsc::Receiver<KeyCommand>>> = Lazy::new(|| {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut escape = 0u8; // progress through ESC [ A / ESC [ B (arrow keys)
        for byte in std::io::stdin().lock().bytes() {
            let Ok(byte) = byte else { break };
            let command = match (escape, byte) {
                (0, 27) => {
                    escape = 1;
                    continue;
                }
                (1, b'[') => {
                    escape = 2;
                    continue;
                }
                (2, b'A') => KeyCommand::ArrowUp,
                (2, b'B') => KeyCommand::ArrowDown,
                (_, b'h' | b'H') => KeyCommand::Help,
                (_, b'q' | b'Q') => KeyCommand::Quit,
                (_, b'u' | b'U') => KeyCommand::ArrowUp,
                (_, b'd' | b'D') => KeyCommand::ArrowDown,
                _ => KeyCommand::None,
            };
            escape = 0;
            if command != KeyCommand::None && sender.send(command).is_err() {
                break; // the main loop has gone
            }
        }
        // stdin closed (EOF) or failed: no more keys; the device keeps running.
    });
    Mutex::new(receiver)
});

/// The next key command, or `KeyCommand::None` - never blocks.
///
/// DEVIATION FROM THE C++ HELPER: its `PollKey()` reads single raw key
/// presses (`_kbhit`/`_getch` on Windows, a raw-mode terminal on POSIX).
/// Rust's standard library cannot switch a terminal out of line mode, so on
/// a terminal a key arrives when Enter is pressed, and `u` / `d` stand in
/// for the up / down arrows (an arrow's ESC [ A / ESC [ B is still
/// understood where the terminal sends one). From a pipe - how the Wire
/// Tests drive it - each byte is a key, as in the C++ edition.
pub fn poll_key() -> KeyCommand {
    KEYS.lock()
        .map(|receiver| receiver.try_recv().unwrap_or(KeyCommand::None))
        .unwrap_or(KeyCommand::None)
}

/// Put the terminal back as it was. Nothing to restore here (the terminal
/// never leaves line mode); kept so `main()` reads like the C++ edition.
pub fn restore_input() {}

// -----------------------------------------------------------------------------
// One-line frame summary for the RX / TX console lines, e.g.
//   TX 25 bytes to 192.168.1.255:47808 (broadcast) (Network Port 1) - Unconfirmed: I-Am
// Same names as the C++ helper (ANSI/ASHRAE 135 cl. 21). The C++ helper also
// names the object and property of a ReadProperty / WriteProperty, and the
// DNET / DADR of a routed frame; this edition stops at the service.
// -----------------------------------------------------------------------------

const CONFIRMED_SERVICE_NAMES: [&str; 32] = [
    "AcknowledgeAlarm", "ConfirmedCOVNotification", "ConfirmedEventNotification",
    "GetAlarmSummary", "GetEnrollmentSummary", "SubscribeCOV", "AtomicReadFile",
    "AtomicWriteFile", "AddListElement", "RemoveListElement", "CreateObject",
    "DeleteObject", "ReadProperty", "ReadPropertyConditional", "ReadPropertyMultiple",
    "WriteProperty", "WritePropertyMultiple", "DeviceCommunicationControl",
    "ConfirmedPrivateTransfer", "ConfirmedTextMessage", "ReinitializeDevice",
    "VTOpen", "VTClose", "VTData", "Authenticate", "RequestKey", "ReadRange",
    "LifeSafetyOperation", "SubscribeCOVProperty", "GetEventInformation",
    "SubscribeCOVPropertyMultiple", "ConfirmedCOVNotificationMultiple",
];

const UNCONFIRMED_SERVICE_NAMES: [&str; 12] = [
    "I-Am", "I-Have", "UnconfirmedCOVNotification", "UnconfirmedEventNotification",
    "UnconfirmedPrivateTransfer", "UnconfirmedTextMessage", "TimeSynchronization",
    "Who-Has", "Who-Is", "UTCTimeSynchronization", "WriteGroup",
    "UnconfirmedCOVNotificationMultiple",
];

const REJECT_REASON_NAMES: [&str; 10] = [
    "other", "buffer-overflow", "inconsistent-parameters",
    "invalid-parameter-data-type", "invalid-tag", "missing-required-parameter",
    "parameter-out-of-range", "too-many-arguments", "undefined-enumeration",
    "unrecognized-service",
];

const ABORT_REASON_NAMES: [&str; 12] = [
    "other", "buffer-overflow", "invalid-apdu-in-this-state",
    "preempted-by-higher-priority-task", "segmentation-not-supported",
    "security-error", "insufficient-security", "window-size-out-of-range",
    "application-exceeded-reply-time", "out-of-resources", "tsm-timeout",
    "apdu-too-long",
];

fn named_or_number(label: &str, names: &[&str], number: Option<u8>, number_label: &str) -> String {
    match number {
        None => label.to_string(),
        Some(number) => match names.get(number as usize) {
            Some(name) => format!("{label}: {name}"),
            None => format!("{label}: {number_label}={number}"),
        },
    }
}

/// Describe a BACnet/IP frame (BVLC + NPDU + APDU) in one short line; "?"
/// when it is not one.
pub fn summarize_bacnet_frame(frame: &[u8]) -> String {
    if frame.len() < 4 || frame[0] != 0x81 {
        return "?".to_string();
    }
    let bvlc_function = frame[1];
    let mut offset = 4usize;
    match bvlc_function {
        0x0A | 0x0B => {}         // Original-Unicast-NPDU, Original-Broadcast-NPDU
        0x04 => offset += 6,      // Forwarded-NPDU carries the original source's B/IP address
        _ => return format!("BVLC function=0x{bvlc_function:02X}"),
    }
    if offset + 2 > frame.len() {
        return "?".to_string();
    }
    let control = frame[offset + 1];
    offset += 2;
    let has_destination = control & 0x20 != 0;
    if has_destination {
        if offset + 3 > frame.len() {
            return "?".to_string();
        }
        offset += 3 + frame[offset + 2] as usize;
    }
    if control & 0x08 != 0 {
        // source specifier
        if offset + 3 > frame.len() {
            return "?".to_string();
        }
        offset += 3 + frame[offset + 2] as usize;
    }
    if has_destination {
        offset += 1; // hop count
    }
    if offset >= frame.len() {
        return "?".to_string();
    }
    if control & 0x80 != 0 {
        return format!("Network-Layer-Message: type={}", frame[offset]);
    }
    let at = |index: usize| frame.get(index).copied();
    let pdu_type = frame[offset] >> 4;
    let segmented = frame[offset] & 0x08 != 0;
    match pdu_type {
        0 => named_or_number(
            "ConfirmedRequest",
            &CONFIRMED_SERVICE_NAMES,
            at(offset + if segmented { 5 } else { 3 }),
            "service",
        ),
        1 => named_or_number("Unconfirmed", &UNCONFIRMED_SERVICE_NAMES, at(offset + 1), "service"),
        2 => named_or_number("SimpleACK", &CONFIRMED_SERVICE_NAMES, at(offset + 2), "service"),
        3 => named_or_number(
            "ComplexACK",
            &CONFIRMED_SERVICE_NAMES,
            at(offset + if segmented { 4 } else { 2 }),
            "service",
        ),
        4 => "SegmentACK".to_string(),
        5 => named_or_number("Error", &CONFIRMED_SERVICE_NAMES, at(offset + 2), "service"),
        6 => named_or_number("Reject", &REJECT_REASON_NAMES, at(offset + 2), "reason"),
        7 => named_or_number("Abort", &ABORT_REASON_NAMES, at(offset + 2), "reason"),
        _ => "?".to_string(),
    }
}
