// Windows session host: the WinUI 3 router and the Rust session own one window.
// Renderer peer envelopes become session action events; session batches become
// JSONL lines pushed to the router. Wake callbacks and host request results
// marshal to the UI dispatcher and never dispatch inline; only action
// envelopes and request results cross the boundary. The loop mirrors
// hosts/apple/Sources/GeneratedApp.swift: render the batch, then hand off its
// requests; attach each mounted page from the queue.
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using A2UI.WinUI.Rendering;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace WindowsHost;

/// <summary>Wires the router, the session DLL, and the action loop together.</summary>
public sealed partial class MainWindow : Window
{
    private readonly A2UIRouter router;

    // Caller-owned media resolver: the manifest's media policy authorizes remote
    // media, and runtime disclosure (when enabled) adds hosts before images load.
    // The router never disposes it; the window does, after the router.
    private readonly MediaResolver media;
    private readonly NativeSession session;
    private readonly Dictionary<string, FrameworkElement> roots = new(StringComparer.Ordinal);

    // Page identity the session discloses on mount; actions and results must carry it.
    private volatile uint pageInstanceId;

    // In-flight host requests, keyed by request ID. Entry identity drops a late
    // completion after a page replacement, the way the Web host does.
    private readonly Dictionary<uint, Pending> pending = new();

    // The surface the session last mounted. A page replacement detaches the
    // superseded surface first: the renderer rejects a createSurface for an
    // existing surface ID, and the session emits no deleteSurface itself.
    private string? currentSurface;
    private string? detach;

    // The drawer's open/close names from the session, until it sends more.
    private string drawerOpen = "Open navigation";
    private string drawerClose = "Close navigation";

    // The language the session last disclosed; the renderer's culture is fixed
    // at creation, so labels (not formatter functions) carry the translation.
    private string? languageTag;

    // Set once the window closes; late completions resolve to nothing.
    private volatile bool closed;

    // The event kind most recently dispatched; rejections name their cause.
    private string lastEvent = "none";

    /// <summary>One tracked host request: its page and the wire kind to echo back.</summary>
    private sealed record Pending(uint Page, string WireKind);

    /// <summary>Create the router and session on the UI thread and start the loop.</summary>
    public MainWindow()
    {
        InitializeComponent();

        // The manifest's media policy decides which remote hosts may load media;
        // without a media block the allowlist is empty and every remote URL is
        // blocked. Diagnostics may run off the UI thread; never throw.
        media = new MediaResolver(
            GeneratedMedia.AnyHttps
                ? MediaPolicy.AnyPublicHttps
                : new MediaPolicy { AllowedHosts = GeneratedMedia.Hosts },
            (level, message) => System.Diagnostics.Debug.WriteLine($"[{level}] {message}"));
        router = A2UIRouter.CreateWithResolver(DispatcherQueue, media,
            diagnostic: (level, message) => System.Diagnostics.Debug.WriteLine($"[{level}] {message}"));

        router.EnableVersionOne(new VersionOneHost
        {
            // An explicit list replaces Basic. Register both before the first surface.
            Catalogs = [BasicCatalog.V1, .. GeneratedControls.Load()],
            AgentRouting = AgentRoutingMode.ExplicitOnly,
            Peer = new ForwardingPeer(DispatcherQueue, () => closed ? 0 : pageInstanceId, DispatchAndApply),
            AllowDisclosure = ForwardingPeer.AllowAction,
        });

        router.VersionOneCreated += view =>
        {
            roots.Add(view.SurfaceId, view.Root);
            Surfaces.Children.Add(view.Root);
        };
        router.SurfaceDeleted += (_, id) =>
        {
            if (roots.Remove(id, out var root)) Surfaces.Children.Remove(root);
        };

        session = new NativeSession(DispatcherQueue, OnWake);
        Closed += (_, _) =>
        {
            // Window teardown releases Rust state on the owner thread. The
            // caller-owned resolver outlives the router and is disposed after it.
            closed = true;
            session.Close();
            router.Dispose();
            media.Dispose();
        };

        // The startup batch mounts the first page; later batches push messages.
        DispatchAndApply(new JsonObject { ["kind"] = "startup", ["path"] = "/", ["foreground"] = true });
    }

