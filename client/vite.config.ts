import { defineConfig } from "vitest/config";

export default defineConfig({
  server: {
    proxy: {
      "/ws": { target: "ws://localhost:8080", ws: true },
      "/auth": "http://localhost:8080",
      "/api": "http://localhost:8080",
    },
  },
});
