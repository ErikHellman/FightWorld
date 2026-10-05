import { type Mode, type PlayerStatus, SongPlayer, type Wish } from "./player";
import type { AreaId, Intensity, Song, SongId } from "./song";
import { STINGERS, type StingerKind, playStinger } from "./stinger";
import type { MusicBus } from "./synth/bus";
import type { SynthOut } from "./synth/out";
import type { NoteSink } from "./synth/synth";

/** What the music follows. */
export interface MusicState {
  area: AreaId;
  /** The fight level outside; in the tavern, the crowd. */
  intensity: Intensity;
  boss: boolean;
  dead: boolean;
  /** How dark it is: 0 day to 1 night (the sky's `night`). */
  night: number;
  /** How hard it rains, 0 to 1, eased as the sky draws it. */
  rain: number;
}

/** Which song plays, and how. */
export interface Cue {
  song: SongId;
  mode: Mode;
}

export interface MusicStatus extends PlayerStatus {
  /** Notes sounding or to come. */
  voices: number;
  /** Songs playing: two during a crossfade. */
  songs: number;
}

/** Seconds a song change crossfades over. */
export const CROSSFADE = 2;
/** Night comes on above this and goes off below that; rain the same. */
export const NIGHT_ON = 0.6;
export const NIGHT_OFF = 0.4;
export const RAIN_ON = 0.6;
export const RAIN_OFF = 0.4;
/** The first song starts this long after audio may play. */
export const START_DELAY = 0.1;
/** A song cut to keep within two fades this fast. */
const CUT = 0.05;
/** The song under a victory flourish fades this fast. */
const VICTORY_FADE = 0.4;
/** Leaving the world fades the music over this long. */
const STOP_FADE = 1;

/** Dead: the area's hook alone. A boss near: the boss's song. Otherwise the area's. */
export function cueFor(s: MusicState): Cue {
  if (s.dead) return { song: s.area, mode: "dead" };
  return { song: s.boss ? "boss" : s.area, mode: "normal" };
}

/** Picks the song, moves between songs on the beat (at most two at once), and plays the stingers. */
export class Conductor {
  private ctx: SynthOut;
  private synth: NoteSink;
  private bus: MusicBus;
  private songs: Record<SongId, Song>;
  /** Oldest first; the last is the one playing or coming in. */
  private players: SongPlayer[] = [];
  /** Songs cut short, kept until they have rung out. */
  private leaving: SongPlayer[] = [];
  private state: MusicState | null = null;
  private wanted: Wish = { intensity: 1, night: false, rainy: false };
  private stingers: StingerKind[] = [];
  /** No song starts before this: a victory flourish is playing. */
  private holdUntil = 0;
  /** The stinger playing, and when it ends. */
  private sounding: { kind: StingerKind; until: number } | null = null;

  constructor(ctx: SynthOut, synth: NoteSink, bus: MusicBus, songs: Record<SongId, Song>) {
    this.ctx = ctx;
    this.synth = synth;
    this.bus = bus;
    this.songs = songs;
  }

  get wish(): Wish {
    return this.wanted;
  }

  get songsPlaying(): number {
    return this.players.length;
  }

  /** Stopped and rung out: nothing left to schedule. */
  get idle(): boolean {
    return this.state === null && this.players.length === 0 && this.leaving.length === 0;
  }

  set(state: MusicState): void {
    this.state = state;
    this.wanted = {
      intensity: state.intensity,
      night: this.wanted.night ? state.night > NIGHT_OFF : state.night > NIGHT_ON,
      rainy: this.wanted.rainy ? state.rain > RAIN_OFF : state.rain > RAIN_ON,
    };
    this.bus.setTone(state.night, state.rain);
  }

  /** Plays `kind` on the next beat of the song playing; nothing before the first state. */
  stinger(kind: StingerKind): void {
    if (this.state) this.stingers.push(kind);
  }

  /** Schedules everything due before `until` (audio seconds); call every wake. */
  schedule(now: number, until: number): void {
    this.synth.prune(now);
    if (this.state) {
      for (const kind of this.stingers.splice(0)) this.playStinger(kind, now);
      const cue = cueFor(this.state);
      const current = this.players.at(-1);
      // A song already fading out (a victory, the music turned off) is replaced too.
      const stale = !current || current.endsAt !== Number.POSITIVE_INFINITY || current.id !== cue.song || current.mode !== cue.mode;
      if (stale) this.change(cue, now);
    }
    for (const player of [...this.players, ...this.leaving]) player.schedule(now, until, this.wanted);
    this.players = this.players.filter((p) => this.keep(p, now));
    this.leaving = this.leaving.filter((p) => this.keep(p, now));
  }

  /** The music turned off: every song out at once; the state stays, for when it comes back on. */
  silence(now: number): void {
    for (const player of this.players) player.fadeOut(now, CUT);
    this.stingers = [];
    this.sounding = null;
  }

  /** Leaving the world: every song fades out, and nothing new starts until the next state. */
  stop(now: number): void {
    for (const player of this.players) player.fadeOut(now, STOP_FADE);
    this.state = null;
    this.stingers = [];
    this.holdUntil = 0;
    this.sounding = null;
  }

  status(now: number): MusicStatus | null {
    const current = this.players.at(-1);
    return current ? { ...current.status(), voices: this.synth.prune(now), songs: this.players.length } : null;
  }

  private keep(player: SongPlayer, now: number): boolean {
    if (!player.over(now)) return true;
    player.disconnect();
    return false;
  }

  private change(cue: Cue, now: number): void {
    // A song that has not begun is dropped, rather than cutting the one being heard.
    const pending = this.players.at(-1);
    if (pending && pending.start > now) {
      this.players.pop();
      pending.fadeOut(now, CUT);
      this.leaving.push(pending);
    }
    const current = this.players.at(-1);
    if (this.players.length >= 2) {
      const oldest = this.players.shift()!;
      oldest.fadeOut(now, CUT);
      this.leaving.push(oldest);
    }
    const live = current && current.endsAt > now ? current : null;
    // Rising waits only for a beat of the slow death tune, not its long bar.
    const rising = live?.mode === "dead" && cue.mode === "normal";
    const next = live ? (rising ? live.beatAfter(now) : live.barAfter(now)) : now + START_DELAY;
    const at = Math.max(next, this.holdUntil);
    live?.fadeOut(at, CROSSFADE);
    const player = new SongPlayer(this.ctx, this.synth, this.bus.songs, cue.song, this.songs[cue.song], cue.mode, at, this.wanted, cue.mode === "normal");
    player.fadeIn(at, live && live.endsAt > at ? CROSSFADE : 0);
    this.players.push(player);
  }

  private playStinger(kind: StingerKind, now: number): void {
    const current = this.players.at(-1);
    if (!current || current.endsAt <= now) return;
    // One at a time: the same again while it plays is dropped, another waits for it to end.
    const busy = this.sounding && this.sounding.until > now ? this.sounding : null;
    if (busy?.kind === kind) return;
    const at = current.beatAfter(Math.max(now, busy?.until ?? now));
    const seconds = playStinger(STINGERS[kind], current.song, at, this.synth, this.bus.stingers);
    this.sounding = { kind, until: at + seconds };
    if (kind === "levelUp") {
      this.bus.duck(at, seconds);
    } else {
      current.fadeOut(at, VICTORY_FADE);
      this.holdUntil = at + seconds;
    }
  }
}
