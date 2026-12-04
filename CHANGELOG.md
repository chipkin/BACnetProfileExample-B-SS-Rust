# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Updated to CAS BACnet Stack 6.x `83e04a2d` (6.1.2, 2026-12-02).
- The stack library is now found in the submodule's `dist/` folder, where 6.1.2's `cmake --install` puts it (it was `bin/`). The CI workflow, the run-time search and the build instructions all use `dist/`.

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