    /// <summary>Dispatch one event on the owner thread and apply the batch.</summary>
    private void DispatchAndApply(JsonObject evt)
    {
        lastEvent = evt["kind"]?.GetValue<string>() ?? "?";
        Apply(session.Dispatch(evt));
    }

    /// <summary>
    /// A deferred wake means async session work finished; dispatch the wake
    /// event and apply the batch it returns, on the owner thread.
    /// </summary>
    private void OnWake(ulong registration) =>
        DispatchAndApply(new JsonObject { ["kind"] = "wake" });

    /// <summary>
    /// Apply one batch: track the page instance, apply presentation, push the
    /// structured messages, then start the host requests — render first, hand
    /// off after, exactly as the Apple and Web hosts do.
    /// </summary>
    private void Apply(JsonObject? batch)
    {
        if (batch is null)
        {
            Log.Text = "FAIL: the session returned no response";
            return;
        }
        if (batch.ContainsKey("rejected"))
        {
            // A rejected event consumes no sequence; stay visible instead of hiding it.
            Log.Text = $"FAIL: the session rejected the {lastEvent} event";
            return;
        }
        if (batch["mount"] is JsonObject mount && mount["pageInstanceId"] is JsonValue id)
        {
            AttachPage(id.GetValue<uint>(), mount);
        }
        // Presentation outlives the current surface, as on Web and Apple.
        if (batch["themeMode"] is JsonValue mode) ApplyTheme(mode.GetValue<string>());
        if (batch["languageTag"] is JsonValue tag)
        {
            // The renderer's culture is fixed at creation, so the session's
            // data-model labels carry the translation; record the disclosure.
            languageTag = tag.GetValue<string>();
        }
        if (batch["drawerLabels"] is JsonObject labels) UpdateDrawer(labels);
        // Runtime disclosure lands ahead of the images it authorizes. The
        // session only supplies hosts the app's own code learned from its
        // network fetches, and only apps whose manifest opts into disclosure
        // send them at all.
        if (GeneratedMedia.RuntimeDisclosure && batch["mediaHosts"] is JsonArray disclosed)
        {
            foreach (var host in disclosed.OfType<JsonValue>())
            {
                media.AllowHost(host.GetValue<string>());
            }
        }
        // The page replacement may require detaching the superseded surface
        // before the new one mounts; the renderer applies lines in order.
        var lines = new List<string>();
        if (detach is not null)
        {
            lines.Add(new JsonObject
            {
                ["version"] = "1.0",
                ["deleteSurface"] = new JsonObject { ["surfaceId"] = detach },
            }.ToJsonString());
            detach = null;
        }
        if (batch["messages"] is JsonArray messages)
        {
            foreach (var message in messages) lines.Add(message!.ToJsonString());
        }
        if (lines.Count > 0)
        {
            router.Push(string.Join("\n", lines));
        }
        if (batch["requests"] is JsonArray { Count: > 0 } requests)
        {
            foreach (var request in requests.OfType<JsonObject>()) HandOff(request);
        }
    }

