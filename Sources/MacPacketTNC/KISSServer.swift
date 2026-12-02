import Foundation
import Network

/// Loopback-only KISS TCP endpoint. Received data frames are queued for a future modem.
final class KISSServer {
    private var listener: NWListener?
    private var clients: [UUID: NWConnection] = [:]
    private let queue = DispatchQueue(label: "macpacket.kiss.network")
    var onMessage: ((String) -> Void)?
    var onDataFrame: ((Data) -> Void)?

    func start(port: UInt16) throws {
        guard listener == nil else { return }
        guard let nwPort = NWEndpoint.Port(rawValue: port) else { throw ServerError.invalidPort }
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: nwPort)
        let newListener = try NWListener(using: parameters, on: nwPort)
        newListener.stateUpdateHandler = { [weak self] state in
            switch state {
            case .ready: self?.onMessage?("KISS TCP listening on 127.0.0.1:\(port)")
            case .failed(let error): self?.onMessage?("KISS listener failed: \(error)"); self?.stop()
            default: break
            }
        }
        newListener.newConnectionHandler = { [weak self] connection in self?.accept(connection) }
        listener = newListener
        newListener.start(queue: queue)
    }

    func stop() {
        listener?.cancel(); listener = nil
        clients.values.forEach { $0.cancel() }; clients.removeAll()
        onMessage?("KISS TCP stopped")
    }

    private func accept(_ connection: NWConnection) {
        let id = UUID()
        let parser = KISSParser()
        clients[id] = connection
        connection.stateUpdateHandler = { [weak self] state in
            if case .ready = state { self?.onMessage?("KISS client connected") }
            if case .failed = state { self?.remove(id) }
            if case .cancelled = state { self?.remove(id) }
        }
        connection.start(queue: queue)
        receive(connection, id: id, parser: parser)
    }

    private func receive(_ connection: NWConnection, id: UUID, parser: KISSParser) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 8192) { [weak self] data, _, complete, error in
            guard let self = self else { return }
            if let data = data {
                for frame in parser.feed(data) {
                    guard let command = frame.first else { continue }
                    let port = command >> 4
                    let kind = command & 0x0F
                    if kind == 0 {
                        let payload = Data(frame.dropFirst())
                        self.onMessage?("KISS RX: port \(port), \(payload.count) AX.25 bytes (queued only)")
                        self.onDataFrame?(payload)
                    } else {
                        self.onMessage?("KISS control: port \(port), command \(kind) (not applied)")
                    }
                }
            }
            if complete || error != nil { self.remove(id) }
            else { self.receive(connection, id: id, parser: parser) }
        }
    }

    private func remove(_ id: UUID) {
        clients.removeValue(forKey: id)?.cancel()
    }

    /// For future modem RX: send AX.25 bytes to every connected KISS client.
    func broadcastAX25(_ bytes: Data) {
        let frame = KISS.encode(Array(bytes))
        queue.async { [weak self] in
            self?.clients.values.forEach { $0.send(content: frame, completion: .contentProcessed { _ in }) }
        }
    }

    enum ServerError: Error { case invalidPort }
}
