// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "MacPacketTNC",
    platforms: [.macOS(.v13)],
    products: [.executable(name: "MacPacketTNC", targets: ["MacPacketTNC"])],
    targets: [.executableTarget(name: "MacPacketTNC", path: "Sources/MacPacketTNC")]
)
