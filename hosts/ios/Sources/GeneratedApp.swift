// Owns the main-actor event queue, live renderer, and native history for a generated app.
import A2UICore
import A2UISwiftUI
import BasicCatalogSwiftUI
import OrderedJSON
import OSLog
import SwiftUI

@main
struct TertiumApp: App {
    @Environment(\.scenePhase) private var phase
    @StateObject private var host = GeneratedHost()
    @State private var showMenu = false

    var body: some Scene {
        // View recreation keeps the same processor, drafts and attachment identity.
        WindowGroup {
            NavigationStack {
                VStack {
                    if host.failed {
                        Text("The session stopped. Restart discards unsaved changes. Your last submission may have succeeded.")
                            .accessibilityIdentifier("host-error")
                        Button("Restart") { host.restart(foreground: phase == .active) }
                    } else if let surface = host.surface, let page = host.viewPage {
                        ScrollView {
                            A2UISwiftUI.Surface(viewModel: surface, catalogs: host.catalogs).padding()
                        }
                        .environment(\.tertiumAction) { action in host.send(action, page: page) }
                        .environment(\.locale, host.locale)
                        .id(page)
                        .task(id: page) { host.attach(page) }
                    } else if host.routeState == .notFound {
                        Text("Page not found")
                    } else if host.routeState == .forbidden {
                        Text("Access denied")
                    }
                }
                .toolbar {
                    if host.canGoBack {
                        Button { host.back() } label: { Label("Back", systemImage: "chevron.backward") }
                    }
                    if !host.drawer.isEmpty && !host.failed {
                        Button { showMenu = true } label: { Label("Menu", systemImage: "line.3.horizontal") }
                    }
                }
                .sheet(isPresented: $showMenu) {
                    List(host.drawer, id: \.route) { entry in
                        Button(entry.label) {
                            showMenu = false
                            host.navigate(entry.route)
                        }
                    }
                }
            }
            .modifier(NativeThemeModifier(theme: host.theme))
            .task { host.start(foreground: phase == .active) }
            .onChange(of: phase) { _, next in host.lifecycle(foreground: next == .active) }
            .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                if let url = activity.webpageURL { host.open(url) }
            }
        }
    }
}

private struct PageKey: Hashable {
    let session: UInt32
    let instance: UInt32
}

