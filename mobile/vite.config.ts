import { defineConfig } from "vite";

export default defineConfig({
  root: ".",
  publicDir: "public",
  assetsInclude: ["**/*.wasm"],
  build: {
    outDir: "dist",
    emptyOutDir: true,
    assetsInlineLimit: 0,
  },
  server: {
    host: "127.0.0.1",
    port: 5179,
  },
  optimizeDeps: {
    exclude: ["nsr-generate"],
  },
});
