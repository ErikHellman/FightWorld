import { execSync } from "node:child_process";
import { vakaVite } from "@hellsoft/vaka-bundler-plugin";
import { defineConfig } from "vitest/config";

/**
 * Which commit this is. The Docker build has no `.git`, so the deploy passes the tag or commit in
 * as FIGHTWORLD_VERSION. The server is built with the same value, so both report one release.
 */
function buildCommit(): string {
  const given = process.env.FIGHTWORLD_VERSION?.trim();
  if (given) return given;
  try {
    return execSync("git describe --always --dirty", { stdio: ["ignore", "pipe", "ignore"] }).toString().trim();
  } catch {
    return "unknown";
  }
}

const commit = buildCommit();
const built = new Date().toISOString().slice(0, 16).replace("T", " ");
/**
 * Source maps go to Vaka only when a token is given (VAKA_TOKEN, a write token for the
 * fightworld-web project); they are deleted after the upload, so they are never deployed.
 */
const uploadSourceMaps = Boolean(process.env.VAKA_TOKEN);

export default defineConfig({
  define: {
    // Which build this is: the commit and when it was built.
    __APP_VERSION__: JSON.stringify(`${commit} · built ${built} UTC`),
    // The release crashes and feedback are filed under in Vaka.
    __APP_RELEASE__: JSON.stringify(commit),
  },
  build: { sourcemap: uploadSourceMaps ? "hidden" : false },
  plugins: uploadSourceMaps
    ? [
        vakaVite({
          url: process.env.VAKA_URL ?? "https://vaka.fly.dev",
          project: process.env.VAKA_PROJECT ?? "fightworld-web",
          release: commit,
          deleteAfterUpload: true,
          defineRelease: false,
        }),
      ]
    : [],
  server: {
    proxy: {
      "/ws": { target: "ws://localhost:8080", ws: true },
      "/auth": "http://localhost:8080",
      "/api": "http://localhost:8080",
    },
  },
});
