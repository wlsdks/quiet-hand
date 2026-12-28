import AppKit
print(NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0)
