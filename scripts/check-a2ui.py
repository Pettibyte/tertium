"""Validate the shared session fixtures with local A2UI schemas only."""

import hashlib
import json
from pathlib import Path
from urllib.parse import urljoin

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "crates/tertium-compiler/a2ui"
FIXTURES = ROOT / "tests/session/fixtures"


def load_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def main():
    for line in (VENDOR / "SHA256SUMS").read_text(encoding="ascii").splitlines():
        expected, path = line.split("  ", 1)
        if hashlib.sha256((VENDOR / path).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"A2UI checksum mismatch: {path}")

    schemas = {
        path.stem: load_json(path)
        for path in (VENDOR / "specification/v1_0/json").glob("*.json")
    }
    catalog = load_json(VENDOR / "catalogs/basic/v1/catalog.json")
    common = schemas["common_types"]
    # Registry has no network retrieval callback. The two relative references
    # cross directories, so bind them to the local resources at their resolved URLs.
    registry = Registry().with_resources(
        (schema["$id"], Resource.from_contents(schema))
        for schema in (*schemas.values(), catalog)
    ).with_resources([
        (urljoin(common["$id"], "catalog.json"), Resource.from_contents(catalog)),
        (urljoin(catalog["$id"], "common_types.json"), Resource.from_contents(common)),
    ])

    def validator(name):
        return Draft202012Validator(
            schemas[name], registry=registry, format_checker=Draft202012Validator.FORMAT_CHECKER,
        )

    validator("catalog_definition").validate(catalog)
    surface = load_json(FIXTURES / "surface.json")
    if surface["createSurface"]["catalogId"] != catalog["catalogId"]:
        raise SystemExit("The sample must select the pinned Basic Catalog.")
    validator("agent_to_renderer_list").validate([
        surface,
        load_json(FIXTURES / "validation-update.json"),
    ])
    validator("renderer_to_agent").validate(load_json(FIXTURES / "action.json"))
    print("A2UI checksums, Basic Catalog, and session fixtures passed (offline).")


if __name__ == "__main__":
    main()
