// Owns the main-actor event queue, live renderer, and native history for a generated app.
// One source set serves the iOS and macOS targets; platform differences sit
// behind #if os(macOS) seams instead of forks.
import A2UICore
import A2UISwiftUI
import BasicCatalog
import BasicCatalogSwiftUI
import OrderedJSON
import OSLog
import SwiftUI
#if os(macOS)
// Desktop opens external links through AppKit; there is no UIApplication.
import AppKit
#endif

// The drawer button leads on both platforms. macOS marks .topBarLeading
// unavailable, so .navigation carries the same leading placement there.
// Computed, never stored: ToolbarItemPlacement is not Sendable.
#if os(macOS)
private var drawerPlacement: ToolbarItemPlacement { .navigation }
#else
private var drawerPlacement: ToolbarItemPlacement { .topBarLeading }
#endif

@main
struct TertiumApp: App {
    @Environment(\.scenePhase) private var phase
    @StateObject private var host = GeneratedHost()
    @State private var showMenu = false
    #if os(macOS)
    // The desktop drawer is a window-level overlay mirroring the Web drawer.
    @State private var windowSize: CGSize = .zero
    #endif

    // The toolbar trigger opens and closes the drawer with the overlay motion.
    private func menuAction() {
        #if os(macOS)
        withAnimation(.easeOut(duration: 0.18)) { showMenu.toggle() }
        #else
        showMenu = true
        #endif
    }

    var body: some Scene {
        // View recreation keeps the same processor, drafts and attachment identity.
        WindowGroup {
            ZStack {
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
                            ToolbarItem(placement: .automatic) {
                                Button { host.back() } label: { Label(host.labels?.back ?? "Back", systemImage: "chevron.backward") }
                            }
                        }
                        if !host.drawer.isEmpty && !host.failed {
                            ToolbarItem(placement: drawerPlacement) {
                                Button(action: menuAction) { Label(host.labels?.open ?? "Menu", systemImage: "line.3.horizontal") }
                            }
                        }
                    }
                    #if !os(macOS)
                    .sheet(isPresented: $showMenu) {
                        List(host.drawer, id: \.route) { entry in
                            Button(host.labels?.entries[entry.route] ?? entry.label) {
                                showMenu = false
                                host.navigate(entry.route)
                            }
                        }
                        .preferredColorScheme(host.preferredScheme)
                        .accessibilityLabel(host.labels?.navigation ?? "Navigation")
                        .safeAreaInset(edge: .top) {
                            Button(host.labels?.close ?? "Close") { showMenu = false }
                        }
                    }
                    #endif
                }
                #if os(macOS)
                if showMenu {
                    DrawerOverlay(host: host, windowSize: windowSize) {
                        withAnimation(.easeOut(duration: 0.18)) { showMenu = false }
                    }
                }
                #endif
            }
            #if os(macOS)
            .onGeometryChange(for: CGSize.self, of: { $0.size }) { windowSize = $0 }
            #endif
            .modifier(NativeThemeModifier(theme: host.theme))
            .preferredColorScheme(host.preferredScheme)
            .environment(\.tertiumPreferredScheme, host.preferredScheme)
            .environment(\.locale, host.locale)
            .task { host.start(foreground: phase == .active) }
            .onChange(of: phase) { _, next in host.lifecycle(foreground: next == .active) }
            .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                if let url = activity.webpageURL { host.open(url) }
            }
        }
    }
}

#if os(macOS)
// Desktop navigation drawer. Mirrors the Web drawer: a 40% scrim, a panel
// sliding in from the leading edge, and the close target at the panel top.
private struct DrawerOverlay: View {
    let host: GeneratedHost
    let windowSize: CGSize
    let onDismiss: () -> Void

    var body: some View {
        ZStack(alignment: .leading) {
            Color.black.opacity(0.4)
                .ignoresSafeArea()
                .onTapGesture(perform: onDismiss)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                Button(action: onDismiss) {
                    Label(host.labels?.close ?? "Close", systemImage: "xmark")
                }
                .buttonStyle(.plain)
                .padding()
                ScrollView {
                    VStack(alignment: .leading, spacing: 2) {
                        ForEach(host.drawer, id: \.route) { entry in
                            drawerEntry(entry)
                        }
                    }
                    .padding(.horizontal, 12)
                }
            }
            .frame(width: min(320, max(0, windowSize.width * 0.86)))
            .frame(maxHeight: .infinity)
            .background(Color(nsColor: .windowBackgroundColor))
            .shadow(color: .black.opacity(0.18), radius: 12, x: 4, y: 0)
            .accessibilityLabel(host.labels?.navigation ?? "Navigation")
            .transition(.move(edge: .leading))
        }
    }

    private func drawerEntry(_ entry: GeneratedHost.DrawerEntry) -> some View {
        // The session, not the drawer, checks access; highlight the current page.
        let label = host.labels?.entries[entry.route] ?? entry.label
        let current = host.currentPath == entry.route
        return Button {
            onDismiss()
            host.navigate(entry.route)
        } label: {
            Text(label)
                .fontWeight(current ? .semibold : .regular)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, 8)
                .padding(.horizontal, 12)
                .background(current ? Color.primary.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
    }
}

