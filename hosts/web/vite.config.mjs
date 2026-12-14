/** Preview the generated validation sample for the browser tests. */
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

export default defineConfig({
  build: { outDir: fileURLToPath(new URL('../../samples/validation-form/dist/web/', import.meta.url)) },
});
