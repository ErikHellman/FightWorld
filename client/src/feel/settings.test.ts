import { describe, expect, it } from "vitest";
import { SETTINGS_KEY, type SettingsStore, defaultSettings, loadSettings, saveSettings } from "./settings";

function memory(initial: Record<string, string> = {}): SettingsStore & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (key) => data[key] ?? null,
    setItem: (key, value) => {
      data[key] = value;
    },
  };
}

describe("settings", () => {
  it("defaults to shake on and only my numbers, or shake off for reduced motion", () => {
    expect(defaultSettings(false)).toEqual({ shake: true, allNumbers: false });
    expect(defaultSettings(true)).toEqual({ shake: false, allNumbers: false });
  });

  it("round-trips through the store", () => {
    const store = memory();
    saveSettings(store, { shake: false, allNumbers: true });
    expect(loadSettings(store, false)).toEqual({ shake: false, allNumbers: true });
  });

  it("falls back to defaults for missing, corrupt or mistyped values", () => {
    expect(loadSettings(memory(), false)).toEqual(defaultSettings(false));
    expect(loadSettings(memory({ [SETTINGS_KEY]: "{not json" }), false)).toEqual(defaultSettings(false));
    expect(loadSettings(memory({ [SETTINGS_KEY]: '{"shake":"no","allNumbers":1}' }), true)).toEqual(
      defaultSettings(true),
    );
    expect(loadSettings(memory({ [SETTINGS_KEY]: '{"allNumbers":true}' }), false)).toEqual({
      shake: true,
      allNumbers: true,
    });
  });

  it("survives a store that is missing or throws", () => {
    const throwing: SettingsStore = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(loadSettings(null, false)).toEqual(defaultSettings(false));
    expect(loadSettings(throwing, false)).toEqual(defaultSettings(false));
    expect(() => saveSettings(throwing, defaultSettings(false))).not.toThrow();
    expect(() => saveSettings(null, defaultSettings(false))).not.toThrow();
  });
});
