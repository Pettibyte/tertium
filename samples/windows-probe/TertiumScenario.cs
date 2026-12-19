// Phase 4 real-window verification of the Tertium catalog adapters. The scenario
// pushes tests/session/fixtures/tertium-surface.json and plays the session role:
// action envelopes become model updates, the way the Rust session answers them.
// The checks mirror the plan's Phase 4 list — visibility toggling moves focus out
// of the hidden subtree, grid row actions resolve distinct {row_id} payloads, and
// a real sheet close returns focus to its pre-open element. Each verdict lands in
// the probe log, and the assembled result in the probe result text for the UIA
// driver (verify-tertium.ps1). The renderer's card tests remain the primary proof;
// this scenario confirms the same adapters inside the real probe window.
using System.Text.Json;
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace WindowsProbe;

/// <summary>Drives the tertium-surface.json fixture and verifies the three Tertium adapters.</summary>
sealed class TertiumScenario
{
    /// <summary>The fixture surface ID; model updates and deletion target it.</summary>
    public const string SurfaceId = "tertium_probe";

    // The sheet's dialog closes asynchronously; poll focus this often, this many times.
    private const int PollMilliseconds = 100;
    private const int PollSamples = 50;

    private readonly A2UIRouter router;
    private readonly UIElement content;
    private readonly TextBlock result;
    private readonly TextBlock log;

    // Row action payloads collected from the two grid rows, in arrival order.
    private readonly List<string> rowIds = [];

    // One verdict string per check; null until the check reports.
    private string? visibilityVerdict;
    private string? gridVerdict;
    private string? sheetVerdict;

    // Sheet focus poll state: the invoker snapshot and whether a poll is running.
    private bool sheetWaiting;
    private DependencyObject? sheetInvoker;

    /// <summary>Take the router, the window content, and the two verdict text blocks.</summary>
    public TertiumScenario(A2UIRouter router, UIElement content, TextBlock result, TextBlock log)
    {
        this.router = router;
        this.content = content;
        this.result = result;
        this.log = log;
    }

    /// <summary>Push the Tertium fixture; the checks run as actions arrive.</summary>
    public void Start()
    {
        router.Push(Compact(Fixture("tertium-surface.json")));
        result.Text = "tertium scenario: waiting for the visibility, grid, and sheet checks";
        AppendLog("Pushed tertium-surface.json.");
    }

    /// <summary>Append one line to the probe log; the log is the scenario's evidence trail.</summary>
    public void AppendLog(string line) =>
        log.Text = log.Text.Length == 0 ? line : log.Text + "\n" + line;

    /// <summary>Report the surface deletion the delete button pushed for this scenario.</summary>
    public void OnSurfaceDeleted() => AppendLog($"deleteSurface pushed for {SurfaceId}");

    /// <summary>
    /// Route one disclosed action envelope: the scenario is the session here, so
    /// each known action becomes the model update a real session would answer with.
    /// </summary>
    public void OnEnvelope(JsonObject envelope)
    {
        AppendLog("Emitted: " + envelope.ToJsonString());
        var action = envelope["action"]?.AsObject();
        switch (action?["name"]?.GetValue<string>())
        {
            case "hide_inner": CheckVisibility(); break;
            case "open_row": RecordRow(action); break;
            case "open_sheet": OpenSheet(); break;
            case "dismiss_sheet": CloseSheet(); break;
            case null: break; // Not an action envelope; the log line above tells the story.
            default: AppendLog($"ignored action '{action!["name"]}'"); break;
        }
        Report();
    }

    // --- The three Phase 4 checks -------------------------------------------------

