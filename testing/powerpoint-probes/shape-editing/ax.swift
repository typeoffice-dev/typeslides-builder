// PowerPoint's accessibility elements for the on-screen shape-editing readings:
//   ax trusted                 prints whether this process may read accessibility
//   ax dump [TEXT]             every element whose title or description holds TEXT: role, title,
//                              description, value, x, y, w, h, one per line, tab separated
//   ax press TEXT [ROLE]       AXPress on the first element whose title or description is TEXT
//   ax set TEXT ROLE VALUE     sets the value of the first element of ROLE whose title or
//                              description is TEXT, then confirms it (AXConfirm)
//   ax at X Y                  the bundle identifiers of the application in front and of the one whose
//                              element stands at the screen point, tab separated
// It reads the focused PowerPoint window, its popup windows and any open context menu.
import ApplicationServices
import AppKit

func attr(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}
func str(_ e: AXUIElement, _ name: String) -> String { (attr(e, name) as? String) ?? "" }
func frame(_ e: AXUIElement) -> CGRect {
    var p = CGPoint.zero, s = CGSize.zero
    if let v = attr(e, kAXPositionAttribute) { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
    if let v = attr(e, kAXSizeAttribute) { AXValueGetValue(v as! AXValue, .cgSize, &s) }
    return CGRect(origin: p, size: s)
}

let args = CommandLine.arguments
if args.count > 1 && args[1] == "trusted" { print(AXIsProcessTrusted()); exit(0) }
if args.count > 3 && args[1] == "at" {
    var hit: AXUIElement?
    var pid: pid_t = 0
    let x = Float(args[2]) ?? -1, y = Float(args[3]) ?? -1
    if AXUIElementCopyElementAtPosition(AXUIElementCreateSystemWide(), x, y, &hit) == .success, let e = hit {
        AXUIElementGetPid(e, &pid)
    }
    let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? ""
    print(front + "\t" + (NSRunningApplication(processIdentifier: pid)?.bundleIdentifier ?? ""))
    exit(0)
}
guard let app = NSRunningApplication.runningApplications(withBundleIdentifier: "com.microsoft.Powerpoint").first else { exit(3) }
let root = AXUIElementCreateApplication(app.processIdentifier)
let want = args.count > 2 ? args[2] : ""
let role = args.count > 3 ? args[3] : ""
var found: AXUIElement?

func walk(_ e: AXUIElement, _ depth: Int) {
    if depth > 30 || found != nil { return }
    let r = str(e, kAXRoleAttribute), t = str(e, kAXTitleAttribute), d = str(e, kAXDescriptionAttribute)
    if args[1] == "dump" {
        if (!t.isEmpty || !d.isEmpty) && (want.isEmpty || t.contains(want) || d.contains(want)) {
            let f = frame(e)
            var v = (attr(e, kAXValueAttribute) as? String) ?? ((attr(e, kAXValueAttribute) as? NSNumber)?.stringValue ?? "")
            if r == "AXMenuItem" {
                v = "mark=" + str(e, kAXMenuItemMarkCharAttribute)
                if (attr(e, kAXEnabledAttribute) as? NSNumber)?.boolValue == false { v += " dimmed" }
            }
            print([r, t, d, v, "\(Int(f.minX))", "\(Int(f.minY))", "\(Int(f.width))", "\(Int(f.height))"].joined(separator: "\t"))
        }
    } else if (t == want || d == want) && (role.isEmpty || r == role) {
        found = e
        return
    }
    if let kids = attr(e, kAXChildrenAttribute) as? [AXUIElement] {
        for k in kids { walk(k, depth + 1) }
    }
}
// The focused window first, then the application's other children (popup windows and open
// context menus), leaving out the menu bar and the other document windows.
var tops: [AXUIElement] = []
let focused = attr(root, kAXFocusedWindowAttribute).map { $0 as! AXUIElement }
if let w = focused { tops.append(w) }
if let kids = attr(root, kAXChildrenAttribute) as? [AXUIElement] {
    for k in kids {
        let r = str(k, kAXRoleAttribute)
        if r == "AXMenuBar" { continue }
        if r == "AXWindow" && str(k, kAXSubroleAttribute) == "AXStandardWindow" { continue }
        if let f = focused, CFEqual(f, k) { continue }
        tops.append(k)
    }
}
for t in tops { walk(t, 0) }
if args[1] == "set" {
    guard let e = found, args.count > 4 else { print("not found"); exit(1) }
    AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, args[4] as CFString)
    AXUIElementPerformAction(e, kAXConfirmAction as CFString)
    print("set\t\(r.rawValue)")
    exit(0)
}
if args[1] == "press" {
    guard let e = found else { print("not found"); exit(1) }
    let f = frame(e)
    print("pressed\t\(Int(f.midX))\t\(Int(f.midY))")
    AXUIElementPerformAction(e, kAXPressAction as CFString)
}
