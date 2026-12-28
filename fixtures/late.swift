// An app that does what it is asked and then answers badly: with an error, late, or not where it is pressed.
import AppKit

var done: [String: Int] = ["sent": 0, "confirmed": 0, "keyed": 0, "plain": 0, "under": 0, "over": 0]
func count(_ what: String) {
  if !what.isEmpty { done[what, default: 0] += 1 }
  try! JSONEncoder().encode(done).write(to: URL(fileURLWithPath: ProcessInfo.processInfo.environment["STATE"]!), options: .atomic)
}
final class Fails: NSButton {
  override func accessibilityPerformPress() -> Bool {
    count("sent")
    NSException(name: .genericException, reason: "after it was sent").raise()
    return true
  }
}
final class Late: NSTextField, NSTextFieldDelegate {
  override func accessibilityPerformConfirm() -> Bool { count("confirmed"); Thread.sleep(forTimeInterval: 0.6); return true }
  func control(_: NSControl, textView _: NSTextView, doCommandBy command: Selector) -> Bool {
    if command == #selector(NSResponder.insertNewline(_:)) { count("keyed"); return true }
    return false
  }
}
/// Drawn for a pointer alone: it has a name and no action.
final class Drawn: NSView {
  let what: String
  init(_ name: String, _ what: String, _ frame: NSRect) {
    self.what = what
    super.init(frame: frame)
    setAccessibilityElement(true); setAccessibilityRole(.image); setAccessibilityLabel(name)
  }
  required init?(coder: NSCoder) { nil }
  override func acceptsFirstMouse(for _: NSEvent?) -> Bool { true }
  override func mouseDown(with _: NSEvent) { count(what) }
}
/// A list of the old kind, whose rows say nothing about scrolling.
final class Rows: NSObject, NSTableViewDataSource {
  func numberOfRows(in _: NSTableView) -> Int { 200 }
  func tableView(_: NSTableView, objectValueFor _: NSTableColumn?, row: Int) -> Any? { "Line \(row + 1)" }
}
let rows = Rows()
final class App: NSObject, NSApplicationDelegate {
  var window: NSWindow!
  func applicationDidFinishLaunching(_: Notification) {
    window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "Late"
    let all = window.contentView!
    func put(_ view: NSView, _ name: String, _ y: Int) { view.frame = NSRect(x: 20, y: y, width: 160, height: 28); view.setAccessibilityLabel(name); all.addSubview(view) }
    put(NSButton(title: "Remove all", target: nil, action: nil), "Remove all", 20)
    put(Fails(title: "Send", target: nil, action: nil), "Send", 60)
    let field = Late(string: ""); field.delegate = field
    put(field, "Message", 100)
    all.addSubview(Drawn("Plain", "plain", NSRect(x: 200, y: 20, width: 100, height: 40)))
    all.addSubview(Drawn("Under", "under", NSRect(x: 200, y: 80, width: 100, height: 40)))
    all.addSubview(Drawn("Over", "over", NSRect(x: 200, y: 80, width: 100, height: 40)))
    let list = NSTableView(), scroll = NSScrollView(frame: NSRect(x: 200, y: 140, width: 180, height: 120))
    list.addTableColumn(NSTableColumn(identifier: .init("line"))); list.dataSource = rows
    scroll.documentView = list; scroll.hasVerticalScroller = true; all.addSubview(scroll)
    window.setFrameOrigin(NSPoint(x: NSScreen.main!.frame.maxX - 3, y: 100)); window.orderBack(nil)
    count("")
  }
}
let app = NSApplication.shared, delegate = App(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
