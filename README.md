# Mac Packet — Beta

**Created by Eduardo ([N4EAC](https://github.com/N4EAC)).**

Mac Packet is a macOS AX.25 packet-radio modem application for MacWinlink,
with a compact Rust/egui interface, KISS TCP connectivity, audio telemetry,
DigiRig serial PTT, and optional Hamlib radio control.

**Beta release: v0.2.0-beta.1.** Hardware and over-air interoperability
validation is still in progress.

![Mac Packet dashboard showing RF profile, packet throughput, receive spectrum and transport status](Docs/images/overview.png)

## Download and install

Download the **standalone ZIP** or **DMG** from the
[beta release](https://github.com/N4EAC/MacPacket/releases/tag/v0.2.0-beta.1).
Both contain the same self-contained app, including Dire Wolf, Hamlib rigctld,
and their non-system runtime libraries. No Homebrew or Rust installation is
required to run it.

- **Apple Silicon (arm64) only; macOS 27.2 or later** for this binary release.
- **DMG:** open the disk image, drag MacPacket to Applications, then eject it.
- **ZIP:** extract it and move MacPacket.app to Applications.
- This beta is ad-hoc signed and **not Apple notarized**. macOS may block first
  launch; use **System Settings → Privacy & Security → Open Anyway** if you
  trust this download. Security settings do not need to be disabled.
- Allow microphone access when requested to receive or monitor radio audio.
- `SHA256SUMS.txt` accompanies the downloads. Verify with `shasum -a 256`.

## What it is based on

Mac Packet's application, UI, KISS bridge, configuration, and telemetry were
created by **Eduardo / N4EAC**. Its DSP modem engine is
[Dire Wolf 1.8](https://github.com/wb2osz/direwolf), by John Langner, WB2OSZ,
and contributors. Dire Wolf performs modulation/demodulation and AX.25 frame
checking as a separate process; Mac Packet manages it and provides the desktop
interface and monitored KISS connection.

Optional CAT and rig PTT use [Hamlib 4.7.2](https://github.com/Hamlib/Hamlib).
The desktop interface uses [egui/eframe](https://github.com/emilk/egui), audio
capture uses [CPAL](https://github.com/RustAudio/cpal), and spectrum processing
uses [RustFFT](https://github.com/ejmahler/RustFFT). The bundled native backend
also uses PortAudio, HIDAPI, and libusb. See [third-party credits](THIRD_PARTY.md)
for versions, licenses, and corresponding-source information.

MacWinlink supplies the AX.25 connected session and Winlink message handling.
Mac Packet supplies the packet modem and KISS transport. This is an independent
project, with no claim of endorsement by Winlink or these upstream projects.

A Rust/egui macOS application for AX.25 packet radio and MacWinlink. It
supervises a separately executable Dire Wolf DSP backend and exposes a
monitored KISS TCP interface. The original SwiftUI integration prototype is
retained in `Sources/` for reference; `cargo` builds the current application.

## Run the built app

Open **dist/MacPacket.app**. The local Apple Silicon bundle includes the modem
engine, Hamlib rigctld and their runtime libraries. It is ad-hoc signed and not Apple notarized. No Homebrew installation is
needed to run this bundle. This local build targets this Mac (macOS 27.2+);
its minimum OS follows the installed backend/library binaries. Rebuild with
dependencies targeting your intended OS before distributing to older Macs.

1. In the **Modem** tab, enter your station callsign and choose the gateway's
   RF modulation/rate. The same RF profile selector is available on Overview;
   stop the station before changing it, then click Start again. Choose the radio interface's receive and transmit audio
   devices; a DigiRig usually appears as a USB audio device.
   System default is resolved to the current macOS input/output names at
   startup. Select the DigiRig devices explicitly when using a radio; the
   system defaults may be the built-in microphone and speakers.
2. Choose VOX, serial RTS/DTR, or Hamlib PTT. For DigiRig serial PTT, select its
   actual `/dev/cu.*` serial interface and the line appropriate to its cable.
   Do not assign the same serial port to competing CAT and PTT owners.
3. Click **Start**. Check **Log** for device/configuration
   errors and wait for **ONLINE**. TX is enabled on Start unless **Inhibit TX** is checked.
4. In MacWinlink, open **Settings → Connection → Packet**, set **Interface**
   to **KISS over TCP**, host **127.0.0.1**, port **8001**, **Radio Port 0**.
   Match its Air Data Rate / AX.25 timing to your RF profile. The modem's
   waveform rate is selected in MacPacket, not by the TCP port or serial speed.
5. Use **Inhibit TX** next to Start to block packet transmission when needed.
   Clear it to allow the Packet session in MacWinlink to transmit. MacWinlink implements the
   AX.25 connected link and Winlink messaging; MacPacket passes raw AX.25 frames.

MacWinlink's installed UI was inspected to confirm the KISS over TCP option.
A real MacWinlink-to-RMS radio session has **not** been verified.

## Modems and rate scope

| Profile | Modulation | Offline encode/decode | Hardware requirement |
|---|---|---|---|
| 300 bps | 1600/1800 Hz AFSK | Passed at 48 kHz | Suitable HF SSB audio path |
| 1200 bps | Bell 202 AFSK | Passed at 48 kHz | Ordinary compatible VHF FM audio path |
| 2400 bps | V.26B QPSK / MFJ alternative | Passed at 48 kHz | Matching QPSK modem at the other end |
| 4800 bps | V.27 8PSK | Passed at 48 kHz | Matching modem and sufficient audio bandwidth |
| 9600 bps | G3RUH scrambled baseband | Passed at 48 kHz | Flat/baseband radio data connection |
| 19200 bps | G3RUH, experimental | Passed at 96 kHz | Wider baseband path and matching modem |
| 38400 bps | G3RUH, experimental | Passed at 192 kHz | Wide baseband path and 192 kHz interface |
| Custom | AFSK or G3RUH | Not individually verified | Explicit compatible modulation and rate |
| External TNC | Any rate the external KISS TNC supports | Transport tested | External modem owns DSP, audio, PTT |

Custom rates are 100–40000 bps, excluding Dire Wolf's reserved 39998/39999
values. Custom AFSK tone frequencies must be 300–5000 Hz. At least three audio
samples per bit are required by this app's validation. Devices must actually
support the selected sample rate; the backend reports failures in Log.

This is **not universal support for every historical or proprietary modem**.
A bit rate does not uniquely identify a radio waveform. Higher rates and a
DigiRig voice-audio cable do not imply a compatible wideband radio data path.
VARA, ARDOP, PACTOR, 2400-bps AFSK variants, and every vendor-specific packet
format are not implemented by these presets. Use a compatible external KISS
backend for additional packet modulations. No rate autonegotiation is claimed.

## UI and telemetry

The default window is 980 × 700 with monospaced text and compact tabs. Radio and
PTT serial devices are discovered automatically and refreshed every two seconds;
missing saved devices remain marked unavailable until reconnected. Both modem
executables are bundled and selected automatically; no executable paths are shown.


- Station dashboard: RX and submitted TX counters/bytes, payload throughput,
  connected client count, transport errors, rejected TX and event loss.
- Packet monitor: AX.25 source/destination, SSID, digipeater path, control-frame
  type, text/hex inspection, filters, frozen view and bounded capture export.
- Audio lab: actual input RMS/peak in dBFS, clipped-sample counter, native
  monitor sample rate, 1024-point Hann FFT and latest waveform. Monitoring is
  opt-in and uses the selected input's first channel. Select the same input
  as the modem; monitor rate can differ from modem rate.
- Rig control: rigctld connection, frequency/mode/bandwidth and supported PTT
  readback, frequency/mode commands, unkey, optional managed rigctld process.
- Station setup: callsign, modulation, custom rates/tones, sample rate, audio
  devices, serial inventory, PTT polarity, TX delay/tail and CSMA parameters.
- Log: backend stdout/stderr, connection lifecycle, generated config,
  log export and configuration validation. Saved profile is JSON and never
  persists TX enable.

KISS does not contain signal strength, SNR, DCD, RF power, FCS, or confirmation
that a submitted frame went over the air. These values are not synthesized.
FCS checking is delegated to Dire Wolf (`FIX_BITS 0` disables bit repair).
I-frame control/PID interpretation depends on the connection's AX.25 modulo;
raw numbered-frame bytes are retained without claiming full link decoding.

Packet capture keeps 5000 frames, the log keeps 2000 lines, each socket's
outbound queue is bounded to 256 KiB, and eight clients are accepted. Slow
clients are disconnected. UI event loss is counted; exports contain retained
frames, not guaranteed complete captures. Capture/log exports go to Downloads.

## DigiRig + Hamlib

In the **Radio** tab, select a named radio model from the searchable dropdown,
choose its discovered CAT serial device and baud, then **Start radio control**.
The bundled rigctld binds to `127.0.0.1:4532`. Its catalog contains all 312 models
reported by the bundled Hamlib version. You can also connect to an existing
rigctld server on loopback. Model **1** is a dummy rig, suitable for
hardware-free UI testing; it is the default and does not address a radio.

For Hamlib-controlled PTT, select **Hamlib rigctld** in the Modem tab before
starting the modem. Dire Wolf uses Hamlib NET rigctl model 2 to contact the
same server. Radio-specific support for mode changes and PTT readback varies.
MacWinlink can also control the radio; avoid two applications simultaneously
changing frequency/mode or owning PTT.

Valid KISS timing and duplex settings are applied even while TX is disabled;
only packet-data submissions are blocked by Inhibit TX. Log records received
control values and reports unsupported SetHardware requests.

TX enable is a **submission gate**, not a hard RF inhibit: frames already
accepted into the backend cannot be recalled. STOP terminates the managed
backend and requests Hamlib unkey if connected. In external-TNC mode STOP
only closes this bridge; it does not stop that external TNC or its other
clients. There is no hardware PTT watchdog or arbitrary-radio fail-safe.

The bridge and the locally built modified Dire Wolf KISS server bind to
loopback. An externally selected stock Dire Wolf may listen on all network
interfaces. Its private backend port bypasses the bridge's TX gate for direct
clients; do not treat the gate as an authentication boundary.

## Build from source

Requires Rust, Python 3, Xcode command-line tools, and (for rebuilding the DSP
engine) CMake, PortAudio, hidapi and Hamlib. Example Homebrew dependencies:

```sh
brew install cmake portaudio hidapi hamlib
scripts/build-app.sh
```

For development, `cargo run --locked` uses `.runtime/bin/direwolf` when present.
`scripts/build-engine.sh` downloads a SHA-256-verified Dire Wolf 1.8 source
archive, changes its macOS IPv4 KISS bind address to loopback and builds locally.
`scripts/bundle-macos.py` copies non-system dylibs into the app and rewrites
references. Before distributing, collect dependency notices and sources, then
re-bundle and package:

```sh
cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-darwin > .runtime/release-metadata.json
python3 scripts/collect-release-dependencies.py
python3 scripts/bundle-macos.py
python3 scripts/package-release.py
```

Backend licensing/source notes are in `THIRD_PARTY.md`.
The Rust toolchain used for this build is isolated in `.runtime/toolchain`;
the build script discovers it if Rust isn't on PATH.

Profile: `~/Library/Application Support/MacPacket/profile.json`.
Override with `MACPACKET_PROFILE=/path/to/profile.json` for isolated tests.
`macpacket --print-config` prints the current generated backend configuration.

## Validation

```sh
cargo test --locked
cargo clippy --all-targets -- -D warnings
python3 scripts/test-modems.py
```

Tests cover streaming KISS fragmentation/escaping/resynchronization and size
limits, AX.25 addresses/control frames, FCS reference vector, configuration
validation, FFT frequency/amplitude, TCP forwarding/TX gating/reconnect/restart,
and Hamlib tuning/mode/unkey with a dummy rig. Offline DSP tests generate and
decode clean WAV fixtures at all seven preset rates with no radio access.
These are software tests, not independent modem interoperability, noisy-channel
performance, or over-air certification. See `Docs/VALIDATION.md`.
