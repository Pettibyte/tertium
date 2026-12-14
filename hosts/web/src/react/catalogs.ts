/** Assemble the pinned React catalogs and check the generated registration. */
import type { ReactCatalogComponent } from '@a2ui/react';
import { Catalog } from '@a2ui/web_core';
import { basicCatalog } from '@a2ui/web_core/catalogs/basic/v1';


/** Create one runtime catalog from a checked name-to-module mapping. */
export function registerCatalog(id: string, entries: readonly (readonly [string, ReactCatalogComponent])[]) {
  for (const [name, implementation] of entries) {
    if (implementation?.name !== name) {
      throw new Error(`Catalog ${id}: expected React implementation for ${name}`);
    }
  }
  return new Catalog<ReactCatalogComponent>(id, '1.0', entries.map(([, component]) => component));
}

/** The upstream Basic Catalog remains unchanged. */
export const builtInCatalogs = [basicCatalog];

/** Require each checked support entry to be present without exposing upstream extras. */
export function checkCatalogSupport(
  catalogs: readonly Catalog<ReactCatalogComponent>[],
  supported: Readonly<Record<string, readonly string[]>>,
) {
  for (const [id, names] of Object.entries(supported)) {
    const catalog = catalogs.find(catalog => catalog.id === id);
    for (const name of names) {
      if (!catalog?.components.has(name)) throw new Error(`React support manifest: ${id} does not register ${name}`);
    }
  }
}
