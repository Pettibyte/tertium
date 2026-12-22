// Present the portable grid model as a native table. The model owns display order and row identity.
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace TertiumControls;

internal static class DataGrid
{
    // A model update or translated action label can arrive first.
    internal static FrameworkElement Build(ComponentNode node)
    {
        var table = new Grid { ColumnSpacing = 12, RowSpacing = 4 };
        JsonObject? model = null;
        JsonArray? actions = null;
        var handlers = new List<(Button Button, RoutedEventHandler Click)>();

        void Clear()
        {
            // Retired rows must not send actions after a model update.
            foreach (var (button, click) in handlers) button.Click -= click;
            handlers.Clear();
            table.Children.Clear();
            table.ColumnDefinitions.Clear();
            table.RowDefinitions.Clear();
        }

        void Add(FrameworkElement element, int column)
        {
            // All cells in the current row share the same column definitions.
            Grid.SetColumn(element, column);
            Grid.SetRow(element, table.RowDefinitions.Count - 1);
            table.Children.Add(element);
        }

        void Render()
        {
            // Match cells by field ID, never by their position in the row.
            Clear();
            if (model?["fields"] is not JsonArray fields || model["rows"] is not JsonArray rows || actions is null) return;
            var title = model["title"]!.GetValue<string>();
            AutomationProperties.SetName(table, title);
            for (int i = 0; i <= fields.Count + actions.Count; i++)
                table.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            table.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            Add(new TextBlock { Text = title }, 0);
            for (int i = 0; i < fields.Count; i++)
                Add(new TextBlock { Text = fields[i]!["label"]!.GetValue<string>() }, i + 1);

            foreach (var row in rows)
            {
                var id = row!["id"]!.GetValue<string>();
                var label = row["label"]!.GetValue<string>();
                table.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
                Add(new TextBlock { Text = label }, 0);
                var cells = row["cells"]!.AsArray().ToDictionary(cell => cell!["field_id"]!.GetValue<string>(),
                    cell => cell!["text"]!.GetValue<string>(), StringComparer.Ordinal);
                for (int i = 0; i < fields.Count; i++)
                {
                    var key = fields[i]!["id"]!.GetValue<string>();
                    Add(new TextBlock { Text = cells.GetValueOrDefault(key, "") }, i + 1);
                }
                for (int i = 0; i < actions.Count; i++)
                {
                    var action = actions[i]!;
                    var name = action["name"]!.GetValue<string>();
                    var caption = action["label"]!.GetValue<string>();
                    var button = new Button { Content = caption };
                    AutomationProperties.SetName(button, $"{caption}: {label}");
                    // Capture the stable ID, not the current row index.
                    RoutedEventHandler click = (_, _) => node.TryDispatchEvent(name, new JsonObject { ["row_id"] = id });
                    button.Click += click;
                    handlers.Add((button, click));
                    Add(button, fields.Count + 1 + i);
                }
            }
        }

        node.OnDispose(Clear);
        node.Props.Observe("data", value => { model = value as JsonObject; Render(); });
        node.Props.Observe("actions", value => { actions = value as JsonArray; Render(); });
        return new ScrollViewer { Content = table, HorizontalScrollMode = ScrollMode.Enabled,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollMode = ScrollMode.Disabled };
    }
}
