import { describe, expect, it } from "vitest";
import { FakeBuffer, FakeContext, type FakeGain, type FakePanner, type FakeSource } from "./fakeAudio";
import { SOUND_IDS, type SoundId } from "./ids";
import { DEFAULT_VOLUMES, FAR, MAX_PAN, MAX_VOICES, Mixer, NEAR, PER_ID, distanceGain, screenPan } from "./mixer";

/** No spread: pitch ×1 and level ×1. */
const middle = () => 0.5;

function setup(random = middle, missing: SoundId[] = []) {
  const ctx = new FakeContext();
  const mixer = new Mixer(ctx, { pick: (id) => (missing.includes(id) ? null : new FakeBuffer(1)) }, random);
  return { ctx, mixer };
}

/** The gain and panner a source plays through. */
function chain(source: FakeSource): { gain: FakeGain; panner: FakePanner } {
  const gain = source.connections[0] as FakeGain;
  return { gain, panner: gain.connections[0] as FakePanner };
}

/** The bus gain a source ends up in. */
const busGain = (source: FakeSource) => chain(source).panner.connections[0] as FakeGain;

/** Effect sounds other than "hit.blade", enough to fill every voice without meeting the per-sound limit. */
const OTHERS = SOUND_IDS.filter((id) => !id.startsWith("amb.") && !id.startsWith("ui.") && id !== "hit.blade");

