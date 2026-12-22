// Keep the renderer's child mounted while hiding its layout and moving focus outside.
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace TertiumControls;

internal static class VisibilityContainer
{
    // A collapsed root can be omitted permanently by Basic Row and Column during initial layout.
    internal static FrameworkElement Build(ComponentNode node)
    {
        var child = new Border { Visibility = Visibility.Collapsed };
        var root = new Grid();
        root.Children.Add(child);
        node.ObserveChildren(children => child.Child = children.Single("child").View);
        node.Props.Observe("visible", value =>
        {
            var show = value?.GetValue<bool>() == true;
            if (!show && child.XamlRoot is { } window &&
                FocusManager.GetFocusedElement(window) is DependencyObject focused && Inside(child, focused))
            {
                // Skip all tab stops in this subtree before collapsing it.
                var options = new FindNextElementOptions { SearchRoot = window.Content };
                foreach (var direction in new[] { FocusNavigationDirection.Next, FocusNavigationDirection.Previous })
                {
                    if (FocusManager.FindNextElement(direction, options) is UIElement target &&
                        !Inside(child, target) && target.Focus(FocusState.Programmatic)) break;
                }
            }
            child.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        });
        return root;
    }

    // Native focus can be on a descendant of the child control.
    private static bool Inside(DependencyObject ancestor, DependencyObject element)
    {
        for (var current = element; current != null; current = VisualTreeHelper.GetParent(current))
            if (current == ancestor) return true;
        return false;
    }
}
