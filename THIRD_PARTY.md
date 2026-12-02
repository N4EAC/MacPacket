# Third-party credits and redistribution

Mac Packet was created by **Eduardo (N4EAC)**. The Rust application is MIT
licensed; see [LICENSE](LICENSE). Upstream components retain their own copyrights
and licenses. Mac Packet is an independent application built around these projects.

| Component | Bundled version | Purpose | License |
|---|---|---|---|
| [Dire Wolf](https://github.com/wb2osz/direwolf) | 1.8 | Separately executed packet DSP engine | GPL-2.0-or-later |
| [Hamlib](https://github.com/Hamlib/Hamlib) | 4.7.2 | rigctld radio control and libhamlib | GPL/LGPL; see component notices |
| [PortAudio](https://www.portaudio.com/) | 19.7.0 | Backend audio I/O | MIT |
| [HIDAPI](https://github.com/libusb/hidapi) | 0.15.0 | HID access | BSD-3-Clause alternative |
| [libusb](https://libusb.info/) | 1.0.30 | USB access | LGPL-2.1-or-later |
| [egui/eframe](https://github.com/emilk/egui) | 0.31.1 | Native desktop UI | MIT OR Apache-2.0 |
| [CPAL](https://github.com/RustAudio/cpal) | Cargo.lock | Rust audio capture | Apache-2.0 |
| [RustFFT](https://github.com/ejmahler/RustFFT) | Cargo.lock | Spectrum FFT | MIT OR Apache-2.0 |

Dire Wolf is copyright John Langner, WB2OSZ, and contributors. The bundled
Dire Wolf source is changed only to bind its macOS IPv4 KISS listener to
127.0.0.1. The original source archive and exact patch/build recipe are included
inside `MacPacket.app/Contents/Resources/BackendSource`. The recipe is also
published in [scripts/build-engine.sh](scripts/build-engine.sh).

The downloadable ZIP and DMG each contain the same app with:

- `Contents/Resources/Licenses`: native and Rust dependency notices, copyright
  statements, GPL/LGPL texts, and a machine-readable Rust dependency inventory.
- `Contents/Resources/DependencySource`: checksum-verified native source
  archives, installed Homebrew formula build recipes, and exact resolved Rust
  registry source packages, including platform/build dependencies.
- `Contents/Resources/BackendSource`: Dire Wolf source and its build recipe.

Hamlib, PortAudio, HIDAPI and libusb are unmodified upstream sources, built via
the included Homebrew recipes. Bundling changes their dylib load paths and
ad-hoc signatures. Libraries remain dynamically linked and replaceable; rebuild
instructions are supplied with the source archives. No proprietary signing key
is needed to rebuild and ad-hoc sign this beta.

Cargo.lock records exact Rust versions. The dependency inventory may include
build-time or platform-specific crates absent from the arm64 executable; its
license expressions do not replace the accompanying license texts. The app
bundle includes font notices from the egui default-font package as well.

Run `scripts/collect-release-dependencies.py` after generating Cargo metadata
(as described in the script) before packaging a redistributable release.
The project source is MIT licensed; this does not relicense bundled dependencies.