    /// <summary>
    /// Visibility check: focus starts inside the container, the hide collapses the
    /// container, and focus must land outside the hidden subtree — the web control's
    /// app-root focus, mapped to the adapter's ancestor/tab-order evacuation.
    /// </summary>
    private void CheckVisibility()
    {
        if (content.XamlRoot is not { } root)
        {
            visibilityVerdict = "FAIL: the window has no XamlRoot; focus cannot be checked";
            return;
        }
        var inner = FindButton(content, "Hide inner");
        var before = FocusManager.GetFocusedElement(root) as DependencyObject;
        if (inner is null)
        {
            visibilityVerdict = "FAIL: the inner button is not in the tree";
            return;
        }
        if (!ReferenceEquals(before, inner))
        {
            visibilityVerdict = $"FAIL: focus was not on the inner button before hiding ({Describe(before)})";
            return;
        }
        router.Push(ModelUpdate("/visible", false));
        // Push applies inline on the UI thread, so the collapse and the evacuation
        // are already visible when Push returns, like the card test observes.
        var after = FocusManager.GetFocusedElement(root) as DependencyObject;
        var container = FirstCollapsedAncestor(inner);
        if (container is null)
        {
            visibilityVerdict = "FAIL: the container did not collapse";
            return;
        }
        if (after is null)
        {
            visibilityVerdict = "FAIL: focus was dropped instead of moved out of the subtree";
            return;
        }
        visibilityVerdict = Within(container, after)
            ? $"FAIL: focus stayed inside the hidden subtree ({Describe(after)})"
            : $"PASS: focus left the hidden subtree and landed on {Describe(after)}";
        AppendLog("visibility: " + visibilityVerdict);
    }

    /// <summary>
    /// Grid check: the two rows' action envelopes must carry the fixture's distinct
    /// stable row ids, the same {row_id} payload the web and Apple targets send.
    /// </summary>
    private void RecordRow(JsonObject? action)
    {
        var rowId = action?["context"]?["row_id"]?.GetValue<string>();
        if (rowId is null)
        {
            gridVerdict = "FAIL: the row action carried no row_id";
            return;
        }
        rowIds.Add(rowId);
        if (rowIds.Count < 2)
        {
            AppendLog($"grid: row payload {rowIds.Count}/2 = {rowId}");
            return;
        }
        gridVerdict = rowIds[0] != rowIds[1] && rowIds.Contains("r1") && rowIds.Contains("r2")
            ? $"PASS: row actions resolved distinct payloads {rowIds[0]} and {rowIds[1]}"
            : $"FAIL: row payloads were not the distinct fixture ids ({string.Join(", ", rowIds)})";
        AppendLog("grid: " + gridVerdict);
    }

    /// <summary>
    /// Sheet open: snapshot what had focus so the close can be checked against it.
    /// The adapter snapshots the same element during the push; nothing changes focus
    /// between the snapshot and Show() because Push applies inline.
    /// </summary>
    private void OpenSheet()
    {
        sheetInvoker = content.XamlRoot is { } root ? FocusManager.GetFocusedElement(root) as DependencyObject : null;
        router.Push(ModelUpdate("/sheet_open", true));
        AppendLog(sheetInvoker is null
            ? "sheet: opened with no element focused; the driver must focus the opener first"
            : $"sheet: focus snapshot {Describe(sheetInvoker)}");
    }

    /// <summary>
    /// Sheet close: push open=false — the session-owned dismissal — then poll for the
    /// focus return the adapter promises after the dialog closes. The dialog closes
    /// asynchronously, so each sample runs on the UI thread through the dispatcher.
    /// </summary>
    private void CloseSheet()
    {
        if (sheetInvoker is null)
        {
            sheetVerdict = "FAIL: the sheet opened without a focus snapshot";
            return;
        }
        router.Push(ModelUpdate("/sheet_open", false));
        sheetWaiting = true;
        _ = PollFocusReturnAsync();
    }

    /// <summary>
    /// Sample the focused element until it matches the open-time snapshot, the sample
    /// budget runs out, or the scenario stops waiting. Never blocks the UI thread.
    /// </summary>
    private async Task PollFocusReturnAsync()
    {
        for (var sample = 0; sample < PollSamples && sheetWaiting; sample++)
        {
            await Task.Delay(PollMilliseconds);
            if (!sheetWaiting) return;
            var settled = new TaskCompletionSource();
            content.DispatcherQueue.TryEnqueue(() =>
            {
                var after = FocusManager.GetFocusedElement(content.XamlRoot) as DependencyObject;
                if (ReferenceEquals(after, sheetInvoker) || sample == PollSamples - 1)
                {
                    sheetWaiting = false;
                    sheetVerdict = ReferenceEquals(after, sheetInvoker)
                        ? $"PASS: the sheet close returned focus to {Describe(after)}"
                        : $"FAIL: focus did not return after the close ({Describe(after)})";
                }
                settled.TrySetResult();
            });
            await settled.Task;
            if (!sheetWaiting)
            {
                AppendLog("sheet: " + sheetVerdict);
                Report();
                return;
            }
        }
    }

