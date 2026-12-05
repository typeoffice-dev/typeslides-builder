// Prints the window number of PowerPoint's first on-screen window, for screencapture -l.
import CoreGraphics

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows where window[kCGWindowOwnerName as String] as? String == "Microsoft PowerPoint" {
    print(window[kCGWindowNumber as String] as? Int ?? 0)
    break
}
