import type { Device, Dir } from "../game/gamepad";
import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { shopHelp } from "./bindings";
import { button, itemCell, panelHeader, wareRow } from "./cells";
import { BAG_COLUMNS, moveSelection, rowsOf } from "./grid";
import type { ItemIcons } from "./itemIcons";
import { buyable, forSale } from "./items";
import { versionTag } from "./version";

export interface ShopPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  readonly open: boolean;
  /** Move the pad's selection over the wares, the bags and the leave button. */
  navigate(dir: Dir): void;
  /** Click the selected button: buy, sell or leave. */
  use(): void;
  /** Show the pad's selection and button names, or the mouse's help. */
  setDevice(device: Device): void;
  dispose(): void;
}

const REFUSED = { gold: "Not enough gold", room: "No room in your bags" };

/** The innkeeper: buy wares, sell what is in the bags one at a time, or leave the game safely. */
export function createShopPanel(root: HTMLElement, send: (msg: ClientMsg) => void, icons: ItemIcons): ShopPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel shop-panel";
  panel.hidden = true;
  root.append(panel);
  /** Every button in reading order, and the widths of the rows they sit in. */
  let buttons: HTMLButtonElement[] = [];
  let rows: number[] = [];
  let help: HTMLElement | null = null;
  let device: Device = "keyboard";
  let selected = 0;

  const highlight = () => {
    selected = Math.min(selected, Math.max(0, buttons.length - 1));
    buttons.forEach((b, i) => b.classList.toggle("selected", device !== "keyboard" && i === selected));
    // The wares scroll; keep the selection in view.
    if (device !== "keyboard" && !panel.hidden) buttons[selected]?.scrollIntoView({ block: "nearest" });
  };

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      panelHeader(panel, "The innkeeper", view.gold);
      const wares = document.createElement("div");
      wares.className = "shop-wares";
      panel.append(wares);
      const sellCells: HTMLButtonElement[] = [];
      const waresButtons: HTMLButtonElement[] = [];
      for (const item of forSale(items, cls)) {
        const el = wareRow(wares, icons, item);
        waresButtons.push(el);
        const verdict = buyable(item, view, items);
        el.disabled = verdict !== "ok";
        el.title = verdict === "ok" ? `${item.effect}\nClick to buy` : REFUSED[verdict];
        el.onclick = () => send({ type: "Buy", item: item.id });
      }
      const sell = document.createElement("h3");
      sell.textContent = "Sell (click an item, one at a time)";
      panel.append(sell);
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = itemCell(bags, icons, item, stack?.count ?? 0, "");
        sellCells.push(el);
        if (!item) return;
        el.title = `Sell ${item.name} for ${item.value} gold`;
        el.onclick = () => send({ type: "Sell", slot: i });
      });
      const leave = button(panel, "shop-leave", "Leave the game");
      leave.title = "Your character rests here; everything you carry is saved.";
      leave.onclick = () => send({ type: "LeaveGame" });
      help = document.createElement("p");
      help.textContent = shopHelp(device);
      panel.append(help, versionTag());
      buttons = [...waresButtons, ...sellCells, leave];
      rows = [...waresButtons.map(() => 1), ...rowsOf(sellCells.length, BAG_COLUMNS), 1];
      highlight();
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      highlight();
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    get open() {
      return !panel.hidden;
    },
    navigate: (dir) => {
      selected = moveSelection(selected, dir, rows);
      highlight();
    },
    // A disabled ware cannot be bought; click() already ignores it.
    use: () => buttons[selected]?.click(),
    setDevice: (next) => {
      device = next;
      if (help) help.textContent = shopHelp(device);
      highlight();
    },
    dispose: () => panel.remove(),
  };
}
