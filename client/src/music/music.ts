import type { NodeLike } from "../audio/mixer";
import { Conductor, type MusicState, type MusicStatus } from "./conductor";
import type { Song, SongId } from "./song";
import { SONGS } from "./songs";
import type { StingerKind } from "./stinger";
import { MusicBus } from "./synth/bus";
import type { SynthOut } from "./synth/out";
import { Synth } from "./synth/synth";

/** Milliseconds between the scheduler's wakes. */
export const WAKE_MS = 25;
/** Seconds ahead of the audio clock each wake schedules. */
export const LOOKAHEAD = 0.1;

/** What the game asks of the music. Nothing plays before the first update, nor before audio may start. */
export interface Music {
  /** What to follow; call whenever it may have changed (every frame in the world). */
  update(state: MusicState): void;
  /** A one-off over the songs, on the next beat. */
  stinger(kind: StingerKind): void;
  /** Off (no volume) schedules nothing; back on starts the song again from its pickup. */
  setEnabled(on: boolean): void;
  /** Fades out and goes quiet until the next update: leaving the world. */
  stop(): void;
  /** What is playing, for the jukebox. */
  status(): MusicStatus | null;
}

/** For a browser without Web Audio. */
export const SILENT_MUSIC: Music = { update() {}, stinger() {}, setEnabled() {}, stop() {}, status: () => null };

/**
 * The music: `songs` played into `out` (the mixer's music bus) on `ctx`'s clock. A timer wakes
 * every WAKE_MS while there is music to play and schedules LOOKAHEAD ahead, but only while the
 * audio context runs and the music is on, so nothing piles up while it cannot be heard.
 */
export function createMusic(ctx: SynthOut, out: NodeLike, songs: Record<SongId, Song> = SONGS): Music {
  const conductor = new Conductor(ctx, new Synth(ctx), new MusicBus(ctx, out), songs);
  let enabled = true;
  let timer: ReturnType<typeof setInterval> | null = null;
  const tick = () => {
    if (ctx.state === "running" && enabled) conductor.schedule(ctx.currentTime, ctx.currentTime + LOOKAHEAD);
    if (conductor.idle && timer !== null) {
      clearInterval(timer);
      timer = null;
    }
  };
  return {
    update(state) {
      conductor.set(state);
      timer ??= setInterval(tick, WAKE_MS);
    },
    stinger: (kind) => conductor.stinger(kind),
    setEnabled(on) {
      if (on === enabled) return;
      enabled = on;
      if (!on) conductor.silence(ctx.currentTime);
    },
    stop: () => conductor.stop(ctx.currentTime),
    status: () => conductor.status(ctx.currentTime),
  };
}
