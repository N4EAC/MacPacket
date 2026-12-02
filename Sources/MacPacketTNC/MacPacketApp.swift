import SwiftUI

@main
struct MacPacketApp: App {
    @StateObject private var model = PacketModel()
    var body: some Scene {
        WindowGroup("MacPacket TNC") { ContentView().environmentObject(model) }
            .defaultSize(width: 980, height: 720)
    }
}
