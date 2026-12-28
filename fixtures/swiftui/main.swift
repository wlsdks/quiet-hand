import AppKit
import SwiftUI
struct State_: Codable { var tools = ["Drill", "Saw", "Level"]; var kind = "Hand tool"; var shared = false; var count = 0; var saved: [String]?; var feed = 0; var volume = 3.0; var amount = 2 }
final class Model: ObservableObject {
  @Published var s = State_() { didSet { write() } }
  func write() { try! JSONEncoder().encode(s).write(to: URL(fileURLWithPath: ProcessInfo.processInfo.environment["STATE"]!), options: .atomic) }
}
struct Main: View {
  @ObservedObject var m: Model
  @State var name = ""; @State var find = ""; @State var secret = "hunter2"; @State var asking = false; @State var note = ""
  var body: some View {
    VStack(alignment: .leading) {
      HStack { TextField("Name", text: $name); Button("Add") { if !name.isEmpty { m.s.tools.append(name) }; name = "" } }
      TextField("Find", text: $find)
      Picker("Kind", selection: $m.s.kind) { ForEach(["Hand tool", "Machine", "Material"], id: \.self) { Text($0) } }
      Toggle("Shared", isOn: $m.s.shared)
      SecureField("Secret", text: $secret)
      Text(m.s.count == 0 ? "Count me" : "Counted \(m.s.count)").onTapGesture { m.s.count += 1 }.accessibilityAddTraits(.isButton)
      HStack { Button("Remove all") { asking = true }; Button("Save") { save() }; Button("Send") {}.disabled(true) }
      List(m.s.tools.filter { find.isEmpty || $0.contains(find) }, id: \.self) { t in
        HStack { Text(t); Button("Remove \(t)") { m.s.tools.removeAll { $0 == t } } }
      }
      ScrollView { LazyVStack { ForEach(1..<100, id: \.self) { n in Text("Entry \(n)").onAppear { m.s.feed = max(m.s.feed, n) } } } }.frame(height: 60)
      Slider(value: $m.s.volume, in: 0...10, step: 1).accessibilityLabel("Volume")
      Stepper("Amount", value: $m.s.amount)
      Text(note)
    }.padding().frame(width: 600, height: 640)
      .sheet(isPresented: $asking) { VStack { Text("Remove every tool?"); Button("Cancel") { asking = false; note = "Kept" }; Button("Remove") { m.s.tools = []; asking = false } }.padding() }
      .onReceive(NotificationCenter.default.publisher(for: .init("save"))) { _ in save() }
  }
  func save() { m.s.saved = m.s.tools; note = "Saved \(m.s.tools.count)" }
}
final class App: NSObject, NSApplicationDelegate, NSMenuItemValidation {
  var window: NSWindow!; let m = Model()
  // As many Mac apps do: off unless this is the active app with a key window.
  func validateMenuItem(_ i: NSMenuItem) -> Bool { i.tag == 0 || i.tag == 1 && NSApp.isActive && NSApp.keyWindow != nil }
  @objc func clear() { m.s.tools = [] }
  @objc func save() { NotificationCenter.default.post(name: .init("save"), object: nil) }
  func applicationDidFinishLaunching(_ n: Notification) {
    m.write()
    let bar = NSMenu(), first = NSMenuItem(), file = NSMenuItem(), menu = NSMenu(title: "File")
    first.submenu = NSMenu(title: "Sample")
    let save = NSMenuItem(title: "Save tools", action: #selector(save), keyEquivalent: "s"); save.target = self
    menu.addItem(save)
    for (tag, name) in [(1, "Clear tools"), (2, "Never on")] { let i = NSMenuItem(title: name, action: #selector(clear), keyEquivalent: ""); i.target = self; i.tag = tag; menu.addItem(i) }
    file.submenu = menu; bar.addItem(first); bar.addItem(file); NSApp.mainMenu = bar
    window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 640), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "Sample"; window.contentView = NSHostingView(rootView: Main(m: m))
    window.setFrameOrigin(NSPoint(x: NSScreen.main!.frame.maxX - 3, y: 100)); window.orderBack(nil)
  }
}
let app = NSApplication.shared, delegate = App(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
