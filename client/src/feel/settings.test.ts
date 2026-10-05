import { describe, expect, it } from "vitest";
import { DEFAULT_VOLUMES } from "../audio/mixer";
import { SETTINGS_KEY, type Settings, type SettingsStore, defaultSettings, loadSettings, saveSettings, stepVolume } from "./settings";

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
  it("defaults to shake on, only my numbers, the default volumes and muting a hidden tab; shake off for reduced motion", () => {
    expect(defaultSettings(false)).toEqual({ shake: true, allNumbers: false, volume: DEFAULT_VOLUMES, muteHidden: true });
    expect(defaultSettings(true).shake).toBe(false);
  });

  it("round-trips through the store", () => {
    const store = memory();
    const mine: Settings = {
      shake: false,
      allNumbers: true,
      volume: { master: 0.5, effects: 0.25, ambience: 0, interface: 1, music: 0.4 },
      muteHidden: false,
    };
    saveSettings(store, mine);
    expect(loadSettings(store, false)).toEqual(mine);
  });

  it("falls back to defaults for missing, corrupt or mistyped values", () => {
    expect(loadSettings(memory(), false)).toEqual(defaultSettings(false));
    expect(loadSettings(memory({ [SETTINGS_KEY]: "{not json" }), false)).toEqual(defaultSettings(false));
    expect(
      loadSettings(memory({ [SETTINGS_KEY]: '{"shake":"no","allNumbers":1,"muteHidden":"yes","volume":7}' }), true),
    ).toEqual(defaultSettings(true));
  });

  it("keeps saved choices and fills in the volumes an older save lacks", () => {
    expect(loadSettings(memory({ [SETTINGS_KEY]: '{"shake":false,"allNumbers":true}' }), false)).toEqual({
      ...defaultSettings(false),
      shake: false,
      allNumbers: true,
    });
  });

  it("takes only volumes from 0 to 1", () => {
    const saved = '{"volume":{"master":"loud","effects":2,"ambience":-0.1,"interface":0.25}}';
    expect(loadSettings(memory({ [SETTINGS_KEY]: saved }), false).volume).toEqual({ ...DEFAULT_VOLUMES, interface: 0.25 });
  });

  it("keeps the music volume, and gives an older save the default half", () => {
    const store = memory();
    saveSettings(store, { ...defaultSettings(false), volume: { ...DEFAULT_VOLUMES, music: 0.3 } });
    expect(loadSettings(store, false).volume.music).toBe(0.3);
    const older = '{"volume":{"master":0.5,"effects":1,"ambience":0.6,"interface":0.7}}';
    expect(loadSettings(memory({ [SETTINGS_KEY]: older }), false).volume).toEqual({ ...DEFAULT_VOLUMES, master: 0.5 });
    const blocked: SettingsStore = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {},
    };
    expect(loadSettings(blocked, false).volume.music).toBe(0.5);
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

  it("turns a volume in whole percents, within 0 and 1", () => {
    expect(stepVolume(0.8, 0.1)).toBe(0.9);
    expect(stepVolume(0.3, -0.1)).toBe(0.2);
    expect(stepVolume(0.95, 0.1)).toBe(1);
    expect(stepVolume(0.05, -0.1)).toBe(0);
  });
});
