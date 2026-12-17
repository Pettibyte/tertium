// Owns one matched-build Rust handle. Workers only post registration numbers.
import Foundation

@MainActor
final class NativeSession {
    private static var lastRegistration: UInt64 = 0
    private static var listeners: [UInt64: @MainActor () -> Void] = [:]
    private let registration: UInt64
    private var handle: OpaquePointer?
    let id: UInt32

    private nonisolated static func postWake(_ number: UInt64) {
        // Rust can call this entry point on any worker. Only the deferred block is isolated.
        DispatchQueue.main.async { NativeSession.listeners[number]?() }
    }

    init(wake: @escaping @MainActor () -> Void) throws {
        // Never recycle an ID: a worker can post even after we unregister it.
        guard Self.lastRegistration < .max else { throw Failure.open }
        Self.lastRegistration += 1
        registration = Self.lastRegistration
        var sessionID: UInt32 = 0
        // Without @Sendable the C callback inherits MainActor and traps before a worker can post its wake.
        guard let pointer = tertium_ios_open(registration, { @Sendable in NativeSession.postWake($0) }, &sessionID) else {
            throw Failure.open
        }
        guard sessionID != 0 else {
            tertium_ios_close(pointer)
            throw Failure.open
        }
        handle = pointer
        id = sessionID
        Self.listeners[registration] = wake
    }

    isolated deinit {
        // Even window teardown must release Rust state on the owner thread.
        close()
    }

    func close() {
        // Queued callbacks must resolve to nothing before the Rust handle is freed.
        guard let handle else { return }
        Self.listeners.removeValue(forKey: registration)
        self.handle = nil
        tertium_ios_close(handle)
    }

    func dispatch(_ event: SessionEvent) throws -> SessionBatch? {
        // A rejected input consumes no sequence. A missing or unreadable response is fatal.
        guard let handle else { throw Failure.closed }
        let json = String(decoding: try JSONEncoder().encode(event), as: UTF8.self)
        guard let pointer = json.withCString({ tertium_ios_dispatch(handle, $0) }) else {
            throw Failure.dispatch
        }
        defer { tertium_ios_free(pointer) }
        let data = Data(bytes: pointer, count: strlen(pointer))
        if data == Data(#"{"rejected":true}"#.utf8) { return nil }
        return try JSONDecoder().decode(SessionBatch.self, from: data)
    }

    enum Failure: Error { case open, closed, dispatch }
}
