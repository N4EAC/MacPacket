# Validation — November 19, 2026

Local Apple Silicon build; Rust 1.100.0, egui/eframe 0.31.1,
Dire Wolf 1.8, Hamlib 4.7.2. No real radio was keyed for these tests.

## Automated checks

- 11 protocol/audio/configuration tests passed: all-byte KISS escaping at
  every split boundary, resynchronization, frame-size bounds, invalid escapes,
  malformed AX.25 addresses, UI/SABM and digipeater decoding, CRC-16/X.25
  reference value, configuration validation, deterministic byte-stream fuzzing,
  and FFT frequency/amplitude with a known 1500 Hz tone.
- Two integration tests passed using real loopback sockets: multi-client KISS
  forwarding, fragmented RX, default TX gate, enabled TX, rejected commands,
  channel filtering, timing commands, disarm on disconnect, no replay after
  reconnect, listener restart; and actual Hamlib dummy-rig connection,
  frequency/mode changes and PTT unkey/readback.
- `cargo clippy --offline --all-targets -- -D warnings` passed.
- Release build succeeded; local app bundle passed deep/strict ad-hoc code
  signature verification. Shared library references are relocated into the
  bundle, which includes the engine and rigctld.

## Offline DSP round trips

`scripts/test-modems.py` uses the actual compiled Dire Wolf `gen_packets`
and `atest` tools. A known AX.25 payload is encoded into a WAV, then decoded
with a minimum one-frame assertion and payload check. All passed:

| bps | audio sample rate |
|---:|---:|
| 300 | 48000 |
| 1200 | 48000 |
| 2400 (V.26B) | 48000 |
| 4800 | 48000 |
| 9600 | 48000 |
| 19200 | 96000 |
| 38400 | 192000 |

Reproducible artifacts/logs are generated in `.runtime/modem-tests/`.
These use the same modem implementation at both ends and clean synthetic
signals; they do not establish independent interoperability or RF performance.

## UI checks

- Opened the packaged egui station and visually inspected the dashboard and
  Hamlib page.
- Launched the bundled rigctld dummy rig from the UI; confirmed frequency,
  FM mode, bandwidth and idle PTT readback.
- Used Set frequency in the UI and observed 145.000000 MHz change to
  145.050000 MHz; stopped the dummy rig after testing.
- Inspected installed MacWinlink Settings → Connection → Packet and verified
  that its Interface menu offers KISS over TCP. Its active session transport
  was not changed and no Winlink messages were sent.

## Still requires equipment

DigiRig input/output identity, cable/PTT polarity, CAT model and serial baud;
actual audio permissions/capture on the chosen interface; radio gain and
frequency/mode behavior; independent modem and noisy-channel tests; real
MacWinlink ↔ RMS connection and message transfer; physical shutdown/unkey
behavior. 19200/38400 remain experimental despite clean-WAV success.

## Startup correction — November 20, 2026

The exported failure log identified `Input device name null`: the macOS
PortAudio backend does not fill omitted ADEVICE entries. Startup now resolves
System default via CoreAudio to explicit input/output names; unresolved names
cannot generate a backend configuration. Device-name resolution was verified
on this Mac without capturing audio. Live radio/audio startup remains untested.

The app supplies bundled symbols/tocalls data from its private runtime directory,
uses a short relative config filename, and waits for backend output readers
before displaying actual startup errors in the failure banner. The test suite
now has 15 passing tests, including unresolved-device rejection and a real
Dire Wolf launch with deliberately missing devices to verify error reporting.

## Compact controls and automatic TX — November 20, 2026

The UI now uses monospaced text, compact controls/tabs, and a 980 × 700 default
window. All 312 radio models reported by the bundled rigctld are present in the
compiled searchable catalog. Both executables resolve from the app bundle;
legacy saved executable paths are replaced on profile load. CAT and serial PTT
selectors discover /dev/cu.* devices and refresh every two seconds.

An isolated preview app was visually checked without opening audio or connecting
a radio: searched IC-705, selected Icom IC-705 [3085], inspected both serial
port dropdowns, confirmed the executable fields were removed, and toggled the
Inhibit TX checkbox. A popup close-on-search bug found during QA was corrected
and the search/selection flow was rechecked successfully.

All 18 tests passed. The additional localhost integration test verifies that
Start enables packet transmission by default, Inhibit TX blocks data, and TNC
configuration commands continue to pass while inhibited. Explicit startup
inhibition and disarm-on-backend-loss remain covered. No RF transmission occurred.

## Public beta packaging — December 2, 2026

Release: v0.2.0-beta.1, Apple Silicon arm64, macOS 27.2 or later.

- All 18 tests passed, including four localhost/dummy-rig integration tests.
  The restricted sandbox prevents socket binding; rerunning with localhost
  networking permitted passed. No physical radio was keyed.
- Clippy passed with warnings denied; optimized release build succeeded.
- All seven offline DSP encode/decode checks passed again.
- The app's deep/strict ad-hoc signature was verified. Every bundled native
  binary was checked for unresolved Homebrew or /usr/local library paths.
- The standalone ZIP passed CRC integrity checks and contains the app, both
  backend executables, runtime dylibs, dependency sources and license notices.
- The DMG passed hdiutil checksum verification; both packages contain the
  same self-contained application. SHA256SUMS.txt records artifact checksums.
- The dashboard screenshot in README was captured from an isolated, offline
  preview profile with audio monitoring stopped and no radio attached.

Hardware, RF, independent-modem interoperability, notarization, Intel builds,
and older macOS deployment targets remain outside this beta's validation.
