#!/usr/bin/env python3
"""Add Milestone 2 cases to a disposable ttm starter without changing its host."""
import json
from pathlib import Path
import sys


def button(name, label, context=None):
    """Return a Basic Catalog button, its label, and its named event."""
    event = {"name": name}
    if context is not None:
        event["context"] = context
    return [
        {"id": name, "component": "Button", "child": name + "_label", "action": {"event": event}},
        {"id": name + "_label", "component": "Text", "text": label},
    ]


def extend(app):
    """Keep the initial reference form and add the same mode and list cases as Web."""
    package = Path(__file__).resolve().parents[1] / "crates/rating-controls"
    manifest = app / "Cargo.toml"
    dependency = 'rating-controls = { path = ' + json.dumps(str(package)) + ' }'
    manifest.write_text(manifest.read_text().replace('[dependencies]', '[dependencies]\n' + dependency))
    lib = app / "src/lib.rs"
    lib.write_text(lib.read_text().replace('vec![]', 'vec![rating_controls::catalog()]'))
    screen = app / "app/index.t.json"
    document = json.loads(screen.read_text())
    surface = document["createSurface"]
    components = surface["components"]
    root = next(item for item in components if item["id"] == "root")
    root["children"] += ["business", "personal", "section", "submit_mode", "rows", "rating"]
    components += button("business", "Business") + button("personal", "Personal") + [
        {"id": "section", "component": "VisibilityContainer",
         "@catalogId": "https://tertium.dev/catalogs/tertium/v1/catalog.json",
         "visible": {"@path": "/business"}, "child": "tax"},
        {"id": "tax", "component": "TextField", "label": "Tax ID", "value": {"@path": "/tax"}},
        {"id": "rating", "component": "Rating", "@catalogId": "https://example.org/rating/catalog.json",
         "value": {"@path": "/rating"}, "actions": [{"name": "rated", "label": "Rate"}]},
        {"id": "rows", "component": "List", "children": {"path": "/rows", "componentId": "row"}},
        {"id": "row", "component": "Text", "text": {"@path": "label"}},
    ] + button("submit_mode", "Save mode", {"business": {"@path": "/business"}, "tax": {"@path": "/tax"}})
    screen.write_text(json.dumps(document, indent=2) + "\n")

    # Use normal authoring declarations. The generated project does not contain these rules.
    controller = app / "app/index.t.rs"
    source = controller.read_text()
    changes = {
        'struct Form {': 'struct Form {\n    business: bool,\n    tax: String,\n    rows: Vec<Row>,\n    rating: f64,',
        'struct ValidationForm;': '''#[derive(Clone, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Row { label: String }
struct ValidationForm;''',
        'impl ValidationForm {': '''impl ValidationForm {
    fn load(ctx: ActionContext<Form>) {
        ctx.update(|form| {
            form.rows = vec![Row { label: "Bound list row".into() }];
            form.rating = 4.0;
        });
    }
    fn rated(ctx: ActionContext<Form>, value: f64) {
        ctx.update(|form| form.status = format!("Rated {value}"));
    }
    fn business(ctx: ActionContext<Form>) { ctx.update(|form| form.business = true); }
    fn personal(ctx: ActionContext<Form>) { ctx.update(|form| form.business = false); }
    fn submit_mode(ctx: ActionContext<Form>, business: bool, tax: String) {
        let status = if !business { "Personal saved." }
            else if tax.is_empty() { "Enter a tax ID." } else { "Business saved." };
        ctx.update(|form| form.status = status.into());
    }
''',
    }
    for original, replacement in changes.items():
        if source.count(original) != 1:
            raise ValueError(f"Starter controller no longer has one {original!r}")
        source = source.replace(original, replacement)
    controller.write_text(source)


if __name__ == "__main__":
    extend(Path(sys.argv[1]))
