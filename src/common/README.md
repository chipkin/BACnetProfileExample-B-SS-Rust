# `common/` - shared example plumbing (Rust edition)

The helpers a Rust example in the BACnet profile example series shares - the
Rust edition of the C++ examples' `common/` (`CASExampleHelper`, `SimpleUDP`,
`CASBACnetStackExampleConstants.h`), following its 3.4.0 conventions.
**Vendored**: this directory is a *copy* in each example repo, not a published
crate - change it in one repo and you must sweep the same change to every Rust
sibling and bump `COMMON_VERSION` (in `cas_example_helper.rs`) with a
`CHANGELOG.md` entry (this directory). This is the only Rust example in the
series so far.

## Versioning

`COMMON_VERSION` in `cas_example_helper.rs`, changelog in
`src/common/CHANGELOG.md`. The Rust `common/` versions independently of the
C++/C#/Python/Go `common/` directories - same rules, separate lineage. This
copy is **1.2.0**.

## What's here

| File | What it is |
|---|---|
| `cas_example_helper.rs` | The one BACnet/IP socket (`setup_udp()`, `shutdown_udp()`, `set_network_port_instance()`), the receive / send / system-time callbacks (`register_common_callbacks()`; the 6-byte IPv4 connection string, port big-endian, is packed here once; the C++ helper's broadcast rules), `send_i_am()`, `get_local_ipv4()` (the primary interface's address and real subnet mask), the command line (`handle_help_and_version_args()` / `handle_help_and_version_args_with_options()`, `parse_port_arg()`, `parse_device_id_arg()`, `parse_device_name_arg()` for `--deviceName`), the console (`print_version()`, `print_help()`, the one-line `RX` / `TX` frame summary) and the keys (`poll_key()`). |
| `simple_udp.rs` | The UDP socket the application owns: bind, poll for inbound datagrams (non-blocking `recv_from`, no background thread), send. The stack never touches the socket - it pulls datagrams through the receive callback. |
| `device_state.rs` | The `once_cell::sync::Lazy<Mutex<DeviceState>>` static every `get_property_*` callback in `main.rs` reads from (sensor values, Reliability, IP addressing, device instance and Object_Name, Firmware_Revision). See its module doc. |
| `constants.rs` | The BACnet enumeration values the example needs, under the C++ edition's names (`OBJECT_TYPE_*`, `PROPERTY_IDENTIFIER_*`, `SERVICE_*`, ...). |

## How main.rs uses it

```rust
helper::handle_help_and_version_args(&arguments, APP_NAME, APP_VERSION); // exits on --help / --version
let port = helper::parse_port_arg(&arguments, 47808);
helper::set_network_port_instance(NETWORK_PORT_INSTANCE);
helper::setup_udp(port);
helper::get_local_ipv4(&mut ip_address, &mut ip_subnet_mask);
helper::register_common_callbacks();          // before AddDevice
// ... AddDevice, objects, services, properties ...
helper::send_i_am(device_instance);           // announce on start-up
loop {
    bacnet::BACnetStack_Tick();
    match helper::poll_key() { /* h, q, u, d */ }
}
```

There is no deferred-restart (`RequestRestart` / `RestartDue`) or `--xml`
frame dump here: B-SS implements neither DM-RD-B nor uses the dump.

## Why `extern "C" fn`, not closures

`BACnetStack_RegisterCallback*` takes `Option<extern "C" fn(...)>` - a plain,
non-capturing function pointer. The transport callbacks are therefore
free-standing items that reach the socket, the bound port and the Network Port
instance through module-level statics, the same pattern `device_state.rs`
documents for the property callbacks. Every one of them wraps its body in
`std::panic::catch_unwind` - see AGENTS.md.