#endif

// The Basic Catalog holds a weak handler. Each host retains its own for the session.
private final class ExternalLinks: OpenURLHandler {
    func open(_ url: URL) {
        // Match the generated Web host's external navigation policy.
        guard url.scheme?.lowercased() == "https", url.host != nil else { return }
        Task { @MainActor in
            #if os(macOS)
            // Desktop hands the URL to the system browser through AppKit.
            NSWorkspace.shared.open(url)
            #else
            UIApplication.shared.open(url)
            #endif
        }
    }
}

// The node resolver caches evaluated expressions, not just their function definitions.
@MainActor private final class SessionFunctions {
    private let links = ExternalLinks()
    private var functions: [String: any FunctionImplementation] = [:]

    func update(_ locale: Locale) {
        // Keep the pinned implementations; only their formatting locale changes.
        functions = Dictionary(uniqueKeysWithValues: V10BasicFunctions.makeFunctions(
            locale: locale, openURLHandler: links
        ).map { ($0.api.name, $0) })
    }

    func refresh(_ surface: SurfaceViewModel) {
        // The resolver skips unchanged definitions. Alternate equivalent implicit
        // and explicit catalog IDs to refresh only localized expressions in place.
        // A full resolve replaces node boxes still held by editing SwiftUI views.
        guard let id = surface.defaultCatalogID else { return }
        func refreshCall(_ value: JSONValue) -> JSONValue {
            if var object = value.objectValue {
                for (key, child) in object { object[key] = refreshCall(child) }
                if let name = object["@call"]?.stringValue, Self.localized.contains(name) {
                    if object["catalogId"] == nil { object["catalogId"] = .string(id) }
                    else if object["catalogId"] == .string(id) { object.removeValue(forKey: "catalogId") }
                }
                return .object(object)
            }
            if let items = value.arrayValue { return .array(items.map(refreshCall)) }
            return value
        }
        let model = surface.componentsModel
        let changed = model.components.values.compactMap { component -> ComponentModel? in
            var next = component
            next.properties = component.properties.mapValues(refreshCall)
            return next == component ? nil : next
        }
        if !changed.isEmpty { model.applyBatch(adding: changed) }
    }

    private static let localized = ["formatNumber", "formatCurrency", "formatDate", "pluralize"]

    func catalog() -> Catalog<ComponentImplementation> {
        // Stable forwarding functions preserve the processor, drafts and focus.
        var catalog = BasicCatalogImplementation.makeCatalog(version: .v10, openURLHandler: links)
        for name in Self.localized {
            if let original = catalog.functions[name] {
                catalog.functions[name] = Localized(api: original.api, session: self)
            }
        }
        return catalog
    }

    private struct Localized: FunctionImplementation {
        let api: FunctionAPI
        let session: SessionFunctions

        @MainActor func evaluate(arguments: [String: JSONValue], context: DataContext) throws -> JSONValue {
            // The session table and this API come from the same pinned catalog.
            try session.functions[api.name]!.evaluate(arguments: arguments, context: context)
        }
    }
}

private struct PageKey: Hashable {
    let session: UInt32
    let instance: UInt32
}

@MainActor
private final class GeneratedHost: ObservableObject {
    private let functions = SessionFunctions()
    private(set) var catalogs: [Catalog<ComponentImplementation>] = []
    @Published private(set) var drawer: [DrawerEntry] = []
    @Published private(set) var surface: SurfaceViewModel?
    @Published private(set) var viewPage: PageKey?
    @Published private(set) var routeState: Mount.State?
    @Published private(set) var failed = false
    @Published private(set) var theme: NativeTheme?
    @Published private(set) var mode: ThemeMode?
    @Published private(set) var labels: DrawerLabels?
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

    var preferredScheme: ColorScheme? {
        // An explicit session choice overrides the manifest, including System.
        (mode ?? theme?.mode ?? .system).scheme
    }

    var canGoBack: Bool { !failed && order.history.count > 1 }

    // The resolved current path; the drawer highlights it as the current page.
    var currentPath: String? { order.history.last }

    func start(foreground: Bool) {
        // Startup establishes the lifecycle baseline without a separate foreground event.
        guard session == nil, !failed else { return }
        do {
            functions.update(.current)
            catalogs = [functions.catalog()] + (try GeneratedControls.load())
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
            mode = nil
            labels = nil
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
        // Select the locale before any bindings are evaluated in this transaction.
        if let tag = batch.languageTag, locale != Locale(identifier: tag) {
            locale = Locale(identifier: tag)
            functions.update(locale)
            if batch.mount == nil, let surface { functions.refresh(surface) }
        }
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
        if let mode = batch.themeMode { self.mode = mode }
        if let labels = batch.drawerLabels { self.labels = labels }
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
