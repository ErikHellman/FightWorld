import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { EquipSlot } from "../protocol/EquipSlot";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { RARITY_COLORS, slotAction } from "./items";

export interface InventoryPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  readonly open: boolean;
  dispose(): void;
}

const WORN: [EquipSlot, keyof Pick<InventoryView, "weapon" | "offhand" | "trinket">, string][] = [
  ["Weapon", "weapon", "Weapon"],
  ["OffHand", "offhand", "Off-hand"],
  ["Trinket", "trinket", "Trinket"],
];

/** A cell showing an item, or an empty one. */
function cell(parent: HTMLElement, item: ItemInfo | undefined, count: number, caption: string): HTMLElement {
  const el = document.createElement("button");
  el.className = "inv-cell";
  el.type = "button";
  // A clicked cell must not keep focus, or the next Space (dodge) would click it again.
  el.tabIndex = -1;
  el.onmousedown = (e) => e.preventDefault();
  if (item) {
    el.style.borderColor = RARITY_COLORS[item.rarity];
    el.title = `${item.name} (${item.rarity})\n${item.effect}\nWorth ${item.value} gold`;
    el.textContent = item.name;
    if (count > 1) {
      const n = document.createElement("b");
      n.textContent = String(count);
      el.append(n);
    }
  } else {
    el.classList.add("empty");
    el.textContent = caption;
  }
  parent.append(el);
  return el;
}

/** Bags, worn gear and gold. Click to wear or drink, right-click to drop, click worn gear to take it off. */
export function createInventoryPanel(root: HTMLElement, send: (msg: ClientMsg) => void): InventoryPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel";
  panel.hidden = true;
  root.append(panel);

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      const title = document.createElement("h2");
      title.textContent = `Inventory — ${view.gold} gold`;
      panel.append(title);
      const worn = document.createElement("div");
      worn.className = "inv-worn";
      panel.append(worn);
      for (const [slot, field, caption] of WORN) {
        const id = view[field];
        const el = cell(worn, id === null ? undefined : items[id], 1, caption);
        if (id !== null) el.onclick = () => send({ type: "Unequip", slot });
      }
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = cell(bags, item, stack?.count ?? 0, "");
        if (!item) return;
        const action = slotAction(item, cls);
        el.onclick = () => {
          if (action === "Equip") send({ type: "Equip", slot: i });
          else if (action === "Drink" && item.potion) send({ type: "UsePotion", kind: item.potion });
        };
        el.oncontextmenu = (e) => {
          e.preventDefault();
          send({ type: "DropItem", slot: i });
        };
      });
      const help = document.createElement("p");
      help.textContent = "Click: wear or drink · Right-click: drop · I or click the world: close";
      panel.append(help);
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    get open() {
      return !panel.hidden;
    },
    dispose: () => panel.remove(),
  };
}
