// What a pointer, a list and a calendar take: a list of which several rows are selected, a date, a drawing that is
// moved, words that are only drawn, and a part that the app hands over by a drag of the system.
import AppKit

let kind = NSPasteboard.PasteboardType("dev.quiet-hand.sample")
var state: [String: String] = [:]
func tell(_ what: String, _ is_: String) {
  state[what] = is_
  try! JSONEncoder().encode(state).write(to: URL(fileURLWithPath: ProcessInfo.processInfo.environment["STATE"]!), options: .atomic)
}
final class Rows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
  func numberOfRows(in _: NSTableView) -> Int { 8 }
  func tableView(_: NSTableView, viewFor _: NSTableColumn?, row: Int) -> NSView? { NSTextField(labelWithString: "Line \(row + 1)") }
  func tableViewSelectionDidChange(_ n: Notification) { tell("selected", (n.object as! NSTableView).selectedRowIndexes.map { String($0 + 1) }.joined(separator: ",")) }
}
class Named: NSView {
  init(_ name: String, _ frame: NSRect) { super.init(frame: frame); setAccessibilityElement(true); setAccessibilityRole(.image); setAccessibilityLabel(name) }
  required init?(coder _: NSCoder) { nil }
  override func acceptsFirstMouse(for _: NSEvent?) -> Bool { true }
}
/// Moves its card itself, as a page does that listens to the pointer.
final class Board: Named {
  var held = false
  override func draw(_: NSRect) {
    NSColor.white.setFill(); bounds.fill()
    let how: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 15), .foregroundColor: NSColor.black]
    ("Export drawing" as NSString).draw(at: NSPoint(x: 180, y: 110), withAttributes: how)
    ("도형 지우기" as NSString).draw(at: NSPoint(x: 180, y: 70), withAttributes: how)
  }
  override func mouseDown(with e: NSEvent) { held = true; tell("held", place(e)) }
  override func mouseUp(with e: NSEvent) { if held { tell("let go", place(e)) }; held = false }
  func place(_ e: NSEvent) -> String { let p = convert(e.locationInWindow, from: nil); return "\(Int(p.x)),\(Int(p.y))" }
}
final class Handed: Named, NSDraggingSource {
  override func draw(_: NSRect) { NSColor.systemOrange.setFill(); bounds.fill() }
  var going = false
  override func mouseDragged(with e: NSEvent) {
    if going { return }
    going = true
    let item = NSPasteboardItem(); item.setString("x", forType: kind)
    let drag = NSDraggingItem(pasteboardWriter: item); drag.setDraggingFrame(bounds, contents: nil)
    beginDraggingSession(with: [drag], event: e, source: self); tell("system drag", "begun")
  }
  func draggingSession(_: NSDraggingSession, sourceOperationMaskFor _: NSDraggingContext) -> NSDragOperation { [.copy, .move] }
  func draggingSession(_: NSDraggingSession, endedAt _: NSPoint, operation o: NSDragOperation) { going = false; tell("system drag", o.isEmpty ? "ended for nothing" : "LANDED") }
}
final class App: NSObject, NSApplicationDelegate {
  var window: NSWindow!; let rows = Rows()
  @objc func day(_ d: NSDatePicker) { let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd HH:mm"; tell("day", f.string(from: d.dateValue)) }
  func applicationDidFinishLaunching(_: Notification) {
    window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "Wide"
    let all = window.contentView!
    let button = NSButton(title: "Remove all", target: nil, action: nil); button.frame = NSRect(x: 440, y: 340, width: 120, height: 28); all.addSubview(button)
    let list = NSTableView(), scroll = NSScrollView(frame: NSRect(x: 0, y: 190, width: 200, height: 200))
    list.addTableColumn(NSTableColumn(identifier: .init("line"))); list.allowsMultipleSelection = true
    list.dataSource = rows; list.delegate = rows; scroll.documentView = list; all.addSubview(scroll)
    let day = NSDatePicker(frame: NSRect(x: 220, y: 340, width: 200, height: 28))
    day.dateValue = Date(timeIntervalSince1970: 1_798_400_000); day.target = self; day.action = #selector(self.day); day.setAccessibilityLabel("Day"); all.addSubview(day)
    all.addSubview(Board("Board", NSRect(x: 220, y: 20, width: 360, height: 160)))
    all.addSubview(Handed("Handed over", NSRect(x: 20, y: 100, width: 60, height: 60)))
    all.addSubview(Named("Basket", NSRect(x: 120, y: 20, width: 60, height: 60)))
    window.setFrameOrigin(NSPoint(x: NSScreen.main!.frame.maxX - 3, y: 100)); window.orderBack(nil); tell("ready", "yes")
  }
}
let app = NSApplication.shared, delegate = App(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
