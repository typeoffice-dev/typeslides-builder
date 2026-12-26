// Presses one key of PowerPoint a number of times a given number of milliseconds apart, each press
// posted through ../lib/events.swift: exit code 3 where PowerPoint is not in front.
// keys <key code> <count> <gap ms>
import CoreGraphics
import Foundation

let a = Array(CommandLine.arguments.dropFirst())
guard a.count == 3, let code = CGKeyCode(a[0]), let count = Int(a[1]), let gapMs = Int(a[2]) else {
  FileHandle.standardError.write(Data("usage: keys <key code> <count> <gap ms>\n".utf8))
  exit(2)
}
let source = CGEventSource(stateID: .hidSystemState)
let hold: useconds_t = 20_000
let gap = Double(gapMs) / 1000
var next = Date()
for _ in 0..<count {
  Events.key(code, hold: hold, source: source)
  // The check before a press takes its own time: the presses keep their distance from start to start.
  next += gap
  let rest = next.timeIntervalSinceNow
  if rest > 0 { usleep(useconds_t(rest * 1_000_000)) }
}
