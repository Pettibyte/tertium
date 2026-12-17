// Executes the small set of native host effects requested by Rust.
import CryptoKit
import Foundation

struct HostRequests {
    func run(_ request: HostRequest) async throws -> HostOutcome {
        // Delay never blocks the main actor. A cancelled task must not send a result.
        if request.kind == .delay {
            guard let ms = request.ms else { return HostOutcome(kind: .error, code: .unavailable) }
            let limit: UInt32 = 10_000
            try await Task.sleep(for: .milliseconds(Int64(min(ms, limit))))
            return ms > limit ? HostOutcome(kind: .error, code: .timeout) : HostOutcome(kind: .ok)
        }
        guard let key = request.key else { return HostOutcome(kind: .error, code: .unavailable) }
        return storage(request, key: key)
    }

    private func storage(_ request: HostRequest, key: String) -> HostOutcome {
        // Use the app's sandbox and a fixed-length filename, never an app-provided path.
        let manager = FileManager.default
        do {
            let support = try manager.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                          appropriateFor: nil, create: true)
            let directory = support.appendingPathComponent("TertiumStorage", isDirectory: true)
            let file = directory.appendingPathComponent(SHA256.hash(data: Data(key.utf8))
                .map { String(format: "%02x", $0) }.joined())
            switch request.kind {
            case .storageGet:
                return try HostOutcome(kind: .ok, value: String(contentsOf: file, encoding: .utf8))
            case .storageSet:
                #if targetEnvironment(simulator)
                // Test error propagation without filling the guest disk or modifying its permissions.
                let args = ProcessInfo.processInfo.arguments
                if let flag = args.firstIndex(of: "--tertium-simulator-write-error"),
                   args.indices.contains(flag + 1), let code = HostOutcome.Code(rawValue: args[flag + 1]) {
                    return HostOutcome(kind: .error, code: code)
                }
                #endif
                guard let value = request.value else { return HostOutcome(kind: .error, code: .unavailable) }
                try manager.createDirectory(at: directory, withIntermediateDirectories: true)
                try Data(value.utf8).write(to: file, options: .atomic)
                return HostOutcome(kind: .ok)
            case .storageRemove:
                try manager.removeItem(at: file)
                return HostOutcome(kind: .ok)
            case .delay:
                return HostOutcome(kind: .error, code: .unavailable)
            }
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {
            // A missing read and a successful removal are distinct outcomes.
            if request.kind == .storageGet { return HostOutcome(kind: .missing) }
            if request.kind == .storageRemove { return HostOutcome(kind: .ok) }
            return HostOutcome(kind: .error, code: .unavailable)
        } catch let error as CocoaError where error.code == .fileWriteOutOfSpace {
            return HostOutcome(kind: .error, code: .quota)
        } catch {
            return HostOutcome(kind: .error, code: .unavailable)
        }
    }
}
