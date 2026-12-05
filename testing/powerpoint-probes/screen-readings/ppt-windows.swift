// Prints PowerPoint's on-screen windows, one per line as `<id>\t<layer>\t<x>\t<y>\t<w>\t<h>\t<name>`,
// bounds in screen points with the origin at the top left of the main display.
import CoreGraphics

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows where window[kCGWindowOwnerName as String] as? String == "Microsoft PowerPoint" {
    let id = window[kCGWindowNumber as String] as? Int ?? -1
    let layer = window[kCGWindowLayer as String] as? Int ?? -1
    let b = window[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let name = window[kCGWindowName as String] as? String ?? ""
    let f = { (k: String) in Int(b[k] as? Double ?? 0) }
    print("\(id)\t\(layer)\t\(f("X"))\t\(f("Y"))\t\(f("Width"))\t\(f("Height"))\t\(name)")
}
