import { createSound } from "../audio/sound";
import { defaultSettings } from "../feel/settings";
import type { MusicState } from "../music/conductor";
import { crowdLevel } from "../music/situation";
import { AREAS, type AreaId, type Intensity } from "../music/song";
import type { StingerKind } from "../music/stinger";

// A dev page: every song and arrangement, heard without playing the game.
const settings = defaultSettings(false);
const volume = { ...settings.volume };
const sound = createSound(settings);
const panel = document.getElementById("panel") as HTMLElement;
const statusLine = document.getElementById("status") as HTMLElement;

interface Knobs {
  area: AreaId;
  night: number;
  rain: number;
  intensity: Intensity;
  boss: boolean;
  dead: boolean;
  crowd: number;
}
const knobs: Knobs = { area: "village", night: 0, rain: 0, intensity: 1, boss: false, dead: false, crowd: 1 };

/** What the music hears for the knobs: in the tavern, the crowd is the intensity. */
const stateOf = (k: Knobs): MusicState => ({
  area: k.area,
  intensity: k.area === "tavern" ? crowdLevel(k.crowd) : k.intensity,
  boss: k.boss,
  dead: k.dead,
  night: k.night,
  rain: k.rain,
});

/** Each control re-marks itself from the knobs. */
const marks: (() => void)[] = [];
const push = () => {
  sound.music.update(stateOf(knobs));
  for (const mark of marks) mark();
};

function section(title: string): HTMLElement {
  const heading = document.createElement("h2");
  heading.textContent = title;
  const row = document.createElement("div");
  panel.append(heading, row);
  return row;
}

function choice<T>(title: string, values: readonly T[], name: (v: T) => string, get: () => T, set: (v: T) => void): void {
  const row = section(title);
  const buttons = values.map((value) => {
    const b = document.createElement("button");
    b.textContent = name(value);
    b.addEventListener("click", () => {
      set(value);
      push();
    });
    row.append(b);
    return b;
  });
  marks.push(() => buttons.forEach((b, i) => (b.dataset.on = values[i] === get() ? "1" : "0")));
}

function slider(title: string, get: () => number, set: (v: number) => void, min = 0, max = 1, step = 0.05): void {
  const row = section(title);
  const input = document.createElement("input");
  input.type = "range";
  input.min = String(min);
  input.max = String(max);
  input.step = String(step);
  input.value = String(get());
  const shown = document.createElement("span");
  input.addEventListener("input", () => {
    set(Number(input.value));
    push();
  });
  row.append(input, shown);
  marks.push(() => {
    input.value = String(get());
    shown.textContent = ` ${get()}`;
  });
}

choice("Area (click the page once first: browsers keep a page silent until then)", AREAS, (a) => a, () => knobs.area, (a) => (knobs.area = a));
choice("Intensity", [1, 2, 3] as const, (i) => ["calm", "danger", "fight"][i - 1]!, () => knobs.intensity, (i) => (knobs.intensity = i));
slider("Night", () => knobs.night, (v) => (knobs.night = v));
slider("Rain", () => knobs.rain, (v) => (knobs.rain = v));
choice("Boss near", [false, true], (on) => (on ? "on" : "off"), () => knobs.boss, (on) => (knobs.boss = on));
choice("Dead", [false, true], (on) => (on ? "on" : "off"), () => knobs.dead, (on) => (knobs.dead = on));
slider("Tavern crowd (players)", () => knobs.crowd, (v) => (knobs.crowd = v), 1, 8, 1);
slider("Music volume", () => volume.music, (v) => {
  volume.music = v;
  sound.apply({ ...settings, volume: { ...volume } });
});

const stingers = section("Stingers");
const stingerButton = (label: string, act: () => void) => {
  const b = document.createElement("button");
  b.textContent = label;
  b.addEventListener("click", act);
  stingers.append(b);
};
stingerButton("Level up", () => sound.music.stinger("levelUp"));
stingerButton("Boss falls", () => {
  sound.music.stinger("victory");
  knobs.boss = false;
  push();
});

setInterval(() => {
  const s = sound.music.status();
  statusLine.textContent = s
    ? `${s.song} (${s.mode}) · section ${s.section}, bar ${s.bar} · intensity ${s.intensity} · ${s.night ? "night" : "day"}${s.rainy ? ", rain" : ""} · ${s.voices} voices · ${s.songs} song${s.songs === 1 ? "" : "s"}`
    : "silent: click the page so the browser lets audio start";
}, 250);

// For the Browser pane and the console: `jukebox.set({ area: "farm", night: 1 })`, `jukebox.state()`.
Object.assign(window, {
  jukebox: {
    set: (k: Partial<Knobs>) => {
      Object.assign(knobs, k);
      push();
    },
    state: () => ({ knobs: { ...knobs }, playing: sound.music.status() }),
    stinger: (kind: StingerKind) => sound.music.stinger(kind),
  },
});
push();
