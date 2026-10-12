import type { Volumes } from "../audio/mixer";
import { type Settings, stepVolume } from "../feel/settings";
import { type Device, type Dir, isPad } from "../game/gamepad";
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
const BOXES: [keyof Pick<Settings, "muteHidden" | "shake" | "allNumbers">, string][] = [
  ["muteHidden", "Mute when the tab is hidden"],
  ["shake", "Screen shake on heavy hits"],
  ["allNumbers", "Damage numbers for every hit, not just mine"],
];
/** How far one press of the pad turns a volume. */
const VOLUME_STEP = 0.1;

/** A row the pad can choose: a volume it turns, or a box it ticks. */
interface Row {
  el: HTMLElement;
  turn?: (step: number) => void;
  tick?: () => void;
}

/** Volumes and checkboxes for the player's preferences; every change is handed to `onChange` at once. */
export function createSettingsPanel(
  root: HTMLElement,
  initial: Settings,
  onChange: (settings: Settings) => void,
): SettingsPanel {
  const settings: Settings = { ...initial, volume: { ...initial.volume } };
  const changed = () => onChange({ ...settings, volume: { ...settings.volume } });
  const panel = document.createElement("div");
  panel.className = "settings-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Settings";
  panel.append(title);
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
  for (const [key, text] of BOXES) {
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
  }
  const help = document.createElement("p");
  panel.append(help, versionTag());
  root.append(panel);

  let device: Device = "keyboard";
  let chosen = 0;
  // The pad's ring shows only while a pad is in use; the mouse has its own pointer.
  const mark = () => rows.forEach((row, i) => row.el.classList.toggle("pad-focus", isPad(device) && i === chosen));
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
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    navigate: (dir) => {
      if (dir === "Up") chosen = Math.max(0, chosen - 1);
      else if (dir === "Down") chosen = Math.min(rows.length - 1, chosen + 1);
      else rows[chosen]?.turn?.(dir === "Right" ? VOLUME_STEP : -VOLUME_STEP);
      mark();
    },
    use: () => rows[chosen]?.tick?.(),
    setDevice,
    dispose: () => panel.remove(),
  };
}
