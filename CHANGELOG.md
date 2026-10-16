# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-10-16

A faithful Rust port of the Profile-functional
[BACnetProfileExample-B-SS-CPP](https://github.com/chipkin/BACnetProfileExample-B-SS-CPP)
v1.3.0: the readings follow a sensor Simulation, a broken sensor is reported the
BACnet way, and the C++ edition's Wire Tests run against this program unchanged.

### Added

- **The sensor Simulation** (`src/main.rs` section 2,
  `sensor_simulation_tick()`): Analog Input 1 ramps 18.0 .. 26.0 C at 0.5 C a
  second, Binary Input 1 toggles every 3 s, Multi-State Input 1 steps
  1 -> 2 -> 3 -> 1 every 4 s. Outside the BACnet Surface, labelled as
  Simulation in the README.
- **Failure Mode - a broken sensor.** Analog Input 1 `Reliability` (optional,
  now enabled and served) reads `open-loop` while the simulated wire is broken,
  and the stack sets the FAULT bit of `Status_Flags` from it; the reading
  freezes. The wire breaks only through the test-only hook
  `CAS_EXAMPLE_TEST_SENSOR_FAULT_FILE` (an environment variable naming a file:
  broken while the file exists), as in the C++ edition.
- **Wire Tests**: `tests/` copied unchanged from the C++ edition (discovery,
  sensing, failure modes) and `wiretest/` 0.7.0 vendored byte-identical. Run
  with `--exe target/release/BACnetExampleBSS`. Verified on Windows: 3 runs in
  a row, 36/36 checks each.
- `TODO.md`: the stack's Rust adapter defect this example works around.

### Changed

- **Stack Pin `ec60c718` -> `64b2cfac5`** (`6.x`, CAS BACnet Stack 6.0.23).
- **The stack's adapter is used in place, never copied.** The vendored, edited
  copy of the Rust adapter (`src/cas_bacnet_stack/`) is gone. `src/main.rs`
  compiles `submodules/cas-bacnet-stack/adapters/rust/cas_bacnet_stack_adapters.rs`
  in place (`#[path]` module), and the stack library is loaded from
  `submodules/cas-bacnet-stack/bin/`, where it is built - no copy next to the
  executable. A library that cannot be loaded makes the adapter panic, so
  `load_bacnet_functions()` finds and opens it before any binding is touched,
  marked as a workaround (adapter defect
  [cas-bacnet-stack#3970](https://github.com/chipkin/cas-bacnet-stack/issues/3970),
  TODO.md).
- **A release ships the app without the stack library** (owner ruling
  2026-10-16). At start-up, before any stack call, the example looks for the
  library in `CAS_BACNET_STACK_LIBRARY_PATH` (if set), then the folder that
  holds the executable, then - in a development checkout only -
  `submodules/cas-bacnet-stack/bin/` found by walking up from the executable.
  If none has it, it prints the series' message (`ERROR: This example cannot
  run without the CAS BACnet Stack library.`, the missing file name, every
  folder searched, and where to license the stack) to stderr and exits with
  code 1 - never a panic. `--help` and `--version` work without it. No path is
  fixed at compile time. A library that is present but cannot be loaded gets
  its own `ERROR:` message, exit 1.
- **The executable is `BACnetExampleBSS`**, the C++ edition's name
  (`[[bin]]` in `Cargo.toml`).
- Start-up follows the C++ `main()` step for step: load the stack, `--help` /
  `--version` before the socket, the three-line version banner,
  `FYI: Listening for BACnet/IP on UDP port ...`, the start-up I-Am to the
  local subnet broadcast, then `ready`; every frame in or out prints an `RX` /
  `TX` line.
- Command line as in the C++ edition: an invalid `--port` / `--deviceID` prints
  a warning and the default is used (it used to stop the program), and unknown
  arguments are ignored.
- Interactive keys read stdin byte by byte: `h`, `q`, `u`, `d` (on a terminal,
  key then Enter); a `q` written to a pipe quits at once, so the Wire Tests stop
  the example cleanly.
- Errors print to stdout with the C++ edition's wording.
- `common/` 1.1.0 (see `src/common/CHANGELOG.md`); new dependency `if-addrs`
  (the primary interface's real subnet mask).
- Protocol_Revision 30 (from the stack at the pin).
- `.gitignore` covers every stack binary name; `release.yml` builds the stack
  only to compile and test, runs the Wire Tests on Linux, and publishes the
  executable, metrics and docs but never a `CASBACnetStack*` library or
  `.node` file (the package step and a guard step in the release job check
  it). It runs the packaged executable without the library and requires the
  missing-library message's first line and exit code 1.
- README, TUTORIAL, AGENTS.md, docs/PICS.md and docs/objects.json rewritten
  for the above.

## [1.0.2] - unreleased

### Changed

- **Device renamed from the series' colour placeholder "Rainbow" to "Chipkin
  Example B-SS"** so devices from different examples in the series are
  distinguishable from each other on the same BACnet network - every example
  previously announced the identical Object_Name "Rainbow", which made two
  examples on one subnet indistinguishable by name. Sub-object names are
  unchanged. `docs/colour-table.md` (series root) updated to match.
  APP_VERSION bumped 1.0.1 -> 1.0.2.

## [1.0.1] - 2026-09-22

### Fixed

- `Application_Software_Version` (12) and `Firmware_Revision` (44) were
  hardcoded `"1.0.0"` constants that never tracked reality - the same class
  of bug just found and fixed in the sibling C++ example
  (BACnetProfileExample-B-SCHUB-CPP) by someone reading a real device with
  CAS BACnet Explorer and noticing the reported version didn't match the
  running build. `Application_Software_Version` now reads `APP_VERSION`
  directly (the same constant `--version`'s own banner uses - one source of
  truth, can't drift again). `Firmware_Revision` is now built once at
  start-up, in `main()` right after the native library loads, from the CAS
  BACnet Stack's own `BACnetStack_GetAPIMajorVersion`/`MinorVersion`/
  `PatchVersion`/`BuildVersion` - the same four calls
  `cas_example_helper::print_version` already uses for the start-up banner -
  and stored in `STATE.firmware_revision` (the existing
  `once_cell`-backed `Mutex<DeviceState>` pattern already used for
  start-up-resolved fields like the Network Port's IP addressing).
  `Firmware_Revision` was never meant to be this example's own version; it
  names the platform underneath the app.

## [1.0.0] - 2026-09-16

### Added

- The **first B-SS (Smart Sensor) Rust implementation** in this example
  series, and the **first Rust example in the series overall** - ported from
  [BACnetProfileExample-B-SS-CPP](https://github.com/chipkin/BACnetProfileExample-B-SS-CPP)
  (same device model, same object/property split between "app" and "stack",
  same section layout) with the documentation skeleton carried over from the
  C#/Python editions. The binding mechanism is new to this series in one
  specific way: `libloading`-based lazy symbol resolution plus free-standing
  `extern "C" fn` callbacks reading from a shared `Mutex`-guarded static,
  because Rust's `BACnetStack_RegisterCallbackGetProperty*` bindings take
  plain function pointers, not closures - see `src/common/CHANGELOG.md` for
  the full list of what that changes.
- The complete B-SS example application (`src/main.rs`): device 389001
  ("Rainbow"), the series' three read-only input objects (Analog Input
  "Bronze", Binary Input "Emerald", Multi-State Input "Hot Pink") plus the
  required Network Port ("Vermilion"), DS-RP-B (ReadProperty), DM-DDB-B /
  DM-DOB-B (Who-Is/I-Am, Who-Has/I-Have), unsolicited I-Am on start-up,
  series-standard CLI (`--help`/`--version`/`--deviceID`/`--port`, hand-rolled
  - no `clap` dependency) and interactive commands (`h`/`q`/`up`/`down`, via a
  line-buffered background-thread reader - a documented simplification from
  the other editions' raw single-keypress polling, since Rust's standard
  library has no portable non-blocking single-keypress read; see
  TUTORIAL.md). There are no `Set*` callbacks and no
  `SERVICES_SUPPORTED_WRITE_PROPERTY` enable anywhere - this device is
  read-only end to end, matching the B-SS profile boundary.
- Every `Get*Property` callback and every transport callback wrapped in
  `std::panic::catch_unwind`, returning the "no opinion"/"nothing sent" value
  on a caught panic rather than letting it unwind across the `extern "C"`
  boundary into the native stack (undefined behavior otherwise). This
  example's own build is, as far as this project is aware, **the first
  automated CI compilation gate the Rust adapter has ever had** - see
  `src/cas_bacnet_stack/README.md` and AGENTS.md; treat any future change to
  the vendored adapter files as unverified again until this (or another) CI
  re-checks it.
- Vendored Rust `src/common/` v1.0.0: `simple_udp.rs` (written from scratch -
  no transport helper exists in the stack's `adapters/rust/` to vendor),
  `cas_example_helper.rs` (transport callbacks + the 6-byte IPv4 connection
  string, I-Am, local-IP discovery via a UDP-connect probe with an assumed
  `/24` netmask, CLI helpers), `constants.rs` (the **complete** set of BACnet
  enumeration values this example needs - the Rust adapter defines none of
  its own, unlike the C#/Python adapters), `device_state.rs` (new: the
  `once_cell::sync::Lazy<Mutex<DeviceState>>` static every callback reads
  from - no equivalent file in the other editions, made necessary by Rust's
  function-pointer-only callback registration). See `src/common/CHANGELOG.md`
  for the full list of what targeting the `submodules/cas-bacnet-stack` `6.x`
  branch's Rust adapter means.
- `src/cas_bacnet_stack/` - the vendored Rust FFI adapter
  (`cas_bacnet_stack_adapters.rs`, 14,000+ generated lines;
  `property_buffer_helper.rs`, vendored for parity but unused by this
  read-only example), copied (not referenced) from
  `submodules/cas-bacnet-stack/adapters/rust/`, with one deliberate
  hand-edit: `load_library()` now resolves
  `CASBACnetStack_x64_Release{.dll,.so,.dylib}` next to the running
  executable instead of the generated default's `./bin/CASBACnetStack_x64_Debug`
  (a Debug-named DLL under a working-directory-relative path that does not
  match this example's Release-only build/ship convention) - see
  `src/cas_bacnet_stack/README.md`.
- Repository scaffold: CAS BACnet Stack submodule
  (`submodules/cas-bacnet-stack`, tracking `6.x`, pinned at commit
  `ec60c71801aad076a46c0ec783c5566a6cd0f3a0` - the same commit the C#/Python
  siblings are pinned at), CC0-1.0 licence, README, TUTORIAL, `docs/PICS.md` +
  `docs/objects.json` (identical content to the C++/C#/Python editions - same
  device model), AGENTS.md, `.github/workflows/release.yml` (native-library
  build + `cargo build --release` + smoke test + release-on-tag, adapted from
  the C# edition's workflow).

Verified locally: `cargo build --release` succeeds with **0 warnings, 0
errors** (one `#![allow(dead_code)]` in the vendored adapter file, documented
in place and in `src/cas_bacnet_stack/README.md` - the generated file's own
231 exports are a complete binding surface, of which this minimal example
calls roughly a dozen). The built binary, run with `--port 47834` next to the
native `CASBACnetStack_x64_Release.dll`, prints the version banner and the
"ready" line and stays up as a live BACnet/IP device until stopped.

Not yet exercised in this change: a live BACnet client session (Who-Is →
I-Am; ReadProperty of every required property; `State_Text[4]` erroring
`invalid-array-index`; WriteProperty rejection) - the local smoke test
confirms the device starts, binds its socket, and stays running, but this
change did not run a full client-side conformance pass. Follow
[TUTORIAL.md "Reviewing your device"](TUTORIAL.md#reviewing-your-device)
before relying on this as a certified-equivalent reference.
