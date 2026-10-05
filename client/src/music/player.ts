import type { GainLike, NodeLike } from "../audio/mixer";
import { type Hit, LEGATO, type Line, STEPS, parseHits, parseLine } from "./notes";
import { type BarNote, arpBar, bassBar, chordBar } from "./patterns";
import type { DrumId, DrumPattern, InstrumentId, Intensity, KitId, Layer, Palette, Role, SectionId, Song, SongId, Voiced } from "./song";
import type { SynthOut } from "./synth/out";
import type { NoteSink } from "./synth/synth";
import { type Chord, parseChord } from "./theory";

/** A song as it normally plays, or the hook alone while the player is dead. */
export type Mode = "normal" | "dead";

/** What the conductor wants of the songs now; each player takes it up on its own bar lines and phrases. */
export interface Wish {
  intensity: Intensity;
  night: boolean;
  rainy: boolean;
}

export interface PlayerStatus {
  song: SongId;
  mode: Mode;
  section: SectionId;
  /** Bar within the section, from 1. */
  bar: number;
  intensity: Intensity;
  night: boolean;
  rainy: boolean;
}

/** Death slows the hook to this share of its tempo. */
export const DEAD_TEMPO = 0.6;
/** How far the pad and bass dip on a kick at the fight level. */
export const PUMP_DEPTH = 0.45;
/** Seconds a player keeps its output after its fade has ended, for the last notes to ring out. */
export const TAIL = 1.5;
/** A step this many seconds past is skipped, not played late. */
const LATE = 0.02;
/** A drum hit without an accent plays at this share. */
const UNACCENTED = 0.75;
/** These roles pump with the kick. */
const PUMPED: ReadonlySet<Role> = new Set<Role>(["pad", "bass"]);
const DEAD_LAYERS: Layer[] = [{ role: "lead", part: { kind: "hook" }, from: 1 }];
const DEAD_PALETTE: Palette = { lead: "musicBox" };

type DrumHits = (Hit & { drum: DrumId })[];

interface Track {
  layer: Layer;
  /** A line's or the hook's notes. */
  line: Line | null;
  drums: { main: DrumHits; fill: DrumHits | null; night: DrumHits | null } | null;
  gain: GainLike;
  /** Whether it is wanted: its gain is at 1 or on its way there. */
  on: boolean;
}

type Strike =
  | { kind: "note"; inst: InstrumentId; midi: number; steps: number; vel: number; lag: number; dest: NodeLike }
  | { kind: "drum"; kit: KitId; drum: DrumId; vel: number; dest: NodeLike };

function drumHits(pattern: DrumPattern): DrumHits {
  return Object.entries(pattern).flatMap(([drum, steps]) => parseHits(steps ?? "").map((hit) => ({ ...hit, drum: drum as DrumId })));
}

/** Plays one song from `start`: decides each bar on its bar line, and sends its notes to the synth at exact times. */
export class SongPlayer {
  readonly id: SongId;
  readonly song: Song;
  readonly mode: Mode;
  /** The song's own level: fades move it. */
  readonly out: GainLike;
  /** When its first step sounds (the pickup's, if it has one). */
  readonly start: number;
  private synth: NoteSink;
  private pump: GainLike;
  private tracks: Track[];
  private chords: Record<SectionId, Chord[]>;
  private hookBars: number;
  private pickup: { role: Voiced; line: Line; drums: DrumHits } | null;
  private stepSeconds: number;
  /** How far, in steps, swing moves the off-beat eighth. */
  private swingShift: number;
  /** The next step to schedule, counted from `start`. */
  private next = 0;
  /** The bar being played, laid out by step. */
  private strikes: Strike[][] = [];
  private section: SectionId = "A";
  /** Bar within the section of the bar being played; −1 before the first. */
  private sectionBar = -1;
  private intensity: Intensity;
  private night: boolean;
  private rainy: boolean;
  private ending = Number.POSITIVE_INFINITY;

