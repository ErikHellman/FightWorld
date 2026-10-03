import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";

const KEYS = ["LMB", "RMB", "Q", "E", "Space"];

export interface Hud {
  update(hp: number, maxHp: number, you: SelfState): void;
  setDead(dead: boolean): void;
  dispose(): void;
}

function element(tag: string, className: string, parent: HTMLElement, text = ""): HTMLElement {
  const el = document.createElement(tag);
  el.className = className;
  el.textContent = text;
  parent.append(el);
  return el;
}

/** Health and resource bars and the skill bar, at the bottom of the screen. */
export function createHud(root: HTMLElement, kit: SkillInfo[], maxResource: number): Hud {
  const panel = element("div", "hud-panel", root);
  const bars = element("div", "hud-bars", panel);
  const health = element("i", "", element("div", "hud-bar health", bars));
  const healthText = element("span", "", health.parentElement!);
  const resource = element("i", "", element("div", "hud-bar resource", bars));
  const skills = element("div", "hud-skills", panel);
  const slots = kit.map((skill, i) => {
    const slot = element("div", "hud-skill", skills);
    slot.title = skill.cost > 0 ? `${skill.name} (${skill.cost})` : skill.name;
    const shade = element("i", "", slot);
    element("b", "", slot, KEYS[i] ?? "");
    element("span", "", slot, skill.name);
    return { slot, shade, skill };
  });
  const died = element("div", "hud-died", root, "You died. Respawning…");
  died.hidden = true;

  return {
    update: (hp, maxHp, you) => {
      health.style.width = `${(hp / Math.max(1, maxHp)) * 100}%`;
      healthText.textContent = `${hp} / ${maxHp}`;
      resource.style.width = `${(you.resource / maxResource) * 100}%`;
      slots.forEach(({ slot, shade, skill }, i) => {
        const left = you.cooldowns[i] ?? 0;
        shade.style.height = `${Math.min(1, left / Math.max(0.01, skill.cooldown)) * 100}%`;
        slot.classList.toggle("unaffordable", you.resource < skill.cost);
      });
    },
    setDead: (dead) => {
      died.hidden = !dead;
    },
    dispose: () => {
      panel.remove();
      died.remove();
    },
  };
}
