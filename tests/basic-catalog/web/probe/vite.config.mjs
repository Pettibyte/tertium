import { defineConfig } from 'vite';

/** Probe root is this directory; node_modules is a symlink to hosts/web. */
export default defineConfig({
  root: import.meta.dirname,
  esbuild: { jsx: 'automatic' },
  server: { host: '127.0.0.1', port: 4399, strictPort: true },
});