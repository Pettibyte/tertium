// Executes the host operations Rust requests: typed storage and delay.
// Mirrors hosts/apple/Sources/HostRequests.swift — fixed-length file names
// from hashed keys (never an app-supplied path), a missing read distinct
// from success, and a delay that never exceeds the host timeout. Requests
// run off the UI thread; the caller marshals the outcome back to the owner
// thread. The outcome shapes are the session's wire contract: only
// ok/missing/error with quota/unavailable/timeout codes, because the
// session rejects any other combination.
using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;

namespace WindowsHost;

/// <summary>The typed host operations the session can request.</summary>
public enum RequestKind
{
    StorageGet,
    StorageSet,
    StorageRemove,
    Delay,
}

/// <summary>One parsed host request, ready to run on a worker thread.</summary>
/// <param name="Kind">The typed operation to run.</param>
/// <param name="Key">The storage key; null only for a delay.</param>
/// <param name="Value">The stored text for a set; null otherwise.</param>
/// <param name="Ms">The delay length; zero for storage operations.</param>
public sealed record HostRequest(RequestKind Kind, string? Key, string? Value, uint Ms);

/// <summary>One terminal request outcome, serialized on the session's wire shape.</summary>
public static class HostRequests
{
    /// <summary>The delay cap in milliseconds; a longer request times out.</summary>
    private const uint TimeoutMs = 10_000;

    /// <summary>WinUI disk-full HRESULT; the only quota signal Windows reports.</summary>
    private const int DiskFull = unchecked((int)0x80070070);

    /// <summary>UTF-8 without a BOM, mirroring the Apple hosts' raw byte writes.</summary>
    private static readonly Encoding Utf8 = new UTF8Encoding(false);

    /// <summary>
    /// Parse one request from the batch wire shape, or null when the kind or
    /// its fields are unusable. Storage kinds require a key; a set also
    /// requires a value; only a delay carries milliseconds.
    /// </summary>
    public static HostRequest? Parse(JsonObject request)
    {
        string? kind = request["kind"]?.GetValue<string>();
        string? key = request["key"]?.GetValue<string>();
        string? value = request["value"]?.GetValue<string>();
        uint ms = request["ms"] is JsonValue valueNode ? valueNode.GetValue<uint>() : 0;
        return kind switch
        {
            "storageGet" when key is not null => new HostRequest(RequestKind.StorageGet, key, null, 0),
            "storageSet" when key is not null && value is not null =>
                new HostRequest(RequestKind.StorageSet, key, value, 0),
            "storageRemove" when key is not null =>
                new HostRequest(RequestKind.StorageRemove, key, null, 0),
            "delay" => new HostRequest(RequestKind.Delay, null, null, ms),
            _ => null,
        };
    }

    /// <summary>The per-user store directory, mirroring the Apple hosts' app-support folder.</summary>
    private static string StorageDirectory =>
        // The offline journey shares a fresh store across its own restarts only.
        Guid.TryParseExact(Environment.GetEnvironmentVariable("TERTIUM_TEST_STORAGE_ID"), "N", out var testId)
            ? Path.Combine(Path.GetTempPath(), $"TertiumStorage-{testId:N}")
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "TertiumStorage");

    /// <summary>
    /// Run one request and return its outcome. Never throws: a failed or
    /// unexpected request becomes an unavailable error, which the session
    /// surfaces to the app instead of killing the host.
    /// </summary>
    public static JsonObject Run(HostRequest request)
    {
        try
        {
            return request.Kind switch
            {
                RequestKind.Delay => Delay(request.Ms),
                RequestKind.StorageGet => Get(request.Key!),
                RequestKind.StorageSet => Set(request.Key!, request.Value!),
                RequestKind.StorageRemove => Remove(request.Key!),
                _ => Error("unavailable"),
            };
        }
        catch (Exception)
        {
            return Error("unavailable");
        }
    }

    /// <summary>Sleep the requested time, capped at the timeout; a longer request times out.</summary>
    private static JsonObject Delay(uint ms)
    {
        // Runs on the worker thread, so sleeping never blocks the UI thread.
        Thread.Sleep((int)Math.Min(ms, TimeoutMs));
        return ms > TimeoutMs ? Error("timeout") : Ok();
    }

    /// <summary>
    /// One fixed-length file per key, named by the SHA-256 of the key, so an
    /// app-supplied string never becomes a path. A missing file is a distinct
    /// outcome, never an empty success.
    /// </summary>
    private static JsonObject Get(string key)
    {
        var file = FilePath(key);
        try
        {
            return Ok(File.ReadAllText(file, Utf8));
        }
        catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException)
        {
            return Missing();
        }
    }

    /// <summary>
    /// Write the value atomically: a unique temp file beside the target, then
    /// a move over it. A full disk is a quota error; any other failure is
    /// unavailable.
    /// </summary>
    private static JsonObject Set(string key, string value)
    {
        try
        {
            Directory.CreateDirectory(StorageDirectory);
            var file = FilePath(key);
            var temp = $"{file}.{Guid.NewGuid():N}.tmp";
            File.WriteAllText(temp, value, Utf8);
            File.Move(temp, file, overwrite: true);
            return Ok();
        }
        catch (IOException ex)
        {
            // A full disk is the only quota signal Windows reports.
            return ex.HResult == DiskFull ? Error("quota") : Error("unavailable");
        }
        catch (UnauthorizedAccessException)
        {
            return Error("unavailable");
        }
    }

    /// <summary>Delete one key. Deleting an absent key succeeds, as on Apple.</summary>
    private static JsonObject Remove(string key)
    {
        try
        {
            File.Delete(FilePath(key));
            return Ok();
        }
        catch (Exception)
        {
            return Error("unavailable");
        }
    }

    /// <summary>The storage file for one key: the store directory plus the hash name.</summary>
    private static string FilePath(string key)
    {
        var hash = SHA256.HashData(Encoding.UTF8.GetBytes(key));
        return Path.Combine(StorageDirectory, Convert.ToHexStringLower(hash));
    }

    /// <summary>A success with no value, the wire shape of a unit result.</summary>
    private static JsonObject Ok() => new() { ["kind"] = "ok" };

    /// <summary>A success carrying one stored string.</summary>
    private static JsonObject Ok(string value) => new() { ["kind"] = "ok", ["value"] = value };

    /// <summary>The absent-key outcome, distinct from an empty success.</summary>
    private static JsonObject Missing() => new() { ["kind"] = "missing" };

    /// <summary>A terminal error with one of the session's host codes.</summary>
    private static JsonObject Error(string code) => new()
    {
        ["kind"] = "error",
        ["code"] = code,
    };
}