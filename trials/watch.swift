import AppKit
// One line per change of the front app or of the pointer, with the time, until the input closes.
let mine = pid_t(CommandLine.arguments[1])!
var stop = false; Thread.detachNewThread { while readLine() != nil {}; stop = true }
func front() -> pid_t? { NSWorkspace.shared.frontmostApplication?.processIdentifier }
var f = front(), p = NSEvent.mouseLocation, looks = 0
setvbuf(stdout, nil, _IOLBF, 0)
while !stop { RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.01)); looks += 1
  let t = Date().timeIntervalSince1970
  if front() != f { f = front(); print("front \(t) \(f == mine ? "COPY" : "other")") }
  if NSEvent.mouseLocation != p { p = NSEvent.mouseLocation; print("pointer \(t)") } }
print("looks \(looks)")
