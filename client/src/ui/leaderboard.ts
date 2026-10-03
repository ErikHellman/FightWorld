import type { LeaderboardEntry } from "../protocol/LeaderboardEntry";

export interface Leaderboard {
  render(entries: LeaderboardEntry[]): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  dispose(): void;
}

function cell(row: HTMLElement, text: string, className = ""): HTMLElement {
  const el = document.createElement("td");
  el.textContent = text;
  el.className = className;
  row.append(el);
  return el;
}

/** The highest characters, best first; `myName` is marked. Shown and hidden with Tab. */
export function createLeaderboard(root: HTMLElement, myName: () => string | null): Leaderboard {
  const panel = document.createElement("div");
  panel.className = "board-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Leaderboard";
  const table = document.createElement("table");
  const head = document.createElement("tr");
  for (const heading of ["", "Name", "Class", "Level", "Kills"]) {
    const th = document.createElement("th");
    th.textContent = heading;
    head.append(th);
  }
  const body = document.createElement("tbody");
  table.append(head, body);
  panel.append(title, table);
  root.append(panel);

  return {
    render: (entries) => {
      body.replaceChildren();
      entries.forEach((entry, i) => {
        const row = document.createElement("tr");
        row.classList.toggle("offline", !entry.online);
        row.classList.toggle("me", entry.online && entry.name === myName());
        cell(row, String(i + 1));
        // The dot says the character is in the world now.
        cell(row, entry.name, entry.online ? "online" : "");
        cell(row, entry.class);
        cell(row, String(entry.level));
        cell(row, String(entry.kills));
        body.append(row);
      });
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      return !panel.hidden;
    },
    dispose: () => panel.remove(),
  };
}
