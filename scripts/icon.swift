import AppKit

let output = CommandLine.arguments[1]
try FileManager.default.createDirectory(atPath: output, withIntermediateDirectories: true)

func draw(_ pixels: Int) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    let side = CGFloat(pixels)
    let body = NSRect(x: side * 0.1, y: side * 0.1, width: side * 0.8, height: side * 0.8)
    let shape = NSBezierPath(roundedRect: body, xRadius: side * 0.18, yRadius: side * 0.18)
    NSGradient(
        starting: NSColor(red: 0.42, green: 0.36, blue: 0.98, alpha: 1),
        ending: NSColor(red: 0.05, green: 0.55, blue: 1, alpha: 1))!.draw(in: shape, angle: -60)
    let key = side * 0.115
    let gap = side * 0.028
    let lift: [CGFloat] = [0, 0.03, 0.03, 0]
    for half in 0..<2 {
        for column in 0..<2 {
            for row in 0..<3 {
                let index = half * 2 + column
                let x = side * (half == 0 ? 0.185 : 0.557) + CGFloat(column) * (key + gap)
                let y = side * (0.27 + lift[index]) + CGFloat(row) * (key + gap)
                let accent = row == 2 && (index == 1 || index == 2)
                NSColor.white.withAlphaComponent(accent ? 1 : 0.62).setFill()
                NSBezierPath(
                    roundedRect: NSRect(x: x, y: y, width: key, height: key),
                    xRadius: side * 0.028, yRadius: side * 0.028
                ).fill()
            }
        }
    }
    return bitmap.representation(using: .png, properties: [:])!
}

for size in [16, 32, 128, 256, 512] {
    try draw(size).write(to: URL(fileURLWithPath: "\(output)/icon_\(size)x\(size).png"))
    try draw(size * 2).write(to: URL(fileURLWithPath: "\(output)/icon_\(size)x\(size)@2x.png"))
}
