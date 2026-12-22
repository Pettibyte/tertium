// Host one borrowed child in a native modal. Only the controller changes the open state.
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace TertiumControls;

internal static class Sheet
{
    // The anchor supplies the window root, including when a surface starts with the sheet open.
    internal static FrameworkElement Build(ComponentNode node)
    {
        var anchor = new Grid { Height = 0 };
        var dismiss = new Button { IsEnabled = false };
        var body = new Border();
        var panel = new StackPanel { Spacing = 12 };
        panel.Children.Add(dismiss);
        panel.Children.Add(body);
        var dialog = new ContentDialog { Content = panel };
        string? action = null;
        bool open = false, showing = false, disposed = false;
        UIElement? opener = null;

        void RequestDismissal(object sender, RoutedEventArgs? args)
        {
            // A queued request can still be vetoed by the controller.
            if (!disposed && open && dismiss.IsEnabled && action != null) node.TryDispatchEvent(action);
        }

        void Closing(ContentDialog sender, ContentDialogClosingEventArgs args)
        {
            // Treat Escape as a request. A model-driven close never echoes a second event.
            if (disposed || !open) return;
            args.Cancel = true;
            RequestDismissal(sender, null);
        }

        void Sync()
        {
            // Do not open a second dialog during the native close animation.
            if (showing)
            {
                if (!open) dialog.Hide();
                return;
            }
            if (!open || disposed || !anchor.IsLoaded || anchor.XamlRoot is not { } root) return;
            opener = FocusManager.GetFocusedElement(root) as UIElement;
            dialog.XamlRoot = root;
            showing = true;
            _ = dialog.ShowAsync();
        }

        void Closed(ContentDialog sender, ContentDialogClosedEventArgs args)
        {
            // Restore focus only in the original window, after WinUI releases the modal.
            showing = false;
            if (disposed) return;
            if (opener != null && opener.XamlRoot == anchor.XamlRoot) opener.Focus(FocusState.Programmatic);
            opener = null;
            if (open) anchor.DispatcherQueue.TryEnqueue(Sync);
        }

        // Initial bindings can arrive before the anchor joins the visual tree.
        RoutedEventHandler loaded = (_, _) => Sync();
        anchor.Loaded += loaded;
        dialog.Closing += Closing;
        dialog.Closed += Closed;
        dismiss.Click += RequestDismissal;
        node.OnDispose(() =>
        {
            disposed = true;
            anchor.Loaded -= loaded;
            dismiss.Click -= RequestDismissal;
            dialog.Closing -= Closing;
            dialog.Closed -= Closed;
            if (showing) dialog.Hide();
            body.Child = null;
        });
        node.ObserveChildren(children => body.Child = children.Single("child").View);
        node.Props.Observe("title", value => dialog.Title = value?.ToString());
        node.Props.Observe("dismissible", value => dismiss.IsEnabled = value?.GetValue<bool>() == true);
        node.Props.Observe("dismiss", value =>
        {
            action = value?["name"]?.GetValue<string>();
            dismiss.Content = value?["label"]?.ToString();
        });
        node.Props.Observe("open", value => { open = value?.GetValue<bool>() == true; Sync(); });
        return anchor;
    }
}
