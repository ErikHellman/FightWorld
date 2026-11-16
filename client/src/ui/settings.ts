import type { Volumes } from "../audio/mixer";
import { type Settings, stepVolume } from "../feel/settings";
import { type Device, type Dir, isPad } from "../game/gamepad";
import { DEFAULT_KEYS, KEY_ACTIONS, type KeyAction, copyKeys, keyName, optional, rebind, unbind } from "../game/keymap";
import { GRAPHICS, QUALITIES } from "../render/graphics";
import { settingsHelp } from "./bindings";
import { versionTag } from "./version";

export interface SettingsPanel {
  readonly open: boolean;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  /** The pad: up and down choose a row, left and right turn the chosen volume down or up. */
  navigate(dir: Dir): void;
  /** The pad: tick or untick the chosen box. */
  use(): void;
  /** Show the pad's selection and button names, or the mouse's help. */
  setDevice(device: Device): void;
  dispose(): void;
}

const VOLUMES: [keyof Volumes, string][] = [
  ["master", "Volume"],
  ["music", "Music"],
  ["effects", "Effects"],
  ["ambience", "Ambience"],
  ["interface", "Interface"],
];
type Box = keyof Pick<Settings, "muteHidden" | "shake" | "allNumbers" | "showFps">;
const BOXES: [Box, string][] = [
  ["muteHidden", "Mute when the tab is hidden"],
  ["shake", "Screen shake on heavy hits"],
  ["allNumbers", "Damage numbers for every hit, not just mine"],
];
/** How far one press of the pad turns a volume. */
const VOLUME_STEP = 0.1;

const GRAPHICS_BOXES: [Box, string][] = [["showFps", "Show frames per second"]];

/** A row the pad can choose: a volume it turns, or a box it ticks. */
interface Row {
  el: HTMLElement;
  turn?: (step: number) => void;
  tick?: () => void;
}

function heading(parent: HTMLElement, text: string): void {
  const h = document.createElement("h3");
  h.textContent = text;
  parent.append(h);
}

/**
 * Volumes, checkboxes, graphics and keys for the player's preferences; every change is handed to
 * `onChange` at once. With `onFeedback` the panel also offers to send feedback.
 */
