// Presses one key of PowerPoint, which must be frontmost, a number of times a given number of
// milliseconds apart.
// keys <key code> <count> <gap ms>
import AppKit
import CoreGraphics
import Foundation

let id = "com.microsoft.Powerpoint"
var front = false
for _ in 0..<20 {
  if NSWorkspace.shared.frontmostApplication?.bundleIdentifier == id { front = true; break }
  NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.activate()
  usleep(150_000)
}
if !front {
  FileHandle.standardError.write("PowerPoint is not frontmost\n".data(using: .utf8)!)
  exit(3)
}
let a = Array(CommandLine.arguments.dropFirst())
guard a.count == 3, let code = CGKeyCode(a[0]), let count = Int(a[1]), let gapMs = Int(a[2]) else {
  FileHandle.standardError.write("usage: keys <key code> <count> <gap ms>\n".data(using: .utf8)!)
  exit(2)
}
let src = CGEventSource(stateID: .hidSystemState)
let hold: useconds_t = 20_000
let gap = useconds_t(gapMs * 1000)
for _ in 0..<count {
  CGEvent(keyboardEventSource: src, virtualKey: code, keyDown: true)?.post(tap: .cghidEventTap)
  usleep(hold)
  CGEvent(keyboardEventSource: src, virtualKey: code, keyDown: false)?.post(tap: .cghidEventTap)
  usleep(gap > hold ? gap - hold : 0)
}
