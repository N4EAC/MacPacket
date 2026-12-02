# MacPacket development status

The active implementation is Rust/egui in `src/`. The SwiftUI prototype in
`Sources/` remains as reference and is not the current application.

Delivered in 0.2: separately executed Dire Wolf modem integration; KISS TCP
bridge with TX submission gate and bounded queues; 300–38400 bps presets and
custom AFSK/G3RUH configuration; live opt-in audio metrics, FFT and waveform;
AX.25 monitor/capture; saved profile; serial RTS/DTR and Hamlib PTT setup;
rigctld supervision, frequency/mode control and readback; local app bundle;
protocol, transport, dummy-rig and offline DSP tests.

Remaining acceptance work:

- Over-air MacWinlink ↔ RMS sessions with DigiRig and named radios.
- Independent reference recordings and other-TNC interoperability at each rate.
- Audio calibration, sample-clock drift and noisy-channel performance tests.
- Physical PTT hardware watchdog and verified radio-specific recovery behavior.
- Additional modem engines / historical waveforms and wider hardware validation.
- Multiple radio channels, virtual serial KISS and full AX.25 link analysis.
- Developer ID signing, notarization, and binary builds for older macOS releases.

Do not interpret a rate preset or a clean synthetic WAV pass as proof of RF
compatibility. Match modulation, bandwidth, radio data path and remote modem.