export function createSettingsPanel(
  root: HTMLElement,
  initial: Settings,
  onChange: (settings: Settings) => void,
  onFeedback?: () => void,
): SettingsPanel {
  const settings: Settings = { ...initial, volume: { ...initial.volume }, keys: copyKeys(initial.keys) };
  const changed = () => onChange({ ...settings, volume: { ...settings.volume }, keys: copyKeys(settings.keys) });
  const panel = document.createElement("div");
  panel.className = "settings-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Settings";
  panel.append(title);
  heading(panel, "Sound and display");
  const rows: Row[] = [];
  for (const [key, text] of VOLUMES) {
    const row = document.createElement("label");
    row.className = "settings-volume";
    const name = document.createElement("span");
    name.textContent = text;
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "0";
    slider.max = "100";
    slider.step = "5";
    slider.value = String(Math.round(settings.volume[key] * 100));
    const set = (volume: number) => {
      settings.volume[key] = volume;
      slider.value = String(Math.round(volume * 100));
      changed();
    };
    slider.addEventListener("input", () => set(Number(slider.value) / 100));
    row.append(name, slider);
    panel.append(row);
    rows.push({ el: row, turn: (step) => set(stepVolume(settings.volume[key], step)) });
  }
  const addBox = ([key, text]: [Box, string]) => {
    const row = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = settings[key];
    const set = (on: boolean) => {
      settings[key] = on;
      box.checked = on;
      changed();
    };
    box.addEventListener("change", () => set(box.checked));
    row.append(box, document.createTextNode(text));
    panel.append(row);
    rows.push({ el: row, tick: () => set(!settings[key]) });
  };
  BOXES.forEach(addBox);

  heading(panel, "Graphics");
  const qualityRow = document.createElement("label");
  qualityRow.className = "settings-volume";
  const qualityName = document.createElement("span");
  qualityName.textContent = "Quality";
  const quality = document.createElement("select");
  for (const [value, text] of QUALITIES) quality.append(new Option(text, value));
  quality.value = settings.quality;
  const qualityNote = document.createElement("p");
  // The renderer takes smoothed edges only when it is made.
  const loadedEdges = GRAPHICS[initial.quality].antialias;
  const setQuality = (index: number) => {
    const entry = QUALITIES[Math.max(0, Math.min(QUALITIES.length - 1, index))]!;
    settings.quality = entry[0];
    quality.value = entry[0];
    qualityNote.textContent =
      GRAPHICS[entry[0]].antialias === loadedEdges ? "" : "Smoothed edges change on the next load; the rest already has.";
    changed();
  };
  const qualityIndex = () => QUALITIES.findIndex(([q]) => q === settings.quality);
  quality.addEventListener("change", () => setQuality(quality.selectedIndex));
  qualityRow.append(qualityName, quality);
  panel.append(qualityRow, qualityNote);
  rows.push({ el: qualityRow, turn: (step) => setQuality(qualityIndex() + Math.sign(step)) });
  GRAPHICS_BOXES.forEach(addBox);

  heading(panel, "Controls");
  const keyNote = document.createElement("p");
  /** The action waiting for its new key, if any. */
  let listening: KeyAction | null = null;
  const keyRows = KEY_ACTIONS.map(([action, text]) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "settings-key";
    const name = document.createElement("span");
    name.textContent = text;
    const key = document.createElement("b");
    button.append(name, key);
    button.addEventListener("click", () => {
      // A focused button would also be pressed by the Space or Enter of later play.
      button.blur();
      listen(listening === action ? null : action);
    });
    panel.append(button);
    return { action, key, button };
  });
  const reset = document.createElement("button");
  reset.type = "button";
  reset.className = "settings-reset";
  reset.textContent = "Reset keys to defaults";
  reset.addEventListener("click", () => {
    reset.blur();
    listen(null);
    settings.keys = copyKeys(DEFAULT_KEYS);
    keyNote.textContent = "Every key is back where it started.";
    showKeys();
    changed();
  });
  panel.append(keyNote, reset);
  const showKeys = () => {
    for (const { action, key, button } of keyRows) {
      const waiting = listening === action;
      button.classList.toggle("listening", waiting);
      key.textContent = waiting ? "Press a key…" : keyName(settings.keys[action]) || "None";
    }
  };
  /** While a row waits, the next key press is its new key and nothing else hears it. */
  const onKey = (e: KeyboardEvent) => {
    if (listening === null) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.repeat) return;
    const action = listening;
    if (e.code === "Escape") {
      keyNote.textContent = "";
      listen(null);
      return;
    }
    if ((e.code === "Backspace" || e.code === "Delete") && optional(action)) {
      settings.keys = unbind(settings.keys, action);
      keyNote.textContent = "";
      listen(null);
      changed();
      return;
    }
    const result = rebind(settings.keys, action, e.code);
    keyNote.textContent = result.note;
    // A refused key leaves the row waiting for another.
    if (!result.ok) return;
    settings.keys = result.keys;
    listen(null);
    changed();
  };
  const listen = (action: KeyAction | null) => {
    if (action !== null && listening === null) window.addEventListener("keydown", onKey, { capture: true });
    if (action === null && listening !== null) window.removeEventListener("keydown", onKey, { capture: true });
    listening = action;
    if (action !== null) {
      keyNote.textContent = optional(action) ? "Esc cancels · Backspace leaves it on the right click alone" : "Esc cancels";
    }
    showKeys();
  };
  showKeys();

  const help = document.createElement("p");
  panel.append(help);
  if (onFeedback) {
    heading(panel, "Feedback");
    const feedback = document.createElement("button");
    feedback.type = "button";
    feedback.className = "settings-reset";
    feedback.textContent = "Send feedback";
    feedback.addEventListener("click", () => {
      feedback.blur();
      onFeedback();
    });
    panel.append(feedback);
  }
  panel.append(versionTag());
  root.append(panel);

  let device: Device = "keyboard";
  let chosen = 0;
  // The pad's ring shows only while a pad is in use; the mouse has its own pointer.
  const mark = () =>
    rows.forEach((row, i) => {
      const focused = isPad(device) && i === chosen;
      row.el.classList.toggle("pad-focus", focused);
      if (focused) row.el.scrollIntoView({ block: "nearest" });
    });
  const setDevice = (next: Device) => {
    device = next;
    help.textContent = settingsHelp(next);
    mark();
  };
  setDevice("keyboard");

  return {
    get open() {
      return !panel.hidden;
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      if (panel.hidden) listen(null);
      keyNote.textContent = "";
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
      listen(null);
    },
    navigate: (dir) => {
      if (dir === "Up") chosen = Math.max(0, chosen - 1);
      else if (dir === "Down") chosen = Math.min(rows.length - 1, chosen + 1);
      else rows[chosen]?.turn?.(dir === "Right" ? VOLUME_STEP : -VOLUME_STEP);
      mark();
    },
    use: () => rows[chosen]?.tick?.(),
    setDevice,
    dispose: () => {
      listen(null);
      panel.remove();
    },
  };
}
