import type { Talent } from "../protocol/Talent";
import { talentsHelp } from "./bindings";

/** The level each tier opens at. Mirrors TALENT_LEVELS in crates/game/src/talents.rs. */
export const TALENT_LEVELS = [10, 20];
export const TALENTS: [Talent, string][] = [
  ["Might", "Might: +8% damage"],
  ["Vigor", "Vigor: +10% health"],
  ["Focus", "Focus: +1.5 resource per second"],
];

/** The note under a tier. */
export function tierNote(
  openAt: number,
  level: number,
  chosen: Talent | null,
  inTavern: boolean,
): string {
  if (level < openAt) return `Opens at level ${openAt}.`;
  if (chosen === null) return "Choose one.";
  return inTavern ? "Choose again for free." : "Change it in the tavern.";
}

export interface TalentPanel {
  readonly open: boolean;
  toggle(): boolean;
  close(): void;
  render(level: number, chosen: (Talent | null)[], inTavern: boolean): void;
  dispose(): void;
}

/** Talent tiers as rows of buttons; a click asks the server through `choose`. */
export function createTalentPanel(
  root: HTMLElement,
  choose: (tier: number, talent: Talent) => void,
): TalentPanel {
  const panel = document.createElement("div");
  panel.className = "settings-panel talent-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Talents";
  panel.append(title);
  const tiers = TALENT_LEVELS.map((openAt, tier) => {
    const box = document.createElement("div");
    box.className = "talent-tier";
    const head = document.createElement("h3");
    head.textContent = `Level ${openAt}`;
    const buttons = TALENTS.map(([talent, text]) => {
      const button = document.createElement("button");
      button.textContent = text;
      button.addEventListener("click", () => choose(tier, talent));
      return button;
    });
    const note = document.createElement("p");
    box.append(head, ...buttons, note);
    panel.append(box);
    return { openAt, buttons, note };
  });
  const help = document.createElement("p");
  help.textContent = talentsHelp();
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
    render(level, chosen, inTavern) {
      tiers.forEach(({ openAt, buttons, note }, tier) => {
        const picked = chosen[tier] ?? null;
        const usable = level >= openAt && (picked === null || inTavern);
        buttons.forEach((button, i) => {
          button.disabled = !usable;
          button.classList.toggle("chosen", TALENTS[i][0] === picked);
        });
        note.textContent = tierNote(openAt, level, picked, inTavern);
      });
      help.textContent = talentsHelp();
    },
    dispose: () => panel.remove(),
  };
}
