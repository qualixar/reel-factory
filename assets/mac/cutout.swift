// Cuts the speaker out of a video with Apple's Vision framework. Nothing is uploaded or downloaded.
// Usage: cutout <video> <width> <height> <step> > mask.gray   (one byte per pixel, every <step>th frame)
// With a step above 1 it also prints "face <seconds> <x> <y> <w> <h>" lines, as parts of the picture from its top left.
import AVFoundation
import CoreImage
import Vision

func fail(_ text: String) -> Never {
    FileHandle.standardError.write((text + "\n").data(using: .utf8)!)
    exit(1)
}

let args = CommandLine.arguments
guard args.count == 5, let width = Int(args[2]), let height = Int(args[3]), let step = Int(args[4]), step > 0 else { fail("usage: cutout <video> <width> <height> <step>") }
let asset = AVURLAsset(url: URL(fileURLWithPath: args[1]))
guard let track = asset.tracks(withMediaType: .video).first, let reader = try? AVAssetReader(asset: asset) else { fail("cannot read the video") }
let output = AVAssetReaderTrackOutput(track: track, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
output.alwaysCopiesSampleData = false
reader.add(output)
guard reader.startReading() else { fail("cannot start reading the video") }

let context = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])
let person = VNGeneratePersonSegmentationRequest()
person.qualityLevel = .accurate
person.outputPixelFormat = kCVPixelFormatType_OneComponent8
let sequence = VNSequenceRequestHandler()
let frame = CGRect(x: 0, y: 0, width: width, height: height)
var bytes = [UInt8](repeating: 0, count: width * height)
var written = 0, seen = 0

func note(_ text: String) { FileHandle.standardError.write((text + "\n").data(using: .utf8)!) }

func printFace(_ buffer: CVPixelBuffer, at time: Double) {
    let request = VNDetectFaceRectanglesRequest()
    try? VNImageRequestHandler(cvPixelBuffer: buffer).perform([request])
    guard let box = request.results?.map(\.boundingBox).max(by: { $0.width < $1.width }) else { return }
    note(String(format: "face %.3f %.4f %.4f %.4f %.4f", time, box.minX, 1 - box.maxY, box.width, box.height))
}

/// The mask at full size, its edge pulled to the real edge in the picture so hair keeps its shape.
func sharpened(_ mask: CVPixelBuffer, _ picture: CIImage) -> CIImage {
    let small = CIImage(cvPixelBuffer: mask)
    let guided = CIFilter(name: "CIEdgePreserveUpsampleFilter", parameters: [
        kCIInputImageKey: picture, "inputSmallImage": small, "inputSpatialSigma": 3.0, "inputLumaSigma": 0.15,
    ])?.outputImage
    let scale = CGAffineTransform(scaleX: picture.extent.width / small.extent.width, y: picture.extent.height / small.extent.height)
    return (guided ?? small.transformed(by: scale)).cropped(to: picture.extent)
}

while let sample = output.copyNextSampleBuffer() {
    defer { seen += 1 }
    if seen % step != 0 { continue }
    autoreleasepool {
        guard let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
        let picture = CIImage(cvPixelBuffer: buffer)
        do { try sequence.perform([person], on: buffer) } catch { fail("Vision: \(error.localizedDescription)") }
        guard let mask = person.results?.first?.pixelBuffer else { fail("no person was found") }
        let full = sharpened(mask, picture).transformed(by: CGAffineTransform(scaleX: CGFloat(width) / picture.extent.width, y: CGFloat(height) / picture.extent.height))
        context.render(full, toBitmap: &bytes, rowBytes: width, bounds: frame, format: .R8, colorSpace: nil)
        bytes.withUnsafeBytes { raw in
            if fwrite(raw.baseAddress, 1, raw.count, stdout) != raw.count { fail("the next program stopped reading") }
        }
        if step > 1 { printFace(buffer, at: CMSampleBufferGetPresentationTimeStamp(sample).seconds) }
        written += 1
    }
}
if reader.status == .failed || written == 0 { fail("the video could not be read to the end") }
