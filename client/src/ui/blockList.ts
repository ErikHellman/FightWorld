import type { SettingsStore } from "../feel/settings";

export const BLOCKED_KEY = "fightworld.blocked";

/** Players whose chat this device hides. Kept in the browser, so it is the player's own business. */
export class BlockList {
  private names: Set<string>;

  constructor(private store: SettingsStore | null) {
    let saved: unknown = [];
    try {
      saved = JSON.parse(store?.getItem(BLOCKED_KEY) ?? "[]");
    } catch {
      saved = [];
    }
    this.names = new Set(Array.isArray(saved) ? saved.filter((n): n is string => typeof n === "string") : []);
  }

  has(name: string): boolean {
    return this.names.has(name.toLowerCase());
  }

  list(): string[] {
    return [...this.names].sort();
  }

  /** Adds or removes a name; false when nothing changed. */
  set(name: string, blocked: boolean): boolean {
    const key = name.toLowerCase();
    if (this.names.has(key) === blocked) return false;
    if (blocked) this.names.add(key);
    else this.names.delete(key);
    try {
      this.store?.setItem(BLOCKED_KEY, JSON.stringify(this.list()));
    } catch {
      // Private windows may refuse storage; the list still holds for this visit.
    }
    return true;
  }
}

/**
 * Handles the chat commands the browser answers itself: /block, /unblock and /blocked. Returns
 * the lines to show, or null when `text` is for the server.
 */
export function localCommand(text: string, blocks: BlockList, self: string | null): string[] | null {
  const match = /^\/(\S+)\s*(.*)$/.exec(text.trim());
  if (!match) return null;
  const command = match[1].toLowerCase();
  const name = match[2].split(/\s+/)[0] ?? "";
  if (command === "blocked") {
    const names = blocks.list();
    return [names.length ? `You hide chat from ${names.join(", ")}.` : "You hide nobody's chat."];
  }
  if (command !== "block" && command !== "unblock") return null;
  if (!name) return [`Write it as /${command} <name>.`];
  if (command === "block") {
    if (self !== null && name.toLowerCase() === self.toLowerCase()) return ["You cannot block yourself."];
    return [blocks.set(name, true) ? `You will no longer see chat from ${name}.` : `${name} is already blocked.`];
  }
  return [blocks.set(name, false) ? `You will see chat from ${name} again.` : `${name} was not blocked.`];
}
