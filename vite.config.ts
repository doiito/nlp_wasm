import { defineConfig } from 'vite';

export default defineConfig({
  base: './',
  build: {
    target: 'es2022',
    outDir: 'dist',
    assetsInlineLimit: 0,
  },
  server: {
    host: 'localhost',
    port: 5178,
  },
  preview: {
    host: 'localhost',
    port: 5179,
  },
});
