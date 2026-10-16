/** One member as the party list shows them. */
export interface PartyRow {
  name: string;
  /** 0 to 1; null when they are too far away to be seen. */
  hp: number | null;
  leader: boolean;
}

/** The party list under the minimap: each member's name and health. Hidden when there is no party. */
export function createPartyPanel(root: HTMLElement) {
  const box = document.createElement("div");
  box.className = "party-panel";
  box.hidden = true;
  root.append(box);
  let shown = "";
  return {
    render(rows: PartyRow[]) {
      box.hidden = rows.length === 0;
      // Rebuilt only when who is listed changes; health moves the bars in place.
      const names = rows.map((r) => `${r.leader ? "*" : ""}${r.name}`).join("|");
      if (names !== shown) {
        shown = names;
        box.replaceChildren(
          ...rows.map((r) => {
            const row = document.createElement("div");
            row.className = "party-row";
            const name = document.createElement("span");
            name.textContent = r.leader ? `${r.name} (leader)` : r.name;
            const bar = document.createElement("div");
            bar.append(document.createElement("i"));
            row.append(name, bar);
            return row;
          }),
        );
      }
      rows.forEach((r, i) => {
        const fill = box.children[i]?.querySelector("i") as HTMLElement | null;
        if (!fill) return;
        fill.style.width = `${Math.round((r.hp ?? 0) * 100)}%`;
        fill.parentElement?.classList.toggle("unseen", r.hp === null);
      });
    },
    dispose: () => box.remove(),
  };
}
