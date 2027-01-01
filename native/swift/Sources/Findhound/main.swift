import Foundation

let arguments = CommandLine.arguments
if ProcessInfo.processInfo.environment["FINDHOUND_PROBE"] != nil {
    // For native/parity.py: one search per line, answered with the IDs in order.
    let engine = Engine()
    while let query = readLine() {
        let lines = engine.searchNow(query)!.text.split(separator: "\n")
        print(lines.map { Item(line: $0)!.key }.joined(separator: ","))
    }
} else if let i = arguments.firstIndex(of: "--snap"), arguments.indices.contains(i + 1) {
    MainActor.assumeIsolated { Snapshot.write(to: arguments[i + 1]) }
} else {
    FindhoundApp.main()
}
