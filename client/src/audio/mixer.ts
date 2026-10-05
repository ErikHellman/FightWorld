import { Bed } from "./bed";
import { type Bus, type SoundId, busOf } from "./ids";

/** Volume of the master and of each bus, 0 to 1. */
export interface Volumes {
  master: number;
  effects: number;
  ambience: number;
  interface: number;
  music: number;
}

export const DEFAULT_VOLUMES: Volumes = { master: 0.8, effects: 1, ambience: 0.6, interface: 0.7, music: 0.5 };

// The parts of Web Audio the mixer uses, so tests can stand in for the browser. A real AudioContext fits.
export interface ParamLike {
  value: number;
  setValueAtTime(value: number, time: number): unknown;
  linearRampToValueAtTime(value: number, time: number): unknown;
  setTargetAtTime(target: number, time: number, timeConstant: number): unknown;
  cancelScheduledValues(cancelTime: number): unknown;
}
export interface NodeLike {
  connect(destination: NodeLike): unknown;
  disconnect(): void;
}
export interface GainLike extends NodeLike {
  readonly gain: ParamLike;
}
export interface PannerLike extends NodeLike {
  readonly pan: ParamLike;
}
export interface BufferLike {
  readonly duration: number;
}
export interface SourceLike extends NodeLike {
  buffer: BufferLike | null;
  readonly playbackRate: ParamLike;
  onended: ((event: Event) => void) | null;
  start(when?: number): void;
  stop(when?: number): void;
}
export interface AudioOut {
  readonly currentTime: number;
  readonly state: string;
  readonly destination: NodeLike;
  createGain(): GainLike;
  createStereoPanner(): PannerLike;
  createBufferSource(): SourceLike;
}

/** Where sounds come from: a decoded variant of a sound, or null when there is none to play. */
export interface Buffers {
  pick(id: SoundId, random: () => number): BufferLike | null;
}

export interface PlayOptions {
  /** Where in the world it sounds; without it, it sounds in the middle at full level. */
  at?: { x: number; z: number };
  /** It involves the player: never faded by distance, and dropped last. */
  mine?: boolean;
  /** Level before distance, 0 to 1 (default 1). */
  volume?: number;
  /** Playback rate before the random spread (default 1); below 1 is slower and deeper. */
  rate?: number;
}

/** A sound playing. */
export interface Voice {
  readonly id: SoundId;
  readonly mine: boolean;
  /** Its level after distance, which decides who is dropped when voices run out. */
  readonly level: number;
}

/** At most this many sounds play at once. */
export const MAX_VOICES = 32;
/** At most this many of one sound play at once. */
export const PER_ID = 4;
/** Sounds this close (metres) play at full level... */
export const NEAR = 4;
/** ...fading to silence here. */
export const FAR = 40;
/** Each play's pitch varies by up to this share either way. */
export const PITCH_SPREAD = 0.08;
/** And its level by up to this many decibels either way. */
export const LEVEL_SPREAD_DB = 2;
/** No sound pans further to one side than this. */
export const MAX_PAN = 0.8;
/** Sounds nearer than this (metres) pan less, as if heard from all round. */
const PAN_NEAR = 2;
/** Seconds a dropped voice takes to fade, so it does not click. */
const CUT_SECONDS = 0.03;
/** Time constant (seconds) of a volume change, so moving a slider does not click. */
const VOLUME_GLIDE = 0.02;

const BUSES: Bus[] = ["effects", "ambience", "interface"];

/** How loud a sound `distance` metres from the listener plays: full near, silent at FAR. */
export function distanceGain(distance: number): number {
  if (distance <= NEAR) return 1;
  if (distance >= FAR) return 0;
  return ((FAR - distance) / (FAR - NEAR)) ** 2;
}

/**
 * Where a sound (dx, dz) metres from the listener sits between the speakers, -1 left to 1 right,
 * for a camera turned to `yaw` (game/orbit.ts `toWorld`: screen right is (cos yaw, -sin yaw)).
 */
export function screenPan(dx: number, dz: number, yaw: number): number {
  const distance = Math.hypot(dx, dz);
  if (distance < 1e-6) return 0;
  const right = dx * Math.cos(yaw) - dz * Math.sin(yaw);
  return Math.max(-MAX_PAN, Math.min(MAX_PAN, right / Math.max(distance, PAN_NEAR)));
}

interface Playing extends Voice {
  source: SourceLike;
  gain: GainLike;
  panner: PannerLike;
}

/** Plays sounds through the master and bus volumes, placed around the listener, within a fixed number of voices. */
export class Mixer {
  private ctx: AudioOut;
  private buffers: Buffers;
  private random: () => number;
  private master: GainLike;
  private buses: Record<Bus, GainLike>;
  /** Where the music plays: its own bus under the master. */
  readonly musicBus: GainLike;
  /** Oldest first. */
  private playing: Playing[] = [];
  private listener = { x: 0, z: 0, yaw: 0 };
  private volume: Volumes = { ...DEFAULT_VOLUMES };
  private muted = false;

