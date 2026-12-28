import CoreGraphics
import Foundation
// <pid>: one line per window: number, x, y, w, h, on screen
let pid = Int(CommandLine.arguments[1])!
for w in CGWindowListCopyWindowInfo(.optionAll, 0) as! [[String: Any]] where w["kCGWindowOwnerPID"] as? Int == pid && w["kCGWindowLayer"] as? Int == 0 {
  let b = w["kCGWindowBounds"] as! [String: Double]; print(w["kCGWindowNumber"]!, b["X"]!, b["Y"]!, b["Width"]!, b["Height"]!, w["kCGWindowIsOnscreen"] as? Bool == true ? 1 : 0) }