  constructor(ctx: SynthOut, synth: NoteSink, dest: NodeLike, id: SongId, song: Song, mode: Mode, start: number, wish: Wish, withPickup: boolean) {
    this.id = id;
    this.song = song;
    this.mode = mode;
    this.start = start;
    this.synth = synth;
    this.stepSeconds = 60 / (song.bpm * (mode === "dead" ? DEAD_TEMPO : 1)) / 4;
    this.swingShift = ((song.swing ?? 0) * 2) / 3;
    this.intensity = wish.intensity;
    this.night = wish.night;
    this.rainy = wish.rainy;
    this.out = ctx.createGain();
    this.out.connect(dest);
    this.pump = ctx.createGain();
    this.pump.connect(this.out);
    const chordsOf = (section: SectionId) =>
      song.sections[section].chords
        .trim()
        .split(/\s+/)
        .map((symbol) => {
          const chord = parseChord(symbol);
          if (!chord) throw new Error(`${song.name}: "${symbol}" is not a chord`);
          return chord;
        });
    this.chords = { A: chordsOf("A"), B: chordsOf("B") };
    const hook = parseLine(song.hook);
    this.hookBars = hook.bars;
    this.tracks = (mode === "dead" ? DEAD_LAYERS : song.layers).map((layer) => {
      const gain = ctx.createGain();
      gain.connect(PUMPED.has(layer.role) ? this.pump : this.out);
      const on = this.wanted(layer);
      gain.gain.value = on ? 1 : 0;
      const part = layer.part;
      return {
        layer,
        line: part.kind === "hook" ? hook : part.kind === "line" ? parseLine(part.notes) : null,
        drums:
          part.kind === "drums"
            ? { main: drumHits(part.main), fill: part.fill ? drumHits(part.fill) : null, night: part.night ? drumHits(part.night) : null }
            : null,
        gain,
        on,
      };
    });
    const pickup = song.pickup;
    this.pickup =
      withPickup && mode === "normal" && pickup
        ? { role: pickup.role, line: parseLine(pickup.notes), drums: pickup.drums ? drumHits(pickup.drums) : [] }
        : null;
  }

  /** When its fade-out ends; infinite until it is told to fade. */
  get endsAt(): number {
    return this.ending;
  }

  private get barSeconds(): number {
    return STEPS * this.stepSeconds;
  }

  /** When step `i` (16ths from the start) sounds: off-beats are moved later by the swing. */
  stepTime(i: number): number {
    const beat = Math.floor(i / 4);
    const k = i % 4;
    const off = 2 + this.swingShift;
    const within = k === 0 ? 0 : k === 1 ? off / 2 : k === 2 ? off : (off + 4) / 2;
    return this.start + (beat * 4 + within) * this.stepSeconds;
  }

  /** The first bar line at or after `t`. */
  barAfter(t: number): number {
    return this.start + Math.max(0, Math.ceil((t - this.start) / this.barSeconds - 1e-9)) * this.barSeconds;
  }

  /** The first beat at or after `t`. */
  beatAfter(t: number): number {
    const beat = 4 * this.stepSeconds;
    return this.start + Math.max(0, Math.ceil((t - this.start) / beat - 1e-9)) * beat;
  }

  /** Schedules every step before `until`; a step more than LATE before `now` is skipped, its bar still decided. */
  schedule(now: number, until: number, wish: Wish): void {
    for (;;) {
      const at = this.stepTime(this.next);
      if (at >= until || at >= this.ending) return;
      const step = this.next % STEPS;
      if (step === 0) this.newBar(this.next / STEPS, at, wish);
      if (at >= now - LATE) for (const strike of this.strikes[step]!) this.play(strike, at);
      this.next += 1;
    }
  }

  /** From silence at `at`, easing in fast over about `seconds`; at once for 0. */
  fadeIn(at: number, seconds: number): void {
    if (seconds <= 0) {
      this.out.gain.setValueAtTime(1, at);
      return;
    }
    this.out.gain.setValueAtTime(0, at);
    this.out.gain.setTargetAtTime(1, at, seconds / 6);
  }

  /**
   * Eases out from `at` over `seconds`, then schedules nothing more; a fade that would end later
   * than one already set is ignored. A fade that comes before the song has begun drops it: it never sounds.
   */
  fadeOut(at: number, seconds: number): void {
    const begun = at > this.start;
    const end = begun ? at + seconds : at;
    if (end >= this.ending) return;
    this.ending = end;
    // Clears a fade-in still to come, or a later fade-out this one replaces.
    this.out.gain.cancelScheduledValues(at);
    if (begun) this.out.gain.setTargetAtTime(0, at, Math.max(seconds, 0.01) / 5);
    else this.out.gain.setValueAtTime(0, at);
  }

  /** Faded out and rung out: it can be let go. */
  over(now: number): boolean {
    return now >= this.ending + TAIL;
  }

  disconnect(): void {
    this.out.disconnect();
  }

  status(): PlayerStatus {
    return {
      song: this.id,
      mode: this.mode,
      section: this.section,
      bar: Math.max(0, this.sectionBar) + 1,
      intensity: this.intensity,
      night: this.night,
      rainy: this.rainy,
    };
  }

  private wanted(layer: Layer): boolean {
    if (this.mode === "dead") return true;
    return layer.from <= this.intensity && !(layer.sparkle && (this.night || this.rainy));
  }

