// PowerPoint's windows for the browsed show probe, one JSON document a run:
//   windows list                  the on-screen windows: id, layer, box, title
//   windows front                 whether PowerPoint is the front app, and its focused window
//   windows tree TITLE            the accessibility tree of the window titled TITLE (or starting so)
//   windows menus                 the titles in PowerPoint's menu bar
//   windows popup                 the trees of its open context menus
//   windows size TITLE W H        gives that window a size; prints its box after it
//   windows place TITLE X Y       moves its upper left corner; prints its box after it
// It presses nothing. Boxes are [x, y, w, h] in points from the main display's upper left corner.
import AppKit
import ApplicationServices
import CoreGraphics

func attr(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}
func str(_ e: AXUIElement, _ name: String) -> String { (attr(e, name) as? String) ?? "" }
func box(_ e: AXUIElement) -> [Double] {
    var p = CGPoint.zero, s = CGSize.zero
    if let v = attr(e, kAXPositionAttribute) { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
    if let v = attr(e, kAXSizeAttribute) { AXValueGetValue(v as! AXValue, .cgSize, &s) }
    return [p.x, p.y, s.width, s.height]
}
func children(_ e: AXUIElement) -> [AXUIElement] { (attr(e, kAXChildrenAttribute) as? [AXUIElement]) ?? [] }
func tree(_ e: AXUIElement, _ depth: Int) -> [String: Any] {
    var out: [String: Any] = ["role": str(e, kAXRoleAttribute), "box": box(e)]
    for (key, name) in [("subrole", kAXSubroleAttribute), ("title", kAXTitleAttribute), ("description", kAXDescriptionAttribute)] {
        let text = str(e, name)
        if !text.isEmpty { out[key] = text }
    }
    if let on = attr(e, kAXEnabledAttribute) as? Bool, !on { out["enabled"] = false }
    let under = depth > 0 ? children(e).map { tree($0, depth - 1) } : []
    if !under.isEmpty { out["children"] = under }
    return out
}
func say(_ value: Any) {
    guard let data = try? JSONSerialization.data(withJSONObject: value, options: [.sortedKeys]),
          let text = String(data: data, encoding: .utf8) else { exit(1) }
    print(text)
}

let args = CommandLine.arguments
guard args.count > 1,
      let app = NSRunningApplication.runningApplications(withBundleIdentifier: "com.microsoft.Powerpoint").first
else { exit(2) }
let root = AXUIElementCreateApplication(app.processIdentifier)
func named(_ title: String) -> AXUIElement? {
    ((attr(root, kAXWindowsAttribute) as? [AXUIElement]) ?? []).first { str($0, kAXTitleAttribute).hasPrefix(title) }
}

switch args[1] {
case "list":
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    say(all.filter { ($0[kCGWindowOwnerPID as String] as? pid_t) == app.processIdentifier }.map { w -> [String: Any] in
        let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
        return [
            "id": w[kCGWindowNumber as String] as? Int ?? 0, "layer": w[kCGWindowLayer as String] as? Int ?? -1,
            "title": w[kCGWindowName as String] as? String ?? "",
            "box": [b["X"] ?? 0, b["Y"] ?? 0, b["Width"] ?? 0, b["Height"] ?? 0],
        ]
    })
case "front":
    let front = NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
    var out: [String: Any] = ["front": front]
    if let w = attr(root, kAXFocusedWindowAttribute) { out["window"] = tree(w as! AXUIElement, 0) }
    say(out)
case "tree":
    guard args.count > 2, let w = named(args[2]) else { exit(3) }
    say(tree(w, 8))
case "menus":
    guard let bar = attr(root, kAXMenuBarAttribute) else { exit(3) }
    say(children(bar as! AXUIElement).map { str($0, kAXTitleAttribute) })
case "popup":
    say(children(root).filter { str($0, kAXRoleAttribute) == "AXMenu" }.map { tree($0, 6) })
case "size", "place":
    guard args.count > 4, let w = named(args[2]), let a = Double(args[3]), let b = Double(args[4]) else { exit(3) }
    if args[1] == "size" {
        var s = CGSize(width: a, height: b)
        if let v = AXValueCreate(.cgSize, &s) { AXUIElementSetAttributeValue(w, kAXSizeAttribute as CFString, v) }
    } else {
        var p = CGPoint(x: a, y: b)
        if let v = AXValueCreate(.cgPoint, &p) { AXUIElementSetAttributeValue(w, kAXPositionAttribute as CFString, v) }
    }
    usleep(500_000)
    say(box(w))
default:
    exit(2)
}
