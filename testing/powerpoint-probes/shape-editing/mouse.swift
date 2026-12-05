// Posts mouse events at screen points (origin at the main display's top left), one command per
// argument list, for the on-screen shape-editing readings:
//   mouse click X Y [shift]       a left click, holding Shift when asked
//   mouse right X Y               a right click
//   mouse drag X1 Y1 X2 Y2 STEPS  a left drag in STEPS moves
//   mouse path X1 Y1 X2 Y2 ...    a left drag through every point, MOUSE_STEP_MS apart (15 ms
//                                 when unset)
//   mouse down X Y                the left button pressed at a point and held
//   mouse dragto X Y STEPS        the held button dragged from the pointer's place to a point
//   mouse up X Y                  the held button let go at a point
import CoreGraphics
import Foundation

func post(_ type: CGEventType, _ p: CGPoint, _ button: CGMouseButton = .left, flags: CGEventFlags = []) {
    guard let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: button) else { return }
    e.flags = flags
    e.post(tap: .cghidEventTap)
}

let a = CommandLine.arguments
func num(_ i: Int) -> Double { Double(a[i]) ?? 0 }
switch a.count > 1 ? a[1] : "" {
case "click":
    let p = CGPoint(x: num(2), y: num(3))
    let flags: CGEventFlags = a.count > 4 && a[4] == "shift" ? .maskShift : []
    post(.mouseMoved, p)
    usleep(80_000)
    post(.leftMouseDown, p, flags: flags)
    usleep(60_000)
    post(.leftMouseUp, p, flags: flags)
case "right":
    let p = CGPoint(x: num(2), y: num(3))
    post(.mouseMoved, p)
    usleep(80_000)
    post(.rightMouseDown, p, .right)
    usleep(60_000)
    post(.rightMouseUp, p, .right)
case "drag":
    let p0 = CGPoint(x: num(2), y: num(3)), p1 = CGPoint(x: num(4), y: num(5))
    let steps = max(1, Int(num(6)))
    post(.mouseMoved, p0)
    usleep(80_000)
    post(.leftMouseDown, p0)
    usleep(120_000)
    for i in 1...steps {
        let t = Double(i) / Double(steps)
        post(.leftMouseDragged, CGPoint(x: p0.x + (p1.x - p0.x) * t, y: p0.y + (p1.y - p0.y) * t))
        usleep(30_000)
    }
    usleep(120_000)
    post(.leftMouseUp, p1)
case "down":
    let p = CGPoint(x: num(2), y: num(3))
    post(.mouseMoved, p)
    usleep(80_000)
    post(.leftMouseDown, p)
    usleep(120_000)
case "dragto":
    let p0 = CGEvent(source: nil)?.location ?? .zero, p1 = CGPoint(x: num(2), y: num(3))
    let steps = max(1, Int(num(4)))
    for i in 1...steps {
        let t = Double(i) / Double(steps)
        post(.leftMouseDragged, CGPoint(x: p0.x + (p1.x - p0.x) * t, y: p0.y + (p1.y - p0.y) * t))
        usleep(30_000)
    }
case "up":
    post(.leftMouseUp, CGPoint(x: num(2), y: num(3)))
case "path":
    var pts: [CGPoint] = []
    var i = 2
    while i + 1 < a.count { pts.append(CGPoint(x: num(i), y: num(i + 1))); i += 2 }
    guard let first = pts.first, let last = pts.last else { exit(1) }
    post(.mouseMoved, first)
    usleep(80_000)
    post(.leftMouseDown, first)
    usleep(120_000)
    let step = UInt32((Double(ProcessInfo.processInfo.environment["MOUSE_STEP_MS"] ?? "15") ?? 15) * 1000)
    for p in pts.dropFirst() { post(.leftMouseDragged, p); usleep(step) }
    usleep(150_000)
    post(.leftMouseUp, last)
default:
    exit(2)
}
