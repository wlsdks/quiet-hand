import AppKit
// A line at each change of the front app: time and pid. Told by the window server, not by any tool.
setvbuf(stdout, nil, _IOLBF, 0); var last: pid_t = -1
while true { RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.02)); let p = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
  if p != last { last = p; print(Date().timeIntervalSince1970, p) } }
