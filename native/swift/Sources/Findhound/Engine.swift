import Foundation

/// The `finder palette` child process. It answers one line at a time, and each reply
/// ends in NUL. All calls run in order on one queue, so replies can't get mixed up.
final class Engine: @unchecked Sendable {
    struct Reply {
        /// Counts the searches this process has answered, as the palette does.
        let number: Int
        /// Changes when the process was started again. Older lists are then gone.
        let run: Int
        let text: String
    }

    private let queue = DispatchQueue(label: "finder", qos: .userInteractive)
    private var process: Process?
    private var input: FileHandle?
    private var output: Int32 = -1
    private var rest = Data()
    private var number = 0
    private var run = 0

    init() {
        signal(SIGPIPE, SIG_IGN)
    }

    deinit { try? input?.close() }

    /// Run a search. The reply is nil when the finder can't be reached.
    func search(_ query: String, then: @escaping (Reply?) -> Void) {
        queue.async { then(self.searchNow(query)) }
    }

    /// Wait for a search, but not longer than this. For the list a window opens with.
    func search(_ query: String, within seconds: Double, then: @escaping (Reply?) -> Void) {
        let state = Early()
        let ready = DispatchSemaphore(value: 0)
        queue.async {
            let reply = self.searchNow(query)
            let direct = state.lock.withLock {
                if state.waiting { state.reply = .some(reply) }
                return state.waiting
            }
            if direct { ready.signal() } else { DispatchQueue.main.async { then(reply) } }
        }
        _ = ready.wait(timeout: .now() + seconds)
        let reply = state.lock.withLock {
            state.waiting = false
            return state.reply
        }
        if let reply { then(reply) }
    }

    /// Whether someone still waits for the reply, or the reply itself.
    private final class Early: @unchecked Sendable {
        let lock = NSLock()
        var waiting = true
        var reply: Reply??
        var text: String?
    }

    /// Ask for something other than a search, such as the settings.
    func ask(_ line: String, then: @escaping (String?) -> Void) {
        queue.async { then(self.exchange("\t" + line)) }
    }

    /// The same for what the window needs before it is drawn. Nil if that takes too long.
    func ask(_ line: String, within seconds: Double) -> String? {
        let state = Early()
        let ready = DispatchSemaphore(value: 0)
        queue.async {
            let reply = self.exchange("\t" + line)
            state.lock.withLock { state.text = reply }
            ready.signal()
        }
        _ = ready.wait(timeout: .now() + seconds)
        return state.lock.withLock { state.text }
    }

    /// Open a result. This has no reply.
    func tell(_ line: String) {
        queue.async { _ = self.write("\t" + line) }
    }

    func searchNow(_ query: String) -> Reply? {
        let line = String(query.map { "\r\n\t".contains($0) ? " " : $0 })
        // A process that ended gets one fresh start.
        for _ in 0..<2 {
            if let text = exchange(line) {
                number += 1
                return Reply(number: number, run: run, text: text)
            }
        }
        return nil
    }

    private func exchange(_ line: String) -> String? {
        guard start(), write(line) else { return nil }
        while true {
            if let end = rest.firstIndex(of: 0) {
                let text = String(decoding: rest[..<end], as: UTF8.self)
                rest = Data(rest[rest.index(after: end)...])
                return text
            }
            var chunk = [UInt8](repeating: 0, count: 65536)
            let count = read(output, &chunk, chunk.count)
            if count < 0 && errno == EINTR { continue }
            guard count > 0 else {
                stop()
                return nil
            }
            rest.append(contentsOf: chunk[..<count])
        }
    }

    private func write(_ line: String) -> Bool {
        do {
            try input?.write(contentsOf: Data((line + "\n").utf8))
            return input != nil
        } catch {
            stop()
            return false
        }
    }

    private func start() -> Bool {
        if process != nil { return true }
        let child = Process()
        child.executableURL = Self.finder
        child.arguments = ["palette", "--retry", "--excerpts"]
        let (to, from) = (Pipe(), Pipe())
        child.standardInput = to
        child.standardOutput = from
        do { try child.run() } catch { return false }
        // Only the child should hold its ends, so the pipes close when either side ends.
        try? to.fileHandleForReading.close()
        try? from.fileHandleForWriting.close()
        process = child
        input = to.fileHandleForWriting
        output = dup(from.fileHandleForReading.fileDescriptor)
        rest = Data()
        number = 0
        run += 1
        return true
    }

    private func stop() {
        try? input?.close()
        if output >= 0 { close(output) }
        output = -1
        process = nil
        input = nil
    }

    /// The packaged app has the finder beside it. Development builds use the checkout.
    static var finder: URL {
        if let path = ProcessInfo.processInfo.environment["FINDHOUND_FINDER"] {
            return URL(fileURLWithPath: path)
        }
        if let beside { return beside }
        let new = home.appendingPathComponent("findhound/target/release/finder")
        // Where the checkout was before the new name.
        let old = support.appendingPathComponent("Recall/target/release/finder")
        let files = FileManager.default
        return files.fileExists(atPath: old.path) && !files.fileExists(atPath: new.path) ? old : new
    }

    /// The finder inside the packaged app.
    static var beside: URL? {
        let here = Bundle.main.executableURL?.resolvingSymlinksInPath()
        let path = here?.deletingLastPathComponent().appendingPathComponent("finder")
        return path.flatMap { FileManager.default.isExecutableFile(atPath: $0.path) ? $0 : nil }
    }

    static var home: URL {
        URL(fileURLWithPath: ProcessInfo.processInfo.environment["HOME"] ?? NSHomeDirectory())
    }
    static var support: URL { home.appendingPathComponent("Library/Application Support") }
}
