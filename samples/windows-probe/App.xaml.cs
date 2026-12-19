// Application entry point for the Windows renderer probe. The XAML compiler
// generates Main from this file; XamlControlsResources stays merged in App.xaml.
using Microsoft.UI.Xaml;

namespace WindowsProbe;

/// <summary>Owns nothing beyond the app lifetime; one window hosts one router.</summary>
public partial class App : Application
{
    private Window? window;

    /// <summary>Initialize the generated resources; OnLaunched opens the window.</summary>
    public App()
    {
        InitializeComponent();
        // The probe must fail visibly: log any unhandled exception to a file
        // next to the executable instead of disappearing with the window.
        UnhandledException += (_, args) => CrashLog.Write(args.Exception);
    }

    /// <summary>Activate the single probe window once the app launches.</summary>
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new MainWindow();
        window.Activate();
    }
}

/// <summary>Append-only crash and diagnostic log for probe runs on this host.</summary>
static class CrashLog
{
    private static readonly object Gate = new();

    /// <summary>Path of the log file beside the running executable.</summary>
    public static string Path => System.IO.Path.Combine(AppContext.BaseDirectory, "probe-crash.log");

    /// <summary>Append one exception with its stack trace; never throws.</summary>
    public static void Write(Exception error)
    {
        try
        {
            lock (Gate)
            {
                File.AppendAllText(Path, $"[{DateTimeOffset.Now:O}] {error}{Environment.NewLine}{error.StackTrace}{Environment.NewLine}{Environment.NewLine}");
            }
        }
        catch
        {
            // Logging must never become the failure.
        }
    }
}