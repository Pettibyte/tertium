# A2UI 1.0 schema pin

Source: [a2ui-project/a2ui at `fdf652cb827c4b12b5a331e99fbd8c5e0555a256`](https://github.com/a2ui-project/a2ui/tree/fdf652cb827c4b12b5a331e99fbd8c5e0555a256). This commit matches the upstream conformance reference in the Tertium design. Its schemas use the 1.0 wire version and the `@path` binding key.

[`COMMIT`](COMMIT) records the full commit. [`SHA256SUMS`](SHA256SUMS) records SHA-256 hashes and GitHub source paths. The files retain their upstream paths and bytes:

- [`specification/v1_0/json/`](specification/v1_0/json/): all files in the upstream JSON schema directory.
- [`catalogs/basic/v1/catalog.json`](catalogs/basic/v1/catalog.json): the unmodified Basic Catalog.
- [`LICENSE`](LICENSE): the upstream Apache 2.0 license.

## Fetch and check

From the repository root, run:

```sh
bash scripts/fetch-a2ui.sh
python3 scripts/check-a2ui.py
```

The fetch command downloads the files from GitHub at the recorded commit. It replaces local copies only after all hashes match. The offline check requires Python with `jsonschema` installed. It checks the hashes, Basic Catalog, and sample messages without fetching schema references. The checker maps the cross-directory references to local files without editing upstream JSON.

[Renderer versions](../../docs/Renderer-Candidates.md) are tracked separately. A schema pass does not establish renderer compatibility.
