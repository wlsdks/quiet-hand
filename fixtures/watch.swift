// Counts, until its input closes, how often one app came to the front, how often
// the front app changed at all, and how often the pointer moved.
import AppKit
let sample = pid_t(CommandLine.arguments[1])!
var stop = false, mine = 0
Thread.detachNewThread { while readLine() != nil {}; stop = true }
var front = NSWorkspace.shared.frontmostApplication?.processIdentifier, pointer = NSEvent.mouseLocation
var fronts = 0, moves = 0, looks = 0
while !stop {
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.01)); looks += 1
  let f = NSWorkspace.shared.frontmostApplication?.processIdentifier, p = NSEvent.mouseLocation
  if f != front { fronts += 1; front = f; if f == sample { mine += 1 } }; if p != pointer { moves += 1; pointer = p }
}
print("sample in front \(mine) times; front app changed \(fronts), pointer moved \(moves), of \(looks) looks")// pointer \(moves) looks \(looks)")
