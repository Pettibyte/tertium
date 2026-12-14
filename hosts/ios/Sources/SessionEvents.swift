// Wire types and pre-effect checks shared by the generated app and macOS fixture tests.
import A2UICore
import OrderedJSON

struct SessionEvent: Encodable {
    enum Kind: String, Encodable { case startup, attached, action, navigate, lifecycle, result, wake }
    let kind: Kind
    var requestId: UInt32? = nil
    var pageInstanceId: UInt32? = nil
    var name: String? = nil
    var surfaceId: String? = nil
    var sourceComponentId: String? = nil
    var context: [String: JSONValue]? = nil
    var path: String? = nil
    var mode: NavigationMode? = nil
    var foreground: Bool? = nil
    var sessionId: UInt32? = nil
    var requestKind: HostRequest.Kind? = nil
    var outcome: HostOutcome? = nil

    static func action(_ event: RendererAction, pageId: UInt32) -> SessionEvent {
        // Identify the page instance even when another page uses the same surface ID.
        SessionEvent(kind: .action, pageInstanceId: pageId, name: event.name,
                     surfaceId: event.surfaceID, sourceComponentId: event.sourceComponentID,
                     context: event.context)
    }
}

struct SessionBatch: Decodable {
    let sessionId: UInt32
    var sequence: UInt32
    let messages: [JSONValue]
    let requests: [HostRequest]
    let history: History?
    let mount: Mount?
    let languageTag: String?
    let themeMode: ThemeMode?
    let drawerLabels: DrawerLabels?
}

// Keep the wire format independent of SwiftUI for host contract tests.
enum ThemeMode: String, Decodable { case system, light, dark }

struct DrawerLabels: Decodable {
    let open: String
    let close: String
    let navigation: String
    let back: String
    let entries: [String: String]
}

enum NavigationMode: String, Codable { case push, replace, traverse }

struct History: Decodable {
    let path: String
    let mode: NavigationMode
}

struct Mount: Decodable {
    enum State: String, Decodable { case page, notFound, forbidden }
    let state: State
    let pageInstanceId: UInt32?
    let surfaceId: String?
    let pattern: String?
}

struct SessionOrder {
    let id: UInt32
    private(set) var sequence: UInt32 = 0
    private(set) var history: [String] = []
    private(set) var stopped = false
    enum Failure: Error { case invalidBatch }

    mutating func accept(_ batch: SessionBatch, back: Bool) throws {
        // Fail closed before history, rendering, or a platform write, even on duplicates.
        guard !stopped else { throw Failure.invalidBatch }
        stopped = true
        guard id != 0, batch.sessionId == id, sequence < .max, batch.sequence == sequence + 1,
              (batch.history == nil) == (batch.mount == nil) else { throw Failure.invalidBatch }
        if back {
            guard history.count > 1, batch.history != nil else { throw Failure.invalidBatch }
            history.removeLast()
        }
        if let entry = batch.history {
            guard entry.path.hasPrefix("/") else { throw Failure.invalidBatch }
            switch entry.mode {
            case .push: history.append(entry.path)
            case .replace:
                if !history.isEmpty { history.removeLast() }
                history.append(entry.path)
            case .traverse:
                guard !history.isEmpty else { throw Failure.invalidBatch }
                history[history.count - 1] = entry.path
            }
        }
        sequence = batch.sequence
        stopped = false
    }
}

struct HostRequest: Decodable {
    enum Kind: String, Codable { case storageGet, storageSet, storageRemove, delay }
    let pageInstanceId: UInt32
    let requestId: UInt32
    let kind: Kind
    let key: String?
    let value: String?
    let ms: UInt32?
}

struct HostOutcome: Encodable {
    enum Kind: String, Encodable { case ok, missing, error }
    enum Code: String, Encodable { case quota, unavailable, timeout }
    let kind: Kind
    var value: String? = nil
    var code: Code? = nil
}
