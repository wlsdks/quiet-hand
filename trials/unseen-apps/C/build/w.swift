import AppKit
import ApplicationServices
import Darwin
// w front            -> pid of frontmost app
// w setfront <pid>   -> give the front back
// w windows <pid>    -> on/off-screen windows of pid: id layer onscreen WxH+X+Y name
// w tree <pid> [max] -> accessibility tree
// w trusted
func a(_ e: AXUIElement,_ k:String)->AnyObject? { var v: AnyObject?; return AXUIElementCopyAttributeValue(e,k as CFString,&v) == .success ? v : nil }
let v = CommandLine.arguments
func s(_ x: AnyObject?)->String { guard let x = x else {return ""}; let t = String(describing:x); return String(t.replacingOccurrences(of:"\n",with:"\\n").prefix(90)) }
// A test copy is any process whose executable lies in an "apps" folder of a trial (…/apps/<app>/…).
func path(_ p: pid_t)->String { var b=[CChar](repeating:0,count:4096); return proc_pidpath(p,&b,4096)>0 ? String(cString:b) : "" }
func isTest(_ p: pid_t,_ root:String)->Bool { let x = path(p); return x.hasPrefix(root) || x.hasPrefix("/private"+root) || x.contains("/scratchpad/") || x.contains("quiet-hand-trial") }
func pump(_ s: Double) { RunLoop.current.run(until: Date().addingTimeInterval(s)) }
func frontPid()->pid_t { pump(0.01); return NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0 }
func alive(_ p: pid_t)->Bool { p > 0 && kill(p,0) == 0 }
func give(_ p: pid_t) {
  let r = AXUIElementSetAttributeValue(AXUIElementCreateApplication(p), kAXFrontmostAttribute as CFString, kCFBooleanTrue)
  if r != .success { NSRunningApplication(processIdentifier:p)?.activate() } }
// the person's app: the front one unless that is a test copy, else the owner of the topmost ordinary window that is not one
func person(_ root:String)->pid_t {
  let f = frontPid(); if alive(f) && !isTest(f,root) { return f }
  for w in (CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements], kCGNullWindowID) as? [[String:Any]] ?? []) where (w["kCGWindowLayer"] as? Int) == 0 {
    let p = pid_t(w["kCGWindowOwnerPID"] as! Int); if alive(p) && !isTest(p,root) { return p } }
  return 0 }
switch v.count > 1 ? v[1] : "" {
case "front": let f = frontPid(); print(f, path(f))
case "person": print(person(v[2]))
// w keep <person pid> <root> <app pid> <seconds after its window is there> <max wait for the window>
// Follows the person if they switch apps themselves. Exit 0 once the window has been there that long.
case "keep":
  var who = pid_t(v[2])!; let root = v[3], app = pid_t(v[4])!, after = Double(v[5])!, limit = Date().addingTimeInterval(Double(v[6])!)
  var seen: Date? = nil
  while true {
    let f = frontPid()
    if alive(f) && isTest(f,root) { if !alive(who) { who = person(root) }; if alive(who) { give(who); fputs("front given back to \(who)\n",stderr) } }
    else if alive(f) { who = f }
    if seen == nil {
      let ws = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String:Any]] ?? []
      if ws.contains(where:{ ($0["kCGWindowOwnerPID"] as? Int) == Int(app) && ($0["kCGWindowLayer"] as? Int) == 0 && (($0["kCGWindowBounds"] as? [String:Any])?["Height"] as? Double ?? 0) > 200 }) { seen = Date() }
      else if Date() > limit || !alive(app) { exit(3) } }
    else if Date().timeIntervalSince(seen!) >= after { exit(0) }
    pump(0.08) }
case "setfront":
  let p = pid_t(v[2])!
  let r = AXUIElementSetAttributeValue(AXUIElementCreateApplication(p), kAXFrontmostAttribute as CFString, kCFBooleanTrue)
  if r != .success { NSRunningApplication(processIdentifier:p)?.activate() }
case "windows":
  let p = Int(v[2])!
  for w in (CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String:Any]]) where (w["kCGWindowOwnerPID"] as? Int) == p {
    let b = w["kCGWindowBounds"] as! [String:Any]
    print(w["kCGWindowNumber"]!, w["kCGWindowLayer"]!, w["kCGWindowIsOnscreen"] ?? 0, "\(b["Width"]!)x\(b["Height"]!)+\(b["X"]!)+\(b["Y"]!)", w["kCGWindowName"] ?? "")
  }
case "tree":
  let max = v.count > 3 ? Int(v[3])! : 400; var n = 0
  func go(_ e: AXUIElement,_ d:Int) { if n >= max || d > 60 {return}; n += 1
    let role = s(a(e,"AXRole")); if role == "AXMenuBar" && v.count < 5 {return}
    print(String(repeating:" ",count:d)+role, s(a(e,"AXTitle")), "|", s(a(e,"AXDescription")), "|", s(a(e,"AXValue")), "|", s(a(e,"AXIdentifier")))
    for c in (a(e,"AXChildren") as? [AXUIElement] ?? []) { go(c,d+1) } }
  let app = AXUIElementCreateApplication(pid_t(v[2])!); AXUIElementSetMessagingTimeout(app,3); go(app,0)
case "trusted": print(AXIsProcessTrusted())
default: exit(2)
}
