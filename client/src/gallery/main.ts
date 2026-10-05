import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { loadAssets } from "../assets/load";
import type { BedLike } from "../audio/ambience";
import { CombatSound } from "../audio/combat";
import { SOUND_IDS, type SoundId } from "../audio/ids";
import { createSound } from "../audio/sound";
import { HIT, hitFeedback } from "../feel/hits";
import { defaultSettings } from "../feel/settings";
import motion from "../game/__fixtures__/motion.json";
import type { ClassId } from "../protocol/ClassId";
import type { Event } from "../protocol/Event";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillInfo } from "../protocol/SkillInfo";
import { Effects } from "../render/effects";
import type { EntityView } from "../render/entityView";
import { CombatFx } from "../render/fx/combat";
import { dodgeClip } from "../render/clips";
import { FxKit } from "../render/fx/kit";
import { StatusFx } from "../render/fx/statusFx";
import { STATUS_CUES, type StatusName } from "../feel/statuses";
import { FLAG } from "../ui/status";
import { MONSTER_MOVES, type MoveSpec, type Step, classMove, landing, moveEvents } from "./moves";

// A dev page: every effect, played on dummy fighters through the game's own effect code.
const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
const CASTER = 1;
const TARGET = 2;
/** Metres between the caster and the target. */
const GAP = 4;
/** Seconds after a move's last event before the dummies go back to their places. */
const RESET_AFTER = 1.5;
/** Nobody: telegraphs show as someone else's. */
const NOBODY = 0;
const settings = defaultSettings(false);

interface Body {
  x: number;
  z: number;
  facing: number;
  flags: number;
  view: EntityView;
  home: { x: number; z: number; facing: number };
}

interface Glide {
  body: Body;
  from: { x: number; z: number };
  to: { x: number; z: number };
  start: number;
  end: number;
}