    // --- Verdict assembly ----------------------------------------------------------

    /// <summary>Assemble the three check verdicts into the probe result text.</summary>
    private void Report()
    {
        if (visibilityVerdict is null || gridVerdict is null || sheetVerdict is null)
        {
            var pending = new List<string>();
            if (visibilityVerdict is null) pending.Add("visibility");
            if (gridVerdict is null) pending.Add("grid");
            if (sheetVerdict is null) pending.Add("sheet");
            result.Text = "tertium scenario pending: " + string.Join(", ", pending);
            return;
        }
        var all = new[] { visibilityVerdict, gridVerdict, sheetVerdict };
        result.Text = all.All(verdict => verdict.StartsWith("PASS", StringComparison.Ordinal))
            ? "PASS: tertium visibility focus, grid row payloads, and sheet focus return"
            : "FAIL: " + string.Join(" | ", all.Where(verdict => !verdict.StartsWith("PASS", StringComparison.Ordinal)));
    }

    // --- Helpers --------------------------------------------------------------------

    /// <summary>One updateDataModel message for the fixture surface, as one JSON line.</summary>
    private string ModelUpdate(string path, object value) =>
        JsonSerializer.Serialize(new
        {
            version = "1.0",
            updateDataModel = new { surfaceId = SurfaceId, path, value },
        });

    /// <summary>Read one fixture from the copied Content files beside the executable.</summary>
    private static string Fixture(string name) =>
        File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Fixtures", name));

    /// <summary>Compact one fixture to a single JSON line for the router.</summary>
    private static string Compact(string json) => JsonNode.Parse(json)!.ToJsonString();

    /// <summary>Find a button by its inferred automation name in the visual tree.</summary>
    private static Button? FindButton(DependencyObject start, string name)
    {
        var pending = new Stack<DependencyObject>();
        pending.Push(start);
        while (pending.Count > 0)
        {
            var current = pending.Pop();
            int count = VisualTreeHelper.GetChildrenCount(current);
            for (int i = 0; i < count; i++)
            {
                var child = VisualTreeHelper.GetChild(current, i);
                if (child is Button button && AutomationProperties.GetName(button) == name) return button;
                pending.Push(child);
            }
        }
        return null;
    }

    /// <summary>The first collapsed ancestor, which is the VisibilityContainer once hidden.</summary>
    private static FrameworkElement? FirstCollapsedAncestor(DependencyObject node)
    {
        for (var current = node; current is not null; current = Parent(current))
            if (current is FrameworkElement { Visibility: Visibility.Collapsed } element) return element;
        return null;
    }

    /// <summary>Logical first, then visual, mirroring the adapter's own parent walk.</summary>
    private static bool Within(FrameworkElement subtree, DependencyObject node)
    {
        for (var current = node; current is not null; current = Parent(current))
            if (ReferenceEquals(current, subtree)) return true;
        return false;
    }

    /// <summary>Logical parent when present, else the visual parent; null at the tree top.</summary>
    private static DependencyObject? Parent(DependencyObject node)
    {
        if (node is FrameworkElement element && element.Parent is { } logical) return logical;
        try { return VisualTreeHelper.GetParent(node); }
        catch (ArgumentException) { return null; }
    }

    /// <summary>A short human-readable name for the focus log lines.</summary>
    private static string Describe(DependencyObject? node) => node switch
    {
        null => "<none>",
        Button button => $"Button '{AutomationProperties.GetName(button)}'",
        _ => node.GetType().Name,
    };
}