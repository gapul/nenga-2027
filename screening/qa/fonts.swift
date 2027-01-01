// swift qa/fonts.swift /path/to/xterm-256color.ansi
// Read a capture as data, without emitting its terminal controls.
// CoreText measures natural glyph advances. A terminal can override them with its cell grid.
import AppKit
import CoreText
import Foundation

guard CommandLine.arguments.count == 2 else {
    fputs("usage: swift qa/fonts.swift CAPTURE.ansi\n", stderr)
    exit(2)
}
let input = try String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8)
let text = input.replacingOccurrences(of: "\u{1B}\\[[?0-9;]*[a-zA-Z]", with: "", options: .regularExpression)
let kinds = ["ascii", "braille", "japanese", "symbols"]
var groups = [String: Set<UInt16>]()
for scalar in text.unicodeScalars where scalar.value >= 32 {
    let category: String
    switch scalar.value {
    case 32...126: category = "ascii"
    case 0x2800...0x28ff: category = "braille"
    case 0x3000...0x30ff, 0x4e00...0x9fff: category = "japanese"
    case 0x80...0xffff: category = "symbols"
    default: fatalError("Unexpected non-BMP or control character in capture")
    }
    groups[category, default: []].insert(UInt16(scalar.value))
}
func name(_ font: CTFont) -> String {
    CTFontCopyPostScriptName(font) as String
}
func native(_ code: UInt16, _ font: CTFont) -> Bool {
    var c = code
    var glyph: CGGlyph = 0
    return CTFontGetGlyphsForCharacters(font, &c, &glyph, 1) && glyph != 0
}
func measure(_ code: UInt16, _ font: CTFont) -> (face: String, width: Double, missing: Bool) {
    let attr = NSAttributedString(string: String(UnicodeScalar(code)!), attributes: [
        NSAttributedString.Key(kCTFontAttributeName as String): font
    ])
    let line = CTLineCreateWithAttributedString(attr)
    let width = CTLineGetTypographicBounds(line, nil, nil, nil)
    let runs = CTLineGetGlyphRuns(line) as! [CTRun]
    guard let run = runs.first, CTRunGetGlyphCount(run) > 0 else { return ("missing", width, true) }
    let attrs = CTRunGetAttributes(run) as NSDictionary
    let actual = attrs[kCTFontAttributeName] as! CTFont
    var glyph: CGGlyph = 0
    CTRunGetGlyphs(run, CFRange(location: 0, length: 1), &glyph)
    return (name(actual), width, glyph == 0)
}
let monoURL = URL(fileURLWithPath: "/System/Library/Fonts/SFNSMono.ttf")
let sfFaces = CTFontManagerCreateFontDescriptorsFromURL(monoURL as CFURL) as? [CTFontDescriptor] ?? []
let names = [".SFNSMono-Regular", "Menlo-Regular", "system-mono", "Courier", "AndaleMono", "CourierNewPSMT", "PTMono-Regular"]
for requested in names {
    let font: CTFont
    if requested == "system-mono" {
        font = NSFont.monospacedSystemFont(ofSize: 16, weight: .regular) as CTFont
    } else if requested == ".SFNSMono-Regular",
              let face = sfFaces.map({ CTFontCreateWithFontDescriptor($0, 16, nil) }).first(where: { name($0) == requested }) {
        font = face
    } else {
        font = CTFontCreateWithName(requested as CFString, 16, nil)
    }
    guard name(font) == requested || requested == "system-mono" else {
        print("Unavailable: \(requested) resolved to \(name(font))")
        continue
    }
    let cell = measure(0x4d, font).width
    print(String(format: "%@ 16pt: one ASCII cell %.3fpt", name(font), cell))
    for category in kinds {
        let codes = groups[category, default: []].sorted()
        let expected = category == "japanese" ? 2.0 : 1.0
        var faces = [String: Int]()
        var ratios = [Double]()
        var missing = 0
        var nativeCount = 0
        for code in codes {
            if native(code, font) { nativeCount += 1 }
            let result = measure(code, font)
            faces[result.face, default: 0] += 1
            ratios.append(result.width / cell)
            if result.missing { missing += 1 }
        }
        let widths = String(format: "%.3f..%.3f", ratios.min() ?? 0, ratios.max() ?? 0)
        let off = ratios.filter { abs($0 - expected) > 0.05 }.count
        let resolved = faces.keys.sorted().map { "\($0)=\(faces[$0]!)" }.joined(separator: ", ")
        print("  \(category) native \(nativeCount)/\(codes.count), missing after fallback \(missing), cells \(widths), off by >0.05 cell \(off) [\(resolved)]")
    }
}
