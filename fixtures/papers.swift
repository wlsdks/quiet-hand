// An app with four papers open: "Front" before "Behind", "Below" exactly under that, and "Small", which
// like a dialog is never the main window. What the menu saves is the paper whose window is the key one.
import AppKit

var saved: [String: Int] = ["Front": 0, "Behind": 0, "Below": 0, "Small": 0]
func tell() { try! JSONEncoder().encode(saved).write(to: URL(fileURLWithPath: ProcessInfo.processInfo.environment["STATE"]!), options: .atomic) }
final class Paper: NSWindow {
  override var canBecomeMain: Bool { title != "Small" }
  // A key goes to the key window as well, whatever part of it has the focus.
  override func sendEvent(_ event: NSEvent) { if event.type == .keyDown, event.keyCode == 53 { saved[title, default: 0] += 100; tell() }; super.sendEvent(event) }
  @objc func savePaper(_: Any?) { saved[title, default: 0] += 1; tell() }
}
final class App: NSObject, NSApplicationDelegate {
  var papers: [Paper] = []
  func applicationDidFinishLaunching(_: Notification) {
    for (nth, name) in ["Front", "Behind", "Below", "Small"].enumerated() {
      let paper = Paper(contentRect: NSRect(x: 0, y: 0, width: 260, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
      paper.title = name; paper.isReleasedWhenClosed = false
      let field = NSTextField(string: ""); field.frame = NSRect(x: 20, y: 60, width: 200, height: 24); field.setAccessibilityLabel("Text of \(name)")
      paper.contentView!.addSubview(field)
      let button = NSButton(title: nth == 0 ? "Remove all" : "Add to \(name)", target: nil, action: nil); button.frame = NSRect(x: 20, y: 20, width: 200, height: 28)
      paper.contentView!.addSubview(button)
      paper.setFrameOrigin(NSPoint(x: NSScreen.main!.frame.maxX - 200 - CGFloat([0, 1, 1, 2][nth]) * 30, y: 100 + CGFloat([0, 1, 1, 2][nth]) * 40)); paper.orderBack(nil)
      papers.append(paper)
    }
    let bar = NSMenu(), first = NSMenuItem(), file = NSMenuItem(), menu = NSMenu(title: "File"), windows = NSMenuItem(), all = NSMenu(title: "Window")
    first.submenu = NSMenu(title: "Papers"); file.submenu = menu; windows.submenu = all
    menu.addItem(NSMenuItem(title: "Save paper", action: #selector(Paper.savePaper(_:)), keyEquivalent: ""))
    for paper in papers { let entry = NSMenuItem(title: paper.title, action: #selector(NSWindow.makeKeyAndOrderFront(_:)), keyEquivalent: ""); entry.target = paper; all.addItem(entry) }
    for item in [first, file, windows] { bar.addItem(item) }
    NSApp.mainMenu = bar
    tell()
  }
}
let app = NSApplication.shared, delegate = App(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
