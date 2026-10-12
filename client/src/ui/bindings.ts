import { BTN, type Command, type Device, PAD, type PadFamily } from "../game/gamepad";

const KEYBOARD: Record<Command, string> = {
  Attack: "LMB",
  Skill1: "RMB",
  Skill2: "Q",
  Skill3: "E",
  Dodge: "Space",
  PickUp: "F",
  Inventory: "I",
  HealthPotion: "1",
  ResourcePotion: "2",
  WorldLog: "L",
  Use: "Click",
  Drop: "Right-click",
  Close: "I",
  Settings: "O",
};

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
  if (device === "keyboard") return KEYBOARD[command];
  if (device === "touch") return TOUCH[command];
  return buttonName(PAD[command], device);
}

/** The hint shown while the game does not have the mouse; a pad or a touch screen needs no capturing. */
export function captureHint(device: Device): string {
  return device === "keyboard" ? "Click to play · Esc frees the mouse" : "";
}

/** The line at the bottom of the bags. */
export function inventoryHelp(device: Device): string {
  if (device === "keyboard") return "Click: wear or drink · Right-click: drop · I or click the world: close";
  if (device === "touch") return "Tap: wear or drink · Hold: drop · Tap the world: close";
  const b = (c: Command) => label(c, device);
  return `D-pad: choose · ${b("Use")}: wear or drink · ${b("Drop")}: drop · ${b("Close")}: close`;
}

/** The line at the bottom of the innkeeper's panel. */
export function shopHelp(device: Device): string {
  if (device === "keyboard") return "F or click the world: close";
  if (device === "touch") return "Tap: buy, sell or leave · Tap the world: close";
  return `D-pad: choose · ${label("Use", device)}: buy, sell or leave · ${label("Close", device)}: close`;
}

/** The line at the bottom of the settings. */
export function settingsHelp(device: Device): string {
  if (device === "keyboard") return "O or click the world: close";
  if (device === "touch") return "Tap the world: close";
  return `D-pad: choose · ←/→: volume · ${label("Use", device)}: tick · ${label("Close", device)}: close`;
}
