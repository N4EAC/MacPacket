import Foundation

enum KISS {
    static let fend: UInt8 = 0xC0
    static let fesc: UInt8 = 0xDB
    static let tfend: UInt8 = 0xDC
    static let tfesc: UInt8 = 0xDD

    static func encode(_ payload: [UInt8], command: UInt8 = 0x00) -> Data {
        var bytes: [UInt8] = [fend]
        for byte in [command] + payload {
            switch byte {
            case fend: bytes += [fesc, tfend]
            case fesc: bytes += [fesc, tfesc]
            default: bytes.append(byte)
            }
        }
        bytes.append(fend)
        return Data(bytes)
    }
}

/// Per-client streaming parser. The first decoded byte is the KISS command/port nibble.
final class KISSParser {
    private var frame: [UInt8] = []
    private var escaped = false
    private var inside = false
    private let maxFrame = 4096

    func feed(_ data: Data) -> [[UInt8]] {
        var frames: [[UInt8]] = []
        for byte in data {
            if byte == KISS.fend {
                if inside && !frame.isEmpty && !escaped { frames.append(frame) }
                frame.removeAll(keepingCapacity: true)
                escaped = false
                inside = true
                continue
            }
            guard inside else { continue }
            if escaped {
                switch byte {
                case KISS.tfend: frame.append(KISS.fend)
                case KISS.tfesc: frame.append(KISS.fesc)
                default: frame.removeAll(); inside = false
                }
                escaped = false
            } else if byte == KISS.fesc {
                escaped = true
            } else {
                frame.append(byte)
            }
            if frame.count > maxFrame { frame.removeAll(); inside = false; escaped = false }
        }
        return frames
    }
}
