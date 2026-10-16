import type { Settings } from "../feel/settings";
import type { BedLike } from "./ambience";
import { SoundBank, type SoundManifest } from "./bank";
import type { SoundId } from "./ids";
import { Mixer, type PlayOptions, type Voice } from "./mixer";
import { type Music, SILENT_MUSIC, createMusic } from "../music/music";

/** What the game asks of sound. Everything is silent until the browser lets audio start. */
export interface Sound {
  play(id: SoundId, opts?: PlayOptions): Voice | null;
  stop(voice: Voice): void;
  /** A looping ambience bed, silent until given a level. */
  bed(id: SoundId): BedLike;
  /** The listener: the player at (x, z), the camera turned to `yaw`. */
  listen(x: number, z: number, yaw: number): void;
  /** Volumes and mute-when-hidden from the settings. */
  apply(settings: Settings): void;
  /** The music, on its own bus under the master. */
  readonly music: Music;
}

const QUIET_BED: BedLike = { setLevel() {}, update() {}, stop() {} };

/** For a browser without Web Audio. */
export const SILENT: Sound = { play: () => null, stop() {}, bed: () => QUIET_BED, listen() {}, apply() {}, music: SILENT_MUSIC };

/**
 * The game's sound: an audio context that the first click, tap or key press starts (browsers keep a page
 * silent until then), the sounds in /assets/sounds, the mixer and the music, set by `settings`.
 */
export function createSound(settings: Settings): Sound {
  const Context = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!Context) return SILENT;
  const ctx = new Context();
  const bank = new SoundBank(
    async (path) => {
      const response = await fetch(`/assets/${path}`);
      if (!response.ok) throw new Error(`${response.status} ${path}`);
      return response.arrayBuffer();
    },
    (data) => ctx.decodeAudioData(data),
  );
  fetch("/assets/sounds/sounds.json")
    .then((response) => (response.ok ? (response.json() as Promise<SoundManifest>) : Promise.reject(new Error(String(response.status)))))
    .then((manifest) => bank.load(manifest))
    .catch(() => bank.fail());
  const mixer = new Mixer(ctx, bank);
  const music = createMusic(ctx, mixer.musicBus);
  // Any click, tap or key press may start audio; it takes the first that the browser counts.
  const unlock = () => {
    if (ctx.state !== "running" && ctx.state !== "closed") void ctx.resume();
  };
  document.addEventListener("pointerdown", unlock, true);
  // Safari on a phone counts a finger lifting, not landing.
  document.addEventListener("touchend", unlock, true);
  document.addEventListener("keydown", unlock, true);
  let muteHidden = settings.muteHidden;
  const hide = () => mixer.setMuted(muteHidden && document.hidden);
  document.addEventListener("visibilitychange", hide);
  const sound: Sound = {
    play: (id, opts) => mixer.play(id, opts),
    stop: (voice) => mixer.stop(voice),
    bed: (id) => mixer.bed(id),
    listen: (x, z, yaw) => mixer.listen(x, z, yaw),
    apply: (next) => {
      mixer.setVolumes(next.volume);
      // No volume, no music: it costs nothing while it cannot be heard.
      music.setEnabled(next.volume.music > 0 && next.volume.master > 0);
      muteHidden = next.muteHidden;
      hide();
    },
    music,
  };
  sound.apply(settings);
  return sound;
}
