# Mac Packet v0.2.0-beta.1 — Beta

Created by **Eduardo (N4EAC)**.

First public beta of Mac Packet, a macOS AX.25 packet-radio modem for MacWinlink.
Built around the Dire Wolf 1.8 DSP engine, with a Rust/egui desktop interface
and optional Hamlib 4.7.2 radio control.

## Downloads

- **MacPacket-v0.2.0-beta.1-macOS-arm64.zip** — standalone app; extract and move to Applications.
- **MacPacket-v0.2.0-beta.1-macOS-arm64.dmg** — open and drag the app to Applications.
- **SHA256SUMS.txt** — SHA-256 checksums for both downloads.

Both packages contain the same self-contained app, bundled Dire Wolf, rigctld,
runtime libraries, third-party notices, and corresponding dependency sources.
Homebrew and Rust are not required to run it.

**Requirements: Apple Silicon (arm64), macOS 27.2 or later.** Intel Macs and
older macOS versions are not supported by these binary downloads.

The beta is ad-hoc signed and **not Apple notarized**. macOS may block the first
launch; use System Settings → Privacy & Security → Open Anyway if you trust
the download. Allow microphone access when requested for receiving audio.

## Included

- KISS TCP interface for MacWinlink at 127.0.0.1:8001, radio port 0.
- 300, 1200, 2400, 4800, 9600, 19200 and 38400 bps profiles; custom AFSK/G3RUH.
- DigiRig/USB audio selection and discovered serial RTS/DTR PTT devices.
- Optional Hamlib CAT/PTT with named-model dropdown and bundled rigctld.
- Compact monospaced UI, packet inspection/export, throughput, spectrum,
  waveform, audio-level metrics, and backend logs.
- Start enables TX unless Inhibit TX is checked.

## Beta limits and validation

All 18 protocol, configuration, audio and localhost integration tests passed.
Clean offline encode/decode round trips passed for all seven rate presets.
These tests do not establish independent hardware or over-air interoperability.
A real MacWinlink ↔ RMS radio session has not been verified. The 19200/38400 bps
profiles remain experimental; 9600 and faster require compatible flat/baseband
radio connections. RF profile is selected in Mac Packet; selecting a gateway
rate in MacWinlink does not automatically change the modem waveform.

Please report issues with macOS version, radio/interface, RF profile, and the
relevant Log output. Remove private callsigns, message content, or device details
before posting logs publicly.

See the [README](https://github.com/N4EAC/MacPacket#readme) for setup, screenshot,
modulation requirements, and upstream credits.
