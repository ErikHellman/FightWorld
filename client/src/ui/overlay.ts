export interface ScreenPoint {
  x: number;
  y: number;
  visible: boolean;
}

interface Plate {
  root: HTMLElement;
  fill: HTMLElement;
  status: HTMLElement;
}

/** Things drawn over the 3D view at world positions: nameplates and damage numbers. */
export class Overlay {
  private layer: HTMLElement;
  private plates = new Map<number, Plate>();

  constructor(root: HTMLElement) {
    this.layer = document.createElement("div");
    this.layer.className = "overlay";
    root.append(this.layer);
  }

  plate(id: number, name: string, hostile = false): void {
    const root = document.createElement("div");
    root.className = hostile ? "plate monster" : "plate";
    const label = document.createElement("span");
    label.textContent = name;
    const bar = document.createElement("div");
    const fill = document.createElement("i");
    bar.append(fill);
    const status = document.createElement("em");
    root.append(status, label, bar);
    this.layer.append(root);
    this.plates.set(id, { root, fill, status });
  }

  remove(id: number): void {
    this.plates.get(id)?.root.remove();
    this.plates.delete(id);
  }

  place(id: number, at: ScreenPoint, hpFraction: number, status: string): void {
    const plate = this.plates.get(id);
    if (!plate) return;
    plate.root.hidden = !at.visible;
    plate.root.style.transform = `translate(${at.x}px, ${at.y}px) translate(-50%, -100%)`;
    if (plate.status.textContent !== status) plate.status.textContent = status;
    plate.fill.style.width = `${Math.max(0, Math.min(1, hpFraction)) * 100}%`;
  }

  rename(id: number, name: string): void {
    const label = this.plates.get(id)?.root.querySelector("span");
    if (label) label.textContent = name;
  }

  /** Text that rises and fades over a world position: damage numbers, XP, level-ups. */
  float(text: string, at: ScreenPoint, className: string): void {
    if (!at.visible) return;
    const el = document.createElement("span");
    el.className = className;
    el.textContent = text;
    el.style.left = `${at.x}px`;
    el.style.top = `${at.y}px`;
    el.addEventListener("animationend", () => el.remove());
    this.layer.append(el);
  }

  damage(amount: number, at: ScreenPoint): void {
    this.float(String(amount), at, "damage");
  }

  dispose(): void {
    this.layer.remove();
  }
}