    /// <summary>
    /// Track a newly mounted page and attach it from the queue. The session
    /// only accepts actions once attached, and every mount — not just the
    /// first — gets its own attached event, the way the Apple host resets and
    /// re-attaches per page.
    /// </summary>
    private void AttachPage(uint page, JsonObject mount)
    {
        pageInstanceId = page;
        // A new page supersedes all outstanding host work; the session cancels
        // the old requests, and entry identity drops their late completions.
        pending.Clear();
        var state = mount["state"]?.GetValue<string>();
        var isPage = string.Equals(state, "page", StringComparison.OrdinalIgnoreCase);
        // The superseded surface detaches before the new one mounts, even
        // when the replacement reuses the same surface ID (a route visited
        // twice); a non-page mount leaves nothing mounted.
        detach = currentSurface;
        currentSurface = isPage ? mount["surfaceId"]?.GetValue<string>() : null;
        if (!isPage)
        {
            return;
        }
        DispatcherQueue.TryEnqueue(() =>
        {
            // Attach after this batch is applied, never inline; a navigation
            // that superseded the page before this ran resolves to nothing.
            if (closed || page != pageInstanceId) return;
            DispatchAndApply(new JsonObject
            {
                ["kind"] = "attached",
                ["pageInstanceId"] = page,
            });
        });
    }

    /// <summary>Map the session appearance override onto the window theme.</summary>
    private void ApplyTheme(string mode)
    {
        // The override applies to the whole window, as on Web and Apple, but
        // never at application scope: this WinUI build faults in CoreMessaging
        // when Application.RequestedTheme changes after the theme dictionaries
        // merge, at launch or mid-session. The subtree and an opaque client
        // paint therefore carry the choice. System mode overrides nothing:
        // the platform default already follows the platform.
        bool? light = mode switch
        {
            "light" => true,
            "dark" => false,
            _ => null,
        };
        // Theme the subtree and paint the client area directly, because the
        // window paints its client area from the application theme, which must
        // not change mid-session. Renderer views capture theme brushes at
        // creation, so mounted cards keep their colors until the next launch;
        // see specs/Themes.md.
        Root.RequestedTheme = light switch
        {
            true => ElementTheme.Light,
            false => ElementTheme.Dark,
            // System follows the platform, which the Default scope resolves.
            null => ElementTheme.Default,
        };
        // The window paints its client area from the application theme and has
        // no Background of its own, so the scroll view — which covers the whole
        // client area — carries the opaque paint. Mirror the theme dictionary
        // page colors: light pages are white and dark pages black. System mode
        // clears the mirror so the window paint shows: it is the platform theme,
        // the same one the Default subtree above resolves.
        Root.Background = light is bool mountedLight
            ? new SolidColorBrush(
                mountedLight ? Microsoft.UI.Colors.White : Microsoft.UI.Colors.Black)
            : null;
    }

    /// <summary>True when the platform prefers light apps; system mode resolves against it.</summary>
    /// <summary>
    /// Validate one request and start it on a worker thread. Startup requests
    /// carry page zero; every other request must carry the mounted page.
    /// </summary>
    private void HandOff(JsonObject request)
    {
        if (request["requestId"] is not JsonValue idNode
            || request["pageInstanceId"] is not JsonValue pageNode
            || idNode.GetValue<uint>() == 0
            || pageNode.GetValue<uint>() != pageInstanceId)
        {
            Log.Text = $"FAIL: invalid host request {request.ToJsonString()}";
            return;
        }
        uint requestId = idNode.GetValue<uint>();
        if (pending.ContainsKey(requestId))
        {
            Log.Text = $"FAIL: duplicate host request {requestId}";
            return;
        }
        var parsed = HostRequests.Parse(request);
        if (parsed is null)
        {
            Log.Text = $"FAIL: unknown host request {request.ToJsonString()}";
            return;
        }
        string wireKind = request["kind"]!.GetValue<string>();
        var entry = new Pending(pageNode.GetValue<uint>(), wireKind);
        pending[requestId] = entry;
        // Storage and delay run off the UI thread; the result returns through
        // the dispatcher, never inline, and the session validates it before use.
        Task.Run(() =>
        {
            var outcome = HostRequests.Run(parsed);
            DispatcherQueue.TryEnqueue(() => Complete(requestId, entry, outcome));
        });
    }

