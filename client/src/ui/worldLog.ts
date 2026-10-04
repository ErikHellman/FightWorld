import type { Device } from "../game/gamepad";
import type { LogEntry } from "../protocol/LogEntry";
import type { LogName } from "../protocol/LogName";
import { label } from "./bindings";

export interface WorldLog {
  /** Append lines, oldest first. `fresh` ones just happened; the rest are the backlog a joiner is sent. */
  add(entries: LogEntry[], fresh: boolean): void;
  /** Collapse to the header and the latest news, or open again. */
  toggle(): void;
  /** Name the key or button that toggles it. */
  setDevice(device: Device): void;
  dispose(): void;
}

/** Lines kept on screen; older ones fall off the top. */
export const MAX_LINES = 50;
/** How long a line of news shows while the log is collapsed; the last second of it fades. */
const NEWS_MS = 8000;

/** The word that goes before a name in a sentence: "the Black Knight", "an Orc Brute", plain "Ada". */
function article(who: LogName): string {
  if (who.kind === "Player") return "";
  if (who.kind === "Boss") return "the ";
  return /^[aeiou]/i.test(who.name) ? "an " : "a ";
}

/** A line as the words and names it is made of, in reading order. */
export function logParts(entry: LogEntry): (string | LogName)[] {
  switch (entry.type) {
    case "Kill": {
      const { killer, victim } = entry;
      if (victim.kind === "Player") return [victim, ` was slain by ${article(killer)}`, killer];
      return [killer, ` slew ${article(victim)}`, victim];
    }
  }
}

/** Whether a line is shown even while the log is collapsed: every player's death is, and so is a boss brought down. */
export function isNews(entry: LogEntry): boolean {
  return entry.victim.kind !== "Monster";
}

/**
 * What happens to players in the world, newest last. Click the header to collapse it;
 * collapsed, it still shows each piece of news for a few seconds.
 */
export function createWorldLog(root: HTMLElement): WorldLog {
  const box = document.createElement("div");
  box.className = "world-log";
  const header = document.createElement("button");
  header.className = "world-log-header";
  header.type = "button";
  // A clicked header must not keep focus, or the next Space (dodge) would click it again.
  header.tabIndex = -1;
  header.onmousedown = (e) => e.preventDefault();
  const lines = document.createElement("div");
  lines.className = "world-log-lines";
  box.append(header, lines);
  root.append(box);
  let device: Device = "keyboard";
  let collapsed = false;
  const timers = new Set<ReturnType<typeof setTimeout>>();

  const title = () => {
    header.textContent = `${collapsed ? "▸" : "▾"} World log · ${label("WorldLog", device)}`;
  };
  const toggle = () => {
    collapsed = !collapsed;
    box.classList.toggle("collapsed", collapsed);
    title();
    lines.scrollTop = lines.scrollHeight;
  };
  header.onclick = toggle;
  title();

  return {
    add: (entries, fresh) => {
      for (const entry of entries) {
        const line = document.createElement("div");
        for (const part of logParts(entry)) {
          if (typeof part === "string") line.append(part);
          else {
            const name = document.createElement("span");
            name.className = part.kind === "Player" ? "player" : "monster";
            name.textContent = part.name;
            line.append(name);
          }
        }
        if (fresh && isNews(entry)) {
          line.classList.add("news");
          const timer = setTimeout(() => {
            line.classList.remove("news");
            timers.delete(timer);
          }, NEWS_MS);
          timers.add(timer);
        }
        lines.append(line);
      }
      while (lines.childElementCount > MAX_LINES) lines.firstElementChild?.remove();
      lines.scrollTop = lines.scrollHeight;
    },
    toggle,
    setDevice: (next) => {
      device = next;
      title();
    },
    dispose: () => {
      for (const timer of timers) clearTimeout(timer);
      box.remove();
    },
  };
}
