# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Updated to CAS BACnet Stack 6.x `1cafa459` (6.4.0, 2026-12-25); no example code
  changed. The PICS Firmware Revision is now 6.4.0.0.
- **VeriBACnet project** refreshed on stack 6.4.0: 52 tests selected, was 43. The run on 2026-12-25 (VeriBACnet 0.22.0, unattended): 35 PASS, 17 SKIP, 0 FAIL.
  `tests/veribacnet/RESULTS.md` still describes an earlier run.

## [1.3.0] - 2026-12-09

### Added

- **DeviceCommunicationControl (DM-DCC-B), an extra B-SS does not require.**
  `src/main.rs` section 4 checks the optional password (empty = none required;
  the lengths, then every byte, the rule of the C++ edition's
  `PasswordMatches`) and accepts enable and disable-initiation; the service is
  enabled and the callback registered through the stack's Rust adapter. The
  README, PICS and VeriBACnet project files mark it "not required by B-SS".
- **`--dcc-password <string>`** sets that password at start-up (default empty:
  no password required). `--help` lists it, and the start-up says when a
  password is set.
- **`tests/dcc_test.py`** (copied from the C++ edition): a wrong or missing
  password is refused with `password-failure`, the deprecated `disable` with
  `service-request-denied`; disable-initiation and enable with the right
  password are accepted and the sensor keeps answering. Run by
  `run_wire_tests.py`; `configuration_test.py` now expects `--dcc-password` in
  `--help`.

### Changed

- Updated to CAS BACnet Stack 6.x `343774c8` (6.3.0, 2026-12-09). The PICS
  Firmware Revision is now 6.3.0.0, and the VeriBACnet project (device snapshot,
  EPICS and IUT description) is re-captured from the 6.3.0 build.
- The stack library is now found in the submodule's `dist/` folder, where 6.1.2's `cmake --install` puts it (it was `bin/`). The CI workflow, the run-time search and the build instructions all use `dist/`.
- **The stack is loaded with the adapter's own `load()`.** `load_bacnet_functions()`
  still finds the library in the same order (`CAS_BACNET_STACK_LIBRARY_PATH`, the
  executable's folder, the checkout's `submodules/cas-bacnet-stack/dist/`) and
  points the adapter at it, but no longer opens it itself first: the stack's Rust
  adapter now returns a library it cannot open as an error instead of panicking.
  A library that is found but cannot be opened prints
  `Error: failed to load the CAS BACnet Stack: ...`, the same line as the other
  editions.
- **Links to the stack documentation on bacnetstack.com:** the profile and BIBB
  pages, building the examples and presets, the new-device checklist, serving
  property values, the property callbacks, the callback types, the Network Port
  and the `BACnetStack_Tick()` lifecycle. The README's "What is BACnet?" now
  points to the BACnet primer.
- **The profile example table** links each profile to its bacnetstack.com page,
  and names the stack issues blocked examples wait on without linking them.
- **README sections in the series order.** The intro no longer tells the port's
  history; "How the Rust binding differs" is now part of Build (the binding
  notes at the top of `src/main.rs` moved there); "Run a release" is part of
  Run; Prerequisites has Windows and Linux parts; the note about the old
  MSBuild build is gone; the options table says this port has no `--xml`.
- **Shorter comments in `src/main.rs`:** the property callback section explains
  the `error_code` argument and the stack's fallback in a few lines and links
  the tutorial; the section headers say what each section does; the `ok()`
  helper says that it treats a missing symbol like a `false` from the stack.
  History notes and references to internal stack files are gone.
- **Plain words instead of undefined terms** ("Simulation", "BACnet Surface",
  "Failure Mode", "Peer", "Profile Function", "lore-bearing", "Stack Pin"); the
  README defines the Wire Tests.
- **TUTORIAL.md** lists what the Network Port and `Reliability` need you to
  serve.
- **`tests/discovery_test.py`** describes its three named Network Port reads
  instead of citing issue numbers, in its comments and check messages.
