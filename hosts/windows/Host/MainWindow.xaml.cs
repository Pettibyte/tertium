// Windows session host: the WinUI 3 router and the Rust session own one window.
// Renderer peer envelopes become session action events; session batches become
// JSONL lines pushed to the router. Wake callbacks marshal to the UI dispatcher
// and never dispatch inline; only action envelopes cross the boundary.
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;

namespace WindowsHost;

/// <summary>Wires the router, the session DLL, and the action loop together.</summary>
public sealed partial class MainWindow : Window
{
    private readonly A2UIRouter router;
    private readonly NativeSession session;
    private readonly Dictionary<string, FrameworkElement> roots = new(StringComparer.Ordinal);

    // Page identity the session discloses on mount; actions must carry it.
    private uint pageInstanceId;
    private bool attached;

    // The event kind most recently dispatched; rejections name their cause.
    private string lastEvent = "none";

    /// <summary>Create the router and session on the UI thread and start the loop.</summary>
    public MainWindow()
    {
        InitializeComponent();

        // Diagnostics may run off the UI thread; never throw from this callback.
        router = A2UIRouter.Create(DispatcherQueue,
            diagnostic: (level, message) => System.Diagnostics.Debug.WriteLine($"[{level}] {message}"));

        router.EnableVersionOne(new VersionOneHost
        {
            Peer = new ForwardingPeer(OnEnvelope),
            // First-pass disclosure policy: action-event envelopes only.
            AllowDisclosure = (message, metadata) =>
                metadata is null &&
                message.Count == 2 &&
                message["version"]?.GetValue<string>() == "1.0" &&
                message["action"] is JsonObject,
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
            // Window teardown releases Rust state on the owner thread.
            session.Close();
            router.Dispose();
        };

        // The startup batch mounts the first page; later batches push messages.
        DispatchAndApply(new JsonObject { ["kind"] = "startup", ["path"] = "/", ["foreground"] = true });
        Log.Text = $"Session {session.Id} started.";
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
    /// The peer may deliver on any thread; marshal to the UI thread, then turn
    /// the disclosed action envelope into a session action event.
    /// </summary>
    private void OnEnvelope(JsonObject envelope)
    {
        // A rejected enqueue counts as a dropped dispatch; the host stays honest.
        DispatcherQueue.TryEnqueue(() =>
        {
            var action = envelope["action"]!.AsObject();
            DispatchAndApply(new JsonObject
            {
                ["kind"] = "action",
                ["pageInstanceId"] = pageInstanceId,
                ["name"] = action["name"]!.DeepClone(),
                ["surfaceId"] = action["surfaceId"]!.DeepClone(),
                ["sourceComponentId"] = action["sourceComponentId"]!.DeepClone(),
                ["context"] = action["context"]?.DeepClone(),
            });
        });
    }

    /// <summary>
    /// Apply one batch: track the page instance, flag unexpected host requests,
    /// and push the structured messages as one JSON object per line.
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
            pageInstanceId = id.GetValue<uint>();
            if (!attached && string.Equals(mount["state"]?.GetValue<string>(), "page", StringComparison.OrdinalIgnoreCase))
            {
                // The session only accepts actions once the page is attached,
                // the way the Apple host attaches after the initial model.
                attached = true;
                DispatchAndApply(new JsonObject
                {
                    ["kind"] = "attached",
                    ["pageInstanceId"] = pageInstanceId,
                });
            }
        }
        if (batch["requests"] is JsonArray { Count: > 0 } requests)
        {
            // The validation form issues no host requests; anything else is a defect.
            Log.Text = $"FAIL: unexpected host request {requests.ToJsonString()}";
            return;
        }
        if (batch["messages"] is JsonArray messages && messages.Count > 0)
        {
            router.Push(string.Join("\n", messages.Select(message => message!.ToJsonString())));
        }
    }

    /// <summary>Permissive local peer: forwards disclosed envelopes to the window.</summary>
    private sealed class ForwardingPeer : IVersionOnePeer
    {
        private readonly Action<JsonObject> onEnvelope;

        /// <summary>Hand every disclosed envelope to the window for dispatch.</summary>
        public ForwardingPeer(Action<JsonObject> onEnvelope) => this.onEnvelope = onEnvelope;

        /// <summary>Delivery is queued, not executed; never block the renderer.</summary>
        public bool TrySend(JsonObject envelope, JsonObject? metadata)
        {
            onEnvelope(envelope);
            return true;
        }
    }
}