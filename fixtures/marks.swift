// Tells how far around the window of one app the marks lie, and whether they lie directly
// above it. Reads owners and frames only.
import CoreGraphics
import Foundation
let app = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], 0) as! [[String: Any]]
func frame(_ w: [String: Any]) -> CGRect { CGRect(dictionaryRepresentation: w["kCGWindowBounds"] as! CFDictionary)! }
guard let at = list.firstIndex(where: { $0["kCGWindowOwnerPID"] as? Int == app }) else { fatalError("no window") }
let own = frame(list[at])
for w in list[..<at].reversed().prefix(while: { $0["kCGWindowOwnerName"] as? String == "quiet-hand" }) {
  let f = frame(w)
  print(f.contains(own) ? "frame" : own.contains(f.origin) ? "pointer \(Int(f.minX - own.minX)) \(Int(f.minY - own.minY))" : "astray")
}
