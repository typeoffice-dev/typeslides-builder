// Takes a picture of the main display through ScreenCaptureKit at its pixel size, without the
// pointer, into a PNG that carries the display's colour profile: `grab <out.png>`. Prints when the
// picture was asked for and when it came back, in ns of CLOCK_UPTIME_RAW, the clock the slide-show
// driver times its inputs by.

import CoreGraphics
import Foundation
import ImageIO
import ScreenCaptureKit
import UniformTypeIdentifiers

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write("usage: grab <out.png>\n".data(using: .utf8)!)
    exit(2)
}
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let done = DispatchSemaphore(value: 0)
var failed = false
Task {
    defer { done.signal() }
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        guard let display = content.displays.first(where: { $0.displayID == CGMainDisplayID() }) else {
            FileHandle.standardError.write("no main display\n".data(using: .utf8)!)
            failed = true
            return
        }
        let mode = CGDisplayCopyDisplayMode(CGMainDisplayID())
        let config = SCStreamConfiguration()
        config.width = mode?.pixelWidth ?? display.width * 2
        config.height = mode?.pixelHeight ?? display.height * 2
        config.showsCursor = false
        let filter = SCContentFilter(display: display, excludingWindows: [])
        let asked = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
        let came = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        guard let dest = CGImageDestinationCreateWithURL(out as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            failed = true
            return
        }
        CGImageDestinationAddImage(dest, image, nil)
        guard CGImageDestinationFinalize(dest) else {
            failed = true
            return
        }
        print(asked, came)
    } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        failed = true
    }
}
done.wait()
exit(failed ? 1 : 0)
