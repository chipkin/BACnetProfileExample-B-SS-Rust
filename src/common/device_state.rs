// SPDX-License-Identifier: CC0-1.0
// Public-domain example code (CC0) - see ../../LICENSE.

//! device_state.rs
//! =========================================================================
//! The device's mutable state, in one place - the Rust edition of the C++
//! `main.cpp`'s `g_*` globals.
//!
//! THIS IS THE SINGLE MOST IMPORTANT DESIGN POINT IN THIS EXAMPLE. The
//! `BACnetStack_RegisterCallbackGetProperty*` functions take
//! `Option<extern "C" fn(...)>` - plain, non-capturing function pointers,
//! not closures. A `Get*Property` callback therefore CANNOT close over any
//! `main()`-local variable; it can only read module-level state.
//!
//! So every piece of device state a callback needs (the sensors' live values
//! and Reliability, the Network Port's IP addressing, the configured device
//! instance, Object_Name and UDP port, the Firmware_Revision string) lives in
//! this one `once_cell::sync::Lazy<Mutex<DeviceState>>` static. Each callback in
//! `main.rs` locks it and reads; `main()` writes through the same lock (at
//! start-up, in the sensor Simulation, and from the interactive keys).
//!
//! A `std::sync::Mutex` is correct here because the CAS BACnet Stack is
//! single-threaded by contract - the callbacks run inside
//! `BACnetStack_Tick()` on the main loop's thread, and the main loop never
//! holds the lock across a stack call, so the lock is never contended. It
//! exists to satisfy Rust's `Sync` requirement for a `static`.
//! =========================================================================

use once_cell::sync::Lazy;
use std::sync::{Mutex, MutexGuard};

/// Everything a `Get*Property` callback (or `main()`) reads or writes after
/// start-up. Values fixed for the life of the process (the colour names, the
/// Multi-State Input's state count) are plain `const`s in `main.rs`.
pub struct DeviceState {
    /// The BACnet Device instance (`--deviceID`, default 389001).
    pub device_instance: u32,
    /// The Device's Object_Name (`--deviceName`, default `main.rs`'s
    /// `DEVICE_NAME`), set once in `main()` before the Device is readable.
    pub device_name: String,
    /// The BACnet/IP UDP port this device is listening on (`--port`).
    pub bacnet_ip_udp_port: u16,

    /// The sensor objects' live values. The callbacks only ever hand these
    /// back; the sensor Simulation (`main.rs` section 2) is the only thing
    /// that changes them. On a real device your hardware sampling does.
    pub analog_input_1_value: f32,       // degrees Celsius
    pub binary_input_1_value: u32,       // 0 = inactive, 1 = active
    pub multi_state_input_1_value: u32,  // 1..Number_Of_States
    /// Analog Input 1's Reliability (cl. 12.2.9): no-fault-detected (0)
    /// while healthy, open-loop (4) while the simulated wire is broken.
    pub analog_input_1_reliability: u32,

    /// BACnet/IP addressing the Network Port reports - filled in at start-up
    /// from the host's primary interface. The gateway is left unset
    /// (0.0.0.0) for this example.
    pub ip_address: [u8; 4],
    pub ip_subnet_mask: [u8; 4],
    pub ip_default_gateway: [u8; 4],

    /// The Device object's Firmware_Revision (property 44) - the CAS BACnet
    /// Stack's own version, set once in `main()` right after the stack loads.
    pub firmware_revision: String,
}

/// The one instance of device state, reachable from every free-standing
/// `extern "C" fn` callback as well as from `main()`.
pub static STATE: Lazy<Mutex<DeviceState>> = Lazy::new(|| {
    Mutex::new(DeviceState {
        device_instance: 389001,
        device_name: String::new(),
        bacnet_ip_udp_port: 47808,
        analog_input_1_value: 21.5,
        binary_input_1_value: 0,
        multi_state_input_1_value: 1,
        analog_input_1_reliability: 0, // no-fault-detected
        ip_address: [0, 0, 0, 0],
        ip_subnet_mask: [0, 0, 0, 0],
        ip_default_gateway: [0, 0, 0, 0],
        firmware_revision: String::new(),
    })
});

/// Lock the device state. A panic while it was held (caught by a callback's
/// `catch_unwind`) poisons the lock; the data is still valid, so carry on.
pub fn state() -> MutexGuard<'static, DeviceState> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