- **TODO.md** no longer has a section about an internal test tool or the
  fixed adapter defect, and names a stack issue without a link the reader
  cannot open.
- CI: the checkout no longer leaves the access token in `.git/config`
  (`persist-credentials: false`). The Wire Tests step's comment no longer uses
  internal terms, and the header points to the README's "Run" section (it
  pointed to "Run a release", which moved).
- docs/PICS.md gives Firmware Revision 6.1.2.0, the stack this example is built
  on.

### Fixed

- `get_property_unsigned_integer` no longer has a branch for the Network Port's
  `APDU_Length`: the stack answers it for a BACnet/IP port and never asks.
- `return_character_string` cuts a too-long string to `max_element_count - 1`
  bytes: the stack refuses a string that fills its whole buffer.
- `src/main.rs` and TUTORIAL.md said a missed `Object_Name` reads back as
  `"undefined"` (and TUTORIAL.md that a missed `Present_Value` reads back as
  `value-not-initialized`); with this stack they read back as
  `"Object <type>,<instance>"` and `read-access-denied`.
- **The VeriBACnet project matches this build again**, so its 7.1.1 and 7.1.3
  pass (they failed). The device snapshot is re-captured; the EPICS and IUT
  description give Firmware_Revision 6.1.2.0 (they had 6.0.23.0), and the EPICS
  lists the Network Port's BBMD_Accept_FD_Registrations,
  BBMD_Broadcast_Distribution_Table and BBMD_Foreign_Device_Table, which stack
  6.1.2 lists on every BACnet/IP port it can make a BBMD (Table 12-71.3,
  footnote 4).

## [1.2.1] - 2026-11-02

Built on CAS BACnet Stack 6.x (`1e7dffe2b`).

### Changed

