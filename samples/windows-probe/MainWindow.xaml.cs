// Windows renderer probe: pushes the shared wire fixtures in
// tests/session/fixtures/ into the pinned WinUI 3 A2UI renderer. There is no
// Rust session here; if the renderer misbehaves, that is a renderer decision.
// This mirrors samples/macos-probe but has no headless mode: WinUI needs an
// interactive desktop session. The window drives the same pipeline the macOS
// probe checks: create the surface, bind, emit the submit action, patch.
//
// The v1.0 data model lives inside the renderer (SurfaceData is internal), so
// the probe verifies the patch through the rendered status text instead: the
// fixture marks the status Text with @accessibility live=polite, which the
// renderer applies as AutomationProperties.LiveSetting. That TextBlock is the
// "field instance" the patch must update in place.
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;

namespace WindowsProbe;

/// <summary>Mounts the fixture surface and compares renderer output with the fixtures.</summary>
public sealed partial class MainWindow : Window
{
    // The fixture's surface ID; the action and validation fixtures target it.
    private const string SurfaceId = "shared_form";

    private readonly A2UIRouter router;

    // Roots tracked by surface ID, detached on SurfaceDeleted per the renderer's
    // session-lifetime rules. One router per window; disposed on window close.
    private readonly Dictionary<string, FrameworkElement> roots = new(StringComparer.Ordinal);

    // The status TextBlock captured at mount; the validation patch must update
    // this same instance, which is what "same field instance" means here.
    private TextBlock? statusBlock;

    // The Phase 4 Tertium scenario, active only when WINDOWS_PROBE_SCENARIO selects it.
    private TertiumScenario? tertium;

