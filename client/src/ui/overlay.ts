export interface ScreenPoint {
  x: number;
  y: number;
  visible: boolean;
}

interface Plate {
  root: HTMLElement;
  fill: HTMLElement;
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

  plate(id: number, name: string): void {
    const root = document.createElement("div");
    root.className = "plate";
    const label = document.createElement("span");
    label.textContent = name;
    const bar = document.createElement("div");
    const fill = document.createElement("i");
    bar.append(fill);
    root.append(label, bar);
    this.layer.append(root);
    this.plates.set(id, { root, fill });
  }

  remove(id: number): void {
    this.plates.get(id)?.root.remove();
    this.plates.delete(id);
  }

  place(id: number, at: ScreenPoint, hpFraction: number): void {
    const plate = this.plates.get(id);
    if (!plate) return;
    plate.root.hidden = !at.visible;
    plate.root.style.transform = `translate(${at.x}px, ${at.y}px) translate(-50%, -100%)`;
    plate.fill.style.width = `${Math.max(0, Math.min(1, hpFraction)) * 100}%`;
  }

  damage(amount: number, at: ScreenPoint): void {
    if (!at.visible) return;
    const number = document.createElement("span");
    number.className = "damage";
    number.textContent = String(amount);
    number.style.left = `${at.x}px`;
    number.style.top = `${at.y}px`;
    number.addEventListener("animationend", () => number.remove());
    this.layer.append(number);
  }

  dispose(): void {
    this.layer.remove();
  }
}