async function main(): Promise<void> {
  const canvas = document.getElementById("stage") as HTMLCanvasElement;
  const panel = document.getElementById("panel") as HTMLElement;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x2c3a2c);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x6b8f4e, 1.1));
  const sun = new THREE.DirectionalLight(0xffffff, 1.6);
  sun.position.set(20, 30, 10);
  scene.add(sun);
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(80, 80), new THREE.MeshLambertMaterial({ color: 0x5f8f4e }));
  ground.rotation.x = -Math.PI / 2;
  scene.add(ground);
  const camera = new THREE.PerspectiveCamera(55, 1, 0.1, 200);
  camera.position.set(9, 8, -6);
  const controls = new OrbitControls(camera, canvas);
  controls.target.set(0, 1, GAP / 2);
  controls.update();
  const resize = () => {
    renderer.setSize(canvas.clientWidth, canvas.clientHeight, false);
    camera.aspect = canvas.clientWidth / canvas.clientHeight;
    camera.updateProjectionMatrix();
  };
  window.addEventListener("resize", resize);
  resize();

  const assets = await loadAssets();
  const heightAt = () => 0;
  const fx = new FxKit(scene, heightAt);
  const effects = new Effects(fx, scene, heightAt, assets.props);
  const bodies = new Map<number, Body>();
  // Mutable `me`: the View button switches whose telegraphs these are.
  const stage = { me: NOBODY, actor: (id: number) => bodies.get(id), ids: () => bodies.keys(), truth: (id: number) => bodies.get(id) ?? null };
  const combat = new CombatFx(fx, stage);
  const statuses = new StatusFx(fx);
  // Sound starts with the first click anywhere on the page.
  const sound = createSound(settings);
  const combatSound = new CombatSound(sound, stage);
  /** Ambience beds switched on in the Sounds section. */
  const beds = new Map<SoundId, BedLike>();
  /** What the caster is, for its death cry; null for a player. */
  let casterKind: MonsterKind | null = null;
  const knight = () => assets.characters({ class: "Knight", color_scheme: 0, show_headgear: true, show_back: true });

  const place = (id: number, view: EntityView, x: number, z: number, facing: number) => {
    const old = bodies.get(id);
    if (old) scene.remove(old.view.object);
    scene.add(view.object);
    bodies.set(id, { x, z, facing, flags: old?.flags ?? 0, view, home: { x, z, facing } });
  };
  place(CASTER, knight(), 0, 0, 0);
  place(TARGET, knight(), 0, GAP, Math.PI);

  let clock = 0;
  let speed = 1;
  let started = 0;
  let timeline: Step[] = [];
  let glides: Glide[] = [];
  let move: MoveSpec | null = null;
  let dir = { x: 0, z: 1 };
  let lastAt = 0;
  let next = 100;
  const ids = { next: () => ++next };

  const reset = () => {
    for (const b of bodies.values()) {
      b.x = b.home.x;
      b.z = b.home.z;
      b.facing = b.home.facing;
    }
    glides = [];
  };

  const play = (spec: MoveSpec, view: EntityView, toward = { x: 0, z: 1 }, kind: MonsterKind | null = null) => {
    reset();
    place(CASTER, view, 0, 0, 0);
    casterKind = kind;
    move = spec;
    dir = toward;
    timeline = moveEvents(spec, CASTER, TARGET, GAP, ids, toward);
    lastAt = timeline.at(-1)?.at ?? 0;
    started = clock;
  };

  const apply = (event: Event) => {
    switch (event.type) {
      case "Action": {
        const body = bodies.get(event.id);
        if (!body) break;
        const roll = event.skill.type === "Class" && event.skill.slot === 4;
        body.view.playAction(event.anim, event.windup, event.lock, roll ? dodgeClip(event.dir_x, event.dir_z, body.facing) : undefined);
        combat.action(event.id, event.skill, event.windup, event.area, Math.atan2(event.dir_x, event.dir_z), clock);
        combatSound.action(event.id, event.skill, event.windup, clock);
        if (move?.dash) {
          const to = landing(move, GAP, dir);
          glides.push({ body, from: { x: body.x, z: body.z }, to, start: clock + move.windup, end: clock + move.windup + move.dash.duration });
        }
        if (move && move.teleport > 0) {
          const to = { x: body.x + dir.x * move.teleport, z: body.z + dir.z * move.teleport };
          // A tick after release, as a body is drawn there only once the server's next snapshot says so.
          const at = clock + move.windup + 0.05;
          glides.push({ body, from: { x: body.x, z: body.z }, to, start: at, end: at });
        }
        break;
      }
      case "Damage": {
        const target = bodies.get(event.target);
        if (!target) break;
        const feel = hitFeedback(event, stage.me, settings);
        target.view.flash(feel.flash);
        target.view.react(feel.react);
        combat.hit(event);
        combatSound.hit(event);
        if ((event.flags & HIT.knockback) !== 0) {
          glides.push({ body: target, from: { x: target.x, z: target.z }, to: { x: target.x, z: target.z + 2 }, start: clock, end: clock + 0.15 });
        }
        break;
      }
      case "Burst":
        combat.burst(event);
        combatSound.burst(event);
        break;
      case "Healed":
        combat.healed(event);
        break;
      default:
        effects.handle(event, stage.me);
        combatSound.projectile(event);
    }
  };

  const section = (title: string) => {
    const heading = document.createElement("h2");
    heading.textContent = title;
    const row = document.createElement("div");
    panel.append(heading, row);
    return row;
  };
  const button = (row: HTMLElement, label: string, onClick: (b: HTMLButtonElement) => void) => {
    const b = document.createElement("button");
    b.textContent = label;
    b.addEventListener("click", () => onClick(b));
    row.append(b);
    return b;
  };

  const viewRow = section("View");
  button(viewRow, "Telegraphs: someone else's", (b) => {
    stage.me = stage.me === NOBODY ? CASTER : NOBODY;
    b.textContent = stage.me === NOBODY ? "Telegraphs: someone else's" : "Telegraphs: mine";
  });
  const speedButton = button(viewRow, "Speed 1×", (b) => {
    speed = speed === 1 ? 0.25 : speed === 0.25 ? 0.1 : 1;
    b.textContent = `Speed ${speed}×`;
  });

  /** Every move by name, for ?play= */
  const plays = new Map<string, () => void>();
  for (const cls of Object.keys(KITS) as ClassId[]) {
    const row = section(cls);
    KITS[cls].forEach((info, slot) => {
      const go = () => play(classMove(cls, slot, info), assets.characters({ class: cls, color_scheme: 0, show_headgear: true, show_back: true }));
      plays.set(`${cls}:${slot}`, go);
      button(row, info.name, go);
    });
  }
  for (const kind of Object.keys(MONSTER_MOVES) as MonsterKind[]) {
    const row = section(kind);
    const moves = MONSTER_MOVES[kind];
    for (const [key, spec] of [["attack", moves.attack], ["special", moves.special]] as const) {
      if (!spec) continue;
      const go = () => play(spec, assets.monsters(kind), undefined, kind);
      plays.set(`${kind}:${key}`, go);
      button(row, spec.name, go);
    }
  }

  const rolls = section("Rolls");
  const rogue = () => assets.characters({ class: "Rogue", color_scheme: 0, show_headgear: true, show_back: true });
  for (const [label, toward] of [
    ["Forward", { x: 0, z: 1 }],
    ["Back", { x: 0, z: -1 }],
    ["Left", { x: 1, z: 0 }],
    ["Right", { x: -1, z: 0 }],
  ] as const) {
    const go = () => play(classMove("Rogue", 4, KITS.Rogue[4]!), rogue(), toward);
    plays.set(`roll:${label}`, go);
    button(rolls, label, go);
  }

  const worn = section("Statuses on the target");
  for (const name of Object.keys(STATUS_CUES) as StatusName[]) {
    button(worn, name, () => {
      const target = bodies.get(TARGET)!;
      const before = target.flags;
      target.flags ^= FLAG[name];
      combatSound.statuses(TARGET, before, target.flags);
    });
  }

  const life = section("Life (the caster)");
  button(life, "Fall", () => {
    bodies.get(CASTER)!.flags |= FLAG.dead;
    combatSound.died(CASTER, casterKind);
  });
  button(life, "Rise", () => {
    const caster = bodies.get(CASTER)!;
    caster.flags &= ~FLAG.dead;
    combat.respawned(caster.x, caster.z);
    combatSound.respawned(caster.x, caster.z, false);
  });
  button(life, "Level up", () => {
    combat.levelUp(CASTER);
    combatSound.levelUp(CASTER);
  });

  const board = section("Sounds (click anywhere first)");
  for (const id of SOUND_IDS) {
    button(board, id, (b) => {
      if (!id.startsWith("amb.")) {
        sound.play(id, { mine: true });
        return;
      }
      let bed = beds.get(id);
      if (!bed) {
        bed = sound.bed(id);
        beds.set(id, bed);
      }
      const on = b.dataset.on !== "1";
      b.dataset.on = on ? "1" : "0";
      b.textContent = on ? `${id} ■` : id;
      bed.setLevel(on ? 1 : 0);
    });
  }

  // ?play=Mage:2 plays a move once everything has loaded; ?speed=0.25 slows time.
  const params = new URLSearchParams(window.location.search);
  speed = Number(params.get("speed") ?? 1) || 1;
  speedButton.textContent = `Speed ${speed}×`;
  plays.get(params.get("play") ?? "")?.();

  /** Moves everything on by `dt` game seconds. */
  const step = (dt: number) => {
    clock += dt;
    while (timeline.length > 0 && timeline[0]!.at <= clock - started) apply(timeline.shift()!.event);
    glides = glides.filter((g) => {
      const k = g.end <= g.start ? (clock >= g.start ? 1 : 0) : Math.max(0, Math.min(1, (clock - g.start) / (g.end - g.start)));
      g.body.x = g.from.x + (g.to.x - g.from.x) * k;
      g.body.z = g.from.z + (g.to.z - g.from.z) * k;
      return k < 1;
    });
    if (move && timeline.length === 0 && glides.length === 0 && clock - started > lastAt + RESET_AFTER) {
      reset();
      move = null;
    }
    for (const [id, body] of bodies) {
      body.view.object.position.set(body.x, 0, body.z);
      body.view.object.rotation.y = body.facing;
      body.view.setDead((body.flags & FLAG.dead) !== 0);
      statuses.update(id, body.view, body.flags, dt, clock);
      body.view.update(dt);
    }
    combat.update(clock, dt);
    combatSound.update(clock);
    for (const bed of beds.values()) bed.update();
    sound.listen(controls.target.x, controls.target.z, Math.atan2(camera.position.x - controls.target.x, camera.position.z - controls.target.z));
    effects.update(dt);
    fx.update(dt, camera, canvas.clientHeight * renderer.getPixelRatio());
  };
  const draw = () => {
    controls.update();
    renderer.render(scene, camera);
  };
  /** Plays `seconds` of game time in 60 Hz steps and draws the result: for screenshots of an exact moment. */
  const advance = (seconds: number) => {
    for (let left = seconds; left > 1e-9; left -= 1 / 60) step(Math.min(1 / 60, left));
    draw();
  };
  // For poking at from the console; `gallery.advance(0.3)` steps time even while the tab is hidden.
  Object.assign(window, { gallery: { fx, combat, bodies, plays, advance, camera, controls, clock: () => clock } });

  let last = performance.now();
  const frame = (now: number) => {
    requestAnimationFrame(frame);
    // A long pause (a hidden tab) does not jump time ahead.
    step(Math.min(0.1, (now - last) / 1000) * speed);
    last = now;
    draw();
  };
  requestAnimationFrame(frame);
}

void main();
