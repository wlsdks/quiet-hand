// Tells whether the marks lie directly above the window of one app and around it. Reads
// owners and frames only.
import CoreGraphics
import Foundation
let app = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], 0) as! [[String: Any]]
func frame(_ w: [String: Any]) -> CGRect { CGRect(dictionaryRepresentation: w["kCGWindowBounds"] as! CFDictionary)! }
guard let at = list.firstIndex(where: { $0["kCGWindowOwnerPID"] as? Int == app }) else { fatalError("no window") }
let own = frame(list[at])
for w in list[..<at].reversed().prefix(while: { $0["kCGWindowOwnerName"] as? String == "quiet-hand" }) {
  print(frame(w).contains(own) ? "around" : "astray")
}