    /// <summary>Create the router on the UI thread and push the surface fixture.</summary>
    public MainWindow()
    {
        InitializeComponent();

        // Diagnostics may run off the UI thread; never throw from this callback.
        router = A2UIRouter.Create(DispatcherQueue,
            diagnostic: (level, message) => System.Diagnostics.Debug.WriteLine($"[{level}] {message}"));

        var testControls = string.Equals(Environment.GetEnvironmentVariable("WINDOWS_PROBE_SCENARIO"),
            "tertium", StringComparison.OrdinalIgnoreCase);
        Catalog[] packages = testControls ? WindowsHost.GeneratedControls.Load() : [];
        router.EnableVersionOne(new VersionOneHost
        {
            Catalogs = [BasicCatalog.V1, .. packages],
            AgentRouting = AgentRoutingMode.ExplicitOnly,
            Peer = new CapturingPeer(OnEnvelope),
            // First-pass disclosure policy: action-event envelopes only.
            // AllowModelSync stays off; the peer is local and in-process.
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
            if (view.SurfaceId == SurfaceId) statusBlock = FindStatusText(view.Root);
        };
        router.SurfaceDeleted += (_, id) =>
        {
            if (roots.Remove(id, out var root)) Surfaces.Children.Remove(root);
        };
        Closed += (_, _) => router.Dispose();

        // Scenario switch: WINDOWS_PROBE_SCENARIO=tertium runs the Phase 4 Tertium
        // catalog checks against tertium-surface.json, playing the session role
        // itself; the default keeps the validation-form fixture flow.
        if (testControls)
        {
            if (packages.Length == 0)
            {
                ProbeResult.Text = "FAIL: Run ttm build windows in session, then rebuild the probe.";
                return;
            }
            tertium = new TertiumScenario(router, Content, ProbeResult, ProbeLog);
            tertium.Start();
        }
        else
        {
            // Each JSON object must occupy one line; the fixtures are pretty-printed.
            router.Push(Compact(Fixture("surface.json")));
            ProbeLog.Text = "Pushed surface.json. Type into the field, then select Check code.";
        }
    }

    /// <summary>
    /// Read one fixture from the copied Content files. The renderer's Sample
    /// loads its fixtures the same way, relative to the app base directory.
    /// </summary>
    private static string Fixture(string name) =>
        File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Fixtures", name));

    /// <summary>Compact one fixture to a single JSON line for the router.</summary>
    private static string Compact(string json) => JsonNode.Parse(json)!.ToJsonString();

    /// <summary>
    /// Find the fixture's status TextBlock: the only Text in the surface whose
    /// accessibility live setting is polite. Returns null when the fixture tree
    /// is not mounted as expected.
    /// </summary>
    private static TextBlock? FindStatusText(DependencyObject root)
    {
        var pending = new Stack<DependencyObject>();
        pending.Push(root);
        while (pending.Count > 0)
        {
            var current = pending.Pop();
            int count = VisualTreeHelper.GetChildrenCount(current);
            for (int i = 0; i < count; i++)
            {
                var child = VisualTreeHelper.GetChild(current, i);
                if (child is TextBlock block &&
                    AutomationProperties.GetLiveSetting(block) == AutomationLiveSetting.Polite)
                {
                    return block;
                }
                pending.Push(child);
            }
        }
        return null;
    }

    /// <summary>
    /// The peer may deliver on any thread; evaluate on the UI thread like the
    /// macOS probe marshals its capture to the main actor.
    /// </summary>
    private void OnEnvelope(JsonObject envelope)
    {
        // A rejected enqueue counts as a dropped dispatch; the probe stays honest.
        DispatcherQueue.TryEnqueue(() =>
        {
            if (tertium is { } scenario) scenario.OnEnvelope(envelope);
            else Evaluate(envelope);
        });
    }

    /// <summary>
    /// Compare the emitted action with action.json (every field except the
    /// timestamp, which the renderer regenerates), then apply the validation
    /// patch and confirm /status landed in the bound status text.
    /// </summary>
    private void Evaluate(JsonObject emitted)
    {
        ProbeLog.Text = "Emitted: " + emitted.ToJsonString();

        var expected = JsonNode.Parse(Fixture("action.json"))!["action"]!.AsObject();
        bool matches =
            emitted["version"]?.GetValue<string>() == "1.0" &&
            JsonNode.DeepEquals(emitted["action"]?["surfaceId"], expected["surfaceId"]) &&
            JsonNode.DeepEquals(emitted["action"]?["sourceComponentId"], expected["sourceComponentId"]) &&
            JsonNode.DeepEquals(emitted["action"]?["name"], expected["name"]) &&
            JsonNode.DeepEquals(emitted["action"]?["context"], expected["context"]);

        if (!matches)
        {
            // Fail visibly instead of applying the patch, like the macOS probe.
            ProbeResult.Text = "FAIL: emitted action does not match action.json";
            return;
        }

        // The router applies messages inline on the UI thread, so the patch
        // lands before Push returns; the bound status text must have updated
        // in the same TextBlock instance without remounting the field.
        router.Push(Compact(Fixture("validation-update.json")));
        ReportStatus();
    }

    /// <summary>
    /// Verdict: the captured status TextBlock must read the fixture's message.
    /// </summary>
    private void ReportStatus()
    {
        string actual = statusBlock is null ? "<status text not found>" : TextOf(statusBlock);
        const string expected = "Enter at least three characters.";
        ProbeResult.Text = statusBlock is not null && actual == expected
            ? "PASS: action matches action.json; validation-update set /status in place"
            : $"FAIL: status text reads '{actual}', expected '{expected}'";
    }

    /// <summary>
    /// Read a TextBlock's rendered text. The Text renderer writes the safe
    /// Markdown subset into inlines, so prefer those over the plain property.
    /// </summary>
    private static string TextOf(TextBlock block)
    {
        if (block.Inlines.Count == 0) return block.Text;
        var text = new StringBuilder();
        foreach (var inline in block.Inlines)
        {
            if (inline is Run run) text.Append(run.Text);
        }
        return text.ToString();
    }

    /// <summary>
    /// Exercise the unmount path: delete the surface. The router applies the
    /// message inline on the UI thread, so the root is already detached when
    /// Push returns; report whether the tracked root went away.
    /// </summary>
    private void OnDeleteSurface(object sender, RoutedEventArgs e)
    {
        // The active scenario owns the mounted surface; delete targets that one.
        var surfaceId = tertium is not null ? TertiumScenario.SurfaceId : SurfaceId;
        router.Push(JsonSerializer.Serialize(new
        {
            version = "1.0",
            deleteSurface = new { surfaceId },
        }));
        if (tertium is { } scenario)
        {
            scenario.OnSurfaceDeleted();
            return;
        }
        ProbeResult.Text = roots.ContainsKey(SurfaceId)
            ? "FAIL: surface still mounted after delete"
            : "PASS: surface deleted and unmounted";
    }

    /// <summary>Permissive local peer: accepts one action shape and reports it.</summary>
    private sealed class CapturingPeer : IVersionOnePeer
    {
        private readonly Action<JsonObject> onEnvelope;

        /// <summary>Hand every disclosed envelope to the window for evaluation.</summary>
        public CapturingPeer(Action<JsonObject> onEnvelope) => this.onEnvelope = onEnvelope;

        /// <summary>Delivery is queued, not executed; never block the renderer.</summary>
        public bool TrySend(JsonObject envelope, JsonObject? metadata)
        {
            onEnvelope(envelope);
            return true;
        }
    }
}