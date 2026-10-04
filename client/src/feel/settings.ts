/** Per-browser preferences. Conveniences only: losing them costs nothing but a click. */
export interface Settings {
  /** Shake the camera on heavy hits. */
  shake: boolean;
  /** Show damage numbers for every hit in view, not only hits involving the player. */
  allNumbers: boolean;
}

export type SettingsStore = Pick<Storage, "getItem" | "setItem">;

export const SETTINGS_KEY = "fightworld.settings";

export function defaultSettings(reducedMotion: boolean): Settings {
  return { shake: !reducedMotion, allNumbers: false };
}

/** The saved settings, each one checked; anything missing or odd keeps its default. */
export function loadSettings(store: SettingsStore | null, reducedMotion: boolean): Settings {
  const settings = defaultSettings(reducedMotion);
  let saved: unknown;
  try {
    const raw = store?.getItem(SETTINGS_KEY);
    saved = raw ? JSON.parse(raw) : null;
  } catch {
    return settings;
  }
  if (typeof saved !== "object" || saved === null) return settings;
  const s = saved as Record<string, unknown>;
  if (typeof s.shake === "boolean") settings.shake = s.shake;
  if (typeof s.allNumbers === "boolean") settings.allNumbers = s.allNumbers;
  return settings;
}

export function saveSettings(store: SettingsStore | null, settings: Settings): void {
  try {
    store?.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // A blocked store just forgets.
  }
}

/** The browser's `localStorage`, or null where it cannot be reached. */
export function browserStore(): SettingsStore | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}
