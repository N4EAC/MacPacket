import SwiftUI

struct ContentView: View {
    @EnvironmentObject var model: PacketModel

    var body: some View {
        NavigationSplitView {
            List {
                Label("Dashboard", systemImage: "waveform.path")
                Label("Packet monitor", systemImage: "text.alignleft")
                Label("Audio & radio", systemImage: "radio")
                Label("KISS TCP", systemImage: "network")
            }
            .navigationTitle("MacPacket")
        } detail: {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    HStack {
                        VStack(alignment: .leading) {
                            Text("MacPacket TNC").font(.largeTitle.bold())
                            Text("0.1 · KISS integration prototype · No RF modem connected")
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Text(model.running ? "KISS ONLINE" : "KISS OFFLINE")
                            .font(.caption.bold())
                            .foregroundStyle(model.running ? .green : .secondary)
                    }
                    GroupBox("Station and modem profile") {
                        HStack {
                            TextField("Callsign", text: $model.callsign)
                            Stepper("SSID \(model.ssid)", value: $model.ssid, in: 0...15)
                            Picker("Mode", selection: $model.baudMode) {
                                Text("VHF 1200 AFSK").tag("VHF 1200 AFSK")
                                Text("HF 300 AFSK (planned)").tag("HF 300 AFSK (planned)")
                                Text("VHF/UHF 9600 G3RUH (planned)").tag("VHF/UHF 9600 G3RUH (planned)")
                            }
                        }.padding(8)
                    }
                    GroupBox("Audio device configuration (discovery only)") {
                        VStack(alignment: .leading) {
                            HStack {
                                Picker("Input", selection: $model.inputDevice) {
                                    ForEach(model.devices.filter(\.hasInput)) { d in Text(d.name).tag(d.id) }
                                }
                                Picker("Output", selection: $model.outputDevice) {
                                    ForEach(model.devices.filter(\.hasOutput)) { d in Text(d.name).tag(d.id) }
                                }
                            }
                            HStack {
                                Button("Refresh devices") { model.refreshAudio() }
                                Spacer()
                                Text("Capture/playback is not enabled in v0.1")
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                        }.padding(8)
                    }
                    GroupBox("KISS TCP server") {
                        HStack {
                            Text("127.0.0.1:")
                            TextField("Port", text: $model.portText).frame(width: 85)
                                .disabled(model.running)
                            Button(model.running ? "Stop server" : "Start server") { model.toggleServer() }
                            Spacer()
                            Text("Frames queued: \(model.queuedFrames)")
                                .monospacedDigit().foregroundStyle(.secondary)
                        }.padding(8)
                    }
                    GroupBox("Packet / diagnostic monitor") {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text("KISS events and diagnostic messages")
                                    .font(.caption).foregroundStyle(.secondary)
                                Spacer()
                                Button("Clear") { model.clearLog() }
                            }
                            ScrollView {
                                LazyVStack(alignment: .leading, spacing: 5) {
                                    ForEach(Array(model.log.enumerated()), id: \.offset) { _, item in
                                        Text(item).font(.system(size: 12, design: .monospaced))
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                            .textSelection(.enabled)
                                    }
                                }
                            }
                            .frame(minHeight: 170)
                        }.padding(8)
                    }
                    Text("Safety: KISS TX data is never transmitted over RF in this build. CAT/PTT controls are not implemented.")
                        .font(.caption).foregroundStyle(.secondary)
                }.padding(24)
            }
        }
    }
}
