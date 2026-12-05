// Posts one left click at a point of the main display, in points from its top left:
// `click <x> <y>`, or only moves the pointer there (`click --move <x> <y>`), only presses where
// it is (`click --press <x> <y>`), only holds the button down or lets it up where it is
// (`click --down <x> <y>`, `click --up <x> <y>`), double-clicks where it is
// (`click --double <x> <y>`), or presses a key (`click --key <key code>`). The slide-show driver
// clicks a trigger shape with it; the click goes to the window under the point, as a person's
// would. Every input but a move prints when its first event was posted, in ns of
// CLOCK_UPTIME_RAW, the clock the driver times its pictures by.

import CoreGraphics
import Foundation

/// Now, in ns of CLOCK_UPTIME_RAW.
func now() -> UInt64 {
    clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
}

var args = CommandLine.arguments
if args.count == 3, args[1] == "--key", let code = CGKeyCode(args[2]) {
    let source = CGEventSource(stateID: .hidSystemState)
    guard let down = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: true),
          let up = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: false)
    else {
        FileHandle.standardError.write("cannot make the event\n".data(using: .utf8)!)
        exit(1)
    }
    let posted = now()
    down.post(tap: .cghidEventTap)
    usleep(60_000)
    up.post(tap: .cghidEventTap)
    print(posted)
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
    guard let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: point, mouseButton: .left) else {
        FileHandle.standardError.write("cannot make the event\n".data(using: .utf8)!)
        exit(1)
    }
    if double {
        event.setIntegerValueField(.mouseEventClickState, value: index < 2 ? 1 : 2)
    }
    if type == .leftMouseDown || upOnly, firstDown == nil {
        firstDown = now()
    }
    event.post(tap: .cghidEventTap)
    usleep(pause)
}
if let firstDown {
    print(firstDown)
}
