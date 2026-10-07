import { execSync } from "node:child_process";
import { defineConfig } from "vitest/config";

/**
 * Which build this is: the commit and when it was built. The Docker build has no `.git`, so the
 * deploy passes the commit in as FIGHTWORLD_VERSION; a missing commit still leaves the build time.
 */
function buildVersion(): string {
  let commit = process.env.FIGHTWORLD_VERSION?.trim();
  if (!commit) {
    try {
      commit = execSync("git describe --always --dirty", { stdio: ["ignore", "pipe", "ignore"] }).toString().trim();
    } catch {
      commit = "unknown";
    }
  }
  const built = new Date().toISOString().slice(0, 16).replace("T", " ");
  return `${commit} · built ${built} UTC`;
}

export default defineConfig({
  define: {
    __APP_VERSION__: JSON.stringify(buildVersion()),
  },
  server: {
    proxy: {
      "/ws": { target: "ws://localhost:8080", ws: true },
      "/auth": "http://localhost:8080",
      "/api": "http://localhost:8080",
    },
  },
});
