/** Assemble the pinned React catalogs and check the generated registration. */
import type { ReactCatalogComponent } from '@a2ui/react';
import { Catalog, computed, getValue, setValue, signal, type FunctionImplementation } from '@a2ui/web_core';
import { basicCatalog, createBasicCatalogFunctions } from '@a2ui/web_core/catalogs/basic/v1';
import '@fontsource/material-icons/400.css';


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

/** Scope reactive formatting and external navigation to one generated session. */
export function sessionCatalogs(catalogs: Catalog<ReactCatalogComponent>[]) {
  const formatters = signal(basicCatalog.functions);
  const functions = [...basicCatalog.functions.values()].map((fn): FunctionImplementation => {
    // Only these functions depend on locale. The upstream renderer still evaluates them.
    switch (fn.name) {
      case 'formatNumber': case 'formatCurrency': case 'formatDate': case 'pluralize':
        return { ...fn, execute: (args, context, abort) => computed(() =>
          getValue(formatters).get(fn.name)!.execute(args, context, abort)) };
      case 'openUrl':
        return { ...fn, execute(args, context, abort) {
          // Apply the same HTTPS-only policy to bound URLs as to literal links.
          if (typeof args.url === 'string' && /^https:\/\//i.test(args.url)) {
            return fn.execute(args, context, abort);
          }
        } };
      default: return fn;
    }
  });
  const basic = basicCatalog.copyWith({ functions });
  return {
    catalogs: catalogs.map(catalog => catalog === basicCatalog ? basic : catalog),
    setLanguage(locale?: string) {
      // Updating the signal invalidates existing expressions without replacing the surface.
      const localized = createBasicCatalogFunctions({ locale });
      setValue(formatters, new Map(localized.map(fn => [fn.name, fn])));
    },
  };
}

/** Require the host to register every component in the pinned document. */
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