describe("Mixer", () => {
  it("plays nothing, and makes nothing, until the audio context runs", () => {
    const { ctx, mixer } = setup();
    ctx.state = "suspended";
    expect(mixer.play("hit.blade")).toBeNull();
    expect(ctx.sources).toHaveLength(0);
    expect(mixer.voices).toBe(0);
    ctx.state = "running";
    expect(mixer.play("hit.blade")).not.toBeNull();
  });

  it("sends each sound through its bus and the master, at their volumes", () => {
    const { ctx, mixer } = setup();
    mixer.setVolumes({ master: 0.5, effects: 0.2, ambience: 0.3, interface: 0.4, music: 0.5 });
    mixer.play("ui.click");
    mixer.play("hit.blade");
    const ui = busGain(ctx.sources[0]!);
    expect(ui.gain.value).toBe(0.4);
    expect(busGain(ctx.sources[1]!).gain.value).toBe(0.2);
    const master = ui.connections[0] as FakeGain;
    expect(master.gain.value).toBe(0.5);
    expect(master.connections[0]).toBe(ctx.destination);
  });

  it("mutes the master and gives it back", () => {
    const { ctx, mixer } = setup();
    mixer.play("ui.click");
    const master = busGain(ctx.sources[0]!).connections[0] as FakeGain;
    mixer.setMuted(true);
    expect(master.gain.value).toBe(0);
    mixer.setMuted(false);
    expect(master.gain.value).toBe(DEFAULT_VOLUMES.master);
  });

  it("gives music a bus of its own under the master, at the music volume, silenced by the mute", () => {
    const { ctx, mixer } = setup();
    expect(DEFAULT_VOLUMES.music).toBe(0.5);
    mixer.setVolumes({ ...DEFAULT_VOLUMES, master: 0.5, music: 0.3 });
    const bus = mixer.musicBus as FakeGain;
    expect(bus.gain.value).toBe(0.3);
    const master = bus.connections[0] as FakeGain;
    expect(master.gain.value).toBe(0.5);
    expect(master.connections[0]).toBe(ctx.destination);
    mixer.setMuted(true);
    expect(master.gain.value).toBe(0);
  });

  it("fades with distance and spends no voice on what is too far to hear", () => {
    expect(distanceGain(0)).toBe(1);
    expect(distanceGain(NEAR)).toBe(1);
    expect(distanceGain(22)).toBeCloseTo(0.25);
    expect(distanceGain(FAR)).toBe(0);
    const { ctx, mixer } = setup();
    mixer.listen(100, 100, 0);
    expect(mixer.play("hit.blade", { at: { x: 100, z: 141 } })).toBeNull();
    expect(ctx.sources).toHaveLength(0);
    mixer.play("hit.blade", { at: { x: 122, z: 100 } });
    expect(chain(ctx.sources[0]!).gain.gain.value).toBeCloseTo(0.25);
  });

  it("never fades what involves the player", () => {
    const { ctx, mixer } = setup();
    mixer.play("hit.blade", { at: { x: 50, z: 0 }, mine: true });
    expect(chain(ctx.sources[0]!).gain.gain.value).toBe(1);
  });

  it("pans by where the sound is on screen", () => {
    // Yaw 0 looks along -Z, so +X is to the right.
    expect(screenPan(10, 0, 0)).toBe(MAX_PAN);
    expect(screenPan(-10, 0, 0)).toBe(-MAX_PAN);
    expect(screenPan(0, -10, 0)).toBeCloseTo(0);
    // Turned a quarter, looking along -X: -Z is now to the right.
    expect(screenPan(0, -10, Math.PI / 2)).toBe(MAX_PAN);
    // Close by, a sound is heard from all round.
    expect(Math.abs(screenPan(0.5, 0, 0))).toBeLessThan(0.3);
    const { ctx, mixer } = setup();
    mixer.play("hit.blade", { at: { x: 6, z: 0 } });
    expect(chain(ctx.sources[0]!).panner.pan.value).toBeGreaterThan(0);
  });

  it("varies pitch by up to 8% and level by up to 2 dB", () => {
    const low = setup(() => 0);
    low.mixer.play("hit.blade");
    expect(low.ctx.sources[0]!.playbackRate.value).toBeCloseTo(0.92);
    expect(chain(low.ctx.sources[0]!).gain.gain.value).toBeCloseTo(10 ** (-2 / 20));
    const high = setup(() => 0.999999);
    high.mixer.play("hit.blade", { rate: 0.8 });
    expect(high.ctx.sources[0]!.playbackRate.value).toBeCloseTo(0.8 * 1.08);
    expect(chain(high.ctx.sources[0]!).gain.gain.value).toBeCloseTo(10 ** (2 / 20));
  });

  it("plays at most four of one sound, cutting the oldest", () => {
    const { ctx, mixer } = setup();
    for (let i = 0; i < PER_ID + 1; i++) mixer.play("hit.blade");
    expect(mixer.voices).toBe(PER_ID);
    expect(ctx.sources[0]!.stoppedAt).not.toBeNull();
    expect(ctx.sources[1]!.stoppedAt).toBeNull();
  });

  it("never cuts the player's own sound for someone else's of the same kind", () => {
    const { ctx, mixer } = setup();
    for (let i = 0; i < PER_ID; i++) mixer.play("swing.blade", { at: { x: 1, z: 0 }, mine: true });
    expect(mixer.play("swing.blade", { at: { x: 2, z: 0 } })).toBeNull();
    expect(ctx.sources.every((s) => s.stoppedAt === null)).toBe(true);
    // The player's own newer swing may cut their oldest.
    expect(mixer.play("swing.blade", { mine: true })).not.toBeNull();
    expect(ctx.sources[0]!.stoppedAt).not.toBeNull();
  });

  it("keeps loud sounds of a kind rather than swap one for a quieter newcomer", () => {
    const { ctx, mixer } = setup();
    for (let i = 0; i < PER_ID; i++) mixer.play("hit.blade", { at: { x: 1, z: 0 } });
    expect(mixer.play("hit.blade", { at: { x: 30, z: 0 } })).toBeNull();
    expect(ctx.sources.every((s) => s.stoppedAt === null)).toBe(true);
    // The player's own sound of that kind takes the place of someone else's.
    expect(mixer.play("hit.blade", { at: { x: 30, z: 0 }, mine: true })).not.toBeNull();
    expect(ctx.sources[0]!.stoppedAt).not.toBeNull();
  });

  it("plays at most 32 voices, dropping the quietest, oldest one not involving the player", () => {
    const { ctx, mixer } = setup();
    const near = { x: 10, z: 0 };
    mixer.play("hit.blade", { at: near, mine: true });
    for (let i = 1; i < MAX_VOICES; i++) mixer.play(OTHERS[i % 8]!, { at: near });
    expect(mixer.voices).toBe(MAX_VOICES);
    // As loud as the rest: the oldest of them goes, never the player's.
    mixer.play(OTHERS[8]!, { at: near });
    expect(ctx.sources[0]!.stoppedAt).toBeNull();
    expect(ctx.sources[1]!.stoppedAt).not.toBeNull();
    // Quieter than all of them: it gives way instead.
    expect(mixer.play(OTHERS[9]!, { at: { x: 35, z: 0 } })).toBeNull();
    expect(mixer.voices).toBe(MAX_VOICES);
    // The player's own sound always plays.
    expect(mixer.play(OTHERS[9]!, { at: { x: 35, z: 0 }, mine: true })).not.toBeNull();
    expect(ctx.sources[2]!.stoppedAt).not.toBeNull();
    expect(mixer.voices).toBe(MAX_VOICES);
  });

  it("stops a voice with a short fade, and frees one that has played out", () => {
    const { ctx, mixer } = setup();
    const voice = mixer.play("hit.blade")!;
    mixer.stop(voice);
    expect(mixer.voices).toBe(0);
    expect(chain(ctx.sources[0]!).gain.gain.events.at(-1)?.slice(0, 2)).toEqual(["target", 0]);
    expect(ctx.sources[0]!.stoppedAt).toBeGreaterThan(0);
    mixer.play("hit.blunt");
    ctx.sources[1]!.end();
    expect(mixer.voices).toBe(0);
  });

  it("spends no voice on a sound it has no file for", () => {
    const { ctx, mixer } = setup(middle, ["ui.chat"]);
    expect(mixer.play("ui.chat")).toBeNull();
    expect(ctx.sources).toHaveLength(0);
  });

  it("plays beds on the ambience bus", () => {
    const { ctx, mixer } = setup();
    mixer.setVolumes({ master: 1, effects: 0.2, ambience: 0.3, interface: 0.4, music: 0.5 });
    const bed = mixer.bed("amb.rain");
    bed.setLevel(1);
    bed.update();
    const envelope = ctx.sources[0]!.connections[0] as FakeGain;
    const level = envelope.connections[0] as FakeGain;
    expect((level.connections[0] as FakeGain).gain.value).toBe(0.3);
  });
});
