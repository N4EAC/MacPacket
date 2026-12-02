import Foundation
import CoreAudio

@MainActor
final class PacketModel: ObservableObject {
    @Published var callsign = "N0CALL"
    @Published var ssid = 0
    @Published var baudMode = "VHF 1200 AFSK"
    @Published var portText = "8001"
    @Published var inputDevice: AudioDeviceID = 0
    @Published var outputDevice: AudioDeviceID = 0
    @Published var devices: [AudioDeviceInfo] = []
    @Published var running = false
    @Published var log: [String] = []
    @Published var queuedFrames = 0
    private let server = KISSServer()

    init() {
        server.onMessage = { [weak self] message in
            Task { @MainActor [weak self] in self?.append(message) }
        }
        server.onDataFrame = { [weak self] _ in
            Task { @MainActor [weak self] in self?.queuedFrames += 1 }
        }
        refreshAudio()
        append("Prototype initialized — no RF audio modem or PTT is active")
    }

    func refreshAudio() {
        devices = AudioDevices.discover()
        if !devices.contains(where: { $0.id == inputDevice && $0.hasInput }) {
            inputDevice = devices.first(where: \.hasInput)?.id ?? 0
        }
        if !devices.contains(where: { $0.id == outputDevice && $0.hasOutput }) {
            outputDevice = devices.first(where: \.hasOutput)?.id ?? 0
        }
    }

    func toggleServer() {
        if running {
            server.stop(); running = false
        } else {
            guard let port = UInt16(portText), port > 0 else { append("Invalid TCP port"); return }
            do { try server.start(port: port); running = true }
            catch { append("Cannot start KISS server: \(error)") }
        }
    }

    func clearLog() { log.removeAll() }
    private func append(_ text: String) {
        log.append("[\(Date().formatted(date: .omitted, time: .standard))] \(text)")
        if log.count > 1000 { log.removeFirst(log.count - 1000) }
    }
}
