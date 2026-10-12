import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import type { Command, Device } from "../game/gamepad";
import { captureHint, label } from "./bindings";
import { potionCount } from "./items";

/** The commands behind the skill bar's slots, in the kit's order. */
const SKILL_COMMANDS: Command[] = ["Attack", "Skill1", "Skill2", "Skill3", "Dodge"];
const POTION_COMMANDS: Command[] = ["HealthPotion", "ResourcePotion"];
/** Mirrors POTION_COOLDOWN in crates/game/src/world/drops.rs, for the shade only. */
const POTION_COOLDOWN = 8;

export interface Hud {
  update(hp: number, maxHp: number, you: SelfState): void;
  setInventory(inventory: InventoryView, items: ItemInfo[]): void;
  setDead(dead: boolean): void;
  /** A line near the bottom of the screen, such as "F  Pick up Gem"; empty hides it. */
  setPrompt(text: string): void;
  /** A line at the top of the screen, such as where the player is; empty hides it. */
  setNotice(text: string): void;
  /** The time of day and the weather, as `clockText` writes them. */
  setClock(text: string): void;
  /** Crosshair while the game has the mouse; a hint to click back in while it does not and no menu is open. */
  setCaptured(captured: boolean, menuOpen: boolean): void;
  /** Name the keys or pad buttons of the device the player last used. */
  setDevice(device: Device): void;
  dispose(): void;
}

function element(tag: string, className: string, parent: HTMLElement, text = ""): HTMLElement {
  const el = document.createElement(tag);
  el.className = className;
  el.textContent = text;
  parent.append(el);
  return el;
}

/** Bars, level, gold, potions and the skill bar, at the bottom of the screen. */
export function createHud(root: HTMLElement, kit: SkillInfo[], maxResource: number): Hud {
  const panel = element("div", "hud-panel", root);
  const prompt = element("div", "hud-prompt", panel);
  prompt.hidden = true;
  const notice = element("div", "hud-notice", root);
  notice.hidden = true;
  const clock = element("div", "hud-clock", root);
  const top = element("div", "hud-top", panel);
  const level = element("div", "hud-level", top, "1");
  const bars = element("div", "hud-bars", top);
  const health = element("i", "", element("div", "hud-bar health", bars));
  const healthText = element("span", "", health.parentElement!);
  const resource = element("i", "", element("div", "hud-bar resource", bars));
  const xp = element("i", "", element("div", "hud-bar xp", bars));
  const gold = element("div", "hud-gold", top, "0 gold");
  const row = element("div", "hud-skills", panel);
  const slots = kit.map((skill, i) => {
    const slot = element("div", "hud-skill", row);
    // On a touch screen the slots are the buttons; `data-touch` names what each one presses.
    const command = SKILL_COMMANDS[i];
    if (command) slot.dataset.touch = command;
    slot.title = skill.cost > 0 ? `${skill.name} (${skill.cost})` : skill.name;
    const shade = element("i", "", slot);
    const key = element("b", "", slot);
    element("span", "", slot, skill.name);
    const lock = element("em", "", slot, `Lv ${skill.unlock_level}`);
    return { slot, shade, skill, lock, key, command };
  });
  const potions = (["Health", "Resource"] as const).map((kind, i) => {
    const slot = element("div", `hud-skill potion ${kind.toLowerCase()}`, row);
    slot.dataset.touch = POTION_COMMANDS[i];
    const shade = element("i", "", slot);
    const key = element("b", "", slot);
    const count = element("span", "", slot, `${kind} ×0`);
    return { kind, slot, shade, count, key, command: POTION_COMMANDS[i]! };
  });
  // Buttons only a touch screen needs: what F and I do.
  const touchButtons = (["PickUp", "Inventory"] as const).map((command) => {
    const button = element("div", "hud-skill touch-only", row);
    button.dataset.touch = command;
    element("span", "", button, label(command, "touch"));
    return button;
  });
  const died = element("div", "hud-died", root, "You died. Respawning…");
  died.hidden = true;
  const crosshair = element("div", "hud-crosshair", root);
  crosshair.hidden = true;
  const capture = element("div", "hud-capture", root);
  capture.hidden = true;
  const setDevice = (device: Device) => {
    const touch = device === "touch";
    // The buttons say what they do; no key to name.
    for (const { key, command } of [...slots, ...potions]) key.textContent = command && !touch ? label(command, device) : "";
    capture.textContent = captureHint(device);
    for (const button of touchButtons) button.hidden = !touch;
    // On a touch screen the skill bar leaves the bars for the right thumb's corner.
    row.classList.toggle("touch-skills", touch);
    if (touch && row.parentElement !== root) root.append(row);
    else if (!touch && row.parentElement !== panel) panel.append(row);
  };
  setDevice("keyboard");

  return {
    update: (hp, maxHp, you) => {
      health.style.width = `${(hp / Math.max(1, maxHp)) * 100}%`;
      healthText.textContent = `${hp} / ${maxHp}`;
      resource.style.width = `${(you.resource / maxResource) * 100}%`;
      xp.style.width = `${Math.min(1, you.xp / Math.max(1, you.xp_next)) * 100}%`;
      level.textContent = String(you.level);
      level.title = `Level ${you.level}: ${you.xp} / ${you.xp_next} XP`;
      slots.forEach(({ slot, shade, skill, lock }, i) => {
        const left = you.cooldowns[i] ?? 0;
        shade.style.height = `${Math.min(1, left / Math.max(0.01, skill.cooldown)) * 100}%`;
        slot.classList.toggle("unaffordable", you.resource < skill.cost);
        const locked = you.level < skill.unlock_level;
        slot.classList.toggle("locked", locked);
        lock.hidden = !locked;
      });
      for (const p of potions) {
        p.shade.style.height = `${Math.min(1, you.potion_cooldown / POTION_COOLDOWN) * 100}%`;
      }
    },
    setInventory: (inventory, items) => {
      gold.textContent = `${inventory.gold} gold`;
      for (const p of potions) {
        const n = potionCount(inventory, items, p.kind);
        p.count.textContent = `${p.kind} ×${n}`;
        p.slot.classList.toggle("empty", n === 0);
      }
    },
    setDead: (dead) => {
      died.hidden = !dead;
    },
    setPrompt: (text) => {
      prompt.hidden = text === "";
      if (prompt.textContent !== text) prompt.textContent = text;
    },
    setNotice: (text) => {
      notice.hidden = text === "";
      if (notice.textContent !== text) notice.textContent = text;
    },
    setClock: (text) => {
      if (clock.textContent !== text) clock.textContent = text;
    },
    setCaptured: (captured, menuOpen) => {
      crosshair.hidden = !captured || !died.hidden;
      capture.hidden = captured || menuOpen || capture.textContent === "";
    },
    setDevice,
    dispose: () => {
      panel.remove();
      row.remove();
      notice.remove();
      clock.remove();
      died.remove();
      crosshair.remove();
      capture.remove();
    },
  };
}
