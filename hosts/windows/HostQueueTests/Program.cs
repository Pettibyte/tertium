// Run the production peer against a real dispatcher without opening a window or a Rust session.
extern alias HostAssembly;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;
using ForwardingPeer = HostAssembly::WindowsHost.ForwardingPeer;

var expected = JsonNode.Parse(File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "windows-actions.json")))!.AsArray();
var received = new JsonArray();
var controller = DispatcherQueueController.CreateOnDedicatedThread();
var queue = controller.DispatcherQueue;
uint page = 99;
var peer = new ForwardingPeer(queue, () => page, evt => received.Add(evt));
var drained = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
var first = Envelope(expected[0]!);
try
{
    // Change pages inside one dispatcher turn, before any accepted work can run.
    Check(queue.TryEnqueue(() =>
    {
        try
        {
            Check(!ForwardingPeer.AllowAction(first, new JsonObject()), "metadata disclosed");
            Check(!ForwardingPeer.AllowAction(new JsonObject { ["version"] = "1.0", ["error"] = new JsonObject() }, null), "error disclosed");
            Check(peer.TrySend(first, null), "live queue refused stale-page test");
            page = 1;
            foreach (var evt in expected)
            {
                var envelope = Envelope(evt!);
                Check(ForwardingPeer.AllowAction(envelope, null), "action denied");
                Check(peer.TrySend(envelope, null), "live queue refused action");
            }
            Check(received.Count == 0, "inline dispatch");
            Check(queue.TryEnqueue(() => drained.SetResult()), "cannot queue completion");
        }
        catch (Exception error) { drained.SetException(error); }
    }), "cannot start test");
    await drained.Task.WaitAsync(TimeSpan.FromSeconds(10));
    Check(JsonNode.DeepEquals(expected, received), $"unexpected session events: {received}");
}
finally
{
    await controller.ShutdownQueueAsync();
}
Check(!peer.TrySend(first, null), "shut-down queue reported acceptance");
Console.WriteLine("Host queue tests passed.");

// The renderer supplies the action fields but never the Rust page identity.
static JsonObject Envelope(JsonNode evt)
{
    var action = evt.DeepClone().AsObject();
    action.Remove("kind");
    action.Remove("pageInstanceId");
    return new JsonObject { ["version"] = "1.0", ["action"] = action };
}

// Fail the console test with a nonzero exit code.
static void Check(bool condition, string message)
{
    if (!condition) throw new InvalidOperationException(message);
}