  constructor(ctx: AudioOut, buffers: Buffers, random: () => number = Math.random) {
    this.ctx = ctx;
    this.buffers = buffers;
    this.random = random;
    this.master = ctx.createGain();
    this.master.connect(ctx.destination);
    this.buses = { effects: ctx.createGain(), ambience: ctx.createGain(), interface: ctx.createGain() };
    for (const bus of BUSES) this.buses[bus].connect(this.master);
    this.musicBus = ctx.createGain();
    this.musicBus.connect(this.master);
    this.applyVolumes();
  }

  get voices(): number {
    return this.playing.length;
  }

  setVolumes(volumes: Volumes): void {
    this.volume = { ...volumes };
    this.applyVolumes();
  }

  /** Silences everything, as for a hidden tab, without forgetting the volumes. */
  setMuted(muted: boolean): void {
    this.muted = muted;
    this.applyVolumes();
  }

  /** The listener: the player at (x, z), the camera turned to `yaw`. */
  listen(x: number, z: number, yaw: number): void {
    this.listener = { x, z, yaw };
  }

  /** A looping ambience bed of `id` on the ambience bus, silent until given a level. */
  bed(id: SoundId): Bed {
    return new Bed(this.ctx, this.buses.ambience, () => this.buffers.pick(id, this.random));
  }

  /** Plays a variant of `id`, or nothing: before audio may start, too far to hear, no file, or no voice to spare. */
  play(id: SoundId, opts: PlayOptions = {}): Voice | null {
    if (this.ctx.state !== "running") return null;
    const mine = opts.mine ?? false;
    let level = opts.volume ?? 1;
    let pan = 0;
    if (opts.at) {
      const dx = opts.at.x - this.listener.x;
      const dz = opts.at.z - this.listener.z;
      if (!mine) level *= distanceGain(Math.hypot(dx, dz));
      pan = screenPan(dx, dz, this.listener.yaw);
    }
    if (level <= 0) return null;
    const buffer = this.buffers.pick(id, this.random);
    if (!buffer || !this.makeRoom(id, level, mine)) return null;

    const source = this.ctx.createBufferSource();
    source.buffer = buffer;
    source.playbackRate.value = (opts.rate ?? 1) * (1 + (this.random() * 2 - 1) * PITCH_SPREAD);
    const gain = this.ctx.createGain();
    gain.gain.value = level * 10 ** (((this.random() * 2 - 1) * LEVEL_SPREAD_DB) / 20);
    const panner = this.ctx.createStereoPanner();
    panner.pan.value = pan;
    source.connect(gain);
    gain.connect(panner);
    panner.connect(this.buses[busOf(id)]);
    const voice: Playing = { id, mine, level, source, gain, panner };
    source.onended = () => this.ended(voice);
    source.start();
    this.playing.push(voice);
    return voice;
  }

  /** Cuts a voice short, with a fade too quick to hear. */
  stop(voice: Voice): void {
    const playing = voice as Playing;
    const i = this.playing.indexOf(playing);
    if (i < 0) return;
    this.playing.splice(i, 1);
    const t = this.ctx.currentTime;
    playing.gain.gain.setTargetAtTime(0, t, CUT_SECONDS / 3);
    playing.source.stop(t + CUT_SECONDS);
  }

  private ended(voice: Playing): void {
    const i = this.playing.indexOf(voice);
    if (i >= 0) this.playing.splice(i, 1);
    voice.source.disconnect();
    voice.gain.disconnect();
    voice.panner.disconnect();
  }

  /** Frees a voice for `id` if need be, within its own kind and then overall; false when the new sound should give way instead. */
  private makeRoom(id: SoundId, level: number, mine: boolean): boolean {
    const same = this.playing.filter((p) => p.id === id);
    if (same.length >= PER_ID) {
      const victim = this.victim(same, level, mine);
      if (!victim) return false;
      this.stop(victim);
    }
    if (this.playing.length < MAX_VOICES) return true;
    const victim = this.victim(this.playing, level, mine);
    if (!victim) return false;
    this.stop(victim);
    return true;
  }

  /**
   * Which of `pool` a newcomer at `level` replaces: the quietest, and of those the oldest, of the
   * voices not involving the player (of the player's own only for the player's own newcomer). Null
   * when the newcomer should give way: it is someone else's and quieter, or only the player's are left.
   */
  private victim(pool: Playing[], level: number, mine: boolean): Playing | null {
    const others = pool.filter((p) => !p.mine);
    const candidates = others.length > 0 ? others : mine ? pool : [];
    const quietest = candidates.reduce<Playing | null>((q, p) => (q === null || p.level < q.level ? p : q), null);
    if (!quietest || (!mine && quietest.level > level)) return null;
    return quietest;
  }

  private applyVolumes(): void {
    const t = this.ctx.currentTime;
    this.master.gain.setTargetAtTime(this.muted ? 0 : this.volume.master, t, VOLUME_GLIDE);
    for (const bus of BUSES) this.buses[bus].gain.setTargetAtTime(this.volume[bus], t, VOLUME_GLIDE);
    this.musicBus.gain.setTargetAtTime(this.volume.music, t, VOLUME_GLIDE);
  }
}
