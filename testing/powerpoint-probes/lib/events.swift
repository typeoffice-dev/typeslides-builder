// The one place a probe's tool posts pointer and key events from. An event goes to whatever stands in
// front when it is posted, so right before every one of them PowerPoint is asked for: it is the
// application in front and, for the pointer, the topmost window at the point is one of its own (a
// slide show's window among them). Where it is not, nothing more is posted but the release of a button
// this tool holds, at the point where it was pressed, and the tool ends with exit code 3.
//
// A tool is built together with this file by `../lib/powerpoint.py tool <tool.swift> <out>`.
import AppKit
import CoreGraphics
import Foundation

enum Events {
  static let app = "com.microsoft.Powerpoint"

  /// A press that has not been let go, by this process or by an earlier one: `down`, `dragto` and `up`
  /// are commands of their own, so the point is kept in a file beside the tool, which says nothing
  /// once the button is up.
  private static let note = URL(fileURLWithPath: CommandLine.arguments[0] + ".pressed")
  private static var pressed: (at: CGPoint, right: Bool)? = {
    guard let words = try? String(contentsOf: note, encoding: .utf8).split(separator: " "), words.count == 3,
      let x = Double(words[0]), let y = Double(words[1])
    else { return nil }
    let right = words[2] == "right"
    guard CGEventSource.buttonState(.combinedSessionState, button: right ? .right : .left) else { return nil }
    return (CGPoint(x: x, y: y), right)
  }()

  /// Ends the tool with nothing more posted than the release of the button it holds.
  static func refuse(_ why: String) -> Never {
    if let held = pressed {
      CGEvent(
        mouseEventSource: nil, mouseType: held.right ? .rightMouseUp : .leftMouseUp, mouseCursorPosition: held.at,
        mouseButton: held.right ? .right : .left)?.post(tap: .cghidEventTap)
      try? FileManager.default.removeItem(at: note)
    }
    FileHandle.standardError.write(Data("not posted: \(why)\n".utf8))
    exit(3)
  }

  /// Ends the tool unless PowerPoint is in front and, with a point, owns the topmost window there.
  static func ask(at point: CGPoint? = nil) {
    // The workspace learns of a change of the application in front from the run loop.
    _ = RunLoop.current.run(mode: .default, before: Date())
    let front = NSWorkspace.shared.frontmostApplication
    if front?.bundleIdentifier != app { refuse("\(front?.localizedName ?? "nothing") is in front") }
    let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
    guard let shown = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else {
      refuse("the windows on the screen cannot be read")
    }
    // From front to back, without what the window server draws itself: the pointer and the menu bar,
    // which is the front application's.
    let windows = shown.filter {
      $0[kCGWindowOwnerName as String] as? String != "Window Server" && ($0[kCGWindowAlpha as String] as? Double ?? 1) > 0
    }
    func ours(_ window: [String: Any]) -> Bool {
      (window[kCGWindowOwnerPID as String] as? Int32) == front?.processIdentifier
    }
    func name(_ window: [String: Any]?) -> String { window?[kCGWindowOwnerName as String] as? String ?? "nothing" }
    guard let point else { return }
    let top = windows.first {
      guard let bounds = $0[kCGWindowBounds as String] as? NSDictionary,
        let box = CGRect(dictionaryRepresentation: bounds)
      else { return false }
      return box.contains(point)
    }
    guard let top, ours(top) else {
      refuse("the window of \(name(top)) is topmost at (\(Int(point.x)), \(Int(point.y)))")
    }
  }

  /// Posts one event of the pointer; answers when, in ns of CLOCK_UPTIME_RAW.
  @discardableResult static func pointer(
    _ type: CGEventType, _ point: CGPoint, flags: CGEventFlags = [], clicks: Int64 = 1, source: CGEventSource? = nil
  ) -> UInt64 {
    ask(at: point)
    let right = type == .rightMouseDown || type == .rightMouseUp || type == .rightMouseDragged
    guard
      let event = CGEvent(
        mouseEventSource: source, mouseType: type, mouseCursorPosition: point, mouseButton: right ? .right : .left)
    else { refuse("the event cannot be made") }
    event.flags = flags
    event.setIntegerValueField(.mouseEventClickState, value: clicks)
    if type == .leftMouseDown || type == .rightMouseDown {
      pressed = (point, right)
      do {
        try "\(point.x) \(point.y) \(right ? "right" : "left")".write(to: note, atomically: true, encoding: .utf8)
      } catch {
        pressed = nil
        refuse("the press cannot be noted: \(error.localizedDescription)")
      }
    }
    let at = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    event.post(tap: .cghidEventTap)
    if type == .leftMouseUp || type == .rightMouseUp {
      pressed = nil
      try? FileManager.default.removeItem(at: note)
    }
    return at
  }

  /// Posts a key pressed for `hold` microseconds; answers when, in ns of CLOCK_UPTIME_RAW. A key that
  /// went down is let go whatever is in front by then, or it would stay down.
  @discardableResult static func key(
    _ code: CGKeyCode, flags: CGEventFlags = [], hold: useconds_t = 50_000, source: CGEventSource? = nil
  ) -> UInt64 {
    ask()
    guard let down = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: true),
      let up = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: false)
    else { refuse("the event cannot be made") }
    down.flags = flags
    up.flags = flags
    let at = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    down.post(tap: .cghidEventTap)
    usleep(hold)
    up.post(tap: .cghidEventTap)
    return at
  }
}
