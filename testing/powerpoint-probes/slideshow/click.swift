// Posts one left click at a point of the main display, in points from its top left:
// `click <x> <y>`, or only moves the pointer there (`click --move <x> <y>`), only presses where
// it is (`click --press <x> <y>`), only holds the button down or lets it up where it is
// (`click --down <x> <y>`, `click --up <x> <y>`), double-clicks where it is
// (`click --double <x> <y>`), or presses a key (`click --key <key code>`). The slide-show driver
// clicks a trigger shape with it; the click goes to the window under the point, as a person's
// would. Every input but a move prints when its first event was posted, in ns of
// CLOCK_UPTIME_RAW, the clock the driver times its pictures by. Every event is posted through
// ../lib/events.swift: exit code 3 where PowerPoint is not in front or, for the pointer, does not own
// the topmost window at the point (during a show, the show's window).

import CoreGraphics
import Foundation

var args = CommandLine.arguments
if args.count == 3, args[1] == "--key", let code = CGKeyCode(args[2]) {
    print(Events.key(code, hold: 60_000, source: CGEventSource(stateID: .hidSystemState)))
    exit(0)
}
let moveOnly = args.count == 4 && args[1] == "--move"
let pressOnly = args.count == 4 && args[1] == "--press"
let double = args.count == 4 && args[1] == "--double"
let downOnly = args.count == 4 && args[1] == "--down"
let upOnly = args.count == 4 && args[1] == "--up"
if moveOnly || pressOnly || double || downOnly || upOnly {
    args.remove(at: 1)
}
guard args.count == 3, let x = Double(args[1]), let y = Double(args[2]) else {
    FileHandle.standardError.write("usage: click [--move | --press | --down | --up | --double] <x> <y> | --key <code>\n".data(using: .utf8)!)
    exit(2)
}
let at = CGPoint(x: x, y: y)
let source = CGEventSource(stateID: .hidSystemState)
let near = CGPoint(x: x - 4, y: y - 4)
// A hidden pointer's first move only shows it; the show finds the shape under the pointer on a
// later move, so the pointer rests on each point for a second.
var moves: [(CGEventType, CGPoint, useconds_t)] = [(.mouseMoved, near, 500_000)]
for i in 0..<12 {
    let d = Double(i % 4) - 1.5
    moves.append((.mouseMoved, CGPoint(x: x + d, y: y - d), 250_000))
}
moves.append((.mouseMoved, at, 1_000_000))
let press: [(CGEventType, CGPoint, useconds_t)] = [(.leftMouseDown, at, 80_000), (.leftMouseUp, at, 80_000)]
// A double click is two presses within the system's double-click time, the second carrying a click
// count of two.
let twice: [(CGEventType, CGPoint, useconds_t)] = [
    (.leftMouseDown, at, 60_000), (.leftMouseUp, at, 60_000), (.leftMouseDown, at, 60_000), (.leftMouseUp, at, 60_000),
]
let events = moveOnly ? moves : pressOnly ? press : double ? twice
    : downOnly ? [press[0]] : upOnly ? [press[1]] : moves + press
var firstDown: UInt64?
for (index, (type, point, pause)) in events.enumerated() {
    let posted = Events.pointer(type, point, clicks: double && index >= 2 ? 2 : 1, source: source)
    if type == .leftMouseDown || upOnly, firstDown == nil {
        firstDown = posted
    }
    usleep(pause)
}
if let firstDown {
    print(firstDown)
}
