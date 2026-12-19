# FFI smoke test for the Windows bridge DLL: load the real binary through
# P/Invoke, open a session, dispatch one event, free the response, close.
# Run from any directory; pass the DLL directory as the first argument or let
# the script default to the workspace target directory.
param(
    [string]$DllDir = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")) "target\x86_64-pc-windows-msvc\release")
)

$ErrorActionPreference = "Stop"
$env:PATH = "$DllDir;$env:PATH"

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

// Mirrors tertium_windows.h; the wake delegate must stay alive for the process.
[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
public delegate void TertiumWindowsWake(ulong registration);

public static class TertiumWindowsBridge
{
    [DllImport("tertium_windows_bridge.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr tertium_windows_open(ulong registration, IntPtr wake, out uint sessionId);

    [DllImport("tertium_windows_bridge.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr tertium_windows_dispatch(IntPtr session, IntPtr eventJson);

    [DllImport("tertium_windows_bridge.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern void tertium_windows_close(IntPtr session);

    [DllImport("tertium_windows_bridge.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern void tertium_windows_free(IntPtr response);

    public static TertiumWindowsWake KeepAlive;
}
'@

function Fail([string]$message) {
    Write-Output "FAIL: $message"
    exit 1
}

# Read a NUL-terminated UTF-8 string; PowerShell 5.1 lacks Marshal.PtrToStringUTF8.
function ReadUtf8([IntPtr]$pointer) {
    $length = 0
    while ([System.Runtime.InteropServices.Marshal]::ReadByte($pointer, $length) -ne 0) { $length++ }
    $buffer = New-Object byte[] $length
    [System.Runtime.InteropServices.Marshal]::Copy($pointer, $buffer, 0, $length)
    return [System.Text.Encoding]::UTF8.GetString($buffer)
}

# 1. Open: the callback posts a registration; the session ID must be positive.
$callback = [TertiumWindowsWake]{ param($id) }
[TertiumWindowsBridge]::KeepAlive = $callback
$pointer = [System.Runtime.InteropServices.Marshal]::GetFunctionPointerForDelegate($callback)
$sessionId = 0
$session = [TertiumWindowsBridge]::tertium_windows_open(42, $pointer, [ref]$sessionId)
if ($session -eq [IntPtr]::Zero) { Fail "open returned null" }
if ($sessionId -le 0) { Fail "open wrote session id $sessionId" }
Write-Output "PASS: open returned handle and session id $sessionId"

# 2. Dispatch one event: a malformed event must yield {"rejected":true}.
$bytes = [System.Text.Encoding]::UTF8.GetBytes("{}")
$event = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($bytes.Length + 1)
[System.Runtime.InteropServices.Marshal]::Copy($bytes, 0, $event, $bytes.Length)
[System.Runtime.InteropServices.Marshal]::WriteByte($event, $bytes.Length, 0)
$response = [TertiumWindowsBridge]::tertium_windows_dispatch($session, $event)
[System.Runtime.InteropServices.Marshal]::FreeHGlobal($event)
if ($response -eq [IntPtr]::Zero) { Fail "dispatch returned null for a rejected event" }
$rejected = ReadUtf8 $response
if ($rejected -ne '{"rejected":true}') { Fail "dispatch returned '$rejected'" }
Write-Output "PASS: dispatch rejected the malformed event"

# 3. Free the response and close the session.
[TertiumWindowsBridge]::tertium_windows_free($response)
[TertiumWindowsBridge]::tertium_windows_close($session)
Write-Output "PASS: free and close consumed the response and the handle"