    /// <summary>
    /// Return one request outcome to the session. Entry identity prevents a
    /// late completion after page replacement from driving the wrong page.
    /// </summary>
    private void Complete(uint requestId, Pending entry, JsonObject outcome)
    {
        if (closed) return;
        if (!pending.TryGetValue(requestId, out var current) || !ReferenceEquals(current, entry)) return;
        pending.Remove(requestId);
        DispatchAndApply(new JsonObject
        {
            ["kind"] = "result",
            ["sessionId"] = session.Id,
            ["pageInstanceId"] = entry.Page,
            ["requestId"] = requestId,
            ["requestKind"] = entry.WireKind,
            ["outcome"] = outcome,
        });
    }

    /// <summary>Rebuild the drawer from the session's labels: names and route buttons.</summary>
    private void UpdateDrawer(JsonObject labels)
    {
        drawerOpen = labels["open"]?.GetValue<string>() ?? drawerOpen;
        drawerClose = labels["close"]?.GetValue<string>() ?? drawerClose;
        DrawerRoutes.SetValue(AutomationProperties.NameProperty,
            labels["navigation"]?.GetValue<string>() ?? "Navigation");
        DrawerRoutes.Children.Clear();
        if (labels["entries"] is JsonObject entries)
        {
            foreach (var entry in entries)
            {
                // Entries arrive in the session's route order; the label is user text.
                var route = entry.Key;
                var button = new Button
                {
                    Content = entry.Value?.GetValue<string>() ?? route,
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                };
                button.Click += (_, _) => Navigate(route);
                DrawerRoutes.Children.Add(button);
            }
        }
        NameToggle();
    }

    /// <summary>Show or hide the drawer and name the toggle with the matching label.</summary>
    private void OnDrawerToggle(object sender, RoutedEventArgs e)
    {
        bool opening = DrawerRoutes.Visibility != Visibility.Visible;
        DrawerRoutes.Visibility = opening ? Visibility.Visible : Visibility.Collapsed;
        NameToggle();
    }

    /// <summary>Name the toggle with the session's open or close label.</summary>
    private void NameToggle()
    {
        var name = DrawerRoutes.Visibility == Visibility.Visible ? drawerClose : drawerOpen;
        DrawerToggle.SetValue(AutomationProperties.NameProperty, name);
    }

    /// <summary>Close the drawer and ask the session to route to one drawer entry.</summary>
    private void Navigate(string route)
    {
        DrawerRoutes.Visibility = Visibility.Collapsed;
        NameToggle();
        DispatchAndApply(new JsonObject
        {
            ["kind"] = "navigate",
            ["path"] = route,
            ["mode"] = "push",
        });
    }
}

/// <summary>Queue disclosed actions for the page that originated them. Page zero means no active session page.</summary>
internal sealed class ForwardingPeer(DispatcherQueue queue, Func<uint> currentPage, Action<JsonObject> dispatch) : IVersionOnePeer
{
    /// <summary>Allow only action envelopes without separate metadata or model disclosure.</summary>
    internal static bool AllowAction(JsonObject message, JsonObject? metadata) =>
        metadata is null && message.Count == 2 &&
        message["version"]?.GetValue<string>() == "1.0" && message["action"] is JsonObject;

    /// <summary>True means queued, not processed by the Rust session.</summary>
    public bool TrySend(JsonObject envelope, JsonObject? metadata)
    {
        // A peer call can arrive off-thread. Capture the page before crossing the queue.
        uint page = currentPage();
        if (page == 0) return false;
        return queue.TryEnqueue(() =>
        {
            // Navigation may reuse a surface ID. Only the page instance identifies this mount.
            if (page != currentPage()) return;
            var action = envelope["action"]!.AsObject();
            dispatch(new JsonObject
            {
                ["kind"] = "action",
                ["pageInstanceId"] = page,
                ["name"] = action["name"]!.DeepClone(),
                ["surfaceId"] = action["surfaceId"]!.DeepClone(),
                ["sourceComponentId"] = action["sourceComponentId"]!.DeepClone(),
                ["context"] = action["context"]?.DeepClone(),
            });
        });
    }
}