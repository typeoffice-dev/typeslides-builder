// Synthesized input for slide-show measurements.
// inp key <code> [cmd|shift|opt|ctrl ...] | inp move x y | inp click x y | inp rclick x y
// inp drag x1 y1 x2 y2 [steps] | inp poly x1 y1 x2 y2 ... (pressed polyline) | inp type <digits>
import CoreGraphics
import Foundation
import AppKit
// Refuse to post anything unless PowerPoint is the frontmost application.
func ensureFront() {
  let id = "com.microsoft.Powerpoint"
  for _ in 0..<20 {
    if NSWorkspace.shared.frontmostApplication?.bundleIdentifier == id { return }
    NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.activate()
    usleep(150_000)
  }
  FileHandle.standardError.write("PowerPoint is not frontmost\n".data(using: .utf8)!)
  exit(3)
}
let src = CGEventSource(stateID: .hidSystemState)
var a = CommandLine.arguments; a.removeFirst()
if a[0] != "front" { ensureFront() } else { ensureFront(); exit(0) }
func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap) }
func mouse(_ t: CGEventType, _ p: CGPoint, _ b: CGMouseButton = .left) { post(CGEvent(mouseEventSource: src, mouseType: t, mouseCursorPosition: p, mouseButton: b)) }
func key(_ c: CGKeyCode, _ f: CGEventFlags) {
  let d = CGEvent(keyboardEventSource: src, virtualKey: c, keyDown: true); d?.flags = f; post(d); usleep(50_000)
  let u = CGEvent(keyboardEventSource: src, virtualKey: c, keyDown: false); u?.flags = f; post(u); usleep(80_000)
}
let digits: [Character: CGKeyCode] = ["0":29,"1":18,"2":19,"3":20,"4":21,"5":23,"6":22,"7":26,"8":28,"9":25]
switch a[0] {
case "key":
  var f = CGEventFlags()
  for m in a.dropFirst(2) { switch m { case "cmd": f.insert(.maskCommand); case "shift": f.insert(.maskShift); case "opt": f.insert(.maskAlternate); case "ctrl": f.insert(.maskControl); default: break } }
  key(CGKeyCode(a[1])!, f)
case "type": for ch in a[1] { key(digits[ch]!, []) }
case "move":
  let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
  for i in 0..<6 { mouse(.mouseMoved, CGPoint(x: p.x + Double(i%2), y: p.y)); usleep(80_000) }
  mouse(.mouseMoved, p)
case "click", "rclick":
  let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
  mouse(.mouseMoved, p); usleep(300_000)
  if a[0] == "click" { mouse(.leftMouseDown, p); usleep(80_000); mouse(.leftMouseUp, p) }
  else { mouse(.rightMouseDown, p, .right); usleep(80_000); mouse(.rightMouseUp, p, .right) }
case "poly", "polys":
  var rest = Array(a.dropFirst()); var n = 30; var us: useconds_t = 12_000
  if a[0] == "polys" { n = Int(rest[0])!; us = useconds_t(rest[1])!; rest.removeFirst(2) }
  let v = rest.map { Double($0)! }
  var pts: [CGPoint] = []; var i = 0
  while i + 1 < v.count { pts.append(CGPoint(x: v[i], y: v[i+1])); i += 2 }
  mouse(.mouseMoved, pts[0]); usleep(300_000)
  mouse(.leftMouseDown, pts[0]); usleep(100_000)
  for k in 1..<pts.count {
    let s = pts[k-1], e = pts[k]
    for j in 1...n { let t = Double(j)/Double(n); mouse(.leftMouseDragged, CGPoint(x: s.x+(e.x-s.x)*t, y: s.y+(e.y-s.y)*t)); usleep(us) }
  }
  usleep(100_000); mouse(.leftMouseUp, pts.last!)
default: exit(2)
}
