// Prints the window number of each of PowerPoint's on-screen windows whose title contains the argument,
// for `screencapture -l`, which reads a window from the window server without raising it.
import CoreGraphics
import Foundation

let wanted = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
let windows = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
for w in windows {
    guard (w[kCGWindowOwnerName as String] as? String) == "Microsoft PowerPoint",
          (w[kCGWindowIsOnscreen as String] as? Bool) == true,
          let name = w[kCGWindowName as String] as? String, name.contains(wanted),
          let number = w[kCGWindowNumber as String] as? Int else { continue }
    print(number)
}
