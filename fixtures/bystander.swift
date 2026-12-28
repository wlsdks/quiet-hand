// The window of another app that lies on the screen and takes what "wide" hands over. It tells what has landed in it.
import AppKit

final class Lap: NSView {
  override func draw(_: NSRect) { NSColor.systemGreen.setFill(); bounds.fill() }
  override func draggingEntered(_: NSDraggingInfo) -> NSDragOperation { .copy }
  override func performDragOperation(_: NSDraggingInfo) -> Bool { print("LANDED"); fflush(stdout); return true }
}
final class App: NSObject, NSApplicationDelegate {
  var window: NSWindow!
  func applicationDidFinishLaunching(_: Notification) {
    let top = NSScreen.screens[0].frame.height
    window = NSWindow(contentRect: NSRect(x: 0, y: top - 460, width: 240, height: 260), styleMask: [.borderless], backing: .buffered, defer: false)
    let lap = Lap(frame: window.contentView!.bounds); lap.registerForDraggedTypes([.init("dev.quiet-hand.sample")])
    window.contentView = lap; window.level = .floating; window.orderFrontRegardless(); print("ready"); fflush(stdout)
  }
}
let app = NSApplication.shared, delegate = App(); app.delegate = delegate; app.setActivationPolicy(.accessory); app.run()
