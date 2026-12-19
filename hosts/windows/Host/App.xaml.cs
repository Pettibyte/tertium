// Application entry point for the Windows session host. The XAML compiler
// generates Main from this file; XamlControlsResources stays merged in App.xaml.
using Microsoft.UI.Xaml;

namespace WindowsHost;

/// <summary>Owns nothing beyond the app lifetime; one window hosts one router and session.</summary>
public partial class App : Application
{
    private Window? window;

    /// <summary>Initialize the generated resources; OnLaunched opens the window.</summary>
    public App() => InitializeComponent();

    /// <summary>Activate the single host window once the app launches.</summary>
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new MainWindow();
        window.Activate();
    }
}