// Posts mouse events at screen points (origin at the main display's top left) and keys, one command
// per argument list, for the on-screen readings:
//   mouse click X Y [KEY]         a left click, holding the key named (shift, command or option)
//   mouse double X Y              a double click
//   mouse move X Y                the pointer moved to a point, no button held
//   mouse right X Y               a right click
//   mouse drag X1 Y1 X2 Y2 STEPS  a left drag in STEPS moves
//   mouse path X1 Y1 X2 Y2 ...    a left drag through every point, MOUSE_STEP_MS apart (15 ms
//                                 when unset)
//   mouse down X Y                the left button pressed at a point and held
//   mouse dragto X Y STEPS        the held button dragged from the pointer's place to a point
//   mouse up X Y                  the held button let go at a point
//   mouse key CODE [KEY]          a key pressed and let go, holding the key named
// Every event is posted through ../lib/events.swift: exit code 3 where PowerPoint is not in front or
// does not own the topmost window at the point.
import CoreGraphics
import Foundation

let a = CommandLine.arguments
func num(_ i: Int) -> Double {
    guard i < a.count, let value = Double(a[i]) else {
        FileHandle.standardError.write(Data("a number is missing at \(i)\n".utf8))
        exit(2)
    }
    return value
}
func held(_ i: Int) -> CGEventFlags {
    let named: [String: CGEventFlags] = ["shift": .maskShift, "command": .maskCommand, "option": .maskAlternate]
    guard i < a.count else { return [] }
    guard let flags = named[a[i]] else {
        FileHandle.standardError.write(Data("no key is named \(a[i])\n".utf8))
        exit(2)
    }
    return flags
}
/// A left drag from the pointer's press at `p0` to `p1` in `steps` moves.
func moves(_ p0: CGPoint, _ p1: CGPoint, _ steps: Int) {
    for i in 1...max(1, steps) {
        let t = Double(i) / Double(max(1, steps))
        Events.pointer(.leftMouseDragged, CGPoint(x: p0.x + (p1.x - p0.x) * t, y: p0.y + (p1.y - p0.y) * t))
        usleep(30_000)
    }
}
switch a.count > 1 ? a[1] : "" {
case "click":
    let p = CGPoint(x: num(2), y: num(3)), flags = held(4)
    Events.pointer(.mouseMoved, p)
    usleep(80_000)
    Events.pointer(.leftMouseDown, p, flags: flags)
    usleep(60_000)
    Events.pointer(.leftMouseUp, p, flags: flags)
case "double":
    let p = CGPoint(x: num(2), y: num(3))
    Events.pointer(.mouseMoved, p)
    usleep(80_000)
    for n in 1...2 {
        for type in [CGEventType.leftMouseDown, .leftMouseUp] {
            Events.pointer(type, p, clicks: Int64(n))
            usleep(40_000)
        }
    }
case "move":
    Events.pointer(.mouseMoved, CGPoint(x: num(2), y: num(3)))
case "right":
    let p = CGPoint(x: num(2), y: num(3))
    Events.pointer(.mouseMoved, p)
    usleep(80_000)
    Events.pointer(.rightMouseDown, p)
    usleep(60_000)
    Events.pointer(.rightMouseUp, p)
case "drag":
    let p0 = CGPoint(x: num(2), y: num(3)), p1 = CGPoint(x: num(4), y: num(5))
    Events.pointer(.mouseMoved, p0)
    usleep(80_000)
    Events.pointer(.leftMouseDown, p0)
    usleep(120_000)
    moves(p0, p1, Int(num(6)))
    usleep(120_000)
    Events.pointer(.leftMouseUp, p1)
case "down":
    let p = CGPoint(x: num(2), y: num(3))
    Events.pointer(.mouseMoved, p)
    usleep(80_000)
    Events.pointer(.leftMouseDown, p)
    usleep(120_000)
case "dragto":
    moves(CGEvent(source: nil)?.location ?? .zero, CGPoint(x: num(2), y: num(3)), Int(num(4)))
case "up":
    Events.pointer(.leftMouseUp, CGPoint(x: num(2), y: num(3)))
case "path":
    let points = stride(from: 2, to: a.count - 1, by: 2).map { CGPoint(x: num($0), y: num($0 + 1)) }
    guard let first = points.first, let last = points.last else { exit(2) }
    Events.pointer(.mouseMoved, first)
    usleep(80_000)
    Events.pointer(.leftMouseDown, first)
    usleep(120_000)
    let step = UInt32((Double(ProcessInfo.processInfo.environment["MOUSE_STEP_MS"] ?? "15") ?? 15) * 1000)
    for p in points.dropFirst() {
        Events.pointer(.leftMouseDragged, p)
        usleep(step)
    }
    usleep(150_000)
    Events.pointer(.leftMouseUp, last)
case "key":
    Events.key(CGKeyCode(num(2)), flags: held(3))
default:
    exit(2)
}
