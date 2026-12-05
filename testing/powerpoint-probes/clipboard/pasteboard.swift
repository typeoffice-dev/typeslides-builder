// Reads and writes the general pasteboard for the clipboard probe.
//
//   pasteboard count                    the change count
//   pasteboard dump <dir>               every item's types, one file per type under <dir>/<item>/,
//                                       and one line per type: item, type, bytes, leading bytes
//   pasteboard save <dir>               the same dump, kept to restore the person's clipboard
//   pasteboard restore <dir>            writes back what `save` kept, item by item, type by type
//   pasteboard write <type> <file>...   clears the pasteboard and writes one item holding each
//                                       <type> <file> pair given
//
// A type name becomes a file name with every character outside [A-Za-z0-9._-] written as %XX,
// so `restore` reads the type back from the file name.
import AppKit
import Foundation

let board = NSPasteboard.general

func fileName(_ type: String) -> String {
    var out = ""
    for byte in type.utf8 {
        let c = Character(UnicodeScalar(byte))
        if c.isASCII && (c.isLetter || c.isNumber || c == "." || c == "_" || c == "-") {
            out.append(c)
        } else {
            out += String(format: "%%%02X", byte)
        }
    }
    return out
}

func typeName(_ file: String) -> String {
    var bytes: [UInt8] = []
    let chars = Array(file.utf8)
    var i = 0
    while i < chars.count {
        if chars[i] == UInt8(ascii: "%"), i + 2 < chars.count,
            let v = UInt8(String(bytes: chars[(i + 1)...(i + 2)], encoding: .ascii) ?? "", radix: 16)
        {
            bytes.append(v)
            i += 3
        } else {
            bytes.append(chars[i])
            i += 1
        }
    }
    return String(decoding: bytes, as: UTF8.self)
}

func lead(_ data: Data) -> String {
    let head = data.prefix(16)
    let hex = head.map { String(format: "%02x", $0) }.joined()
    let text = String(decoding: head.map { (32..<127).contains($0) ? $0 : UInt8(ascii: ".") }, as: UTF8.self)
    return "\(hex) \(text)"
}

func dump(_ dir: String, quiet: Bool) throws {
    let fm = FileManager.default
    for (n, item) in (board.pasteboardItems ?? []).enumerated() {
        let folder = "\(dir)/\(n)"
        try fm.createDirectory(atPath: folder, withIntermediateDirectories: true)
        for type in item.types {
            let data = item.data(forType: type) ?? Data()
            try data.write(to: URL(fileURLWithPath: "\(folder)/\(fileName(type.rawValue))"))
            if !quiet {
                print("\(n)\t\(type.rawValue)\t\(data.count)\t\(lead(data))")
            }
        }
    }
}

func restore(_ dir: String) throws {
    let fm = FileManager.default
    var items: [NSPasteboardItem] = []
    let folders = (try? fm.contentsOfDirectory(atPath: dir)) ?? []
    for folder in folders.compactMap({ Int($0) }).sorted() {
        let item = NSPasteboardItem()
        for file in try fm.contentsOfDirectory(atPath: "\(dir)/\(folder)").sorted() {
            let data = try Data(contentsOf: URL(fileURLWithPath: "\(dir)/\(folder)/\(file)"))
            item.setData(data, forType: NSPasteboard.PasteboardType(typeName(file)))
        }
        items.append(item)
    }
    board.clearContents()
    if !items.isEmpty && !board.writeObjects(items) {
        throw NSError(domain: "pasteboard", code: 2, userInfo: [NSLocalizedDescriptionKey: "restore refused"])
    }
}

func write(_ pairs: ArraySlice<String>) throws {
    let item = NSPasteboardItem()
    var rest = pairs
    while rest.count >= 2 {
        let type = rest.removeFirst()
        let file = rest.removeFirst()
        let data = try Data(contentsOf: URL(fileURLWithPath: file))
        item.setData(data, forType: NSPasteboard.PasteboardType(type))
    }
    board.clearContents()
    if !board.writeObjects([item]) {
        throw NSError(domain: "pasteboard", code: 2, userInfo: [NSLocalizedDescriptionKey: "write refused"])
    }
}

let args = CommandLine.arguments
do {
    switch args.count > 1 ? args[1] : "" {
    case "count":
        print(board.changeCount)
    case "dump" where args.count == 3:
        try dump(args[2], quiet: false)
    case "save" where args.count == 3:
        try dump(args[2], quiet: true)
    case "restore" where args.count == 3:
        try restore(args[2])
    case "write" where args.count >= 4 && args.count % 2 == 0:
        try write(args[2...])
    default:
        FileHandle.standardError.write("usage: pasteboard count | dump <dir> | save <dir> | restore <dir> | write <type> <file>...\n".data(using: .utf8)!)
        exit(64)
    }
} catch {
    FileHandle.standardError.write("\(error.localizedDescription)\n".data(using: .utf8)!)
    exit(1)
}
