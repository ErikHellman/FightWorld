import type { Device } from "../game/gamepad";
import type { LogEntry } from "../protocol/LogEntry";
import type { LogName } from "../protocol/LogName";
import { label } from "./bindings";

export interface WorldLog {
  /** Append lines, oldest first. */
  add(entries: LogEntry[]): void;
  /** Collapse to the header, or open again. */
  toggle(): void;
  /** Name the key or button that toggles it. */
  setDevice(device: Device): void;
  dispose(): void;
}

/** Lines kept on screen; older ones fall off the top. */
export const MAX_LINES = 50;

/** A line as the words and names it is made of, in reading order. */
export function logParts(entry: LogEntry): (string | LogName)[] {
  switch (entry.type) {
    case "Kill":
      return [entry.killer, " killed ", entry.victim];
  }
}

/** What happens to players in the world, newest last. Click the header to collapse it. */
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

  const title = () => {
    header.textContent = `${lines.hidden ? "▸" : "▾"} World log · ${label("WorldLog", device)}`;
  };
  const toggle = () => {
    lines.hidden = !lines.hidden;
    title();
    lines.scrollTop = lines.scrollHeight;
  };
  header.onclick = toggle;
  title();

  return {
    add: (entries) => {
      for (const entry of entries) {
        const line = document.createElement("div");
        for (const part of logParts(entry)) {
          if (typeof part === "string") line.append(part);
          else {
            const name = document.createElement("span");
            name.className = part.player ? "player" : "monster";
            name.textContent = part.name;
            line.append(name);
          }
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
    dispose: () => box.remove(),
  };
}
