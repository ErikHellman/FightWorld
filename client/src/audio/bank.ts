import type { SoundId } from "./ids";
import type { BufferLike, Buffers } from "./mixer";

/** client/public/assets/sounds/sounds.json, written by tools/import-assets/sounds.mjs: each sound's variants, as paths under /assets/. */
export interface SoundManifest {
  sounds: Record<string, string[]>;
}

/** The decoded sounds, handed out a variant at a time. A sound with nothing to play warns once and stays silent. */
export class SoundBank implements Buffers {
  private fetchFile: (path: string) => Promise<ArrayBuffer>;
  private decode: (data: ArrayBuffer) => Promise<BufferLike>;
  private warn: (message: string) => void;
  private sounds = new Map<string, BufferLike[] | "loading" | "failed">();
  /** The list has been read, or could not be: a sound not in it is missing, not on its way. */
  private settled = false;
  private warned = new Set<string>();
  /** The variant each sound played last. */
  private last = new Map<string, number>();

  constructor(
    fetchFile: (path: string) => Promise<ArrayBuffer>,
    decode: (data: ArrayBuffer) => Promise<BufferLike>,
    warn: (message: string) => void = (message) => console.warn(message),
  ) {
    this.fetchFile = fetchFile;
    this.decode = decode;
    this.warn = warn;
  }

  /** Fetches and decodes every variant; a sound none of whose files load is marked failed. */
  async load(manifest: SoundManifest): Promise<void> {
    this.settled = true;
    await Promise.all(
      Object.entries(manifest.sounds).map(async ([id, files]) => {
        this.sounds.set(id, "loading");
        const decoded = await Promise.all(
          files.map(async (file) => {
            try {
              return await this.decode(await this.fetchFile(file));
            } catch {
              return null;
            }
          }),
        );
        const buffers = decoded.filter((buffer): buffer is BufferLike => buffer !== null);
        this.sounds.set(id, buffers.length > 0 ? buffers : "failed");
      }),
    );
  }

  /** The list could not be read: every sound is missing. */
  fail(): void {
    this.settled = true;
  }

  pick(id: SoundId, random: () => number): BufferLike | null {
    const entry = this.sounds.get(id);
    if (Array.isArray(entry)) return this.variant(id, entry, random);
    if (entry === "loading" || (entry === undefined && !this.settled)) return null;
    if (!this.warned.has(id)) {
      this.warned.add(id);
      this.warn(`No sound "${id}": its files are missing or would not decode`);
    }
    return null;
  }

  /** A random variant, not the one played last when there is a choice. */
  private variant(id: string, buffers: BufferLike[], random: () => number): BufferLike {
    const last = this.last.get(id);
    let i = 0;
    if (buffers.length > 1 && last === undefined) {
      i = Math.min(buffers.length - 1, Math.floor(random() * buffers.length));
    } else if (buffers.length > 1) {
      i = Math.min(buffers.length - 2, Math.floor(random() * (buffers.length - 1)));
      if (i >= last!) i += 1;
    }
    this.last.set(id, i);
    return buffers[i]!;
  }
}
