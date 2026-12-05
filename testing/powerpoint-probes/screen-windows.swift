// Prints how many windows PowerPoint has on screen, one per line as `<layer> <width>x<height>`.
// PowerPoint 16.114 draws its repair prompt on screen without listing it to accessibility,
// so the on-screen window list is the one place that prompt can be seen.
import CoreGraphics

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows where window[kCGWindowOwnerName as String] as? String == "Microsoft PowerPoint" {
    let layer = window[kCGWindowLayer as String] as? Int ?? -1
    let bounds = window[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let width = bounds["Width"] as? Double ?? 0
    let height = bounds["Height"] as? Double ?? 0
    print("\(layer) \(Int(width))x\(Int(height))")
}
