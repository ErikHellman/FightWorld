import { describe, expect, it } from "vitest";
import { SoundBank } from "./bank";
import { FakeBuffer } from "./fakeAudio";

/** A bank over fake files of the given sizes; a file's size becomes its duration, so variants can be told apart. */
function setup(files: Record<string, number>) {
  const warnings: string[] = [];
  const bank = new SoundBank(
    async (path) => {
      const size = files[path];
      if (size === undefined) throw new Error(`404 ${path}`);
      return new ArrayBuffer(size);
    },
    async (data) => {
      if (data.byteLength === 0) throw new Error("not audio");
      return new FakeBuffer(data.byteLength);
    },
    (message) => warnings.push(message),
  );
  return { bank, warnings };
}

const first = () => 0;

describe("SoundBank", () => {
  it("picks among a sound's variants, never the same one twice running", async () => {
    const { bank } = setup({ "sounds/a.1.mp3": 1, "sounds/a.2.mp3": 2, "sounds/a.3.mp3": 3 });
    await bank.load({ sounds: { "hit.blade": ["sounds/a.1.mp3", "sounds/a.2.mp3", "sounds/a.3.mp3"] } });
    const picked = [0, 0, 0, 0.5, 0.99, 0.99, 0].map((r) => bank.pick("hit.blade", () => r)!.duration);
    for (let i = 1; i < picked.length; i++) expect(picked[i]).not.toBe(picked[i - 1]);
    expect(new Set(picked)).toEqual(new Set([1, 2, 3]));
  });

  it("plays a sound's only variant every time", async () => {
    const { bank } = setup({ "sounds/b.mp3": 7 });
    await bank.load({ sounds: { "amb.rain": ["sounds/b.mp3"] } });
    expect(bank.pick("amb.rain", first)!.duration).toBe(7);
    expect(bank.pick("amb.rain", first)!.duration).toBe(7);
  });

  it("is quiet, and warns of nothing, before the list arrives and while a sound loads", async () => {
    let release = () => {};
    const gate = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const warnings: string[] = [];
    const bank = new SoundBank(
      async () => {
        await gate;
        return new ArrayBuffer(4);
      },
      async (data) => new FakeBuffer(data.byteLength),
      (message) => warnings.push(message),
    );
    expect(bank.pick("hit.blade", first)).toBeNull();
    const loading = bank.load({ sounds: { "hit.blade": ["sounds/a.mp3"] } });
    expect(bank.pick("hit.blade", first)).toBeNull();
    expect(warnings).toEqual([]);
    release();
    await loading;
    expect(bank.pick("hit.blade", first)!.duration).toBe(4);
  });

  it("warns once for a sound none of whose files load, and keeps the variants that do", async () => {
    const { bank, warnings } = setup({ "sounds/ok.mp3": 3, "sounds/empty.mp3": 0 });
    await bank.load({
      sounds: { "hit.blade": ["sounds/missing.mp3", "sounds/empty.mp3"], "hit.blunt": ["sounds/missing.mp3", "sounds/ok.mp3"] },
    });
    expect(bank.pick("hit.blade", first)).toBeNull();
    expect(bank.pick("hit.blade", first)).toBeNull();
    expect(warnings).toHaveLength(1);
    expect(warnings[0]).toContain("hit.blade");
    expect(bank.pick("hit.blunt", first)!.duration).toBe(3);
  });

  it("warns once for a sound the list lacks", async () => {
    const { bank, warnings } = setup({});
    await bank.load({ sounds: {} });
    expect(bank.pick("ui.chat", first)).toBeNull();
    expect(bank.pick("ui.chat", first)).toBeNull();
    expect(warnings).toHaveLength(1);
  });

  it("warns once per sound when the list itself could not be read", () => {
    const { bank, warnings } = setup({});
    bank.fail();
    bank.pick("ui.chat", first);
    bank.pick("ui.chat", first);
    bank.pick("hit.blade", first);
    expect(warnings).toHaveLength(2);
  });
});
