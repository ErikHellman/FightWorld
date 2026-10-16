import { BTN, type Command, type Device, PAD, type PadFamily } from "../game/gamepad";
import { DEFAULT_KEYS, type KeyAction, type KeyBindings, copyKeys, keyName } from "../game/keymap";

/** The player's key bindings, which every keyboard hint names. */
let keys: KeyBindings = copyKeys(DEFAULT_KEYS);

/** Name these keys in every hint from now on; the panels showing hints are told to redraw by their owner. */
export function setKeys(next: KeyBindings): void {
  keys = copyKeys(next);
}

/** The name of the key an action is on, or "" when it has none. */
export function keyLabel(action: KeyAction): string {
  return keyName(keys[action]);
}

/** The keys that walk, as "W A S D". */
export function moveKeysLabel(): string {
  return (["MoveForward", "MoveLeft", "MoveBack", "MoveRight"] as const).map(keyLabel).join(" ");
}

/** The keyboard and mouse name of a command; the menu commands that keys close follow the key that opens the bags. */
function keyboardLabel(command: Command): string {
  switch (command) {
    case "Attack":
      return "LMB";
    case "Skill1":
      return keys.Skill1 === null ? "RMB" : `RMB/${keyLabel("Skill1")}`;
    case "Use":
      return "Click";
    case "Drop":
      return "Right-click";
    case "Close":
      return keyLabel("Inventory");
    default:
      return keyLabel(command);
  }
}

/** The words on the on-screen buttons, and the gestures for the rest. */
const TOUCH: Record<Command, string> = {
  Attack: "Attack",
  Skill1: "Skill 1",
  Skill2: "Skill 2",
  Skill3: "Skill 3",
  Dodge: "Dodge",
  PickUp: "Use",
  Inventory: "Bag",
  HealthPotion: "Health",
  ResourcePotion: "Resource",
  WorldLog: "Tap",
  Use: "Tap",
  Drop: "Hold",
  Close: "Tap the world",
  Settings: "☰",
};

/** Face, shoulder and Start button names by family; Nintendo names its face buttons by letter, not place. */
const FACES: Record<PadFamily, Record<number, string>> = {
  xbox: { [BTN.South]: "A", [BTN.East]: "B", [BTN.West]: "X", [BTN.North]: "Y" },
  generic: { [BTN.South]: "A", [BTN.East]: "B", [BTN.West]: "X", [BTN.North]: "Y" },
  playstation: { [BTN.South]: "✕", [BTN.East]: "○", [BTN.West]: "□", [BTN.North]: "△" },
  nintendo: { [BTN.South]: "B", [BTN.East]: "A", [BTN.West]: "Y", [BTN.North]: "X" },
};
const SHOULDERS: Record<PadFamily, Record<number, string>> = {
  xbox: { [BTN.LeftBumper]: "LB", [BTN.RightBumper]: "RB", [BTN.LeftTrigger]: "LT", [BTN.RightTrigger]: "RT" },
  generic: { [BTN.LeftBumper]: "LB", [BTN.RightBumper]: "RB", [BTN.LeftTrigger]: "LT", [BTN.RightTrigger]: "RT" },
  playstation: { [BTN.LeftBumper]: "L1", [BTN.RightBumper]: "R1", [BTN.LeftTrigger]: "L2", [BTN.RightTrigger]: "R2" },
  nintendo: { [BTN.LeftBumper]: "L", [BTN.RightBumper]: "R", [BTN.LeftTrigger]: "ZL", [BTN.RightTrigger]: "ZR" },
};
const DPAD_NAMES: Record<number, string> = { [BTN.Up]: "↑", [BTN.Down]: "↓", [BTN.Left]: "←", [BTN.Right]: "→" };
/** What each family prints on the Start button. */
const START: Record<PadFamily, string> = { xbox: "Menu", playstation: "Options", nintendo: "+", generic: "Start" };

/** The name of a pad button as printed on that family's controller. */
export function buttonName(button: number, family: PadFamily): string {
  if (button === BTN.Start) return START[family];
  return FACES[family][button] ?? SHOULDERS[family][button] ?? DPAD_NAMES[button] ?? `Button ${button}`;
}

/** What to press for a command on the device the player last used. */
export function label(command: Command, device: Device): string {
  if (device === "keyboard") return keyboardLabel(command);
  if (device === "touch") return TOUCH[command];
  return buttonName(PAD[command], device);
}

/** The hint shown while the game does not have the mouse; a pad or a touch screen needs no capturing. */
export function captureHint(device: Device): string {
  return device === "keyboard" ? "Click to play · Esc frees the mouse" : "";
}

/** The line at the bottom of the bags. */
export function inventoryHelp(device: Device): string {
  if (device === "keyboard") return `Click: wear or drink · Right-click: drop · ${keyLabel("Inventory")} or click the world: close`;
  if (device === "touch") return "Tap: wear or drink · Hold: drop · Tap the world: close";
  const b = (c: Command) => label(c, device);
  return `D-pad: choose · ${b("Use")}: wear or drink · ${b("Drop")}: drop · ${b("Close")}: close`;
}

/** The line at the bottom of the innkeeper's panel. */
export function shopHelp(device: Device): string {
  if (device === "keyboard") return `${keyLabel("PickUp")} or click the world: close`;
  if (device === "touch") return "Tap: buy, sell or leave · Tap the world: close";
  return `D-pad: choose · ${label("Use", device)}: buy, sell or leave · ${label("Close", device)}: close`;
}

/** The line at the bottom of the settings. */
export function settingsHelp(device: Device): string {
  if (device === "keyboard") return `${keyLabel("Settings")} or click the world: close`;
  if (device === "touch") return "Tap the world: close";
  return `D-pad: choose · ←/→: volume or quality · ${label("Use", device)}: tick · ${label("Close", device)}: close`;
}

/** The line at the bottom of the talents. */
export function talentsHelp(): string {
  return `${keyLabel("Talents")} or click the world: close`;
}