  private palette(): Palette {
    if (this.mode === "dead") return DEAD_PALETTE;
    return this.night ? this.song.night : this.song.day;
  }

  private loopBars(): number {
    return this.mode === "dead" ? this.hookBars : this.song.sections[this.section].bars;
  }

  /** Decides bar `index`, which starts at `at`, and lays out its notes. */
  private newBar(index: number, at: number, wish: Wish): void {
    this.strikes = Array.from({ length: STEPS }, () => []);
    if (this.pickup && index === 0) {
      this.layPickup(this.pickup);
      return;
    }
    // A fight comes in at once; it leaves one level a bar.
    if (wish.intensity > this.intensity) this.intensity = wish.intensity;
    else if (wish.intensity < this.intensity) this.intensity = (this.intensity - 1) as Intensity;
    this.rainy = wish.rainy;
    this.sectionBar += 1;
    if (this.sectionBar % 4 === 0) {
      this.night = wish.night;
      const want: SectionId = this.mode === "normal" && this.intensity === 3 ? "B" : "A";
      if (want !== this.section) {
        this.section = want;
        this.sectionBar = 0;
      }
    }
    this.sectionBar %= this.loopBars();
    for (const track of this.tracks) {
      const on = this.wanted(track.layer);
      // A layer on its way out still plays the bar it fades over.
      const sounding = on || track.on;
      if (on !== track.on) {
        track.gain.gain.setValueAtTime(track.on ? 1 : 0, at);
        track.gain.gain.linearRampToValueAtTime(on ? 1 : 0, at + this.barSeconds);
        track.on = on;
      }
      const inSection = this.mode === "dead" || !track.layer.section || track.layer.section === this.section;
      if (sounding && inSection) this.lay(track);
    }
  }

  private layPickup(pickup: { role: Voiced; line: Line; drums: DrumHits }): void {
    const palette = this.palette();
    const inst = palette[pickup.role]!;
    for (const n of pickup.line.notes) this.strikes[n.step]!.push({ kind: "note", inst, midi: n.midi, steps: n.steps, vel: 1, lag: 0, dest: this.out });
    const kit = palette.drums;
    if (kit) for (const h of pickup.drums) this.strikes[h.step]!.push({ kind: "drum", kit, drum: h.drum, vel: h.accent ? 1 : UNACCENTED, dest: this.out });
  }

  /** Lays out one layer's notes for the bar being played. */
  private lay(track: Track): void {
    const { layer } = track;
    const level = layer.gain ?? 1;
    const palette = this.palette();
    const dest = track.gain;
    const part = layer.part;
    if (track.drums) {
      const kit = palette.drums!;
      const d = track.drums;
      const hits = (this.night && d.night) || (this.sectionBar % 4 === 3 && d.fill) || d.main;
      for (const h of hits) this.strikes[h.step]!.push({ kind: "drum", kit, drum: h.drum, vel: level * (h.accent ? 1 : UNACCENTED), dest });
      return;
    }
    const inst = palette[layer.role as Voiced]!;
    const add = (n: { step: number; steps: number; midi: number; vel?: number; lag?: number }) =>
      this.strikes[n.step]!.push({ kind: "note", inst, midi: n.midi, steps: n.steps, vel: level * (n.vel ?? 1), lag: n.lag ?? 0, dest });
    if (track.line) {
      const from = (this.sectionBar % track.line.bars) * STEPS;
      for (const n of track.line.notes) if (n.step >= from && n.step < from + STEPS) add({ ...n, step: n.step - from });
      return;
    }
    const chords = this.chords[this.section];
    const chord = chords[this.sectionBar % chords.length]!;
    const next = chords[(this.sectionBar + 1) % chords.length]!;
    const bar: BarNote[] =
      part.kind === "bass"
        ? bassBar(part.pattern, chord, next, part.octave)
        : part.kind === "arp"
          ? arpBar(part.pattern, chord, part.octave)
          : part.kind === "chords"
            ? chordBar(part.pattern, chord, part.octave)
            : [];
    for (const n of bar) add(n);
  }

  private play(strike: Strike, at: number): void {
    if (strike.kind === "drum") {
      this.synth.drum(strike.kit, strike.drum, at, strike.vel, strike.dest);
      if (strike.drum === "kick" && this.intensity === 3 && this.mode === "normal") {
        this.pump.gain.setTargetAtTime(PUMP_DEPTH, at, 0.01);
        this.pump.gain.setTargetAtTime(1, at + 0.06, 0.08);
      }
      return;
    }
    this.synth.note(strike.inst, { midi: strike.midi, at: at + strike.lag * this.stepSeconds, dur: strike.steps * this.stepSeconds * LEGATO, vel: strike.vel }, strike.dest);
  }
}
