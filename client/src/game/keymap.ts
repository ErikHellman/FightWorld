import type { Vec2 } from "./prediction";

/** Everything the keyboard does that the player may move to another key. The mouse buttons stay put. */
export type KeyAction =
  | "MoveForward"
  | "MoveBack"
  | "MoveLeft"
  | "MoveRight"
  | "Skill1"
  | "Skill2"
  | "Skill3"
  | "Dodge"
  | "PickUp"
  | "Inventory"
  | "HealthPotion"
  | "ResourcePotion"
  | "Chat"
  | "Leaderboard"
  | "Minimap"
  | "WorldLog"
  | "Settings"
  | "Talents";

/** Each action's key, as a `KeyboardEvent.code`; null leaves it to the mouse alone (only the right-click skill may be). */
export type KeyBindings = Record<KeyAction, string | null>;

/** The actions in the order the settings list them, with their names there. */
export const KEY_ACTIONS: [KeyAction, string][] = [
  ["MoveForward", "Move forward"],
  ["MoveBack", "Move back"],
  ["MoveLeft", "Move left"],
  ["MoveRight", "Move right"],
  ["Skill1", "First skill (also right click)"],
  ["Skill2", "Second skill"],
  ["Skill3", "Third skill"],
  ["Dodge", "Dodge roll"],
  ["PickUp", "Pick up, trade"],
  ["Inventory", "Inventory"],
  ["HealthPotion", "Health potion"],
  ["ResourcePotion", "Resource potion"],
  ["Chat", "Chat"],
  ["Leaderboard", "Leaderboard"],
  ["Minimap", "Minimap"],
  ["WorldLog", "World log"],
  ["Settings", "Settings"],
  ["Talents", "Talents"],
];

export const DEFAULT_KEYS: KeyBindings = {
  MoveForward: "KeyW",
  MoveBack: "KeyS",
  MoveLeft: "KeyA",
  MoveRight: "KeyD",
  Skill1: null,
  Skill2: "KeyQ",
  Skill3: "KeyE",
  Dodge: "Space",
  PickUp: "KeyF",
  Inventory: "KeyI",
  HealthPotion: "Digit1",
  ResourcePotion: "Digit2",
  Chat: "Enter",
  Leaderboard: "Tab",
  Minimap: "KeyM",
  WorldLog: "KeyL",
  Settings: "KeyO",
  Talents: "KeyT",
};

/** Actions that may have no key at all. */
const OPTIONAL: ReadonlySet<KeyAction> = new Set(["Skill1"]);

/** Which way each movement key walks, in screen space: forward is away from the camera. */
export const MOVES: [KeyAction, Vec2][] = [
  ["MoveForward", { x: 0, z: -1 }],
  ["MoveBack", { x: 0, z: 1 }],
  ["MoveLeft", { x: -1, z: 0 }],
  ["MoveRight", { x: 1, z: 0 }],
];

/** Keys the game cannot give away: Esc frees the mouse and cancels, the system keys belong to the system. */
const RESERVED = new Set(["Escape", "MetaLeft", "MetaRight", "OSLeft", "OSRight", "ContextMenu", "CapsLock", "NumLock"]);

/** Whether `code` may be bound at all. */
export function bindable(code: string): boolean {
  return /^[A-Za-z0-9]+$/.test(code) && !RESERVED.has(code);
}

export function copyKeys(keys: KeyBindings): KeyBindings {
  return { ...keys };
}

const SYMBOLS: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  NumpadEnter: "Num Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  IntlBackslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  ShiftLeft: "Shift",
  ShiftRight: "Right Shift",
  ControlLeft: "Ctrl",
  ControlRight: "Right Ctrl",
  AltLeft: "Alt",
  AltRight: "Right Alt",
  PageUp: "Page Up",
  PageDown: "Page Down",
  NumpadAdd: "Num +",
  NumpadSubtract: "Num -",
  NumpadMultiply: "Num *",
  NumpadDivide: "Num /",
  NumpadDecimal: "Num .",
};

/** How a key is named on screen: "KeyQ" is Q, "Digit1" is 1, "Numpad4" is Num 4. */
export function keyName(code: string | null): string {
  if (code === null) return "";
  const symbol = SYMBOLS[code];
  if (symbol !== undefined) return symbol;
  const m = /^(Key|Digit)([A-Z0-9])$/.exec(code) ?? /^(Numpad)([0-9])$/.exec(code);
  if (m) return m[1] === "Numpad" ? `Num ${m[2]}` : m[2]!;
  return code;
}

/** The action a key does, if any. Enter on the number pad also opens the chat while Enter does. */
export function actionFor(keys: KeyBindings, code: string): KeyAction | null {
  for (const [action] of KEY_ACTIONS) if (keys[action] === code) return action;
  if (code === "NumpadEnter" && keys.Chat === "Enter") return "Chat";
  return null;
}

/** Saved bindings, each one checked; anything missing or odd keeps its default, and a save that gives one key twice is dropped. */
export function loadKeys(saved: unknown): KeyBindings {
  const keys = copyKeys(DEFAULT_KEYS);
  if (typeof saved !== "object" || saved === null) return keys;
  const s = saved as Record<string, unknown>;
  for (const [action] of KEY_ACTIONS) {
    const code = s[action];
    if (typeof code === "string" && bindable(code)) keys[action] = code;
    else if (code === null && OPTIONAL.has(action)) keys[action] = null;
  }
  const used = Object.values(keys).filter((code): code is string => code !== null);
  return new Set(used).size === used.length ? keys : copyKeys(DEFAULT_KEYS);
}

export type Rebind = { ok: true; keys: KeyBindings; note: string } | { ok: false; note: string };

/** The name the settings use for an action. */
export function actionName(action: KeyAction): string {
  return KEY_ACTIONS.find(([a]) => a === action)?.[1] ?? action;
}

/**
 * Put `action` on `code`. A key another action has is swapped: that action takes this one's old key.
 * When this action had no key to give, or the key cannot be bound, nothing changes and `note` says why.
 */
export function rebind(keys: KeyBindings, action: KeyAction, code: string): Rebind {
  if (!bindable(code)) return { ok: false, note: `${keyName(code)} cannot be bound.` };
  const old = keys[action];
  if (old === code) return { ok: true, keys: copyKeys(keys), note: "" };
  const other = KEY_ACTIONS.find(([a]) => a !== action && keys[a] === code)?.[0];
  const next = copyKeys(keys);
  next[action] = code;
  if (other === undefined) return { ok: true, keys: next, note: "" };
  // Only an action that may go without a key comes without one to give.
  if (old === null) return { ok: false, note: `${keyName(code)} is already ${actionName(other)}.` };
  next[other] = old;
  return { ok: true, keys: next, note: `${actionName(other)} moved to ${keyName(old)}.` };
}

/** Take the key off an action that may go without one; others keep theirs. */
export function unbind(keys: KeyBindings, action: KeyAction): KeyBindings {
  const next = copyKeys(keys);
  if (OPTIONAL.has(action)) next[action] = null;
  return next;
}

/** Whether the action may be left without a key. */
export function optional(action: KeyAction): boolean {
  return OPTIONAL.has(action);
}
