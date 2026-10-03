import { describe, expect, it } from "vitest";
import manifest from "../../public/assets/manifest.json";
import { HELD_ROTATION } from "./loadout";

describe("HELD_ROTATION", () => {
  it("only turns models the manifest has", () => {
    const models = Object.keys(manifest.models);
    for (const name of Object.keys(HELD_ROTATION)) expect(models).toContain(name);
  });
});
