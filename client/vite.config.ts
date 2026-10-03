import { defineConfig } from "vitest/config";

export default defineConfig({
  server: {
    proxy: { "/ws": { target: "ws://localhost:8080", ws: true } },
  },
});