- **Updated to CAS BACnet Stack 6.x `1e7dffe2b`.** The README and PICS name the
  new version. In this stack a router's BACnet/IP port no longer acts on its own
  broadcast looped back by the host (cas-bacnet-stack#4604); this sensor is not a
  router, and still hears its own start-up I-Am, which is harmless.
- **A BACnet client on the same computer still hears the device's I-Am and
  I-Have** (`src/common/cas_example_helper.rs`). This stack version leaves the address of a
  broadcast it chooses itself, such as the I-Am that answers a Who-Is, to the
  application, and the example sends it to the local subnet broadcast address.
  That reaches only the device's own UDP port, so the example also sends the same
  frame as a unicast to the last client that wrote to it from another UDP port.
- **README:** the profile example table is the same in every example. The five
  blocked examples (B-ACC, B-AACC, B-AS, B-ACCR, B-DAP) name the stack issue they
  wait on, and B-LSC is no longer marked in progress.

## [1.2.0] - 2026-10-27

Built on CAS BACnet Stack 6.x (`69b6249f`).

### Added

- **`--deviceName <text>`** sets the Device's Object_Name at start-up, like
  `--deviceID` sets its instance (ASHRAE 135-2024 cl. 12.1.1.3, 12.1.1.4).
  Object_Name must be unique on the internetwork, so two units could not share
  the compile-time name. The default is unchanged (`Chipkin Example B-SS`). A name
  must be 1..255 bytes with no control characters, otherwise the example warns and
  keeps the default. The name is not writable over the network. Documented in the
  README, PICS and TUTORIAL.
- **Wire Test** `tests/configuration_test.py` checks `--deviceID` and `--deviceName`
  over Who-Is, ReadProperty and Who-Has, and that `--help` lists exactly the
  options the example reads.

### Changed

- **Updated to CAS BACnet Stack 6.x `69b6249f`.** No change to `src/main.rs`.
- **Wire Tests default to this example's own build and port.** `--exe` defaults to
  `target/release/BACnetExampleBSS` (`.exe` on Windows) and `--port` to 47825, so
  `python tests/run_wire_tests.py` alone runs them.
- **PICS** now cites the CAS BACnet Stack's property profiles for the
  objects-and-properties tables.

### Fixed

- **PICS: Database_Revision is 5**, not 0. The stack adds one per object created at
  start-up (cl. 12.11): the Device and its four objects.

### Compatibility

- **The stack library is built with the stack's CMake presets.** The stack no
  longer ships Visual Studio or Linux makefile projects. On Windows use
  `cmake --preset windows-x64-dll`, `cmake --build --preset windows-x64-dll-release`
  and `cmake --install build-windows-x64-dll --config Release` (the `-vs2022`
  presets for Visual Studio 2022); on Linux use `linux-x64-release-shared`. The
  install step puts the library in the submodule's `bin/`, where the example
  looks for it. CMake is now a prerequisite. See the README.
- Rust 1.70 or later with Cargo. On Windows the MSVC toolchain is used, with
  Visual Studio Build Tools to build the stack library.

## [1.1.0] - 2026-10-16

Built on CAS BACnet Stack 6.x (`64b2cfac`, 6.0.23). This is the first tagged
release; it includes everything from the earlier 1.0.x development builds.

The sensor performs the B-SS Profile Function (ANSI/ASHRAE 135-2024 Annex L.4.5,
"Ability to provide values for any of its BACnet objects upon request") with live
readings and a failure mode, matching the C++ example 1.3.0.

### Added

- **First Rust B-SS (Smart Sensor) example** for the CAS BACnet Stack. It has a
  Device (instance 389001), Analog Input 1, Binary Input 1, Multi-State Input 1
  and Network Port 1; ReadProperty, Who-Is / I-Am and Who-Has / I-Have; an
  unsolicited I-Am at start-up; options `--help`, `--version`, `--deviceID` and
  `--port`; and interactive commands (`h`, `q`, `up`, `down`). The device is
  read-only: WriteProperty is rejected. Property callbacks catch panics rather
  than letting them cross into the native stack.
- **Sensor simulation.** Once a second Analog Input 1 ramps between 18.0 and 26.0
  C in 0.5 C steps, Binary Input 1 toggles every 3 s and Multi-State Input 1 steps
  1, 2, 3 every 4 s.
- **Analog Input 1 `Reliability`** reads `open-loop` while a simulated sensor wire
  is broken, and the FAULT bit of `Status_Flags` follows (cl. 12.2.7, 12.2.9).
- **Wire Tests** under `tests/` (discovery, sensing, failure modes), run against
  `target/release/BACnetExampleBSS`.
- **Missing-library error.** If the stack library cannot be found, the example
  prints a clear message (the file name, every folder searched, where to license
  the stack) and exits with code 1 instead of panicking. The library is looked up
  in `CAS_BACNET_STACK_LIBRARY_PATH`, next to the executable, then in
  `submodules/cas-bacnet-stack/bin/` in a development checkout. `--help` and
  `--version` work without it.
- `TODO.md` records a defect in the stack's Rust adapter that this example works
  around.
- README, TUTORIAL and PICS (`docs/PICS.md`).

### Changed

- **Protocol_Revision 30** and **segmentation supported**, from the stack.
- **The Device is named "Chipkin Example B-SS"** (was "Rainbow") so examples on
  the same network can be told apart.
- **The stack's Rust adapter is compiled in place** from the submodule; no edited
  copy is vendored.
- **Releases ship the application without the stack library.** The executable is
  named `BACnetExampleBSS`.
- Start-up and command line match the C++ example: the version banner, the
  listening port, the start-up I-Am, RX / TX console lines, and a warning with the
  default used for an invalid `--port` or `--deviceID` (unknown arguments are
  ignored).
- Interactive keys are read byte by byte; on a terminal press the key then Enter.
- `common/` 1.1.0 (see `src/common/CHANGELOG.md`); new dependency `if-addrs` for
  the primary interface's real subnet mask.

### Fixed

- **`Application_Software_Version` and `Firmware_Revision` were stale.** The first
  now follows the example's version, the second is built from the running stack's
  version.
