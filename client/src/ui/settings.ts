import type { Settings } from "../feel/settings";

export interface SettingsPanel {
  readonly open: boolean;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  dispose(): void;
}

const OPTIONS: [keyof Settings, string][] = [
  ["shake", "Screen shake on heavy hits"],
  ["allNumbers", "Damage numbers for every hit, not just mine"],
];

/** Checkboxes for the player's preferences; every change is handed to `onChange` at once. */
export function createSettingsPanel(
  root: HTMLElement,
  initial: Settings,
  onChange: (settings: Settings) => void,
): SettingsPanel {
  const settings = { ...initial };
  const panel = document.createElement("div");
  panel.className = "settings-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Settings";
  panel.append(title);
  for (const [key, text] of OPTIONS) {
    const row = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = settings[key];
    box.addEventListener("change", () => {
      settings[key] = box.checked;
      onChange({ ...settings });
    });
    row.append(box, document.createTextNode(text));
    panel.append(row);
  }
  const help = document.createElement("p");
  help.textContent = "O or click the world: close";
  panel.append(help);
  root.append(panel);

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
    dispose: () => panel.remove(),
  };
}