@MainActor
private final class GeneratedHost: ObservableObject {
    private(set) var catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)]
    @Published private(set) var drawer: [DrawerEntry] = []
    @Published private(set) var surface: SurfaceViewModel?
    @Published private(set) var viewPage: PageKey?
    @Published private(set) var routeState: Mount.State?
    @Published private(set) var failed = false
    @Published private(set) var theme: NativeTheme?
    @Published private(set) var locale: Locale = .current
    @Published private var order = SessionOrder(id: 0)
    private var processor: MessageProcessor?
    private var session: NativeSession?
    private var attached = false
    private var foreground = false
    private var initialPath: String?
    private var events: [SessionEvent] = []
    private var draining = false
    private let storage = HostRequests()
    private var pending: [UInt32: Task<Void, Never>] = [:]
    #if targetEnvironment(simulator)
    private var faultAction: String?
    #endif

    isolated deinit {
        // Window teardown must not leave delayed requests or a registered wake behind.
        for task in pending.values { task.cancel() }
        session?.close()
        processor?.dispose()
    }

    var canGoBack: Bool { !failed && order.history.count > 1 }

    func start(foreground: Bool) {
        // Startup establishes the lifecycle baseline without a separate foreground event.
        guard session == nil, !failed else { return }
        do {
            catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)] + (try GeneratedControls.load())
            guard let url = Bundle.main.url(forResource: "tertium-drawer", withExtension: "json") else {
                throw HostFailure.missingDrawer
            }
            drawer = try JSONDecoder().decode([DrawerEntry].self, from: Data(contentsOf: url))
            if let url = Bundle.main.url(forResource: "tertium-theme", withExtension: "json") {
                theme = try JSONDecoder().decode(NativeTheme?.self, from: Data(contentsOf: url))
            }
            let opened = try NativeSession { [weak self] in self?.enqueue(SessionEvent(kind: .wake)) }
            session = opened
            order = SessionOrder(id: opened.id)
            self.foreground = foreground
            locale = .current
            #if targetEnvironment(simulator)
            // Never use the simulator path injection as proof of Universal Links association.
            let args = ProcessInfo.processInfo.arguments
            if let flag = args.firstIndex(of: "--tertium-simulator-path"), args.indices.contains(flag + 1) {
                initialPath = args[flag + 1]
            }
            if let flag = args.firstIndex(of: "--tertium-simulator-gap"), args.indices.contains(flag + 1) {
                faultAction = args[flag + 1]
            }
            #endif
            enqueue(SessionEvent(kind: .startup, path: initialPath, foreground: foreground))
            initialPath = nil
        } catch { stop(error) }
    }

    func restart(foreground: Bool) {
        // Only the explicit restart button can replace a stopped session.
        guard failed else { return }
        failed = false
        start(foreground: foreground)
    }

    func attach(_ page: PageKey) {
        // SwiftUI may attach the same page more than once.
        guard page == viewPage, !attached else { return }
        attached = true
        enqueue(SessionEvent(kind: .attached, pageInstanceId: page.instance))
    }

    func lifecycle(foreground: Bool) {
        // Inactive and background are both non-foreground, including transient interruptions.
        guard session != nil, self.foreground != foreground else { return }
        self.foreground = foreground
        enqueue(SessionEvent(kind: .lifecycle, foreground: foreground))
    }

    func navigate(_ path: String) {
        // History changes only when Rust returns the resolved path.
        enqueue(SessionEvent(kind: .navigate, path: path, mode: .push))
    }

    func back() {
        // The explicit button commits Back; no cancellable gesture reaches Rust.
        guard canGoBack else { return }
        enqueue(SessionEvent(kind: .navigate, path: order.history[order.history.count - 2], mode: .traverse))
    }

    func open(_ url: URL) {
        // Preserve percent escapes for the Rust path matcher.
        guard !failed, let path = URLComponents(url: url, resolvingAgainstBaseURL: false)?.percentEncodedPath else { return }
        if session == nil { initialPath = path.isEmpty ? "/" : path }
        else { navigate(path.isEmpty ? "/" : path) }
    }

    func send(_ action: ControlAction, page: PageKey) {
        // Package controls and Basic controls use the same Rust action adapter.
        guard page == viewPage, let surface else { return }
        enqueue(SessionEvent(kind: .action, pageInstanceId: page.instance, name: action.name,
                             surfaceId: surface.surfaceID, sourceComponentId: action.source, context: action.context))
    }

    private func receive(_ message: RendererToAgentMessage, page: PageKey) {
        // Ignore a renderer callback posted by a replaced page or a previous session.
        guard page == viewPage else { return }
        guard case .action(let action) = message else { stop(HostFailure.unexpectedMessage); return }
        enqueue(.action(action, pageId: page.instance))
    }

    private func enqueue(_ event: SessionEvent) {
        // Never enter Rust while dispatching or applying another response.
        guard let session, !failed else { return }
        events.append(event)
        guard !draining else { return }
        draining = true
        defer { draining = false }
        do {
            while !events.isEmpty {
                let next = events.removeFirst()
                guard var batch = try session.dispatch(next) else { continue }
                #if targetEnvironment(simulator)
                if next.kind == .action, let faultAction, next.name == faultAction {
                    // Corrupt the sequence before the real storage write reaches the adapter.
                    batch.sequence &+= 1
                }
                if next.kind == .action, ProcessInfo.processInfo.arguments.contains("--tertium-status-only") {
                    guard batch.mount == nil, batch.messages.count == 1,
                          batch.messages.first?.dictionaryValue?["updateDataModel"]?.dictionaryValue?["path"]?.stringValue == "/status"
                    else { throw HostFailure.invalidBatch }
                }
                #endif
                try order.accept(batch, back: next.mode == .traverse)
                try withTransaction(Transaction()) { try render(batch) }
                for request in batch.requests { try handOff(request, session: session) }
            }
        } catch { stop(error) }
    }

    private func render(_ batch: SessionBatch) throws {
        // Install a fresh processor only on mount. Apply the entire model before publishing it.
        if let mount = batch.mount {
            disposePage()
            routeState = mount.state
            if mount.state == .page {
                guard let instance = mount.pageInstanceId, instance != 0, let target = mount.surfaceId,
                      batch.messages.count >= 2 else { throw HostFailure.invalidBatch }
                let page = PageKey(session: batch.sessionId, instance: instance)
                let renderer = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
                processor = renderer
                renderer.outboundListener = { [weak self] message in
                    DispatchQueue.main.async { [weak self] in self?.receive(message, page: page) }
                }
                for message in batch.messages { try renderer.processMessages(message) }
                guard let started = renderer.surfaceGroupModel[target] else { throw HostFailure.invalidBatch }
                surface = started
                viewPage = page
            } else if !batch.messages.isEmpty { throw HostFailure.invalidBatch }
        } else {
            for message in batch.messages {
                guard let processor else { throw HostFailure.invalidBatch }
                try processor.processMessages(message)
            }
        }
        if let tag = batch.languageTag { locale = Locale(identifier: tag) }
    }

    private func handOff(_ request: HostRequest, session: NativeSession) throws {
        // Page zero is reserved for startup work, before the first mount.
        guard request.pageInstanceId == (viewPage?.instance ?? 0), request.requestId != 0,
              pending[request.requestId] == nil else { throw HostFailure.invalidBatch }
        pending[request.requestId] = Task { @MainActor [weak self, weak session, storage] in
            guard !Task.isCancelled, let outcome = try? await storage.run(request), !Task.isCancelled,
                  let self, let session, self.session === session,
                  request.pageInstanceId == (self.viewPage?.instance ?? 0) else { return }
            self.pending.removeValue(forKey: request.requestId)
            self.enqueue(SessionEvent(kind: .result, requestId: request.requestId,
                                      pageInstanceId: request.pageInstanceId, sessionId: session.id,
                                      requestKind: request.kind, outcome: outcome))
        }
    }

    private func disposePage() {
        // Cancel native work before installing the replacement surface.
        for task in pending.values { task.cancel() }
        pending.removeAll()
        viewPage = nil
        attached = false
        surface = nil
        processor?.dispose()
        processor = nil
        routeState = nil
    }

    private func stop(_ reason: any Error) {
        // Record only the error type and sequence, never a payload or decoder description.
        let failure = String(describing: type(of: reason))
        Logger().error("Session stopped after batch \(self.order.sequence): \(failure, privacy: .public)")
        failed = true
        events.removeAll()
        session?.close()
        session = nil
        disposePage()
    }

    struct DrawerEntry: Decodable { let route: String; let label: String }
    private enum HostFailure: Error { case invalidBatch, missingDrawer, unexpectedMessage }
}
