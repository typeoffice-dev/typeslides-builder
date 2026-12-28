// Records a part of the main display into a movie while a slide show plays, for the shows whose
// moments one by one (grab.swift) are too few: `stream <out.mp4> <x> <y> <w> <h> <width> <height>`,
// the part in points from the display's top left, the movie in pixels. The pointer is left out.
//
// A frame stands in the movie at the time the display showed it, counted from the first one, so a
// picture that does not change is one frame however long it stands. Colours are written as sRGB
// through the BT.709 matrix in limited range, as PowerPoint's own movies are read. Prints
// `ready <ns>` with the first frame's time on CLOCK_UPTIME_RAW, the clock click.swift and grab.swift
// print; stops at the end of its standard input and prints `written <frames> <frames left out>`.

import AVFoundation
import CoreGraphics
import CoreMedia
import Foundation
import ScreenCaptureKit

/// Writes the stream's frames into the movie as they come.
final class Recorder: NSObject, SCStreamOutput, SCStreamDelegate {
    private let writer: AVAssetWriter
    private let input: AVAssetWriterInput
    private let adaptor: AVAssetWriterInputPixelBufferAdaptor
    private var last: CMTime?
    private(set) var written = 0
    private(set) var leftOut = 0
    private(set) var failure: String?

    init(out: URL, width: Int, height: Int) throws {
        writer = try AVAssetWriter(outputURL: out, fileType: .mp4)
        input = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: width,
            AVVideoHeightKey: height,
            AVVideoCompressionPropertiesKey: [
                AVVideoAverageBitRateKey: 60_000_000,
                AVVideoExpectedSourceFrameRateKey: 60,
                AVVideoAllowFrameReorderingKey: false,
                AVVideoMaxKeyFrameIntervalKey: 60,
            ] as [String: Any],
        ])
        input.expectsMediaDataInRealTime = true
        adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil)
        writer.add(input)
        super.init()
        guard writer.startWriting() else {
            throw writer.error ?? CocoaError(.fileWriteUnknown)
        }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen, sample.isValid, let pixels = sample.imageBuffer,
              let notes = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let status = notes.first?[.status] as? Int, SCFrameStatus(rawValue: status) == .complete
        else { return }
        let at = sample.presentationTimeStamp
        if last == nil {
            writer.startSession(atSourceTime: at)
            print("ready", UInt64(at.seconds * 1e9))
            fflush(stdout)
        }
        // A frame the writer cannot take at once is left out and counted.
        if input.isReadyForMoreMediaData, adaptor.append(pixels, withPresentationTime: at) {
            written += 1
            last = at
        } else {
            leftOut += 1
            last = last ?? at
        }
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        failure = "\(error)"
    }

    /// Ends the movie; the last frame stands until `now`.
    func finish(now: CMTime) async {
        if let last {
            writer.endSession(atSourceTime: max(now, last))
        }
        input.markAsFinished()
        await writer.finishWriting()
        if writer.status != .completed {
            failure = "\(writer.error.map { "\($0)" } ?? "the movie was not written")"
        }
    }
}

let a = CommandLine.arguments
guard a.count == 8, let x = Double(a[2]), let y = Double(a[3]), let w = Double(a[4]), let h = Double(a[5]),
      let width = Int(a[6]), let height = Int(a[7])
else {
    FileHandle.standardError.write("usage: stream <out.mp4> <x> <y> <w> <h> <width> <height>\n".data(using: .utf8)!)
    exit(2)
}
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
        let config = SCStreamConfiguration()
        config.sourceRect = CGRect(x: x, y: y, width: w, height: h)
        config.width = width
        config.height = height
        config.minimumFrameInterval = CMTime(value: 1, timescale: 60)
        config.queueDepth = 8
        config.showsCursor = false
        config.colorSpaceName = CGColorSpace.sRGB
        config.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        config.colorMatrix = CGDisplayStream.yCbCrMatrix_ITU_R_709_2
        let recorder = try Recorder(out: URL(fileURLWithPath: a[1]), width: width, height: height)
        let stream = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: config, delegate: recorder)
        let queue = DispatchQueue(label: "frames", qos: .userInteractive)
        try stream.addStreamOutput(recorder, type: .screen, sampleHandlerQueue: queue)
        try await stream.startCapture()
        await withCheckedContinuation { (ended: CheckedContinuation<Void, Never>) in
            Thread.detachNewThread {
                while readLine() != nil {}
                ended.resume()
            }
        }
        let now = CMClockGetTime(CMClockGetHostTimeClock())
        try? await stream.stopCapture()
        queue.sync {}
        await recorder.finish(now: now)
        if let failure = recorder.failure {
            FileHandle.standardError.write("\(failure)\n".data(using: .utf8)!)
            failed = true
        }
        print("written", recorder.written, recorder.leftOut)
    } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        failed = true
    }
}
done.wait()
exit(failed ? 1 : 0)
