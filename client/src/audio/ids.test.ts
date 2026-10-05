/// <reference types="vite/client" />
import { describe, expect, it } from "vitest";
import manifest from "../../public/assets/sounds/sounds.json";
import { SOUND_IDS, busOf } from "./ids";

/** Every sound file on disk, as a path under public/assets. */
const ON_DISK = new Set(
  Object.keys(import.meta.glob("../../public/assets/sounds/*.mp3")).map((path) => path.replace("../../public/assets/", "")),
);
const SOUNDS = manifest.sounds as Record<string, string[]>;

describe("the sound catalogue", () => {
  it("has every sound the game names, and nothing else", () => {
    expect(Object.keys(SOUNDS).sort()).toEqual([...SOUND_IDS].sort());
  });

  it("gives each sound one to four variants, every one on disk", () => {
    for (const [id, files] of Object.entries(SOUNDS)) {
      expect(files.length, id).toBeGreaterThanOrEqual(1);
      expect(files.length, id).toBeLessThanOrEqual(4);
      for (const file of files) expect(ON_DISK.has(file), file).toBe(true);
    }
  });

  it("sends ambience and interface sounds to their own buses", () => {
    expect(busOf("amb.rain")).toBe("ambience");
    expect(busOf("ui.click")).toBe("interface");
    expect(busOf("hit.blade")).toBe("effects");
    expect(busOf("voice.wolf.aggro")).toBe("effects");
  });
});
