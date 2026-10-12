import { type Device, type Dir, isPad } from "../game/gamepad";
import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { EquipSlot } from "../protocol/EquipSlot";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { inventoryHelp } from "./bindings";
import { itemCell, onLongPress, panelHeader } from "./cells";
import { INVENTORY_ROWS, WORN_CELLS, moveSelection } from "./grid";
import type { ItemIcons } from "./itemIcons";
import { slotAction } from "./items";
import { versionTag } from "./version";

export interface InventoryPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  readonly open: boolean;
  /** Move the pad's selection. */
  navigate(dir: Dir): void;
  /** Click the selected cell: wear, drink or take off. */
  use(): void;
  /** Drop what lies in the selected bag cell. */
  drop(): void;
  /** Show the pad's selection and button names, or the mouse's help. */
  setDevice(device: Device): void;
  dispose(): void;
}

const WORN: [EquipSlot, keyof Pick<InventoryView, "weapon" | "offhand" | "trinket">, string][] = [
  ["Weapon", "weapon", "Weapon"],
  ["OffHand", "offhand", "Off-hand"],
  ["Trinket", "trinket", "Trinket"],
];

function tooltip(item: ItemInfo): string {
  return `${item.name} (${item.rarity})\n${item.effect}\nWorth ${item.value} gold`;
}

/** What a cell does when used or dropped; empty cells do nothing. */
interface Cell {
  el: HTMLElement;
  use?: () => void;
  drop?: () => void;
}

/**
 * Bags, worn gear and gold. Click to wear or drink, right-click (or hold a finger) to drop, click worn gear to take it off.
 * A pad moves a selection over the same cells instead.
 */
export function createInventoryPanel(root: HTMLElement, send: (msg: ClientMsg) => void, icons: ItemIcons): InventoryPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel";
  panel.hidden = true;
  root.append(panel);
  let cells: Cell[] = [];
  let help: HTMLElement | null = null;
  let device: Device = "keyboard";
  // Start on the first bag cell, where loot lands.
  let selected = WORN_CELLS;

  const highlight = () => {
    cells.forEach((c, i) => c.el.classList.toggle("selected", isPad(device) && i === selected));
  };

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      cells = [];
      panelHeader(panel, "Inventory", view.gold);
      const worn = document.createElement("div");
      worn.className = "inv-worn";
      panel.append(worn);
      for (const [slot, field, caption] of WORN) {
        const id = view[field];
        const item = id === null ? undefined : items[id];
        const el = itemCell(worn, icons, item, 1, caption);
        if (item) el.title = tooltip(item);
        const c: Cell = { el };
        if (id !== null) c.use = el.onclick = () => send({ type: "Unequip", slot });
        cells.push(c);
      }
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = itemCell(bags, icons, item, stack?.count ?? 0, "");
        const c: Cell = { el };
        cells.push(c);
        if (!item) return;
        el.title = tooltip(item);
        const action = slotAction(item, cls);
        c.use = el.onclick = () => {
          if (action === "Equip") send({ type: "Equip", slot: i });
          else if (action === "Drink" && item.potion) send({ type: "UsePotion", kind: item.potion });
        };
        c.drop = () => send({ type: "DropItem", slot: i });
        el.oncontextmenu = (e) => {
          e.preventDefault();
          c.drop?.();
        };
        onLongPress(el, () => c.drop?.());
      });
      help = document.createElement("p");
      help.textContent = inventoryHelp(device);
      panel.append(help, versionTag());
      highlight();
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
    navigate: (dir) => {
      selected = moveSelection(selected, dir, INVENTORY_ROWS);
      highlight();
    },
    use: () => cells[selected]?.use?.(),
    drop: () => cells[selected]?.drop?.(),
    setDevice: (next) => {
      device = next;
      if (help) help.textContent = inventoryHelp(device);
      highlight();
    },
    dispose: () => panel.remove(),
  };
}
