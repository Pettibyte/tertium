// Owns one matched-build Rust handle over tertium_windows.h. Workers only post
// registration numbers; the handle and every dispatch stay on the owner thread.
// Mirrors hosts/apple/Sources/NativeSession.swift.
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;

namespace WindowsHost;

/// <summary>One Tertium session: open, dispatch, close, with a deferred wake path.</summary>
public sealed class NativeSession
{
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate void WakeDelegate(ulong registration);

    // The delegate must stay alive for the process; one static instance forwards to listeners.
    private static readonly WakeDelegate Wake = PostWake;
    private static readonly object Gate = new();
    private static readonly Dictionary<ulong, Entry> Listeners = new();
    private static long lastRegistration;

    private readonly ulong registration;
    private readonly Entry entry;
    private IntPtr handle;

    /// <summary>Positive session ID written by the Rust opener.</summary>
    public uint Id { get; }

    private sealed record Entry(DispatcherQueue Queue, Action<ulong> WakeHandler);

    /// <summary>
    /// Open the session. The wake callback may fire from any worker thread, even
    /// after close, so it only posts the registration to the owner dispatcher.
    /// </summary>
    public NativeSession(DispatcherQueue queue, Action<ulong> onWake)
    {
        // Never recycle an ID: a worker can post even after we unregister it.
        registration = (ulong)Interlocked.Increment(ref lastRegistration);
        entry = new Entry(queue, onWake);
        lock (Gate) Listeners[registration] = entry;
        uint id = 0;
        handle = Open(registration, Marshal.GetFunctionPointerForDelegate(Wake), out id);
        if (handle == IntPtr.Zero || id == 0)
        {
            lock (Gate) Listeners.Remove(registration);
            throw new InvalidOperationException("the session DLL refused to open");
        }
        Id = id;
    }

    /// <summary>
    /// Rust can call the wake entry point on any worker. Only the deferred
    /// block is UI-isolated; a registration removed before the post resolves
    /// to nothing.
    /// </summary>
    private static void PostWake(ulong registration)
    {
        Entry? handler;
        lock (Gate) Listeners.TryGetValue(registration, out handler);
        handler?.Queue.TryEnqueue(() => handler.WakeHandler(registration));
    }

    /// <summary>
    /// Dispatch one owner-thread event and return the batch, or null when the
    /// session produced no response. A rejection arrives as its own batch.
    /// </summary>
    public JsonObject? Dispatch(JsonObject evt)
    {
        if (handle == IntPtr.Zero) throw new InvalidOperationException("session is closed");
        byte[] bytes = Encoding.UTF8.GetBytes(evt.ToJsonString());
        IntPtr buffer = Marshal.AllocHGlobal(bytes.Length + 1);
        Marshal.Copy(bytes, 0, buffer, bytes.Length);
        Marshal.WriteByte(buffer, bytes.Length, 0);
        try
        {
            IntPtr response = DispatchNative(handle, buffer);
            if (response == IntPtr.Zero) return null;
            try
            {
                int length = 0;
                while (Marshal.ReadByte(response, length) != 0) length++;
                byte[] text = new byte[length];
                Marshal.Copy(response, text, 0, length);
                return JsonNode.Parse(Encoding.UTF8.GetString(text))?.AsObject();
            }
            finally
            {
                FreeNative(response);
            }
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    /// <summary>
    /// Consume the handle on the owner thread. Queued wake callbacks must
    /// resolve to nothing before the Rust handle is freed.
    /// </summary>
    public void Close()
    {
        if (handle == IntPtr.Zero) return;
        lock (Gate) Listeners.Remove(registration);
        var owned = handle;
        handle = IntPtr.Zero;
        CloseNative(owned);
    }

    [DllImport("tertium_app.dll", CallingConvention = CallingConvention.Cdecl, EntryPoint = "tertium_windows_open")]
    private static extern IntPtr Open(ulong registration, IntPtr wake, out uint sessionId);

    [DllImport("tertium_app.dll", CallingConvention = CallingConvention.Cdecl, EntryPoint = "tertium_windows_dispatch")]
    private static extern IntPtr DispatchNative(IntPtr session, IntPtr eventJson);

    [DllImport("tertium_app.dll", CallingConvention = CallingConvention.Cdecl, EntryPoint = "tertium_windows_close")]
    private static extern void CloseNative(IntPtr session);

    [DllImport("tertium_app.dll", CallingConvention = CallingConvention.Cdecl, EntryPoint = "tertium_windows_free")]
    private static extern void FreeNative(IntPtr response);
}