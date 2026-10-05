/** Live items under a fixed cap: adding to a full list first drops the oldest. */
export class CappedList<T> {
  readonly items: T[] = [];
  private capacity: number;
  private drop: (item: T) => void;

  constructor(capacity: number, drop: (item: T) => void) {
    this.capacity = capacity;
    this.drop = drop;
  }

  add(item: T): void {
    while (this.items.length >= this.capacity) this.drop(this.items.shift()!);
    this.items.push(item);
  }

  /** Drops every item `keep` turns down. */
  retain(keep: (item: T) => boolean): void {
    let n = 0;
    for (const item of this.items) {
      if (keep(item)) this.items[n++] = item;
      else this.drop(item);
    }
    this.items.length = n;
  }
}
