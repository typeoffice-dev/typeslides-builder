// Records the sound one application plays, through ScreenCaptureKit, into a 16-bit mono WAV:
// `capture_audio <bundle id> <seconds> <out.wav>`, or `capture_audio all <seconds> <out.wav>` for the whole
// display's sound (every application but this one). No picture is kept: the stream asks for a 16 x 9
// frame and prints, for each frame, its time and the colour of its centre pixel (a slide's flat
// background names the slide), and the time of the first audio sample, which is the WAV's zero.
// Times are seconds from the stream's first sample, on the stream's own clock.

import AVFoundation
import CoreMedia
import Foundation
import ScreenCaptureKit

guard CommandLine.arguments.count == 4, let seconds = Double(CommandLine.arguments[2]) else {
    FileHandle.standardError.write("usage: capture_audio <bundle id> <seconds> <out.wav>\n".data(using: .utf8)!)
    exit(2)
}
let bundleId = CommandLine.arguments[1]
let out = URL(fileURLWithPath: CommandLine.arguments[3])

final class Sink: NSObject, SCStreamOutput {
    var file: AVAudioFile?
    var failure: Error?
    var zero: CMTime?
    var lastColour = ""
    let lock = NSLock()

    func seconds(_ buffer: CMSampleBuffer) -> Double {
        lock.lock()
        defer { lock.unlock() }
        let t = CMSampleBufferGetPresentationTimeStamp(buffer)
        if zero == nil { zero = t }
        return CMTimeGetSeconds(CMTimeSubtract(t, zero!))
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        if type == .screen {
            guard let image = CMSampleBufferGetImageBuffer(buffer) else { return }
            CVPixelBufferLockBaseAddress(image, .readOnly)
            defer { CVPixelBufferUnlockBaseAddress(image, .readOnly) }
            guard let base = CVPixelBufferGetBaseAddress(image) else { return }
            let row = CVPixelBufferGetBytesPerRow(image)
            let p = base.advanced(by: (CVPixelBufferGetHeight(image) / 2) * row + (CVPixelBufferGetWidth(image) / 2) * 4)
                .assumingMemoryBound(to: UInt8.self)
            let colour = String(format: "%02x%02x%02x", p[2], p[1], p[0])
            if colour != lastColour {
                lastColour = colour
                print(String(format: "frame %.3f %@", seconds(buffer), colour))
                fflush(stdout)
            }
            return
        }
        guard type == .audio, failure == nil else { return }
        if file == nil {
            print(String(format: "audio %.3f", seconds(buffer)))
            fflush(stdout)
        }
        guard let format = buffer.formatDescription,
              let asbd = CMAudioFormatDescriptionGetStreamBasicDescription(format)?.pointee,
              let inFormat = AVAudioFormat(streamDescription: [asbd]) else { return }
        let frames = AVAudioFrameCount(CMSampleBufferGetNumSamples(buffer))
        guard let pcm = AVAudioPCMBuffer(pcmFormat: inFormat, frameCapacity: frames) else { return }
        pcm.frameLength = frames
        let status = CMSampleBufferCopyPCMDataIntoAudioBufferList(
            buffer, at: 0, frameCount: Int32(frames), into: pcm.mutableAudioBufferList)
        guard status == noErr else { return }
        do {
            if file == nil {
                let settings: [String: Any] = [
                    AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: inFormat.sampleRate,
                    AVNumberOfChannelsKey: inFormat.channelCount, AVLinearPCMBitDepthKey: 16,
                    AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false,
                ]
                file = try AVAudioFile(forWriting: out, settings: settings,
                                       commonFormat: inFormat.commonFormat, interleaved: inFormat.isInterleaved)
            }
            try file?.write(from: pcm)
        } catch {
            failure = error
        }
    }
}

let sink = Sink()
let done = DispatchSemaphore(value: 0)
var failed = false
Task {
    defer { done.signal() }
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else {
            FileHandle.standardError.write("no display\n".data(using: .utf8)!)
            failed = true
            return
        }
        let filter: SCContentFilter
        if bundleId == "all" {
            filter = SCContentFilter(display: display, excludingApplications: [], exceptingWindows: [])
        } else {
            guard let app = content.applications.first(where: { $0.bundleIdentifier == bundleId }) else {
                FileHandle.standardError.write("no running \(bundleId)\n".data(using: .utf8)!)
                failed = true
                return
            }
            filter = SCContentFilter(display: display, including: [app], exceptingWindows: [])
        }
        let config = SCStreamConfiguration()
        config.width = 16
        config.height = 9
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.capturesAudio = true
        config.excludesCurrentProcessAudio = true
        config.sampleRate = 48000
        config.channelCount = 1
        let stream = SCStream(filter: filter, configuration: config, delegate: nil)
        try stream.addStreamOutput(sink, type: .audio, sampleHandlerQueue: DispatchQueue(label: "audio"))
        try stream.addStreamOutput(sink, type: .screen, sampleHandlerQueue: DispatchQueue(label: "screen"))
        try await stream.startCapture()
        try await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
        try await stream.stopCapture()
        if let error = sink.failure { throw error }
    } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        failed = true
    }
}
done.wait()
exit(failed ? 1 : 0)
