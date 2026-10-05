# FightWorld Plan 13: Readability — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every move, projectile and status gets a look of its own: telegraphs show where a heavy attack will land, dashes leave dust along the path the server actually took, and deaths, respawns and level-ups read clearly.

**Architecture:** A small effects kit in `client/src/render/fx/` (GPU particles, ground decals, sprites and light columns, ribbon trails, all capped) plays named effects from data recipes. The cue tables in `client/src/feel/` say which effect each move, projectile and status uses. A `CombatFx` director turns server events (and the player's own predicted presses) into telegraphs, casts, bursts, hit effects and path dust; a `StatusFx` dresses bodies from their snapshot flags. Two small protocol additions (`Event::Burst.source`, `SkillInfo.area`) give the client the facts it needs. A dev-only gallery page (`/fx.html`) plays every effect on dummy fighters so each can be checked in the Browser pane.

**Tech Stack:** Rust 2024 (`fightworld-protocol` with `ts-rs`, `fightworld-game`), TypeScript, Three.js 0.186 (ShaderMaterial, Points, Sprite), Vitest, Vite (dev server for the gallery).

**Spec:** `docs/superpowers/specs/2026-10-04-fightworld-iteration-2-fight-feel-design.md` (sections "Cue tables", "Readability", "Testing"; Implementation order step 13: "effects kit, telegraphs, a distinct effect per skill and status, projectile models and trails, dodge, death, respawn and level-up effects").

## Context

Plans 1–12 are merged. What the client does with a fight today:

- `client/src/render/effects.ts` `Effects`: projectiles are coloured boxes (`LOOKS`), the player's predicted shots (`launchOwn`, `dropOwn`, `adopt`), deployables (turret model, a brown disc for traps), and one pale ring (`burst`) for every `Burst`, every exploding `ShotEnded` and the level-up.
- `client/src/feel/cues.ts`: `SkillCue { shake, hitStop }` per class slot (`CLASS_CUES`) and monster move (`MONSTER_CUES`), looked up with `skillCue(ref)`. `feel/hits.ts` `hitFeedback` turns a `Damage` into a number style, flash colour, reaction, hit-stop and camera shake. A boss slam shakes bystanders within `SLAM_RADIUS` (15 m) — but only when it damages someone, measured from the victim.
- `client/src/render/characters.ts` `CharacterView` (players, monsters and the innkeeper): idle/run base, one overlay action paced by `actionPace`, `Death_A` on death, `flash`, `freeze`, `react` (additive flinch, full-body `Hit_A` for a stagger). It clones every material per view.
- `client/src/game/game.ts` routes server messages. Other fighters' events are delayed 100 ms (`EventDelay`) to meet their interpolated bodies; the player's own play at once. The player's own presses are predicted (`beginOwn`), and a refused one is rolled back (`actions.snapshot` → `cancelAction`).
- Statuses show only as nameplate text (`ui/status.ts` `statusLabel`).
- The server: `Event::Action` (sent at the press) carries `skill`, `windup`, `lock`, `area` and `dir_x/dir_z`. `Event::Burst { owner, x, z, radius }` is sent when a nova goes off (`world/combat.rs` `apply`, `Effect::Nova`) and when a trap springs (`step_deployables`); it does not say which move. `SkillInfo` (the kit in `Welcome`) has no area.
- Clips available: Rig_Medium has `Dodge_Forward/_Backward/_Left/_Right`, `Death_A`, `Death_B`, `Spawn_Ground`; Rig_Large has only `Death_A`. `arrow_bow.gltf` is in `KayKit Adventurers 2.0/Assets/gltf` (length along Z, about 1.26 m) but not yet imported.

## Scope decisions

Agreed with the user while planning:

- **Two protocol additions.** `Event::Burst` gains `source: SkillRef` (from the blow that made it), so a nova or a trap's look follows its move and the boss-slam shake can key off the slam itself. `SkillInfo` gains `area: Option<Area>` (the same value the move's `Action` carries), so the player's own telegraph outline starts on the press.
- **A dev-only effects gallery** at `client/fx.html` (served by `npm run dev`, not part of `vite build`): dummy fighters, a button for every class move, monster move, status and life event, played through the same `CombatFx`, `Effects` and `StatusFx` as the game. The Browser pane cannot take pointer lock, so this is how each effect is checked by eye. Plan 15's playtest can reuse it.

Decided here:

- **Carry-forward from Plans 10 and 12** (from the iteration-2 memory): the boss-slam shake is re-keyed to the slam's `Burst` (a dodged slam shakes; distance is from the slam's centre); the dust under a Shield Bash charge is laid from the server's positions, not the prediction (the client still predicts the full 5 m and eases back); stagger gets a wobble and dizzy sparks, knockback a dust skid.
- **Path dust, one rule for every fast move.** Dust is puffed every 0.4 m along the path a body is drawn on whenever it moves between 10 and 60 m/s: dashes (20–30 m/s) and knockback (15 m/s) do, walking (7 m/s), blinks and respawn jumps do not. The player's own body is sampled from a buffer of its own snapshots, 100 ms behind as everyone else is drawn, so the line follows the server's path.
- **Telegraph timing.** A telegraph is drawn from the `Action` (or the own press), rides with its maker until the wind-up ends (a monster's aim is fixed at the press, so only its position follows), then flashes for 0.2 s. If the maker is stunned, staggered or dead before then (snapshot flags), the telegraph and the cast vanish. A refused own press drops them too.
- **Effect timing.** A move's `cast` plays where its maker stands when the wind-up ends; its `burst` plays at each `Burst` it makes; its `hit` plays on each fighter a `Damage` names (a blocked or absorbed hit plays `hit-block` instead); a teleport's `end` plays 0.15 s after release where the maker is then drawn. Projectile hits use the projectile's own impact (from `ShotEnded`), not the move's `hit`.
- **Deaths.** Players play `Death_A` or `Death_B`, lie still 1.8 s, then sink 0.8 m and fade over 1 s. Monsters dissolve (a discard shader on their own materials) from 1.4 s to 3.4 s, before the server despawns the corpse at 4 s. A body coming back to life plays `Spawn_Ground` (medium rig) in a light column; a remote body's interpolation buffer is cleared on revival so it does not glide from its corpse to its spawn point.
- **Stealth on yourself.** The only one who sees a stealthed player is that player; they see themself at 40% opacity.
- **Caps.** Particles: 1,000 glowing (additive) plus 1,000 dust (normal blend) = 2,000. Decals: 64. Sprites and light columns: 160 together. Ribbons are not pooled: each belongs to a projectile and fades when it ends.

## Global Constraints

- "The server sends facts it already knows. It never sends art or sound names." Rules stay server-authoritative; every effect is cosmetic.
- Cue tables: "Plain data, no game rules." "A missing cue in production falls back to the shared ring and a generic hit sound" (sound is Plan 14).
- Effects kit: "Grows from `client/src/render/effects.ts`. No particle library; textures are drawn procedurally on canvases." "Pooled pieces: ground decals (arc, circle, line) with a fill-progress shader; GPU point particle bursts (velocity, gravity, size and fade over life); ribbon trails; camera-facing sprites; per-fighter tint and emissive pulse." "Fixed caps: 2,000 particles, 64 decals. A full pool drops its oldest effect."
- Telegraphs: "When an `Action` carries an `Area` and its cue says telegraph, a ground decal of that exact shape fills from edge to centre over the wind-up and flashes on release." "Red for any other fighter's attack; a faint white outline for the player's own." "Drawn for every monster heavy attack and special and every player heavy skill. Basic attacks get none."
- Skills: "Frost Nova an icy ring, shards and a blue tint on those hit; Whirlwind and Spin a swirl of streaks; Leap Chop a dust crater; Shield Bash a dust line and a shield flash; Fireball an ember trail and explosion; Blink puffs at both ends; Smoke Bomb a grey cloud; Healing Bloom green petals; the turret a muzzle flash."
- Projectiles: "Arrows use `KAYKIT/KayKit Adventurers 2.0/Assets/gltf/arrow_bow.gltf` with a thin trail; bolts and fireballs glow with trails; knives spin; every projectile has an impact puff."
- Statuses: "Stunned circling stars; Staggered a wobble with dizzy sparks; Rooted vines at the feet; Slowed a frost tint and drifting flakes; Blocking a translucent shield arc in front (matching the frontal rule); Enraged a red pulse; Regen rising green motes; Protected a soft shimmer. Nameplate text stays."
- Animation: "Dodges use the clip matching their direction (`Dodge_Forward`, `_Backward`, `_Left`, `_Right`) and a dust puff." "Deaths play `Death_A` or `Death_B`, then sink and fade; monster corpses dissolve." "Respawns play `Spawn_Ground` in a light pillar. Level-ups get a golden column."
- Testing: "every arc, nova and dash effect filling `Area`" (exists); "cue completeness"; "effect pool caps".
- `ts-rs` types are regenerated with `cargo test -p fightworld-protocol` and committed; the motion fixture with `UPDATE_FIXTURES=1 cargo test -p fightworld-game --test motion_fixture`.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets` (no warnings), `cargo test --workspace`, `cd client && npm run typecheck && npm test && npm run build`.

## Review Focus

1. **A telegraph whose maker is cut short.** A monster stunned, staggered, killed or despawned during its wind-up must not leave a red mark on the ground or play its cast. Pinned by "a stun before release takes the telegraph and the cast away" and "forgets a maker that leaves" (Task 4).
2. **A brawl's worth of effects.** Twelve fighters casting at once must not grow memory or draw calls without bound: pools drop their oldest, and no single recipe spawns more than 80 particles. Pinned by the cap tests in Task 2 and "keeps every recipe within its budget" (Task 3).
3. **A press the server refused.** A predicted heavy skill that the server never starts must not flash its outline or play its cast. Pinned by "a refused press drops what it was going to show" (Task 4).
4. **A slam that hits nobody, and one that hits you.** A dodged boss slam still shakes everyone near it; being hit by it shakes once, not twice. Pinned by `burstShake` tests and "a slam's hit no longer shakes bystanders" (Task 8); the single shake comes from `Shake.addBatch`'s window (Plan 10's tests).
5. **Dust where nothing dashed.** Walking, a blink, a respawn teleport or a view reset must not lay a dust line. Pinned by the `PathDust` tests (Task 8).

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/protocol/src/lib.rs`, `client/src/protocol/Event.ts`, `SkillInfo.ts` | 1 | `Burst.source`, `SkillInfo.area` |
| `crates/game/src/world/combat.rs`, `world/mod.rs` | 1 | fill them |
| `crates/game/tests/feedback.rs` | 1 | burst source, kit areas |
| `client/src/game/__fixtures__/motion.json` | 1 | regenerated kits |
| `client/src/render/fx/pool.ts` (new) | 2 | `CappedList` |
| `client/src/render/fx/particles.ts` (new) | 2 | GPU `ParticleField`, `particleAt` |
| `client/src/render/fx/decals.ts` (new) | 2 | `decalGeometry`, `Decal`, `Decals` (fill shader, draped) |
| `client/src/render/fx/textures.ts` (new) | 2 | procedural canvas textures |
| `client/src/render/fx/flares.ts` (new) | 2 | sprites and light columns |
| `client/src/render/fx/trails.ts` (new) | 2 | `Ribbon`, `Trails` |
| `client/src/render/fx/kit.ts` (new) | 2 | `FxKit`: plays recipes; `FxOutput`, `Mark`, `EmitAt` |
| `client/src/render/fx/recipes.ts` (new) | 2, 3 | `Piece`, `RECIPES`, `FALLBACK` |
| `client/src/feel/fx.ts` (new) | 2 | `FX_IDS`, `FxId` |
| `client/src/feel/cues.ts` | 3 | looks per move: telegraph, cast, hit, burst, end, tint |
| `client/src/feel/projectiles.ts` (new) | 3 | `PROJECTILE_CUES` |
| `client/src/feel/statuses.ts` (new) | 3 | `STATUS_CUES`, `statusGlow`, `statusChanges` |
| `client/src/feel/telegraph.ts` (new) | 4 | telegraph style, fill and flash |
| `client/src/render/fx/combat.ts` (new) | 4, 8 | `CombatFx` director |
| `client/src/game/game.ts` | 1, 4, 6, 7, 8, 9 | wiring |
| `client/fx.html`, `client/src/gallery/moves.ts`, `gallery/main.ts` (new) | 5, 6, 7, 8, 9 | effects gallery |
| `client/src/render/effects.ts` | 1, 4, 6 | projectiles by cue: models, glows, trails, spin, launch, impact, bursts |
| `tools/import-assets/import.mjs`, `client/public/assets/` | 6 | `arrow_bow` |
| `client/src/render/fx/statusFx.ts` (new) | 7 | status attachments, glow, wobble, see-through, emissions |
| `client/src/render/entityView.ts`, `characters.ts`, `reactions.ts` | 7, 8, 9 | glow, tint, wobble, opacity, height, clip override, deaths |
| `client/src/render/fx/pathDust.ts` (new) | 8 | dust along fast paths |
| `client/src/render/clips.ts`, `assets/load.ts` | 8, 9 | dodge clips, extra required clips |
| `client/src/feel/hits.ts` | 4, 8 | `BurstEvent`, `burstShake` |
| `client/src/render/dissolve.ts` (new), `render/monsters.ts` | 9 | monster dissolve |
| `README.md` | 10 | the gallery |

---

### Task 0: Branch and plan

**Files:**
- Create: `docs/superpowers/plans/2026-10-05-plan-13-readability.md` (this plan)

- [ ] **Step 1: Name the branch for this plan**

The worktree branch is `claude/plan-12-c78284`, already at Plan 12's merge (`50366a3`).

```bash
git branch -m claude/plan-13-readability
git fetch origin
git merge --ff-only origin/main
git log --oneline -1
```

Expected: `50366a3 Merge pull request #9 ...` (or later).

- [ ] **Step 2: Commit this plan**

```bash
git add docs/superpowers/plans/2026-10-05-plan-13-readability.md
git commit -m "Plan 13: readability"
```

---

### Task 1: A burst names its move, and the kit tells each move's area

**Files:**
- Modify: `crates/protocol/src/lib.rs` (`Event::Burst`, `SkillInfo`, the round-trip tests)
- Modify: `crates/game/src/world/combat.rs:99` and `:415` (fill `source`)
- Modify: `crates/game/src/world/mod.rs` (`kit_info` fills `area`)
- Test: `crates/game/tests/feedback.rs`
- Regenerate: `client/src/protocol/Event.ts`, `client/src/protocol/SkillInfo.ts`, `client/src/game/__fixtures__/motion.json`
- Modify: `client/src/game/actions.test.ts`, `client/src/game/eventDelay.test.ts`, `client/src/render/effects.ts`, `client/src/game/game.ts` (compile fixes)

**Interfaces:**
- Produces: `Event::Burst { owner: EntityId, source: SkillRef, x, z, radius }`; `SkillInfo { .., heavy, area: Option<Area>, motion, volley }`. TS: `{ type: "Burst", owner, source: SkillRef, x, z, radius }`, `SkillInfo.area: Area | null`. `Effects.ring(x, z, radius)` (public until Task 4).

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/feedback.rs`:

```rust
/// The moves that `who`'s bursts name, in order.
fn bursts(events: &[Event], who: EntityId) -> Vec<SkillRef> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Burst { owner, source, .. } if owner == who => Some(source),
            _ => None,
        })
        .collect()
}

#[test]
fn a_burst_names_the_move_that_made_it() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(bursts(&w.drain_events(), knight), [SkillRef::Class { class: ClassId::Knight, slot: 2 }]);

    let mage = join(&mut w, ClassId::Mage, 40.0, 0.0, 0.0);
    act(&mut w, mage, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(bursts(&w.drain_events(), mage), [SkillRef::Class { class: ClassId::Mage, slot: 2 }]);
}

#[test]
fn a_sprung_trap_names_the_snare_trap() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    act(&mut w, ranger, Action::Skill3);
    run(&mut w, 0.3);
    let (tx, tz) = w
        .drain_events()
        .into_iter()
        .find_map(|e| match e {
            Event::Deployed { kind: DeployableKind::Trap, x, z, .. } => Some((x, z)),
            _ => None,
        })
        .expect("a trap");
    join(&mut w, ClassId::Knight, tx, tz + 1.0, 0.0);
    w.tick();
    assert_eq!(bursts(&w.drain_events(), ranger), [SkillRef::Class { class: ClassId::Ranger, slot: 3 }]);
}

#[test]
fn the_kit_tells_each_moves_area() {
    let knight = World::kit_info(ClassId::Knight);
    assert_eq!(knight[0].area, Some(Area::Arc { range: 3.0, half_angle: 0.96 }));
    assert!(matches!(knight[1].area, Some(Area::Line { length, .. }) if length == 5.0));
    assert_eq!(knight[2].area, Some(Area::Circle { radius: 3.6 }));
    assert_eq!(knight[3].area, None, "Block covers no ground");
    assert!(matches!(knight[4].area, Some(Area::Line { .. })), "the dodge");
    assert_eq!(World::kit_info(ClassId::Mage)[0].area, None, "a shot covers no ground");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test feedback 2>&1 | tail -20`
Expected: compile errors — `Event::Burst` has no field `source`, `SkillInfo` has no field `area`.

- [ ] **Step 3: Add the fields**

In `crates/protocol/src/lib.rs`, replace the `Burst` variant:

```rust
    /// An area effect went off around (x, z); `owner` made it with `source`.
    Burst {
        owner: EntityId,
        source: SkillRef,
        x: f32,
        z: f32,
        radius: f32,
    },
```

In `SkillInfo`, after `pub heavy: bool,`:

```rust
    /// The ground the move covers, as its `Action` will say; None for shots, self statuses and deploys.
    pub area: Option<Area>,
```

In the same file's tests: add `area: None,` to the `SkillInfo` literal in `kit_entries_carry_motion_and_volleys_tagged_by_type` (after `heavy: false,`) and to the `SkillInfo` literal near line 1134; change the `Event::Burst` literal near line 1037 to:

```rust
                Event::Burst {
                    owner: 1,
                    source: SkillRef::Class { class: ClassId::Knight, slot: 2 },
                    x: 0.0,
                    z: 0.0,
                    radius: 3.6,
                },
```

In `crates/game/src/world/combat.rs`, the nova (line 99):

```rust
                self.events.push(Event::Burst { owner, source: blow.skill, x, z, radius });
```

and the trap (line 415):

```rust
                        self.events.push(Event::Burst { owner, source: blow.skill, x, z, radius: TRAP_RADIUS });
```

In `crates/game/src/world/mod.rs` `kit_info`, add after `heavy: s.heavy,`:

```rust
                area: area(&s.effect),
```

and add `area` to the existing `use crate::combat::defs::{..}` import beside `motion` and `volley`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fightworld-game --test feedback && cargo test -p fightworld-protocol`
Expected: PASS. The protocol tests rewrite `client/src/protocol/Event.ts` and `SkillInfo.ts`.

- [ ] **Step 5: Regenerate the motion fixture**

Run: `UPDATE_FIXTURES=1 cargo test -p fightworld-game --test motion_fixture && cargo test -p fightworld-game --test motion_fixture`
Expected: PASS twice; `git diff --stat client/src/game/__fixtures__/motion.json` shows only added `"area"` lines in `kits`.

- [ ] **Step 6: Fix the client to match**

`client/src/game/actions.test.ts` `skill()`: add `area: null,` after `heavy: false,`.

`client/src/game/eventDelay.test.ts` lines 56–57: add `source: { type: "Class", class: "Knight", slot: 2 },` to both `Burst` literals.

`client/src/render/effects.ts`: rename `private burst(` to `ring(` (public; the level-up uses it until Task 4) and update its two callers (`ShotEnded`, `Burst`) to `this.ring(...)`.

`client/src/game/game.ts` `LevelUp` case: replace the synthesized `Burst` with

```ts
          effects?.ring(entity.x, entity.z, 2.5);
```

Run: `cd client && npm run typecheck && npm test`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
cargo fmt
git add crates client/src/protocol client/src/game client/src/render/effects.ts
git commit -m "Name the move behind a burst and the ground each kit move covers"
```

---

### Task 2: The effects kit

Pure building blocks with caps; nothing in the game uses them yet.

**Files:**
- Create: `client/src/feel/fx.ts`, `client/src/render/fx/pool.ts`, `particles.ts`, `decals.ts`, `textures.ts`, `flares.ts`, `trails.ts`, `kit.ts`, `recipes.ts`
- Test: `client/src/render/fx/pool.test.ts`, `particles.test.ts`, `decals.test.ts`, `trails.test.ts`, `kit.test.ts`

**Interfaces:**
- Produces:
  - `FX_IDS`, `type FxId` (`feel/fx.ts`).
  - `CappedList<T>(capacity, drop)` with `items`, `add`, `retain`.
  - `ParticleField(capacity, blending)` with `points`, `spawn(p: Particle, time)`, `alive(time)`, `update(time, pixelsPerMetre)`; `particleAt(p, age)`; `GLOW_PARTICLES = 1000`, `DUST_PARTICLES = 1000`.
  - `decalGeometry(area)`; `Decal` (implements `Mark`) with `gone`, `place`, `fill`, `flash`, `setOpacity`, `remove`; `Decals(scene, heightAt, capacity = DECAL_CAP)` with `add(area, x, z, facing, style, life = Infinity)`, `count`, `update(dt)`; `DECAL_CAP = 64`; `DecalStyle { color, opacity, outlineOnly }`.
  - `fxTexture(id: TextureId)`.
  - `Flares(scene, capacity = FLARE_CAP)` with `sprite(spec, x, y, z)`, `beam(color, radius, height, life, x, y, z)`, `update(dt)`; `FLARE_CAP = 160`.
  - `Ribbon` (`push`, `release`), `Trails(scene)` with `add(color, width, opacity)`, `update(dt, camera)`, `count`.
  - `EmitAt { x, z, facing, area?, radius? }`, `Mark`, `FxOutput { play, mark }`, `FxKit(scene, heightAt)` with `time`, `glow`, `dust`, `decals`, `flares`, `trails`, `play(id, at)`, `fallback(at)`, `mark(..)`, `update(dt, camera, viewportHeight)`.
  - `Piece`, `RECIPES: Record<FxId, readonly Piece[]>`, `FALLBACK`.

- [ ] **Step 1: Write the failing tests**

`client/src/render/fx/pool.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { CappedList } from "./pool";

describe("CappedList", () => {
  it("drops the oldest when full", () => {
    const dropped: number[] = [];
    const list = new CappedList<number>(3, (n) => dropped.push(n));
    for (let i = 1; i <= 5; i++) list.add(i);
    expect(list.items).toEqual([3, 4, 5]);
    expect(dropped).toEqual([1, 2]);
  });

  it("drops what retain turns down and keeps the order of the rest", () => {
    const dropped: number[] = [];
    const list = new CappedList<number>(5, (n) => dropped.push(n));
    for (let i = 1; i <= 5; i++) list.add(i);
    list.retain((n) => n % 2 === 1);
    expect(list.items).toEqual([1, 3, 5]);
    expect(dropped).toEqual([2, 4]);
  });
});
```

`client/src/render/fx/particles.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { DUST_PARTICLES, GLOW_PARTICLES, type Particle, ParticleField, particleAt } from "./particles";

const particle = (over: Partial<Particle> = {}): Particle => ({
  x: 0, y: 1, z: 0, vx: 1, vy: 2, vz: 0, gravity: 10, life: 1, size0: 0.2, size1: 0.1, color: 0xffffff, alpha: 1, ...over,
});

describe("particleAt", () => {
  it("moves along its velocity and falls", () => {
    expect(particleAt(particle(), 0.5)).toEqual({ x: 0.5, y: 0.75, z: 0 });
  });
});

describe("ParticleField", () => {
  it("never holds more than its capacity, reusing the oldest slots", () => {
    const field = new ParticleField(100, THREE.AdditiveBlending);
    for (let i = 0; i < 250; i++) field.spawn(particle(), 0);
    expect(field.alive(0.1)).toBe(100);
  });

  it("lets a particle go when its life is over", () => {
    const field = new ParticleField(10, THREE.NormalBlending);
    field.spawn(particle({ life: 0.5 }), 2);
    expect(field.alive(2.4)).toBe(1);
    expect(field.alive(2.6)).toBe(0);
  });

  it("caps glow and dust at 2,000 particles together", () => {
    expect(GLOW_PARTICLES + DUST_PARTICLES).toBe(2000);
  });
});
```

`client/src/render/fx/decals.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { Area } from "../../protocol/Area";
import { DECAL_CAP, Decals, decalGeometry } from "./decals";

const CIRCLE: Area = { type: "Circle", radius: 2 };
const STYLE = { color: 0xff0000, opacity: 0.8, outlineOnly: false };

function vertices(area: Area) {
  const g = decalGeometry(area);
  const pos = g.getAttribute("position");
  const fill = g.getAttribute("fill");
  const edge = g.getAttribute("edge");
  return Array.from({ length: pos.count }, (_, i) => ({ x: pos.getX(i), z: pos.getZ(i), fill: fill.getX(i), edge: edge.getX(i) }));
}

describe("decalGeometry", () => {
  it("fills an arc from the maker out and measures each point's way to the outline", () => {
    const vs = vertices({ type: "Arc", range: 3, half_angle: 0.9 });
    for (const v of vs) {
      expect(v.fill).toBeCloseTo(Math.hypot(v.x, v.z) / 3, 5);
      expect(v.edge).toBeGreaterThanOrEqual(-1e-6);
      expect(Math.abs(Math.atan2(v.x, v.z))).toBeLessThanOrEqual(0.9 + 1e-6);
    }
    const middle = vs.find((v) => Math.abs(v.x) < 1e-6 && Math.abs(v.z - 1.5) < 1e-6)!;
    expect(middle.edge).toBeCloseTo(Math.min(1.5, 1.5 * Math.sin(0.9)), 5);
    expect(vs.filter((v) => v.fill === 1).every((v) => Math.abs(v.edge) < 1e-6)).toBe(true);
  });

  it("lays a line out along +Z from the maker", () => {
    const vs = vertices({ type: "Line", length: 5, width: 1.5 });
    expect(Math.max(...vs.map((v) => v.z))).toBeCloseTo(5);
    expect(Math.max(...vs.map((v) => Math.abs(v.x)))).toBeCloseTo(0.75);
    const middle = vs.find((v) => Math.abs(v.x) < 1e-6 && Math.abs(v.z - 2.5) < 1e-6)!;
    expect(middle.fill).toBeCloseTo(0.5);
    expect(middle.edge).toBeCloseTo(0.75);
  });

  it("rings a circle all the way round", () => {
    const vs = vertices({ type: "Circle", radius: 4 });
    for (const v of vs) expect(v.edge).toBeCloseTo(4 - Math.hypot(v.x, v.z), 5);
    expect(vs.some((v) => v.z < -3.9)).toBe(true);
  });
});

describe("Decals", () => {
  it(`keeps at most ${DECAL_CAP}, dropping the oldest from the scene`, () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    const first = decals.add(CIRCLE, 0, 0, 0, STYLE);
    for (let i = 0; i < 70; i++) decals.add(CIRCLE, 0, 0, 0, STYLE);
    expect(decals.count).toBe(DECAL_CAP);
    expect(scene.children).toHaveLength(DECAL_CAP);
    expect(first.gone).toBe(true);
  });

  it("fades a decal with a life and then takes it away", () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    const d = decals.add(CIRCLE, 0, 0, 0, STYLE, 0.5);
    decals.update(0.25);
    expect(d.mesh.material.uniforms.uOpacity!.value).toBeCloseTo(0.4);
    decals.update(0.3);
    expect(decals.count).toBe(0);
    expect(scene.children).toHaveLength(0);
  });

  it("takes away a decal its owner removed", () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    decals.add(CIRCLE, 0, 0, 0, STYLE).remove();
    decals.update(0.016);
    expect(decals.count).toBe(0);
  });

  it("drapes over the ground wherever it is placed", () => {
    const scene = new THREE.Scene();
    // Ground rising 0.1 m for every metre east.
    const decals = new Decals(scene, (x) => x * 0.1);
    const d = decals.add({ type: "Line", length: 4, width: 1 }, 10, 0, Math.PI / 2);
    const pos = d.mesh.geometry.getAttribute("position");
    d.mesh.updateMatrixWorld();
    for (let i = 0; i < pos.count; i++) {
      const world = new THREE.Vector3(pos.getX(i), pos.getY(i), pos.getZ(i)).applyMatrix4(d.mesh.matrixWorld);
      expect(world.y).toBeCloseTo(world.x * 0.1 + 0.05, 4);
    }
  });
});
```

`client/src/render/fx/trails.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { Trails } from "./trails";

describe("Trails", () => {
  it("draws a ribbon through the points it is given and fades it once released", () => {
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera();
    camera.position.set(0, 10, -10);
    const trails = new Trails(scene);
    const ribbon = trails.add(0xffffff, 0.2, 0.5);
    for (let z = 0; z < 3; z++) ribbon.push(new THREE.Vector3(0, 1, z));
    trails.update(0.016, camera);
    expect(ribbon.mesh.geometry.drawRange.count).toBe(12);
    ribbon.release();
    trails.update(0.3, camera);
    expect(trails.count).toBe(0);
    expect(scene.children).toHaveLength(0);
  });
});
```

`client/src/render/fx/kit.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { FxId } from "../../feel/fx";
import { FxKit } from "./kit";

describe("FxKit", () => {
  it("spawns a recipe's particles where it is played", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("hit-blade", { x: 1, z: 2, facing: 0 });
    expect(kit.glow.alive(kit.time)).toBe(10);
  });

  it("falls back to the shared ring for an effect it does not know", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("no-such-effect" as FxId, { x: 0, z: 0, facing: 0 });
    expect(kit.decals.count).toBe(1);
  });

  it("lets every piece go in time", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("hit-blade", { x: 0, z: 0, facing: 0 });
    kit.fallback({ x: 0, z: 0, facing: 0 });
    for (let i = 0; i < 120; i++) kit.update(1 / 60, new THREE.PerspectiveCamera(), 800);
    expect(kit.glow.alive(kit.time)).toBe(0);
    expect(kit.decals.count).toBe(0);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/fx`
Expected: FAIL — modules not found.

- [ ] **Step 3: The effect names**

`client/src/feel/fx.ts`:

```ts
/** Every effect the cue tables can name; render/fx/recipes.ts says what each one looks like. */
export const FX_IDS = [
  // Swings and hits
  "swipe",
  "hit-blade",
  "hit-heavy",
  "hit-blunt",
  "hit-claw",
  "hit-block",
  "hit-pierce",
  "shield-flash",
  "block-raise",
  // Moving fast
  "dodge-dust",
  "dash-dust",
  // Class skills
  "whirlwind",
  "spin",
  "leap-crater",
  "war-cry",
  "dash-stab",
  "smoke",
  "power-shot",
  "trap-set",
  "trap-snap",
  "turret-pop",
  "field-repair",
  "blink",
  "frost-ring",
  "frost-hit",
  "bloom",
  // Monster specials
  "chill-ring",
  "slam",
  "stomp",
  "dark-whirl",
  // Projectiles
  "fire-explosion",
  "bomb-explosion",
  "roots-burst",
  "muzzle-smoke",
  "muzzle-flash",
  "arcane-flick",
  "fire-flick",
  "impact-arrow",
  "impact-pellet",
  "impact-arcane",
  "impact-fire",
  "impact-thorn",
  "impact-knife",
  // Life
  "heal",
  "level-up",
  "respawn",
  // Given off by statuses, one particle at a time
  "shimmer",
  "ember",
  "flake",
  "mote",
] as const;

export type FxId = (typeof FX_IDS)[number];
```

- [ ] **Step 4: The pool**

`client/src/render/fx/pool.ts`:

```ts
/** Live items under a fixed cap: adding to a full list first drops the oldest. */
export class CappedList<T> {
  readonly items: T[] = [];
  private capacity: number;
  private drop: (item: T) => void;

  constructor(capacity: number, drop: (item: T) => void) {
    this.capacity = capacity;
    this.drop = drop;
  }

  add(item: T): void {
    while (this.items.length >= this.capacity) this.drop(this.items.shift()!);
    this.items.push(item);
  }

  /** Drops every item `keep` turns down. */
  retain(keep: (item: T) => boolean): void {
    let n = 0;
    for (const item of this.items) {
      if (keep(item)) this.items[n++] = item;
      else this.drop(item);
    }
    this.items.length = n;
  }
}
```

- [ ] **Step 5: GPU particles**

`client/src/render/fx/particles.ts`:

```ts
import * as THREE from "three";

/** At most this many particles glow (added light) and this many drift as dust or smoke: 2,000 together. */
export const GLOW_PARTICLES = 1000;
export const DUST_PARTICLES = 1000;

export interface Particle {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  /** Downward pull in m/s²; negative floats up. */
  gravity: number;
  /** Seconds it lives. */
  life: number;
  /** Size in metres at birth and at death. */
  size0: number;
  size1: number;
  color: number;
  /** Opacity at birth; it fades to nothing over its life. */
  alpha: number;
}

/** Where a particle is `age` seconds after its birth: what the vertex shader draws. */
export function particleAt(p: Particle, age: number): { x: number; y: number; z: number } {
  return { x: p.x + p.vx * age, y: p.y + p.vy * age - 0.5 * p.gravity * age * age, z: p.z + p.vz * age };
}

const VERTEX = /* glsl */ `
uniform float uTime;
uniform float uPixels;
attribute vec3 velocity;
attribute vec4 timing; // born, life, gravity, alpha
attribute vec2 sizes;
attribute vec3 tint;
varying vec3 vColor;
varying float vAlpha;
void main() {
  float age = uTime - timing.x;
  float k = age / timing.y;
  if (age < 0.0 || k >= 1.0) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    gl_PointSize = 0.0;
    vAlpha = 0.0;
    return;
  }
  vec3 p = position + velocity * age + vec3(0.0, -0.5 * timing.z * age * age, 0.0);
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_Position = projectionMatrix * mv;
  gl_PointSize = mix(sizes.x, sizes.y, k) * uPixels / max(0.1, -mv.z);
  vColor = tint;
  vAlpha = timing.w * (1.0 - k);
}`;

const FRAGMENT = /* glsl */ `
varying vec3 vColor;
varying float vAlpha;
void main() {
  float r = length(gl_PointCoord - 0.5) * 2.0;
  if (r > 1.0) discard;
  gl_FragColor = vec4(vColor, vAlpha * (1.0 - r * r));
}`;

/**
 * Particles moved by the GPU: each slot holds where and when a particle was born and how it
 * moves, and the vertex shader works out where it is now. A full field reuses its oldest slot.
 */
export class ParticleField {
  readonly points: THREE.Points;
  readonly capacity: number;
  private next = 0;
  private dirty = false;
  private position: THREE.BufferAttribute;
  private velocity: THREE.BufferAttribute;
  private timing: THREE.BufferAttribute;
  private sizes: THREE.BufferAttribute;
  private tint: THREE.BufferAttribute;
  private uniforms = { uTime: { value: 0 }, uPixels: { value: 800 } };
  private color = new THREE.Color();

  constructor(capacity: number, blending: THREE.Blending) {
    this.capacity = capacity;
    const geometry = new THREE.BufferGeometry();
    const attribute = (name: string, size: number) => {
      const a = new THREE.BufferAttribute(new Float32Array(capacity * size), size);
      a.setUsage(THREE.DynamicDrawUsage);
      geometry.setAttribute(name, a);
      return a;
    };
    this.position = attribute("position", 3);
    this.velocity = attribute("velocity", 3);
    this.timing = attribute("timing", 4);
    this.sizes = attribute("sizes", 2);
    this.tint = attribute("tint", 3);
    // Every slot starts long dead.
    for (let i = 0; i < capacity; i++) this.timing.setXYZW(i, -1e9, 1, 0, 0);
    const material = new THREE.ShaderMaterial({
      uniforms: this.uniforms,
      vertexShader: VERTEX,
      fragmentShader: FRAGMENT,
      transparent: true,
      depthWrite: false,
      blending,
    });
    this.points = new THREE.Points(geometry, material);
    // The shader moves the particles; the geometry's bounds mean nothing.
    this.points.frustumCulled = false;
  }

  spawn(p: Particle, time: number): void {
    const i = this.next;
    this.next = (this.next + 1) % this.capacity;
    this.color.setHex(p.color);
    this.position.setXYZ(i, p.x, p.y, p.z);
    this.velocity.setXYZ(i, p.vx, p.vy, p.vz);
    this.timing.setXYZW(i, time, p.life, p.gravity, p.alpha);
    this.sizes.setXY(i, p.size0, p.size1);
    this.tint.setXYZ(i, this.color.r, this.color.g, this.color.b);
    this.dirty = true;
  }

  /** How many particles are still alive at `time`. */
  alive(time: number): number {
    let n = 0;
    for (let i = 0; i < this.capacity; i++) {
      const age = time - this.timing.getX(i);
      if (age >= 0 && age < this.timing.getY(i)) n += 1;
    }
    return n;
  }

  update(time: number, pixelsPerMetre: number): void {
    this.uniforms.uTime.value = time;
    this.uniforms.uPixels.value = pixelsPerMetre;
    if (!this.dirty) return;
    for (const a of [this.position, this.velocity, this.timing, this.sizes, this.tint]) a.needsUpdate = true;
    this.dirty = false;
  }
}
```

- [ ] **Step 6: Ground decals**

`client/src/render/fx/decals.ts`:

```ts
import * as THREE from "three";
import type { Area } from "../../protocol/Area";
import { CappedList } from "./pool";

/** At most this many marks on the ground at once; a new one past it replaces the oldest. */
export const DECAL_CAP = 64;
/** Decals float this far above the ground so it never hides them. */
const LIFT = 0.05;

export interface DecalStyle {
  color: number;
  /** Opacity at full strength. */
  opacity: number;
  /** Only the outline, for the player's own telegraph. */
  outlineOnly: boolean;
}

/**
 * A flat mesh of `area` on y = 0, its maker at the origin facing +Z. Each vertex carries `fill`
 * (0 at the maker, 1 at the far edge) and `edge` (metres to the outline).
 */
export function decalGeometry(area: Area): THREE.BufferGeometry {
  const positions: number[] = [];
  const fill: number[] = [];
  const edge: number[] = [];
  let rows: number;
  let cols: number;
  if (area.type === "Line") {
    rows = 10;
    cols = 4;
    for (let i = 0; i <= rows; i++) {
      for (let j = 0; j <= cols; j++) {
        const z = (area.length * i) / rows;
        const x = -area.width / 2 + (area.width * j) / cols;
        positions.push(x, 0, z);
        fill.push(i / rows);
        edge.push(Math.min(area.width / 2 - Math.abs(x), area.length - z, z));
      }
    }
  } else {
    const radius = area.type === "Arc" ? area.range : area.radius;
    const half = area.type === "Arc" ? area.half_angle : Math.PI;
    rows = 8;
    cols = area.type === "Arc" ? 24 : 48;
    for (let i = 0; i <= rows; i++) {
      for (let j = 0; j <= cols; j++) {
        const r = (radius * i) / rows;
        const a = -half + (2 * half * j) / cols;
        positions.push(r * Math.sin(a), 0, r * Math.cos(a));
        fill.push(i / rows);
        // An arc's straight sides are outline too; a circle has none.
        const side = area.type === "Arc" ? r * Math.sin(Math.min(Math.PI / 2, half - Math.abs(a))) : Number.POSITIVE_INFINITY;
        edge.push(Math.min(radius - r, side));
      }
    }
  }
  const index: number[] = [];
  for (let i = 0; i < rows; i++) {
    for (let j = 0; j < cols; j++) {
      const a = i * (cols + 1) + j;
      const b = a + cols + 1;
      index.push(a, b, a + 1, a + 1, b, b + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute("fill", new THREE.Float32BufferAttribute(fill, 1));
  geometry.setAttribute("edge", new THREE.Float32BufferAttribute(edge, 1));
  geometry.setIndex(index);
  return geometry;
}

const VERTEX = /* glsl */ `
attribute float fill;
attribute float edge;
varying float vFill;
varying float vEdge;
void main() {
  vFill = fill;
  vEdge = edge;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

// Fills from the far edge in toward the maker as uProgress goes 0 to 1; uFlash washes it white.
const FRAGMENT = /* glsl */ `
uniform vec3 uColor;
uniform float uProgress;
uniform float uOpacity;
uniform float uFlash;
uniform float uOutlineOnly;
varying float vFill;
varying float vEdge;
void main() {
  float outline = 1.0 - smoothstep(0.05, 0.12, vEdge);
  float filled = step(1.0 - uProgress, vFill) * (1.0 - uOutlineOnly);
  float wash = 0.12 * (1.0 - uOutlineOnly);
  float alpha = max(outline * 0.9, filled * 0.45 + wash);
  vec3 color = mix(uColor, vec3(1.0), uFlash * 0.7);
  gl_FragColor = vec4(color, min(1.0, alpha + uFlash * 0.4) * uOpacity);
}`;

type Uniforms = {
  uColor: { value: THREE.Color };
  uProgress: { value: number };
  uOpacity: { value: number };
  uFlash: { value: number };
  uOutlineOnly: { value: number };
};

/** One mark on the ground, draped over the terrain wherever it is placed. */
export class Decal {
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial & { uniforms: Uniforms }>;
  /** Seconds it lasts, fading out; Infinity while its owner decides. */
  readonly life: number;
  age = 0;
  /** Taken off the ground: removed by its owner or pushed out of a full pool. */
  gone = false;
  private opacity: number;
  private flat: Float32Array;
  private heightAt: (x: number, z: number) => number;

  constructor(area: Area, style: DecalStyle, life: number, heightAt: (x: number, z: number) => number) {
    const geometry = decalGeometry(area);
    const pos = geometry.getAttribute("position");
    this.flat = new Float32Array(pos.count * 2);
    for (let i = 0; i < pos.count; i++) {
      this.flat[i * 2] = pos.getX(i);
      this.flat[i * 2 + 1] = pos.getZ(i);
    }
    const uniforms: Uniforms = {
      uColor: { value: new THREE.Color(style.color) },
      uProgress: { value: 0 },
      uOpacity: { value: style.opacity },
      uFlash: { value: 0 },
      uOutlineOnly: { value: style.outlineOnly ? 1 : 0 },
    };
    const material = new THREE.ShaderMaterial({
      uniforms,
      vertexShader: VERTEX,
      fragmentShader: FRAGMENT,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -4,
    }) as THREE.ShaderMaterial & { uniforms: Uniforms };
    this.mesh = new THREE.Mesh(geometry, material);
    this.life = life;
    this.opacity = style.opacity;
    this.heightAt = heightAt;
  }

  /** Puts the mark at (x, z) turned to `facing`, and lays it over the ground there. */
  place(x: number, z: number, facing: number): void {
    const ground = this.heightAt(x, z);
    this.mesh.position.set(x, ground, z);
    this.mesh.rotation.y = facing;
    const cos = Math.cos(facing);
    const sin = Math.sin(facing);
    const pos = this.mesh.geometry.getAttribute("position");
    for (let i = 0; i < pos.count; i++) {
      const lx = this.flat[i * 2]!;
      const lz = this.flat[i * 2 + 1]!;
      pos.setY(i, this.heightAt(x + lx * cos + lz * sin, z - lx * sin + lz * cos) - ground + LIFT);
    }
    pos.needsUpdate = true;
  }

  fill(progress: number): void {
    this.mesh.material.uniforms.uProgress.value = progress;
  }

  flash(level: number): void {
    this.mesh.material.uniforms.uFlash.value = level;
  }

  /** Strength from 0 to 1 of the style's opacity. */
  setOpacity(strength: number): void {
    this.mesh.material.uniforms.uOpacity.value = this.opacity * strength;
  }

  remove(): void {
    this.gone = true;
  }
}

/** Every mark on the ground, at most `capacity` of them. */
export class Decals {
  private list: CappedList<Decal>;
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number, capacity = DECAL_CAP) {
    this.scene = scene;
    this.heightAt = heightAt;
    this.list = new CappedList(capacity, (d) => {
      d.gone = true;
      scene.remove(d.mesh);
      d.mesh.geometry.dispose();
      d.mesh.material.dispose();
    });
  }

  add(area: Area, x: number, z: number, facing: number, style: DecalStyle, life = Number.POSITIVE_INFINITY): Decal {
    const decal = new Decal(area, style, life, this.heightAt);
    decal.place(x, z, facing);
    this.scene.add(decal.mesh);
    this.list.add(decal);
    return decal;
  }

  get count(): number {
    return this.list.items.length;
  }

  update(dt: number): void {
    for (const d of this.list.items) {
      if (!Number.isFinite(d.life)) continue;
      d.age += dt;
      d.setOpacity(Math.max(0, 1 - d.age / d.life));
    }
    this.list.retain((d) => !d.gone && d.age < d.life);
  }
}
```

- [ ] **Step 7: Canvas textures, sprites and light columns**

`client/src/render/fx/textures.ts`:

```ts
import * as THREE from "three";

export type TextureId = "glow" | "puff" | "spark" | "star" | "ring" | "shield" | "petal" | "flake" | "beam";

const SIZE = 64;
const made = new Map<TextureId, THREE.Texture>();

function radial(g: CanvasRenderingContext2D, s: number, stops: [number, string][]): void {
  const gradient = g.createRadialGradient(s / 2, s / 2, 0, s / 2, s / 2, s / 2);
  for (const [at, color] of stops) gradient.addColorStop(at, color);
  g.fillStyle = gradient;
  g.fillRect(0, 0, s, s);
}

/** White shapes; a material's colour tints them. */
const DRAW: Record<TextureId, (g: CanvasRenderingContext2D, s: number) => void> = {
  glow: (g, s) => radial(g, s, [[0, "rgba(255,255,255,1)"], [0.35, "rgba(255,255,255,0.6)"], [1, "rgba(255,255,255,0)"]]),
  puff: (g, s) => radial(g, s, [[0, "rgba(255,255,255,0.9)"], [0.6, "rgba(255,255,255,0.35)"], [1, "rgba(255,255,255,0)"]]),
  spark: (g, s) => {
    radial(g, s, [[0, "rgba(255,255,255,1)"], [0.2, "rgba(255,255,255,0.4)"], [0.5, "rgba(255,255,255,0)"]]);
    g.fillStyle = "white";
    g.fillRect(s / 2 - 1, 4, 2, s - 8);
    g.fillRect(4, s / 2 - 1, s - 8, 2);
  },
  star: (g, s) => {
    g.fillStyle = "white";
    g.beginPath();
    for (let i = 0; i < 10; i++) {
      const r = (i % 2 === 0 ? 0.45 : 0.2) * s;
      const a = (i * Math.PI) / 5 - Math.PI / 2;
      g.lineTo(s / 2 + Math.cos(a) * r, s / 2 + Math.sin(a) * r);
    }
    g.closePath();
    g.fill();
  },
  ring: (g, s) => {
    g.strokeStyle = "white";
    g.lineWidth = s * 0.08;
    g.beginPath();
    g.arc(s / 2, s / 2, s * 0.4, 0, Math.PI * 2);
    g.stroke();
  },
  shield: (g, s) => {
    g.beginPath();
    g.moveTo(s * 0.2, s * 0.15);
    g.lineTo(s * 0.8, s * 0.15);
    g.lineTo(s * 0.8, s * 0.5);
    g.quadraticCurveTo(s * 0.8, s * 0.8, s * 0.5, s * 0.92);
    g.quadraticCurveTo(s * 0.2, s * 0.8, s * 0.2, s * 0.5);
    g.closePath();
    g.fillStyle = "rgba(255,255,255,0.35)";
    g.fill();
    g.strokeStyle = "white";
    g.lineWidth = s * 0.06;
    g.stroke();
  },
  petal: (g, s) => {
    g.fillStyle = "white";
    g.beginPath();
    g.ellipse(s / 2, s / 2, s * 0.18, s * 0.38, 0.5, 0, Math.PI * 2);
    g.fill();
  },
  flake: (g, s) => {
    g.strokeStyle = "white";
    g.lineWidth = s * 0.05;
    for (let k = 0; k < 3; k++) {
      const a = (k * Math.PI) / 3;
      g.beginPath();
      g.moveTo(s / 2 - Math.cos(a) * s * 0.4, s / 2 - Math.sin(a) * s * 0.4);
      g.lineTo(s / 2 + Math.cos(a) * s * 0.4, s / 2 + Math.sin(a) * s * 0.4);
      g.stroke();
    }
  },
  // Opaque at the bottom, clear at the top: a column of light.
  beam: (g, s) => {
    const gradient = g.createLinearGradient(0, s, 0, 0);
    gradient.addColorStop(0, "rgba(255,255,255,0.9)");
    gradient.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = gradient;
    g.fillRect(0, 0, s, s);
  },
};

/** A small white texture, drawn on a canvas the first time it is asked for. */
export function fxTexture(id: TextureId): THREE.Texture {
  let texture = made.get(id);
  if (!texture) {
    const canvas = document.createElement("canvas");
    canvas.width = SIZE;
    canvas.height = SIZE;
    DRAW[id](canvas.getContext("2d")!, SIZE);
    texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    made.set(id, texture);
  }
  return texture;
}
```

`client/src/render/fx/flares.ts`:

```ts
import * as THREE from "three";
import { CappedList } from "./pool";
import { type TextureId, fxTexture } from "./textures";

/** At most this many sprites and light columns at once. */
export const FLARE_CAP = 160;

export interface FlareSpec {
  texture: TextureId;
  color: number;
  /** Size in metres at birth and at death. */
  size: readonly [number, number];
  life: number;
  /** Metres per second it rises. */
  rise: number;
  /** Radians per second it turns. */
  spin: number;
  additive: boolean;
}

interface Flare {
  object: THREE.Sprite | THREE.Mesh;
  material: THREE.SpriteMaterial | THREE.MeshBasicMaterial;
  age: number;
  life: number;
  size: readonly [number, number];
  rise: number;
  spin: number;
  beam: boolean;
}

let beamGeometry: THREE.CylinderGeometry | null = null;

/** Short-lived camera-facing sprites and columns of light. */
export class Flares {
  private list: CappedList<Flare>;
  private scene: THREE.Scene;

  constructor(scene: THREE.Scene, capacity = FLARE_CAP) {
    this.scene = scene;
    this.list = new CappedList(capacity, (f) => {
      scene.remove(f.object);
      f.material.dispose();
    });
  }

  sprite(spec: FlareSpec, x: number, y: number, z: number): void {
    const material = new THREE.SpriteMaterial({
      map: fxTexture(spec.texture),
      color: spec.color,
      transparent: true,
      depthWrite: false,
      blending: spec.additive ? THREE.AdditiveBlending : THREE.NormalBlending,
    });
    const sprite = new THREE.Sprite(material);
    sprite.position.set(x, y, z);
    sprite.scale.setScalar(spec.size[0]);
    this.scene.add(sprite);
    this.list.add({ object: sprite, material, age: 0, life: spec.life, size: spec.size, rise: spec.rise, spin: spec.spin, beam: false });
  }

  /** A column of light `height` metres tall standing on (x, y, z). */
  beam(color: number, radius: number, height: number, life: number, x: number, y: number, z: number): void {
    beamGeometry ??= new THREE.CylinderGeometry(1, 1, 1, 20, 1, true).translate(0, 0.5, 0);
    const material = new THREE.MeshBasicMaterial({
      map: fxTexture("beam"),
      color,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
    });
    const mesh = new THREE.Mesh(beamGeometry, material);
    mesh.position.set(x, y, z);
    mesh.scale.set(0.01, height, 0.01);
    this.scene.add(mesh);
    this.list.add({ object: mesh, material, age: 0, life, size: [radius, radius], rise: 0, spin: 0, beam: true });
  }

  update(dt: number): void {
    for (const f of this.list.items) {
      f.age += dt;
      const k = Math.min(1, f.age / f.life);
      if (f.beam) {
        // Widens in quickly, holds, then fades over its second half.
        const width = f.size[0] * Math.min(1, k / 0.15);
        f.object.scale.x = width;
        f.object.scale.z = width;
        f.material.opacity = 1 - Math.max(0, (k - 0.5) / 0.5);
      } else {
        f.object.scale.setScalar(f.size[0] + (f.size[1] - f.size[0]) * k);
        f.object.position.y += f.rise * dt;
        (f.material as THREE.SpriteMaterial).rotation += f.spin * dt;
        f.material.opacity = 1 - k;
      }
    }
    this.list.retain((f) => f.age < f.life);
  }
}
```

- [ ] **Step 8: Ribbon trails**

`client/src/render/fx/trails.ts`:

```ts
import * as THREE from "three";

/** Positions a ribbon remembers. */
const POINTS = 12;
/** Seconds a ribbon whose projectile has ended takes to fade. */
const FADE = 0.25;

/** A ribbon drawn through a projectile's recent positions, turned to face the camera. */
export class Ribbon {
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Seconds of fading left once released; null while its shot flies. */
  fading: number | null = null;
  private points: THREE.Vector3[] = [];
  private position: THREE.BufferAttribute;
  private color: THREE.BufferAttribute;
  private width: number;
  private opacity: number;
  private rgb: THREE.Color;
  private tangent = new THREE.Vector3();
  private toEye = new THREE.Vector3();
  private side = new THREE.Vector3();

  constructor(color: number, width: number, opacity: number) {
    this.width = width;
    this.opacity = opacity;
    this.rgb = new THREE.Color(color);
    const geometry = new THREE.BufferGeometry();
    this.position = new THREE.BufferAttribute(new Float32Array(POINTS * 2 * 3), 3);
    this.color = new THREE.BufferAttribute(new Float32Array(POINTS * 2 * 4), 4);
    this.position.setUsage(THREE.DynamicDrawUsage);
    this.color.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute("position", this.position);
    geometry.setAttribute("color", this.color);
    const index: number[] = [];
    for (let i = 0; i < POINTS - 1; i++) {
      const a = i * 2;
      index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }
    geometry.setIndex(index);
    geometry.setDrawRange(0, 0);
    const material = new THREE.MeshBasicMaterial({
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
    });
    this.mesh = new THREE.Mesh(geometry, material);
    this.mesh.frustumCulled = false;
  }

  /** The projectile's newest position. */
  push(p: THREE.Vector3): void {
    if (this.fading !== null) return;
    this.points.unshift(p.clone());
    if (this.points.length > POINTS) this.points.pop();
  }

  /** Its projectile ended: fade out. */
  release(): void {
    this.fading ??= FADE;
  }

  /** Rebuilds the ribbon to face `eye`; false once it has faded away. */
  update(dt: number, eye: THREE.Vector3): boolean {
    if (this.fading !== null) {
      this.fading -= dt;
      if (this.fading <= 0) return false;
    }
    const fade = this.fading === null ? 1 : this.fading / FADE;
    const n = this.points.length;
    for (let i = 0; i < n; i++) {
      const p = this.points[i]!;
      this.tangent.subVectors(this.points[Math.max(0, i - 1)]!, this.points[Math.min(n - 1, i + 1)]!);
      this.toEye.subVectors(eye, p);
      // 1 at the head, 0 at the tail: the ribbon narrows and fades behind the shot.
      const k = n > 1 ? 1 - i / (n - 1) : 1;
      this.side.crossVectors(this.tangent, this.toEye).normalize().multiplyScalar((this.width / 2) * (0.3 + 0.7 * k));
      this.position.setXYZ(i * 2, p.x + this.side.x, p.y + this.side.y, p.z + this.side.z);
      this.position.setXYZ(i * 2 + 1, p.x - this.side.x, p.y - this.side.y, p.z - this.side.z);
      const alpha = this.opacity * k * fade;
      this.color.setXYZW(i * 2, this.rgb.r, this.rgb.g, this.rgb.b, alpha);
      this.color.setXYZW(i * 2 + 1, this.rgb.r, this.rgb.g, this.rgb.b, alpha);
    }
    this.position.needsUpdate = true;
    this.color.needsUpdate = true;
    this.mesh.geometry.setDrawRange(0, Math.max(0, n - 1) * 6);
    return true;
  }

  dispose(): void {
    this.mesh.geometry.dispose();
    this.mesh.material.dispose();
  }
}

/** Every ribbon in the scene. */
export class Trails {
  private scene: THREE.Scene;
  private list: Ribbon[] = [];

  constructor(scene: THREE.Scene) {
    this.scene = scene;
  }

  add(color: number, width: number, opacity: number): Ribbon {
    const ribbon = new Ribbon(color, width, opacity);
    this.scene.add(ribbon.mesh);
    this.list.push(ribbon);
    return ribbon;
  }

  get count(): number {
    return this.list.length;
  }

  update(dt: number, camera: THREE.Camera): void {
    this.list = this.list.filter((ribbon) => {
      if (ribbon.update(dt, camera.position)) return true;
      this.scene.remove(ribbon.mesh);
      ribbon.dispose();
      return false;
    });
  }
}
```

- [ ] **Step 9: Recipes and the kit**

`client/src/render/fx/recipes.ts` (the full table; Task 3's cue tables name these):

```ts
import type { FxId } from "../../feel/fx";
import type { TextureId } from "./textures";

export type Range = readonly [number, number];

/**
 * One part of an effect. `particles` shapes: `ball` bursts every way from the centre, `ring`
 * starts on a circle and flies out, `swirl` starts on a circle and flies round it, `cone` sprays
 * the way the effect faces, `column` rises from a disc.
 */
export type Piece =
  | {
      type: "particles";
      field: "glow" | "dust";
      shape: "ball" | "ring" | "swirl" | "cone" | "column";
      count: number;
      color: number;
      /** Metres from the centre they start at, or the move's own radius. */
      radius: number | "area";
      /** Speed outward (or round, for a swirl), m/s. */
      speed: Range;
      /** Upward speed, m/s. */
      up: Range;
      gravity: number;
      life: Range;
      size: Range;
      /** Metres above the ground they start at. */
      height: number;
      alpha: number;
      /** Metres ahead (along the facing) the effect is centred. */
      forward: number;
    }
  | {
      type: "sprite";
      texture: TextureId;
      color: number;
      count: number;
      /** Metres around the centre the sprites scatter. */
      spread: number;
      size: Range;
      life: number;
      height: number;
      rise: number;
      spin: number;
      forward: number;
      additive: boolean;
    }
  | {
      /** A short-lived ground mark: the move's own area, or a disc. */
      type: "flash";
      shape: "area" | "ring";
      color: number;
      life: number;
      radius: number | "area";
      opacity: number;
    }
  | { type: "beam"; color: number; radius: number; height: number; life: number };

type Particles = Extract<Piece, { type: "particles" }>;
type Sprite = Extract<Piece, { type: "sprite" }>;
type Flash = Extract<Piece, { type: "flash" }>;

const GLOW: Omit<Particles, "shape" | "count" | "color"> = {
  type: "particles",
  field: "glow",
  radius: 0,
  speed: [2, 5],
  up: [0.5, 2],
  gravity: 6,
  life: [0.25, 0.45],
  size: [0.18, 0.04],
  height: 1.1,
  alpha: 1,
  forward: 0,
};
const DUST: Omit<Particles, "shape" | "count" | "color"> = {
  ...GLOW,
  field: "dust",
  speed: [1, 3],
  up: [0.2, 1],
  gravity: 2,
  life: [0.4, 0.7],
  size: [0.4, 1],
  height: 0.15,
  alpha: 0.55,
};
const glow = (shape: Particles["shape"], count: number, color: number, o: Partial<Particles> = {}): Particles => ({
  ...GLOW,
  shape,
  count,
  color,
  ...o,
});
const dust = (shape: Particles["shape"], count: number, color: number, o: Partial<Particles> = {}): Particles => ({
  ...DUST,
  shape,
  count,
  color,
  ...o,
});
const sprite = (texture: TextureId, color: number, o: Partial<Sprite> = {}): Sprite => ({
  type: "sprite",
  texture,
  color,
  count: 1,
  spread: 0,
  size: [0.6, 1.2],
  life: 0.3,
  height: 1.2,
  rise: 0,
  spin: 0,
  forward: 0,
  additive: true,
  ...o,
});
const flash = (shape: Flash["shape"], color: number, o: Partial<Flash> = {}): Flash => ({
  type: "flash",
  shape,
  color,
  life: 0.2,
  radius: "area",
  opacity: 0.8,
  ...o,
});
const beam = (color: number, radius: number, height: number, life: number): Piece => ({ type: "beam", color, radius, height, life });
/** One particle given off by a status, rising (or falling) around the body. */
const wisp = (color: number, up: Range, height: number): Particles =>
  glow("column", 1, color, { radius: 0.5, speed: [0, 0.3], up, gravity: 0, life: [0.5, 0.9], size: [0.12, 0.03], height });

export const RECIPES: Record<FxId, readonly Piece[]> = {
  swipe: [flash("area", 0xffffff, { life: 0.16, opacity: 0.55 })],
  "hit-blade": [glow("ball", 10, 0xfff1c1, { speed: [3, 6], gravity: 9, life: [0.15, 0.3], size: [0.14, 0.02] })],
  "hit-heavy": [glow("ball", 16, 0xffd27a, { speed: [4, 8], gravity: 9, size: [0.2, 0.03] }), dust("ring", 8, 0x9a8468, { radius: 0.4 })],
  "hit-blunt": [dust("ball", 10, 0x8a7458, { height: 0.9, speed: [1.5, 3.5] }), glow("ball", 5, 0xffe2a8)],
  "hit-claw": [
    glow("cone", 10, 0xff6b5b, { speed: [3, 6], up: [0, 1] }),
    sprite("spark", 0xff8a7a, { count: 3, spread: 0.4, size: [0.5, 0.2], life: 0.18 }),
  ],
  "hit-block": [glow("ball", 8, 0xc8d0d8, { speed: [2, 4], size: [0.12, 0.02], life: [0.12, 0.22] })],
  "hit-pierce": [glow("cone", 12, 0xffe08a, { speed: [6, 10], up: [0, 0.5], gravity: 2, size: [0.1, 0.02] })],
  "shield-flash": [sprite("shield", 0xbfe3ff, { size: [1.1, 1.7], life: 0.28, forward: -0.6 }), glow("ball", 12, 0xbfe3ff, { forward: -0.6 })],
  "block-raise": [sprite("shield", 0xbfe3ff, { size: [0.9, 1.3], life: 0.3, forward: 0.8 })],
  "dodge-dust": [dust("ring", 10, 0xb59f7b, { radius: 0.3, speed: [1.5, 3], up: [0.2, 0.8], size: [0.35, 0.9] })],
  "dash-dust": [dust("ball", 3, 0xa89272, { speed: [0.3, 0.9], up: [0.3, 0.8], life: [0.45, 0.75], size: [0.35, 0.85] })],
  whirlwind: [
    glow("swirl", 28, 0xcfe6ff, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, life: [0.3, 0.45], size: [0.22, 0.05], height: 0.9 }),
    flash("ring", 0xcfe6ff, { life: 0.3, opacity: 0.5 }),
  ],
  spin: [
    glow("swirl", 24, 0xffb067, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, life: [0.3, 0.45], size: [0.22, 0.05], height: 0.9 }),
    dust("ring", 12, 0x9a8468, { radius: "area" }),
  ],
  "leap-crater": [
    dust("ring", 24, 0x8a6a45, { radius: 0.6, speed: [3, 6], up: [1, 3], gravity: 9, size: [0.4, 1.1] }),
    flash("ring", 0x5a4632, { radius: 1.6, life: 0.9, opacity: 0.6 }),
  ],
  "war-cry": [
    flash("ring", 0xff4a3a, { radius: 4, life: 0.4, opacity: 0.6 }),
    glow("column", 18, 0xff5a3a, { radius: 0.6, speed: [0.5, 1], up: [2, 4], gravity: 0, life: [0.5, 0.8], size: [0.2, 0.05], height: 0.5 }),
  ],
  "dash-stab": [glow("cone", 14, 0xb48cff, { speed: [5, 9], up: [0, 0.5], gravity: 1, size: [0.16, 0.03], forward: 0.5 })],
  smoke: [
    dust("column", 30, 0x8c8c8c, { radius: 1.2, speed: [0.5, 1.5], up: [0.3, 1], gravity: 0, life: [1.2, 1.8], size: [1, 2.2], alpha: 0.7, height: 0.4 }),
  ],
  "power-shot": [
    sprite("spark", 0xffe08a, { size: [0.5, 1.4], life: 0.3, forward: 0.7, height: 1.4 }),
    glow("cone", 10, 0xffe08a, { forward: 0.7, height: 1.4, gravity: 0, up: [-0.2, 0.2] }),
  ],
  "trap-set": [dust("ring", 8, 0x8a6a45, { radius: 0.5, size: [0.3, 0.6] })],
  "trap-snap": [
    dust("ring", 14, 0x4f9a3a, { radius: 1, up: [1, 2.5], gravity: 6, size: [0.3, 0.7], alpha: 0.8 }),
    flash("ring", 0x5a3d1e, { life: 0.5, opacity: 0.55 }),
  ],
  "turret-pop": [dust("ball", 12, 0x8a8f98, { speed: [1, 2.5], height: 0.5 }), glow("ball", 6, 0xffb347, { height: 0.6 })],
  "field-repair": [
    glow("column", 20, 0xffb347, { radius: 0.7, speed: [0.5, 1], up: [1.5, 3], gravity: 0, life: [0.6, 0.9], size: [0.14, 0.04], height: 0.3 }),
    sprite("spark", 0xffd27a, { count: 4, spread: 0.6, size: [0.4, 0.1], life: 0.4 }),
  ],
  blink: [
    glow("ball", 24, 0xb48cff, { speed: [1, 3], up: [0, 1.5], gravity: 0, size: [0.2, 0.04] }),
    sprite("ring", 0xb48cff, { size: [0.4, 2], life: 0.3, height: 1 }),
  ],
  "frost-ring": [
    glow("ring", 36, 0xbfe8ff, { radius: "area", speed: [1, 3], up: [0.5, 1.5], gravity: 4, size: [0.2, 0.05], height: 0.4 }),
    sprite("flake", 0xdff4ff, { count: 8, spread: 2.5, size: [0.4, 0.2], life: 0.7, rise: 0.5, spin: 2, height: 0.8 }),
    flash("ring", 0x9fdcff, { life: 0.5, opacity: 0.6 }),
  ],
  "frost-hit": [glow("ball", 8, 0xbfe8ff, { speed: [1, 2.5], size: [0.16, 0.03] })],
  bloom: [
    sprite("petal", 0x8fe08a, { count: 10, spread: 1, size: [0.35, 0.2], life: 1, rise: 0.8, spin: 3, height: 0.4, additive: false }),
    glow("column", 12, 0x7dff8a, { radius: 0.8, speed: [0.3, 0.6], up: [1, 2], gravity: 0, life: [0.7, 1], size: [0.14, 0.04], height: 0.2 }),
  ],
  "chill-ring": [
    glow("ring", 30, 0x7fd6c8, { radius: "area", speed: [1, 3], up: [0.3, 1.2], gravity: 3, height: 0.4 }),
    flash("ring", 0x3a8f84, { life: 0.5, opacity: 0.6 }),
  ],
  slam: [
    dust("ring", 36, 0x9a8468, { radius: "area", speed: [4, 8], up: [1, 3], gravity: 9, size: [0.5, 1.3] }),
    glow("ring", 12, 0xffd27a, { radius: "area" }),
    flash("ring", 0x5a4632, { life: 0.8, opacity: 0.7 }),
  ],
  stomp: [dust("ring", 20, 0x8a7458, { radius: 1, speed: [3, 6] }), flash("area", 0x5a4632, { life: 0.5, opacity: 0.6 })],
  "dark-whirl": [
    glow("swirl", 30, 0x9b4dff, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, height: 0.9 }),
    flash("ring", 0x4b1f7a, { life: 0.5, opacity: 0.6 }),
  ],
  "fire-explosion": [
    glow("ball", 40, 0xff7a1a, { speed: [3, 8], up: [1, 4], gravity: 4, life: [0.3, 0.6], size: [0.5, 0.1], height: 0.8 }),
    dust("ball", 16, 0x555555, { speed: [1, 3], up: [1, 2.5], gravity: -0.5, life: [0.8, 1.2], size: [0.8, 1.8], height: 1 }),
    flash("ring", 0xff7a1a, { life: 0.4, opacity: 0.6 }),
  ],
  "bomb-explosion": [
    glow("ball", 30, 0xffd27a, { speed: [4, 9], up: [1, 4], gravity: 6, life: [0.25, 0.5], size: [0.45, 0.08], height: 0.6 }),
    dust("ball", 24, 0x6b6b6b, { speed: [2, 4], up: [1, 3], gravity: 0, life: [0.9, 1.4], size: [1, 2.2], height: 0.6 }),
    flash("ring", 0xffd27a, { life: 0.4, opacity: 0.6 }),
  ],
  "roots-burst": [
    dust("ring", 20, 0x4f7a2a, { radius: "area", up: [1, 3], gravity: 6, size: [0.3, 0.8], alpha: 0.8 }),
    flash("ring", 0x5a3d1e, { life: 0.6, opacity: 0.6 }),
  ],
  "muzzle-smoke": [
    dust("cone", 8, 0x9a9a9a, { height: 1.3, speed: [1, 2.5], up: [0, 0.5], gravity: 0, size: [0.3, 0.8] }),
    glow("cone", 6, 0xffd27a, { height: 1.3, speed: [3, 5], up: [-0.2, 0.2], gravity: 0, life: [0.06, 0.12] }),
  ],
  "muzzle-flash": [
    sprite("spark", 0xffd166, { size: [0.6, 0.2], life: 0.1, height: 1.2 }),
    glow("cone", 5, 0xffd166, { height: 1.2, speed: [3, 5], gravity: 0, life: [0.06, 0.12] }),
  ],
  "arcane-flick": [glow("cone", 6, 0xb48cff, { height: 1.3, speed: [1, 3], gravity: 0, life: [0.15, 0.25] })],
  "fire-flick": [glow("cone", 10, 0xff8c2a, { height: 1.3, speed: [1, 3], up: [0, 1], gravity: -1, life: [0.2, 0.35] })],
  "impact-arrow": [
    dust("ball", 4, 0x9a8468, { height: 1.2, speed: [0.5, 1.5], size: [0.2, 0.5] }),
    glow("ball", 3, 0xfff1c1, { height: 1.2, size: [0.1, 0.02] }),
  ],
  "impact-pellet": [dust("ball", 3, 0x8a8a8a, { height: 1.2, speed: [0.5, 1.2], size: [0.15, 0.4] })],
  "impact-arcane": [glow("ball", 12, 0xb48cff, { height: 1.3, speed: [1.5, 3.5], size: [0.18, 0.03] })],
  "impact-fire": [glow("ball", 10, 0xff8c2a, { height: 1.3 })],
  "impact-thorn": [dust("ball", 6, 0x4f9a3a, { height: 1.2, speed: [0.8, 2], size: [0.15, 0.4], alpha: 0.8 })],
  "impact-knife": [glow("ball", 6, 0xe8eef4, { height: 1.2, speed: [2, 4], size: [0.1, 0.02], life: [0.1, 0.2] })],
  heal: [glow("column", 8, 0x7dff8a, { radius: 0.5, speed: [0.2, 0.4], up: [1, 2], gravity: 0, life: [0.5, 0.8], size: [0.14, 0.04], height: 0.5 })],
  "level-up": [
    beam(0xffd166, 0.9, 6, 1.2),
    glow("column", 30, 0xffd166, { radius: 0.9, speed: [0.2, 0.5], up: [2, 5], gravity: 0, life: [0.6, 1.1], size: [0.2, 0.05], height: 0.2 }),
  ],
  respawn: [
    beam(0xcfe9ff, 0.8, 8, 1),
    glow("column", 16, 0xcfe9ff, { radius: 0.8, speed: [0.2, 0.4], up: [2, 4], gravity: 0, life: [0.5, 0.9], size: [0.18, 0.04], height: 0.2 }),
  ],
  shimmer: [wisp(0xfff6d5, [0.2, 0.6], 1)],
  ember: [wisp(0xff5a3a, [0.8, 1.6], 0.6)],
  flake: [wisp(0xdff4ff, [-0.6, -0.3], 2)],
  mote: [wisp(0x7dff8a, [0.6, 1.2], 0.2)],
};

/** What plays for an effect the tables do not know: the shared ring. */
export const FALLBACK: readonly Piece[] = [flash("ring", 0xfff2b0, { life: 0.35, opacity: 0.6 })];
```

`client/src/render/fx/kit.ts`:

```ts
import * as THREE from "three";
import type { FxId } from "../../feel/fx";
import type { Area } from "../../protocol/Area";
import { type DecalStyle, Decals } from "./decals";
import { Flares } from "./flares";
import { DUST_PARTICLES, GLOW_PARTICLES, ParticleField } from "./particles";
import { FALLBACK, type Piece, RECIPES, type Range } from "./recipes";
import { Trails } from "./trails";

/** Where an effect plays: on the ground at (x, z), turned to `facing`, sized by the move's area or a radius. */
export interface EmitAt {
  x: number;
  z: number;
  facing: number;
  area?: Area | null;
  radius?: number;
}

/** A telegraph's mark on the ground, kept until its move goes off. */
export interface Mark {
  place(x: number, z: number, facing: number): void;
  fill(progress: number): void;
  flash(level: number): void;
  setOpacity(strength: number): void;
  remove(): void;
}

/** What the fight's effects need from the scene. */
export interface FxOutput {
  play(id: FxId, at: EmitAt): void;
  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark;
}

/** A cone's half-width in radians. */
const CONE = 0.5;

const pick = (r: Range) => r[0] + Math.random() * (r[1] - r[0]);

/** How big an effect sized by its move is: the burst's radius, or the reach of its area. */
function areaRadius(at: EmitAt): number {
  if (at.radius !== undefined) return at.radius;
  const area = at.area;
  if (!area) return 1;
  return area.type === "Circle" ? area.radius : area.type === "Arc" ? area.range : area.length;
}

/** Every piece effects are made of, and the recipes that put them together. */
export class FxKit implements FxOutput {
  /** Seconds since the kit was made; particles are timed by it. */
  time = 0;
  readonly glow = new ParticleField(GLOW_PARTICLES, THREE.AdditiveBlending);
  readonly dust = new ParticleField(DUST_PARTICLES, THREE.NormalBlending);
  readonly decals: Decals;
  readonly flares: Flares;
  readonly trails: Trails;
  private heightAt: (x: number, z: number) => number;

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number) {
    this.heightAt = heightAt;
    this.decals = new Decals(scene, heightAt);
    this.flares = new Flares(scene);
    this.trails = new Trails(scene);
    scene.add(this.glow.points, this.dust.points);
  }

  play(id: FxId, at: EmitAt): void {
    for (const piece of RECIPES[id] ?? FALLBACK) this.piece(piece, at);
  }

  /** The shared ring, for something with no cue of its own. */
  fallback(at: EmitAt): void {
    for (const piece of FALLBACK) this.piece(piece, at);
  }

  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark {
    return this.decals.add(area, x, z, facing, style);
  }

  update(dt: number, camera: THREE.PerspectiveCamera, viewportHeight: number): void {
    this.time += dt;
    const pixelsPerMetre = viewportHeight / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2));
    this.glow.update(this.time, pixelsPerMetre);
    this.dust.update(this.time, pixelsPerMetre);
    this.decals.update(dt);
    this.flares.update(dt);
    this.trails.update(dt, camera);
  }

  private piece(piece: Piece, at: EmitAt): void {
    const forward = piece.type === "particles" || piece.type === "sprite" ? piece.forward : 0;
    const ox = at.x + Math.sin(at.facing) * forward;
    const oz = at.z + Math.cos(at.facing) * forward;
    switch (piece.type) {
      case "particles": {
        const field = piece.field === "glow" ? this.glow : this.dust;
        const radius = piece.radius === "area" ? areaRadius(at) : piece.radius;
        for (let i = 0; i < piece.count; i++) {
          const a = piece.shape === "cone" ? at.facing + (Math.random() - 0.5) * 2 * CONE : Math.random() * Math.PI * 2;
          const r =
            piece.shape === "column" ? radius * Math.sqrt(Math.random()) : piece.shape === "ring" || piece.shape === "swirl" ? radius : 0;
          const x = ox + Math.sin(a) * r;
          const z = oz + Math.cos(a) * r;
          const speed = pick(piece.speed) * (piece.shape === "column" ? 0.2 : 1);
          // Out from the centre, or round it for a swirl.
          const dx = piece.shape === "swirl" ? Math.cos(a) : Math.sin(a);
          const dz = piece.shape === "swirl" ? -Math.sin(a) : Math.cos(a);
          field.spawn(
            {
              x,
              y: this.heightAt(x, z) + piece.height,
              z,
              vx: dx * speed,
              vy: pick(piece.up),
              vz: dz * speed,
              gravity: piece.gravity,
              life: pick(piece.life),
              size0: piece.size[0],
              size1: piece.size[1],
              color: piece.color,
              alpha: piece.alpha,
            },
            this.time,
          );
        }
        break;
      }
      case "sprite":
        for (let i = 0; i < piece.count; i++) {
          const x = ox + (Math.random() - 0.5) * 2 * piece.spread;
          const z = oz + (Math.random() - 0.5) * 2 * piece.spread;
          this.flares.sprite(piece, x, this.heightAt(x, z) + piece.height, z);
        }
        break;
      case "flash": {
        const area: Area =
          piece.shape === "area" && at.area
            ? at.area
            : { type: "Circle", radius: piece.radius === "area" ? areaRadius(at) : piece.radius };
        this.decals.add(area, at.x, at.z, at.facing, { color: piece.color, opacity: piece.opacity, outlineOnly: false }, piece.life).fill(1);
        break;
      }
      case "beam":
        this.flares.beam(piece.color, piece.radius, piece.height, piece.life, at.x, this.heightAt(at.x, at.z), at.z);
        break;
    }
  }
}
```

Note: `this.flares.sprite(piece, ...)` passes the sprite piece as a `FlareSpec` (it has every field `FlareSpec` needs).

- [ ] **Step 10: Run the tests**

Run: `cd client && npx vitest run src/render/fx && npm run typecheck`
Expected: PASS.

- [ ] **Step 11: Commit**

```bash
git add client/src/feel/fx.ts client/src/render/fx
git commit -m "Add an effects kit: GPU particles, ground decals, sprites, light columns and trails"
```

---

### Task 3: Cue tables: a look for every move, projectile and status

**Files:**
- Modify: `client/src/feel/cues.ts`
- Create: `client/src/feel/projectiles.ts`, `client/src/feel/statuses.ts`
- Test: `client/src/feel/cues.test.ts`, `client/src/feel/projectiles.test.ts`, `client/src/feel/statuses.test.ts`, `client/src/render/fx/recipes.test.ts`

**Interfaces:**
- Consumes: `FxId`, `FX_IDS` (Task 2); `SkillInfo.area` in the fixture (Task 1).
- Produces:
  - `Feel { shake, hitStop }`; `LIGHT`, `HEAVY`, `SLAM`, `BOSS_SHAKE` (unchanged values); `SkillCue extends Feel { telegraph, cast, hit, burst, end, tint }`; `CLASS_CUES`, `MONSTER_CUES`, `skillCue(ref)` (now returns a `SkillCue` with looks; `DEFAULT_CUE` for unknown).
  - `ShotLook`, `ProjectileCue { look, trail, spin, launch, impact, burst }`, `PROJECTILE_CUES`.
  - `StatusName`, `Attachment`, `StatusCue { glow, attach, emit, wobble, opacity }`, `STATUS_CUES`, `statusesOf(flags)`, `statusChanges(before, after)`, `statusGlow(flags, time)`, `statusOpacity(flags)`.

- [ ] **Step 1: Write the failing tests**

Replace `client/src/feel/cues.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
// Written by crates/game/tests/motion_fixture.rs: every class's kit as the server sends it.
import motion from "../game/__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
import { CLASS_CUES, DEFAULT_CUE, HEAVY, LIGHT, MONSTER_CUES, SLAM, type SkillCue, skillCue } from "./cues";
import { FX_IDS } from "./fx";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
// Monsters whose basic attack is a heavy smash; every special is heavy.
const HEAVY_ATTACKS: MonsterKind[] = ["SkeletonGolem", "OrcBrute", "BlackKnight"];
const CLASSES = Object.keys(CLASS_CUES) as ClassId[];
const KINDS = Object.keys(MONSTER_CUES) as MonsterKind[];

function every(): [string, SkillCue][] {
  const all: [string, SkillCue][] = [];
  for (const cls of CLASSES) CLASS_CUES[cls].forEach((cue, slot) => all.push([`${cls} ${slot}`, cue]));
  for (const kind of KINDS) all.push([`${kind} attack`, MONSTER_CUES[kind].attack], [`${kind} special`, MONSTER_CUES[kind].special]);
  return all;
}

describe("cues", () => {
  it("has a cue for every class slot and every monster move", () => {
    expect(CLASSES).toHaveLength(7);
    for (const cues of Object.values(CLASS_CUES)) expect(cues).toHaveLength(5);
    expect(KINDS).toHaveLength(11);
  });

  it("shakes and telegraphs exactly the moves the server calls heavy", () => {
    for (const cls of CLASSES) {
      CLASS_CUES[cls].forEach((_, slot) => {
        const cue = skillCue({ type: "Class", class: cls, slot });
        const heavy = KITS[cls][slot]!.heavy;
        expect(cue.shake > 0, `${cls} slot ${slot} shake`).toBe(heavy);
        expect(cue.telegraph, `${cls} slot ${slot} telegraph`).toBe(heavy);
      });
    }
    for (const kind of KINDS) {
      const special = skillCue({ type: "Monster", kind, special: true });
      const attack = skillCue({ type: "Monster", kind, special: false });
      expect(special.shake).toBeGreaterThan(0);
      expect(special.telegraph, kind).toBe(true);
      expect(attack.shake > 0, kind).toBe(HEAVY_ATTACKS.includes(kind));
      expect(attack.telegraph, kind).toBe(HEAVY_ATTACKS.includes(kind));
    }
  });

  it("gives the bosses' slams the strongest shake", () => {
    expect(skillCue({ type: "Monster", kind: "SkeletonGolem", special: true }).shake).toBe(SLAM.shake);
    expect(skillCue({ type: "Monster", kind: "BlackKnight", special: true }).shake).toBe(SLAM.shake);
    expect(HEAVY.shake).toBeLessThan(SLAM.shake);
  });

  it("gives every class skill a look of its own", () => {
    const seen = new Map<string, string>();
    for (const cls of CLASSES) {
      for (const slot of [1, 2, 3]) {
        const cue = CLASS_CUES[cls][slot]!;
        const volley = KITS[cls][slot]!.volley;
        const look = [cue.cast, cue.hit, cue.burst, cue.end, volley?.kind ?? "-", volley?.count ?? 0].join("|");
        expect(seen.get(look), `${cls} ${slot}`).toBeUndefined();
        seen.set(look, `${cls} ${slot}`);
      }
    }
  });

  it("swipes for every melee arc and puffs dust for every dodge", () => {
    for (const cls of CLASSES) {
      KITS[cls].forEach((info, slot) => {
        if (info.area?.type === "Arc") expect(CLASS_CUES[cls][slot]!.cast, `${cls} ${slot}`).toBe("swipe");
      });
      expect(CLASS_CUES[cls][4]!.cast).toBe("dodge-dust");
    }
  });

  it("names only effects that exist", () => {
    for (const [name, cue] of every()) {
      for (const fx of [cue.cast, cue.hit, cue.burst, cue.end]) {
        if (fx !== null) expect(FX_IDS, name).toContain(fx);
      }
    }
  });

  it("falls back to a light cue with no looks for nothing or an unknown move", () => {
    expect(skillCue(null)).toBe(DEFAULT_CUE);
    expect(skillCue({ type: "Class", class: "Knight", slot: 9 })).toBe(DEFAULT_CUE);
    expect(DEFAULT_CUE).toMatchObject({ ...LIGHT, telegraph: false, cast: null, hit: null, burst: null });
  });
});
```

`client/src/feel/projectiles.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import { FX_IDS } from "./fx";
import { PROJECTILE_CUES } from "./projectiles";

const KINDS: ProjectileKind[] = ["Arrow", "Pellet", "Bolt", "Fireball", "Thorn", "Knife", "Bomb", "Roots", "TurretShot"];

describe("projectile cues", () => {
  it("has a cue with an impact for every kind of projectile", () => {
    expect(Object.keys(PROJECTILE_CUES).sort()).toEqual([...KINDS].sort());
    for (const kind of KINDS) expect(FX_IDS).toContain(PROJECTILE_CUES[kind].impact);
  });

  it("flies arrows as the bow arrow with a thin trail", () => {
    const arrow = PROJECTILE_CUES.Arrow;
    expect(arrow.look).toMatchObject({ type: "model", name: "arrow_bow" });
    expect(arrow.trail!.width).toBeLessThanOrEqual(0.08);
  });

  it("makes bolts and fireballs glow with trails", () => {
    for (const kind of ["Bolt", "Fireball"] as const) {
      expect(PROJECTILE_CUES[kind].look.type).toBe("glow");
      expect(PROJECTILE_CUES[kind].trail).not.toBeNull();
    }
  });

  it("spins knives", () => {
    expect(PROJECTILE_CUES.Knife.spin).toBeGreaterThan(0);
  });

  it("bursts every kind that explodes, and the turret flashes at the muzzle", () => {
    for (const kind of ["Bomb", "Fireball", "Roots"] as const) expect(PROJECTILE_CUES[kind].burst).not.toBeNull();
    expect(PROJECTILE_CUES.TurretShot.launch).toBe("muzzle-flash");
  });
});
```

`client/src/feel/statuses.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { FLAG } from "../ui/status";
import { STATUS_CUES, type StatusName, statusChanges, statusGlow, statusOpacity, statusesOf } from "./statuses";

describe("status cues", () => {
  it("has a cue for every status flag but death", () => {
    const flags = (Object.keys(FLAG) as (keyof typeof FLAG)[]).filter((f) => f !== "dead").sort();
    expect(Object.keys(STATUS_CUES).sort()).toEqual(flags);
  });

  it("shows something for every status, and no two alike", () => {
    const seen = new Set<string>();
    for (const [name, cue] of Object.entries(STATUS_CUES)) {
      expect(cue.glow !== null || cue.attach !== null || cue.emit !== null || cue.wobble || cue.opacity < 1, name).toBe(true);
      const look = JSON.stringify(cue);
      expect(seen.has(look), name).toBe(false);
      seen.add(look);
    }
  });

  it("matches the spec's looks", () => {
    expect(STATUS_CUES.stunned.attach).toBe("stars");
    expect(STATUS_CUES.staggered).toMatchObject({ attach: "sparks", wobble: true });
    expect(STATUS_CUES.rooted.attach).toBe("vines");
    expect(STATUS_CUES.slowed.emit?.fx).toBe("flake");
    expect(STATUS_CUES.blocking.attach).toBe("shield");
    expect(STATUS_CUES.enraged.glow?.pulse).toBeGreaterThan(0);
    expect(STATUS_CUES.regen.emit?.fx).toBe("mote");
    expect(STATUS_CUES.protected.emit?.fx).toBe("shimmer");
  });

  it("names the statuses a body carries, none for the dead", () => {
    expect(statusesOf(FLAG.stunned | FLAG.slowed).sort()).toEqual<StatusName[]>(["slowed", "stunned"]);
    expect(statusesOf(FLAG.dead | FLAG.stunned)).toEqual([]);
  });

  it("says which statuses came and went", () => {
    expect(statusChanges(FLAG.stunned | FLAG.rooted, FLAG.rooted | FLAG.blocking)).toEqual({ on: ["blocking"], off: ["stunned"] });
  });

  it("glows for the first glowing status, pulsing ones between 60% and 100% of their level", () => {
    expect(statusGlow(0, 0)).toBeNull();
    expect(statusGlow(FLAG.stunned, 0)).toBeNull();
    expect(statusGlow(FLAG.slowed, 3)).toEqual({ color: 0x7fc8ff, level: 0.35 });
    const levels = [0, 0.05, 0.1, 0.15, 0.2, 0.25].map((t) => statusGlow(FLAG.enraged | FLAG.slowed, t)!);
    for (const g of levels) {
      expect(g.color).toBe(0xff3b2f);
      expect(g.level).toBeGreaterThanOrEqual(0.45 * 0.6 - 1e-9);
      expect(g.level).toBeLessThanOrEqual(0.45 + 1e-9);
    }
  });

  it("makes a hidden body see-through, and nothing else", () => {
    expect(statusOpacity(FLAG.stealth | FLAG.regen)).toBe(0.4);
    expect(statusOpacity(FLAG.regen)).toBe(1);
  });
});
```

`client/src/render/fx/recipes.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { FX_IDS } from "../../feel/fx";
import { RECIPES } from "./recipes";

describe("recipes", () => {
  it("makes every named effect out of something", () => {
    for (const id of FX_IDS) expect(RECIPES[id]?.length, id).toBeGreaterThan(0);
  });

  it("keeps every recipe within its budget, so a brawl cannot flood the pools", () => {
    for (const id of FX_IDS) {
      const pieces = RECIPES[id];
      const particles = pieces.reduce((n, p) => n + (p.type === "particles" ? p.count : 0), 0);
      const sprites = pieces.reduce((n, p) => n + (p.type === "sprite" ? p.count : 0), 0);
      expect(particles, id).toBeLessThanOrEqual(80);
      expect(sprites, id).toBeLessThanOrEqual(12);
      for (const p of pieces) {
        if (p.type === "particles") {
          expect(p.life[0], id).toBeGreaterThan(0);
          expect(p.life[0], id).toBeLessThanOrEqual(p.life[1]);
        }
      }
    }
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/feel src/render/fx/recipes.test.ts`
Expected: FAIL — `DEFAULT_CUE`, `projectiles`, `statuses` do not exist; `telegraph` is undefined.

- [ ] **Step 3: Write the cue tables**

Replace `client/src/feel/cues.ts`:

```ts
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillRef } from "../protocol/SkillRef";
import type { FxId } from "./fx";

/** How a move feels when it lands. */
export interface Feel {
  /** Camera trauma added when a heavy hit of this move involves the player (0 to 1). */
  shake: number;
  /** Seconds both fighters' animations hold when a hit involving the player lands. */
  hitStop: number;
}

export const LIGHT: Feel = { shake: 0, hitStop: 0.05 };
export const HEAVY: Feel = { shake: 0.35, hitStop: 0.09 };
/** A boss's slam: felt by players nearby, not only by the one it hits. */
export const SLAM: Feel = { shake: 0.6, hitStop: 0.09 };
/** Cues this strong shake every player within `SLAM_RADIUS`. */
export const BOSS_SHAKE = SLAM.shake;

/** How a move looks and feels. Looks only: the server decides what a move does. */
export interface SkillCue extends Feel {
  /** Draw the move's area on the ground over its wind-up. */
  telegraph: boolean;
  /** Played where the maker stands, the way it faces, when the wind-up ends. */
  cast: FxId | null;
  /** Played on each fighter a hit of the move strikes. */
  hit: FxId | null;
  /** Played where an area burst of the move goes off. */
  burst: FxId | null;
  /** Played where the maker is drawn a moment after the move goes off: a teleport's arrival. */
  end: FxId | null;
  /** Tints those it hits for a moment. */
  tint: { color: number; seconds: number } | null;
}

function move(feel: Feel, look: Partial<Omit<SkillCue, keyof Feel>> = {}): SkillCue {
  return { ...feel, telegraph: false, cast: null, hit: null, burst: null, end: null, tint: null, ...look };
}

/** For a move nobody knows: light, and nothing to see but the shared fallbacks. */
export const DEFAULT_CUE = move(LIGHT);
const SWING = move(LIGHT, { cast: "swipe", hit: "hit-blade" });
const AXE = move(LIGHT, { cast: "swipe", hit: "hit-blunt" });
/** A shot's look comes from its projectile. */
const SHOT = move(LIGHT);
const DODGE = move(LIGHT, { cast: "dodge-dust" });
/** A heavy move whose look is its projectile, or that never shows (a monster with no special). */
const BIG = move(HEAVY, { telegraph: true });
const HEAVY_SWING = move(HEAVY, { telegraph: true, cast: "swipe", hit: "hit-heavy" });
const FROST = { color: 0x7fc8ff, seconds: 1.2 };

type Kit = readonly [SkillCue, SkillCue, SkillCue, SkillCue, SkillCue];

/** Attack, skills 1-3 and dodge for each class; heavy exactly where crates/game marks a move heavy. */
export const CLASS_CUES: Record<ClassId, Kit> = {
  Knight: [
    SWING,
    move(HEAVY, { telegraph: true, hit: "shield-flash" }),
    move(HEAVY, { telegraph: true, burst: "whirlwind" }),
    move(LIGHT, { cast: "block-raise" }),
    DODGE,
  ],
  Barbarian: [
    AXE,
    move(HEAVY, { telegraph: true, burst: "leap-crater" }),
    move(HEAVY, { telegraph: true, burst: "spin" }),
    move(LIGHT, { cast: "war-cry" }),
    DODGE,
  ],
  Rogue: [SWING, move(HEAVY, { telegraph: true, cast: "dash-stab", hit: "hit-blade" }), move(LIGHT, { cast: "smoke" }), SHOT, DODGE],
  Ranger: [SHOT, move(HEAVY, { telegraph: true, cast: "power-shot", hit: "hit-pierce" }), SHOT, move(LIGHT, { burst: "trap-snap" }), DODGE],
  Engineer: [SHOT, SHOT, BIG, move(LIGHT, { cast: "field-repair" }), DODGE],
  Mage: [
    SHOT,
    BIG,
    move(HEAVY, { telegraph: true, burst: "frost-ring", hit: "frost-hit", tint: FROST }),
    move(LIGHT, { cast: "blink", end: "blink" }),
    DODGE,
  ],
  Druid: [SHOT, SHOT, SHOT, move(LIGHT, { cast: "bloom" }), DODGE],
};

export const MONSTER_CUES: Record<MonsterKind, { attack: SkillCue; special: SkillCue }> = {
  SkeletonMinion: { attack: SWING, special: BIG },
  SkeletonRogue: { attack: SWING, special: BIG },
  SkeletonWarrior: { attack: SWING, special: move(HEAVY, { telegraph: true, cast: "swipe", hit: "shield-flash" }) },
  SkeletonMage: { attack: SHOT, special: BIG },
  Necromancer: {
    attack: SHOT,
    special: move(HEAVY, { telegraph: true, burst: "chill-ring", hit: "frost-hit", tint: { color: 0x7fd6c8, seconds: 1.2 } }),
  },
  SkeletonGolem: { attack: HEAVY_SWING, special: move(SLAM, { telegraph: true, burst: "slam" }) },
  OrcRaider: { attack: AXE, special: BIG },
  OrcBrute: { attack: HEAVY_SWING, special: move(HEAVY, { telegraph: true, cast: "stomp", hit: "hit-blunt" }) },
  PlantWarrior: { attack: SWING, special: BIG },
  Werewolf: { attack: move(LIGHT, { cast: "swipe", hit: "hit-claw" }), special: move(HEAVY, { telegraph: true, hit: "hit-claw" }) },
  BlackKnight: { attack: HEAVY_SWING, special: move(SLAM, { telegraph: true, burst: "dark-whirl" }) },
};

/** The cue for a move; the default when the move is unknown. */
export function skillCue(ref: SkillRef | null): SkillCue {
  if (!ref) return DEFAULT_CUE;
  if (ref.type === "Class") return CLASS_CUES[ref.class]?.[ref.slot] ?? DEFAULT_CUE;
  const cues = MONSTER_CUES[ref.kind];
  if (!cues) return DEFAULT_CUE;
  return ref.special ? cues.special : cues.attack;
}
```

`client/src/feel/projectiles.ts`:

```ts
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { FxId } from "./fx";

export type ShotLook =
  /** A model from the prop library; `turn` (radians about Y) points its tip along +Z. */
  | { type: "model"; name: string; turn: number }
  | { type: "glow"; color: number; size: number }
  | { type: "box"; color: number; size: readonly [number, number, number] };

/** How a kind of projectile looks in flight, leaving, landing and bursting. */
export interface ProjectileCue {
  look: ShotLook;
  trail: { color: number; width: number; opacity: number } | null;
  /** Turns per second end over end. */
  spin: number;
  /** Played where it leaves, the way it flies. */
  launch: FxId | null;
  /** Played where it stops without bursting. */
  impact: FxId;
  /** Played where it bursts, sized by the burst. */
  burst: FxId | null;
}

export const PROJECTILE_CUES: Record<ProjectileKind, ProjectileCue> = {
  Arrow: {
    look: { type: "model", name: "arrow_bow", turn: 0 },
    trail: { color: 0xffffff, width: 0.05, opacity: 0.35 },
    spin: 0,
    launch: null,
    impact: "impact-arrow",
    burst: null,
  },
  Pellet: { look: { type: "box", color: 0x444444, size: [0.14, 0.14, 0.14] }, trail: null, spin: 0, launch: "muzzle-smoke", impact: "impact-pellet", burst: null },
  Bolt: {
    look: { type: "glow", color: 0x9b6bff, size: 0.45 },
    trail: { color: 0x9b6bff, width: 0.25, opacity: 0.6 },
    spin: 0,
    launch: "arcane-flick",
    impact: "impact-arcane",
    burst: null,
  },
  Fireball: {
    look: { type: "glow", color: 0xff7a1a, size: 0.9 },
    trail: { color: 0xff8c2a, width: 0.5, opacity: 0.7 },
    spin: 0,
    launch: "fire-flick",
    impact: "impact-fire",
    burst: "fire-explosion",
  },
  Thorn: {
    look: { type: "box", color: 0x4f9a3a, size: [0.12, 0.12, 0.7] },
    trail: { color: 0x6fbf4a, width: 0.08, opacity: 0.4 },
    spin: 0,
    launch: null,
    impact: "impact-thorn",
    burst: null,
  },
  Knife: { look: { type: "box", color: 0xcfd6dd, size: [0.06, 0.2, 0.5] }, trail: null, spin: 3, launch: null, impact: "impact-knife", burst: null },
  Bomb: {
    look: { type: "box", color: 0x2b2b2b, size: [0.5, 0.5, 0.5] },
    trail: { color: 0x888888, width: 0.12, opacity: 0.35 },
    spin: 1.5,
    launch: null,
    impact: "impact-pellet",
    burst: "bomb-explosion",
  },
  Roots: {
    look: { type: "box", color: 0x7a5230, size: [0.45, 0.45, 0.45] },
    trail: { color: 0x4f7a2a, width: 0.2, opacity: 0.4 },
    spin: 0.5,
    launch: null,
    impact: "impact-thorn",
    burst: "roots-burst",
  },
  TurretShot: {
    look: { type: "glow", color: 0xffd166, size: 0.3 },
    trail: { color: 0xffd166, width: 0.1, opacity: 0.5 },
    spin: 0,
    launch: "muzzle-flash",
    impact: "impact-pellet",
    burst: null,
  },
};
```

`client/src/feel/statuses.ts`:

```ts
import { FLAG } from "../ui/status";
import type { FxId } from "./fx";

export type StatusName = Exclude<keyof typeof FLAG, "dead">;
export type Attachment = "stars" | "sparks" | "vines" | "shield";

/** How a status shows on a body, from its snapshot flag (right for a client that joins mid-fight). */
export interface StatusCue {
  /** A glow over the body: colour, strength, and pulses per second (0 for steady). */
  glow: { color: number; level: number; pulse: number } | null;
  /** Something the body wears while the status lasts. */
  attach: Attachment | null;
  /** What the body gives off, one particle at a time. */
  emit: { fx: FxId; perSecond: number } | null;
  /** Sways as if dazed. */
  wobble: boolean;
  /** How see-through the body is, 1 for solid. */
  opacity: number;
}

const NONE: StatusCue = { glow: null, attach: null, emit: null, wobble: false, opacity: 1 };

/** In order of which glow shows when several statuses glow at once. */
export const STATUS_CUES: Record<StatusName, StatusCue> = {
  stunned: { ...NONE, attach: "stars" },
  staggered: { ...NONE, attach: "sparks", wobble: true },
  enraged: { ...NONE, glow: { color: 0xff3b2f, level: 0.45, pulse: 3 }, emit: { fx: "ember", perSecond: 6 } },
  slowed: { ...NONE, glow: { color: 0x7fc8ff, level: 0.35, pulse: 0 }, emit: { fx: "flake", perSecond: 5 } },
  protected: { ...NONE, glow: { color: 0xfff6d5, level: 0.25, pulse: 1.5 }, emit: { fx: "shimmer", perSecond: 4 } },
  blocking: { ...NONE, attach: "shield" },
  rooted: { ...NONE, attach: "vines" },
  // Only the hidden player sees themself; to everyone else they are not there at all.
  stealth: { ...NONE, opacity: 0.4 },
  regen: { ...NONE, emit: { fx: "mote", perSecond: 8 } },
};

const NAMES = Object.keys(STATUS_CUES) as StatusName[];

/** The statuses `flags` carries, in STATUS_CUES order; none for the dead. */
export function statusesOf(flags: number): StatusName[] {
  if ((flags & FLAG.dead) !== 0) return [];
  return NAMES.filter((name) => (flags & FLAG[name]) !== 0);
}

/** Which statuses came and went between two sets of flags. */
export function statusChanges(before: number, after: number): { on: StatusName[]; off: StatusName[] } {
  const was = new Set(statusesOf(before));
  const now = new Set(statusesOf(after));
  return { on: [...now].filter((n) => !was.has(n)), off: [...was].filter((n) => !now.has(n)) };
}

/** The glow a body shows for its statuses at `time` seconds; null for none. */
export function statusGlow(flags: number, time: number): { color: number; level: number } | null {
  for (const name of statusesOf(flags)) {
    const glow = STATUS_CUES[name].glow;
    if (!glow) continue;
    const level = glow.pulse > 0 ? glow.level * (0.8 + 0.2 * Math.sin(time * glow.pulse * Math.PI * 2)) : glow.level;
    return { color: glow.color, level };
  }
  return null;
}

/** How see-through a body's statuses make it. */
export function statusOpacity(flags: number): number {
  return Math.min(1, ...statusesOf(flags).map((name) => STATUS_CUES[name].opacity));
}
```

Note: a pulse of `0.8 ± 0.2` keeps the level between 60% and 100%, as the test says.

- [ ] **Step 4: Run the tests**

Run: `cd client && npx vitest run src/feel src/render/fx && npm run typecheck`
Expected: PASS. (`feel/hits.ts` still reads only `shake` and `hitStop`, so its tests pass unchanged.)

- [ ] **Step 5: Commit**

```bash
git add client/src/feel client/src/render/fx/recipes.test.ts
git commit -m "Give every move, projectile and status a look in the cue tables"
```

---

### Task 4: Telegraphs, casts, bursts and hit effects in the game

**Files:**
- Create: `client/src/feel/telegraph.ts`, `client/src/render/fx/combat.ts`
- Modify: `client/src/feel/hits.ts` (export `BurstEvent`)
- Modify: `client/src/render/reactions.ts`, `client/src/render/entityView.ts`, `client/src/render/characters.ts` (a timed tint)
- Modify: `client/src/render/effects.ts` (no more `Burst`), `client/src/game/game.ts`
- Test: `client/src/feel/telegraph.test.ts`, `client/src/render/fx/combat.test.ts`, `client/src/render/reactions.test.ts`

**Interfaces:**
- Consumes: `skillCue`, `SkillCue` (Task 3); `FxOutput`, `Mark`, `EmitAt`, `FxKit`, `DecalStyle` (Task 2); `Event::Burst.source`, `SkillInfo.area` (Task 1).
- Produces:
  - `TELEGRAPH_RED`, `OWN_OUTLINE`, `MIN_FILL_SECONDS`, `RELEASE_FLASH_SECONDS`, `INTERRUPTING`, `telegraphStyle(cue, area, maker, me)`, `telegraphFill(age, windup)`, `releaseFlash(since)`.
  - `Actor { x, z, flags, view }`, `Stage { me, actor(id) }`, `END_DELAY`, `CombatFx(out: FxOutput, stage: Stage)` with `action(id, skill, windup, area, facing, now)`, `cancel(id)`, `burst(e)`, `hit(e)`, `healed(e)`, `levelUp(id)`, `respawned(x, z)`, `forget(id)`, `update(now)`. Times in seconds.
  - `BurstEvent` (`feel/hits.ts`).
  - `Glow { color, level }`, `TINT_LEVEL`, `emissiveFor(flash, tint, status)`, `sameGlow(a, b)` (`render/reactions.ts`); `EntityView.tint(color, seconds)`.

- [ ] **Step 1: Write the failing tests**

`client/src/feel/telegraph.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { Area } from "../protocol/Area";
import { FLAG } from "../ui/status";
import { skillCue } from "./cues";
import {
  INTERRUPTING,
  MIN_FILL_SECONDS,
  OWN_OUTLINE,
  RELEASE_FLASH_SECONDS,
  TELEGRAPH_RED,
  releaseFlash,
  telegraphFill,
  telegraphStyle,
} from "./telegraph";

const SLAM = skillCue({ type: "Monster", kind: "SkeletonGolem", special: true });
const SLASH = skillCue({ type: "Class", class: "Knight", slot: 0 });
const CIRCLE: Area = { type: "Circle", radius: 5 };

describe("telegraphStyle", () => {
  it("draws someone else's heavy move in red", () => {
    expect(telegraphStyle(SLAM, CIRCLE, 7, 1)).toEqual({ color: TELEGRAPH_RED, opacity: 0.85, outlineOnly: false });
  });

  it("outlines the player's own in faint white", () => {
    expect(telegraphStyle(SLAM, CIRCLE, 1, 1)).toEqual({ color: OWN_OUTLINE, opacity: 0.4, outlineOnly: true });
  });

  it("draws nothing for a basic attack or a move that covers no ground", () => {
    expect(telegraphStyle(SLASH, { type: "Arc", range: 3, half_angle: 1 }, 7, 1)).toBeNull();
    expect(telegraphStyle(SLAM, null, 7, 1)).toBeNull();
  });
});

describe("telegraphFill", () => {
  it("fills over the wind-up", () => {
    expect(telegraphFill(0, 0.8)).toBe(0);
    expect(telegraphFill(0.4, 0.8)).toBeCloseTo(0.5);
    expect(telegraphFill(2, 0.8)).toBe(1);
  });

  it("shows full at once for a wind-up too short to fill", () => {
    expect(telegraphFill(0, MIN_FILL_SECONDS / 2)).toBe(1);
  });
});

describe("releaseFlash", () => {
  it("fades from full to nothing", () => {
    expect(releaseFlash(0)).toBe(1);
    expect(releaseFlash(RELEASE_FLASH_SECONDS / 2)).toBeCloseTo(0.5);
    expect(releaseFlash(RELEASE_FLASH_SECONDS)).toBe(0);
  });
});

describe("INTERRUPTING", () => {
  it("is what cancels a move in progress on the server: stun, stagger and death", () => {
    expect(INTERRUPTING).toBe(FLAG.stunned | FLAG.staggered | FLAG.dead);
  });
});
```

`client/src/render/fx/combat.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { skillCue } from "../../feel/cues";
import type { FxId } from "../../feel/fx";
import { type DamageEvent, HIT } from "../../feel/hits";
import { OWN_OUTLINE, RELEASE_FLASH_SECONDS, TELEGRAPH_RED } from "../../feel/telegraph";
import type { Area } from "../../protocol/Area";
import type { SkillRef } from "../../protocol/SkillRef";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import { type Actor, CombatFx, END_DELAY } from "./combat";
import type { DecalStyle } from "./decals";
import type { EmitAt, FxOutput, Mark } from "./kit";

class FakeMark implements Mark {
  readonly area: Area;
  readonly style: DecalStyle;
  x: number;
  z: number;
  facing: number;
  progress = 0;
  flashLevel = 0;
  strength = 1;
  removed = false;

  constructor(area: Area, x: number, z: number, facing: number, style: DecalStyle) {
    this.area = area;
    this.x = x;
    this.z = z;
    this.facing = facing;
    this.style = style;
  }

  place(x: number, z: number, facing: number): void {
    this.x = x;
    this.z = z;
    this.facing = facing;
  }

  fill(progress: number): void {
    this.progress = progress;
  }

  flash(level: number): void {
    this.flashLevel = level;
  }

  setOpacity(strength: number): void {
    this.strength = strength;
  }

  remove(): void {
    this.removed = true;
  }
}

class FakeOut implements FxOutput {
  played: [FxId, EmitAt][] = [];
  marks: FakeMark[] = [];

  play(id: FxId, at: EmitAt): void {
    this.played.push([id, at]);
  }

  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark {
    const mark = new FakeMark(area, x, z, facing, style);
    this.marks.push(mark);
    return mark;
  }
}

const ME = 1;
const GOLEM = 2;
const VICTIM = 3;
const SLAM: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: true };
const SMASH: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: false };
const FROST: SkillRef = { type: "Class", class: "Mage", slot: 2 };
const CIRCLE: Area = { type: "Circle", radius: 5 };
const ARC: Area = { type: "Arc", range: 3.8, half_angle: 1 };

function setup() {
  const tints: [number, number][] = [];
  const actor = (x: number, z: number): Actor => ({
    x,
    z,
    flags: 0,
    view: { tint: (color: number, seconds: number) => tints.push([color, seconds]) } as unknown as EntityView,
  });
  const actors = new Map<number, Actor>([
    [ME, actor(0, 0)],
    [GOLEM, actor(10, 0)],
    [VICTIM, actor(12, 0)],
  ]);
  const out = new FakeOut();
  const fx = new CombatFx(out, { me: ME, actor: (id) => actors.get(id) });
  return { out, fx, actors, tints };
}

function damage(over: Partial<DamageEvent>): DamageEvent {
  return { type: "Damage", target: VICTIM, attacker: GOLEM, source: SMASH, flags: 0, amount: 10, x: 12, z: 0, ...over };
}

describe("CombatFx", () => {
  it("draws a red telegraph for someone else's heavy move and keeps it under them", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SLAM, 0.8, CIRCLE, 0, 0);
    const mark = out.marks[0]!;
    expect(mark.style.color).toBe(TELEGRAPH_RED);
    expect(mark.area).toEqual(CIRCLE);
    fx.update(0.4);
    expect(mark.progress).toBeCloseTo(0.5);
    actors.get(GOLEM)!.x = 11;
    fx.update(0.6);
    expect(mark.x).toBe(11);
    expect(out.played).toEqual([]);
  });

  it("flashes on release, plays the cast there, then clears", () => {
    const { out, fx } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0.5, 0);
    fx.update(0.7);
    const mark = out.marks[0]!;
    expect(mark.flashLevel).toBe(1);
    expect(out.played).toEqual([["swipe", { x: 10, z: 0, facing: 0.5, area: ARC }]]);
    fx.update(0.7 + RELEASE_FLASH_SECONDS);
    expect(mark.removed).toBe(true);
  });

  it("outlines the player's own heavy move in white", () => {
    const { out, fx } = setup();
    fx.action(ME, { type: "Class", class: "Knight", slot: 2 }, 0.3, { type: "Circle", radius: 3.6 }, 0, 0);
    expect(out.marks[0]!.style).toMatchObject({ color: OWN_OUTLINE, outlineOnly: true });
  });

  it("draws no telegraph for a basic attack or a shot", () => {
    const { out, fx } = setup();
    fx.action(ME, { type: "Class", class: "Knight", slot: 0 }, 0.25, ARC, 0, 0);
    fx.action(GOLEM, { type: "Class", class: "Mage", slot: 1 }, 0.4, null, 0, 0);
    expect(out.marks).toEqual([]);
  });

  it("a stun before release takes the telegraph and the cast away", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0, 0);
    actors.get(GOLEM)!.flags = FLAG.stunned;
    fx.update(0.3);
    actors.get(GOLEM)!.flags = 0;
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("forgets a maker that leaves", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0, 0);
    actors.delete(GOLEM);
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("a refused press drops what it was going to show", () => {
    const { out, fx } = setup();
    fx.action(ME, FROST, 0.2, CIRCLE, 0, 0);
    fx.cancel(ME);
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("plays a burst's effect by the move that made it, sized by its radius", () => {
    const { out, fx } = setup();
    fx.burst({ type: "Burst", owner: 7, source: FROST, x: 3, z: 4, radius: 5 });
    expect(out.played).toEqual([["frost-ring", { x: 3, z: 4, facing: 0, radius: 5 }]]);
  });

  it("plays a hit's effect on the target, facing away from the attacker, and tints for frost", () => {
    const { out, fx, tints } = setup();
    fx.hit(damage({ source: FROST }));
    expect(out.played).toEqual([["frost-hit", { x: 12, z: 0, facing: Math.PI / 2 }]]);
    expect(tints).toEqual([[skillCue(FROST).tint!.color, skillCue(FROST).tint!.seconds]]);
  });

  it("greys a blocked or absorbed hit and does not tint it", () => {
    const { out, fx, tints } = setup();
    fx.hit(damage({ source: FROST, flags: HIT.blocked }));
    fx.hit(damage({ source: { type: "Class", class: "Ranger", slot: 0 }, flags: HIT.blocked, amount: 0 }));
    expect(out.played.map(([id]) => id)).toEqual(["hit-block", "hit-block"]);
    expect(tints).toEqual([]);
  });

  it("plays a blink at both ends: where the mage left and where it is drawn after", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, { type: "Class", class: "Mage", slot: 3 }, 0, null, 0, 0);
    fx.update(0);
    actors.get(GOLEM)!.z = 9;
    fx.update(END_DELAY);
    expect(out.played).toEqual([
      ["blink", { x: 10, z: 0, facing: 0, area: null }],
      ["blink", { x: 10, z: 9, facing: 0 }],
    ]);
  });

  it("celebrates a level-up where the fighter stands and a respawn where it rises", () => {
    const { out, fx } = setup();
    fx.levelUp(GOLEM);
    fx.respawned(4, 5);
    expect(out.played).toEqual([
      ["level-up", { x: 10, z: 0, facing: 0 }],
      ["respawn", { x: 4, z: 5, facing: 0 }],
    ]);
  });
});
```

Append to `client/src/render/reactions.test.ts` (and add `emissiveFor, sameGlow` to its import from `./reactions`):

```ts
describe("emissiveFor", () => {
  const red = { color: 0xff0000, level: 0.5 };
  const blue = { color: 0x0000ff, level: 0.3 };
  const white = { color: 0xffffff, level: 1 };

  it("shows a flash over a tint over a status glow", () => {
    expect(emissiveFor(white, blue, red)).toBe(white);
    expect(emissiveFor({ ...white, level: 0 }, blue, red)).toBe(blue);
    expect(emissiveFor(null, { ...blue, level: 0 }, red)).toBe(red);
  });

  it("shows the material's own when nothing glows", () => {
    expect(emissiveFor(null, null, null)).toBeNull();
    expect(emissiveFor({ ...white, level: 0 }, null, { ...red, level: 0 })).toBeNull();
  });
});

describe("sameGlow", () => {
  it("compares colour and level, and nothing with nothing", () => {
    expect(sameGlow(null, null)).toBe(true);
    expect(sameGlow({ color: 1, level: 0.5 }, { color: 1, level: 0.5 })).toBe(true);
    expect(sameGlow({ color: 1, level: 0.5 }, { color: 1, level: 0.4 })).toBe(false);
    expect(sameGlow({ color: 1, level: 0.5 }, null)).toBe(false);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/feel/telegraph.test.ts src/render/fx/combat.test.ts src/render/reactions.test.ts`
Expected: FAIL — modules and exports not found.

- [ ] **Step 3: Telegraph rules**

`client/src/feel/telegraph.ts`:

```ts
import type { Area } from "../protocol/Area";
import { FLAG } from "../ui/status";
import type { SkillCue } from "./cues";

/** Anyone else's heavy move. */
export const TELEGRAPH_RED = 0xff3b30;
/** The player's own: a faint white outline. */
export const OWN_OUTLINE = 0xffffff;
/** A wind-up shorter than this is too quick to fill; its telegraph shows full at once. */
export const MIN_FILL_SECONDS = 0.05;
/** Seconds the flash at release lasts. */
export const RELEASE_FLASH_SECONDS = 0.2;
/** While any of these is set the move in progress is cancelled, as Fighter::interrupt does. */
export const INTERRUPTING = FLAG.stunned | FLAG.staggered | FLAG.dead;

export interface TelegraphStyle {
  color: number;
  opacity: number;
  outlineOnly: boolean;
}

/** How `maker`'s move is drawn on the ground for player `me`; null when it is not. */
export function telegraphStyle(cue: SkillCue, area: Area | null, maker: number, me: number): TelegraphStyle | null {
  if (!cue.telegraph || !area) return null;
  return maker === me
    ? { color: OWN_OUTLINE, opacity: 0.4, outlineOnly: true }
    : { color: TELEGRAPH_RED, opacity: 0.85, outlineOnly: false };
}

/** How far a telegraph has filled `age` seconds into a `windup`. */
export function telegraphFill(age: number, windup: number): number {
  if (windup < MIN_FILL_SECONDS) return 1;
  return Math.max(0, Math.min(1, age / windup));
}

/** The release flash `since` seconds after the move went off: 1 falling to 0. */
export function releaseFlash(since: number): number {
  return Math.max(0, 1 - since / RELEASE_FLASH_SECONDS);
}
```

In `client/src/feel/hits.ts`, beside `DamageEvent`:

```ts
export type BurstEvent = Extract<Event, { type: "Burst" }>;
```

- [ ] **Step 4: A tint over the body**

In `client/src/render/reactions.ts`, append:

```ts
/** A colour shown over a body's materials, from 0 (none) to 1. */
export interface Glow {
  color: number;
  level: number;
}

/** How strongly a tint shows when it starts; it fades to nothing over its time. */
export const TINT_LEVEL = 0.6;

/** What a body's emissive shows: a hit flash over a timed tint over its statuses' glow; null for its own. */
export function emissiveFor(flash: Glow | null, tint: Glow | null, status: Glow | null): Glow | null {
  for (const glow of [flash, tint, status]) if (glow && glow.level > 0) return glow;
  return null;
}

export function sameGlow(a: Glow | null, b: Glow | null): boolean {
  return a === b || (a !== null && b !== null && a.color === b.color && a.level === b.level);
}
```

In `client/src/render/entityView.ts`, add to `EntityView` after `flash`:

```ts
  /** Tints the body `color` for `seconds`, fading; a flash shows over it. */
  tint(color: number, seconds: number): void;
```

In `client/src/render/characters.ts`:
- import `type Glow, TINT_LEVEL, emissiveFor, sameGlow` from `./reactions` beside the existing imports;
- add fields after `private frozen = 0;`:

```ts
  private tintColor = 0;
  private tintLeft = 0;
  private tintSeconds = 1;
  /** The emissive last written, so materials are only touched when it changes. */
  private shown: Glow | null = null;
```

- replace `flash` and the end of `update` and `showFlash`:

```ts
  flash(color: number): void {
    this.flashColor = color;
    this.flashLeft = FLASH_SECONDS;
    this.showGlow();
  }

  tint(color: number, seconds: number): void {
    this.tintColor = color;
    this.tintLeft = seconds;
    this.tintSeconds = Math.max(seconds, 1e-3);
  }
```

In `update`, replace

```ts
    if (this.flashLeft > 0) {
      this.flashLeft = Math.max(0, this.flashLeft - dt);
      this.showFlash();
    }
```

with

```ts
    this.flashLeft = Math.max(0, this.flashLeft - dt);
    this.tintLeft = Math.max(0, this.tintLeft - dt);
    this.showGlow();
```

and replace `showFlash` with:

```ts
  /** Writes the strongest glow wanted now, or the materials' own once none is. */
  private showGlow(): void {
    const glow = emissiveFor(
      { color: this.flashColor, level: flashLevel(this.flashLeft) },
      { color: this.tintColor, level: TINT_LEVEL * (this.tintLeft / this.tintSeconds) },
      null,
    );
    if (sameGlow(glow, this.shown)) return;
    this.shown = glow;
    for (const { material, original } of this.materials) showEmissive(material, original, glow?.color ?? 0, glow?.level ?? 0);
  }
```

- [ ] **Step 5: The director**

`client/src/render/fx/combat.ts`:

```ts
import { type SkillCue, skillCue } from "../../feel/cues";
import type { FxId } from "../../feel/fx";
import { type BurstEvent, type DamageEvent, HIT, type HealedEvent } from "../../feel/hits";
import { INTERRUPTING, releaseFlash, telegraphFill, telegraphStyle } from "../../feel/telegraph";
import type { Area } from "../../protocol/Area";
import type { SkillRef } from "../../protocol/SkillRef";
import type { EntityView } from "../entityView";
import type { FxOutput, Mark } from "./kit";

/** Seconds after a teleport goes off that its arrival plays, once the body is drawn there. */
export const END_DELAY = 0.15;

/** A fighter as this client draws it. */
export interface Actor {
  x: number;
  z: number;
  flags: number;
  view: EntityView;
}

/** The fighters on stage. */
export interface Stage {
  readonly me: number;
  actor(id: number): Actor | undefined;
}

/** A move between its press and the end of its release flash. */
interface Pending {
  id: number;
  cue: SkillCue;
  started: number;
  windup: number;
  area: Area | null;
  facing: number;
  mark: Mark | null;
  /** When it went off; null during the wind-up. */
  released: number | null;
}

/** An effect due where a fighter is drawn at a later moment. */
interface Later {
  id: number;
  at: number;
  fx: FxId;
}

/** Turns fight events into what they look like: telegraphs, casts, bursts and hit effects. */
export class CombatFx {
  private out: FxOutput;
  private stage: Stage;
  private pending: Pending[] = [];
  private later: Later[] = [];

  constructor(out: FxOutput, stage: Stage) {
    this.out = out;
    this.stage = stage;
  }

  /**
   * `id` started `skill` facing `facing` at `now` (seconds): the server's `Action`, or the
   * player's own predicted press. Its telegraph shows now, its cast when the wind-up ends.
   */
  action(id: number, skill: SkillRef, windup: number, area: Area | null, facing: number, now: number): void {
    this.cancel(id);
    const actor = this.stage.actor(id);
    if (!actor) return;
    const cue = skillCue(skill);
    const style = telegraphStyle(cue, area, id, this.stage.me);
    const mark = style && area ? this.out.mark(area, actor.x, actor.z, facing, style) : null;
    this.pending.push({ id, cue, started: now, windup, area, facing, mark, released: null });
  }

  /** Drops what `id`'s move still winding up was going to show: the server refused it. */
  cancel(id: number): void {
    this.pending = this.pending.filter((p) => {
      if (p.id !== id || p.released !== null) return true;
      p.mark?.remove();
      return false;
    });
  }

  burst(e: BurstEvent): void {
    const fx = skillCue(e.source).burst;
    if (fx) this.out.play(fx, { x: e.x, z: e.z, facing: 0, radius: e.radius });
  }

  hit(e: DamageEvent): void {
    const target = this.stage.actor(e.target);
    const at = target ?? { x: e.x, z: e.z };
    const from = e.attacker === null ? undefined : this.stage.actor(e.attacker);
    // Facing away from the attacker, so effects placed "behind" land between the two.
    const facing = from ? Math.atan2(at.x - from.x, at.z - from.z) : 0;
    const cue = skillCue(e.source);
    const blocked = (e.flags & HIT.blocked) !== 0;
    const fx = blocked ? "hit-block" : cue.hit;
    if (fx) this.out.play(fx, { x: at.x, z: at.z, facing });
    if (cue.tint && !blocked) target?.view.tint(cue.tint.color, cue.tint.seconds);
  }

  healed(e: HealedEvent): void {
    const at = this.stage.actor(e.target) ?? e;
    this.out.play("heal", { x: at.x, z: at.z, facing: 0 });
  }

  levelUp(id: number): void {
    const actor = this.stage.actor(id);
    if (actor) this.out.play("level-up", { x: actor.x, z: actor.z, facing: 0 });
  }

  /** A fighter came back to life at (x, z). */
  respawned(x: number, z: number): void {
    this.out.play("respawn", { x, z, facing: 0 });
  }

  /** `id` left: nothing of theirs plays any more. */
  forget(id: number): void {
    for (const p of this.pending) if (p.id === id) p.mark?.remove();
    this.pending = this.pending.filter((p) => p.id !== id);
    this.later = this.later.filter((l) => l.id !== id);
  }

  /** Moves telegraphs along, sets off moves whose wind-up is over and plays what has come due. */
  update(now: number): void {
    const keep: Pending[] = [];
    for (const p of this.pending) {
      if (p.released === null) {
        const actor = this.stage.actor(p.id);
        if (!actor || (actor.flags & INTERRUPTING) !== 0) {
          p.mark?.remove();
          continue;
        }
        p.mark?.place(actor.x, actor.z, p.facing);
        p.mark?.fill(telegraphFill(now - p.started, p.windup));
        if (now - p.started < p.windup) {
          keep.push(p);
          continue;
        }
        p.released = now;
        if (p.cue.cast) this.out.play(p.cue.cast, { x: actor.x, z: actor.z, facing: p.facing, area: p.area });
        if (p.cue.end) this.later.push({ id: p.id, at: now + END_DELAY, fx: p.cue.end });
      }
      const flash = releaseFlash(now - p.released);
      if (!p.mark || flash <= 0) {
        p.mark?.remove();
        continue;
      }
      p.mark.flash(flash);
      p.mark.setOpacity(flash);
      keep.push(p);
    }
    this.pending = keep;
    this.later = this.later.filter((l) => {
      if (now < l.at) return true;
      const actor = this.stage.actor(l.id);
      if (actor) this.out.play(l.fx, { x: actor.x, z: actor.z, facing: 0 });
      return false;
    });
  }
}
```

- [ ] **Step 6: Run the tests**

Run: `cd client && npx vitest run src/feel src/render && npm run typecheck`
Expected: PASS.

- [ ] **Step 7: Wire it into the game**

In `client/src/render/effects.ts`: delete the `case "Burst":` branch of `handle` and make `ring` private again (`private ring(`). It now serves only exploding `ShotEnded`s until Task 6.

In `client/src/game/game.ts`:

Imports:

```ts
import { CombatFx, type Stage } from "../render/fx/combat";
import { FxKit } from "../render/fx/kit";
```

After `let effects: Effects | null = null;`:

```ts
  let fx: FxKit | null = null;
  let combat: CombatFx | null = null;
  /** The fighters as drawn, for the effects that follow them. */
  const stage: Stage = {
    get me() {
      return myId;
    },
    actor: (id) => entities.get(id),
  };
```

In `beginOwn`, after `me.view.playAction(skill.anim, blowAt(skill), skill.lock);`:

```ts
    const cls = myClass();
    if (cls) combat?.action(myId, { type: "Class", class: cls, slot: press.slot }, skill.windup, skill.area, facing, now / 1000);
```

In the refusal loop, replace `if (refused.seq === actions?.latest) entity.view.cancelAction();` with:

```ts
              if (refused.seq === actions?.latest) {
                entity.view.cancelAction();
                combat?.cancel(myId);
              }
```

In `handleEvent`:

```ts
      case "Action":
        // A move we predicted is already playing.
        if (event.id === myId && event.skill.type === "Class" && actions?.heard(event.skill.slot)) break;
        entities.get(event.id)?.view.playAction(event.anim, event.windup, event.lock);
        combat?.action(event.id, event.skill, event.windup, event.area, Math.atan2(event.dir_x, event.dir_z), performance.now() / 1000);
        break;
      case "Damage":
        batchShakes.push(showHit(event));
        combat?.hit(event);
        break;
      case "Burst":
        combat?.burst(event);
        break;
```

In the `Healed` case, after the number: `combat?.healed(event);`. In the `LevelUp` case, replace `effects?.ring(entity.x, entity.z, 2.5);` with `combat?.levelUp(event.id);`.

In the `World` case, replace `effects = new Effects(...)` with:

```ts
        fx = new FxKit(world.scene, world.heightAt);
        effects = new Effects(world.scene, world.heightAt, assets.props);
        combat = new CombatFx(fx, stage);
```

In `Despawned`, after `entities.delete(msg.id);`: `combat?.forget(msg.id);`.

In `frame`, replace `effects?.update(frameDt);` with:

```ts
    effects?.update(frameDt);
    combat?.update(now / 1000);
    fx?.update(frameDt, world.camera, window.innerHeight * Math.min(window.devicePixelRatio, 2));
```

- [ ] **Step 8: Check and commit**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

```bash
git add client/src
git commit -m "Draw telegraphs and play each move's cast, burst and hit effects"
```

---

### Task 5: The effects gallery

A dev-only page that fakes the server's events for every move and plays them through the game's own effect code. Later tasks add to it.

**Files:**
- Create: `client/fx.html`, `client/src/gallery/moves.ts`, `client/src/gallery/main.ts`
- Test: `client/src/gallery/moves.test.ts`

**Interfaces:**
- Consumes: `CombatFx`, `Stage`, `FxKit`, `Effects`, `hitFeedback`, `loadAssets`, the motion fixture's `kits`.
- Produces: `MoveSpec`, `Step { at, event }`, `classMove(cls, slot, info)`, `MONSTER_MOVES`, `landing(move, gap, dir?)`, `moveEvents(move, caster, target, gap, ids, dir?)`.

- [ ] **Step 1: Write the failing test**

`client/src/gallery/moves.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { HIT } from "../feel/hits";
import motion from "../game/__fixtures__/motion.json";
import type { ClassId } from "../protocol/ClassId";
import type { Event } from "../protocol/Event";
import type { SkillInfo } from "../protocol/SkillInfo";
import { MONSTER_MOVES, type MoveSpec, type Step, classMove, landing, moveEvents } from "./moves";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
const GAP = 4;
const ids = () => {
  let n = 100;
  return { next: () => ++n };
};
const of = <T extends Event["type"]>(steps: Step[], type: T) =>
  steps.filter((s) => s.event.type === type) as { at: number; event: Extract<Event, { type: T }> }[];

describe("gallery moves", () => {
  it("starts every class and monster move with its Action", () => {
    const moves: MoveSpec[] = [];
    for (const cls of Object.keys(KITS) as ClassId[]) KITS[cls].forEach((info, slot) => moves.push(classMove(cls, slot, info)));
    for (const m of Object.values(MONSTER_MOVES)) moves.push(m.attack, ...(m.special ? [m.special] : []));
    for (const move of moves) {
      const steps = moveEvents(move, 1, 2, GAP, ids());
      expect(steps[0]!.event, move.name).toMatchObject({ type: "Action", id: 1, skill: move.skill, windup: move.windup, area: move.area });
    }
  });

  it("sets off a frost nova as a burst named for it", () => {
    const nova = classMove("Mage", 2, KITS.Mage[2]!);
    const [burst] = of(moveEvents(nova, 1, 2, GAP, ids()), "Burst");
    expect(burst!.at).toBe(nova.windup);
    expect(burst!.event).toMatchObject({ source: { type: "Class", class: "Mage", slot: 2 }, radius: 5 });
  });

  it("flies a fireball to the target and bursts it there, heavy", () => {
    const fireball = classMove("Mage", 1, KITS.Mage[1]!);
    const steps = moveEvents(fireball, 1, 2, GAP, ids());
    const [ended] = of(steps, "ShotEnded");
    const [hit] = of(steps, "Damage");
    expect(of(steps, "Shot")[0]!.at).toBe(fireball.windup);
    expect(ended!.event.burst).toBe(3);
    expect(ended!.at).toBeCloseTo(fireball.windup + (GAP - 0.8) / 18);
    expect(hit!.at).toBe(ended!.at);
    expect(hit!.event.flags & HIT.heavy).toBe(HIT.heavy);
  });

  it("lands a leap chop short of the target and bursts where it lands", () => {
    const leap = classMove("Barbarian", 1, KITS.Barbarian[1]!);
    const [burst] = of(moveEvents(leap, 1, 2, GAP, ids()), "Burst");
    expect(burst!.event.z).toBeCloseTo(GAP - 1.2);
    expect(burst!.at).toBeCloseTo(leap.windup + leap.dash!.duration);
  });

  it("rolls a dodge its full length in any direction but toward the target", () => {
    const dodge = classMove("Rogue", 4, KITS.Rogue[4]!);
    expect(landing(dodge, GAP, { x: 1, z: 0 })).toEqual({ x: 5, z: 0 });
    expect(of(moveEvents(dodge, 1, 2, GAP, ids(), { x: 1, z: 0 }), "Damage")).toEqual([]);
  });
});
```

- [ ] **Step 2: Run it to see it fail**

Run: `cd client && npx vitest run src/gallery`
Expected: FAIL — `./moves` not found.

- [ ] **Step 3: Fake moves**

`client/src/gallery/moves.ts`:

```ts
import { HIT } from "../feel/hits";
import type { Anim } from "../protocol/Anim";
import type { Area } from "../protocol/Area";
import type { ClassId } from "../protocol/ClassId";
import type { DeployableKind } from "../protocol/DeployableKind";
import type { Event } from "../protocol/Event";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { SkillInfo } from "../protocol/SkillInfo";
import type { SkillRef } from "../protocol/SkillRef";

/** What the gallery needs to fake a move the way the server reports it. Looks only; not the rules. */
export interface MoveSpec {
  skill: SkillRef;
  name: string;
  anim: Anim;
  windup: number;
  lock: number;
  area: Area | null;
  heavy: boolean;
  dash: { distance: number; duration: number } | null;
  teleport: number;
  shots: { kind: ProjectileKind; count: number; spread: number; speed: number; range: number; burst: number } | null;
  /** Radius of the area burst it sets off when it goes off (after any dash); 0 for none. */
  nova: number;
  deploy: DeployableKind | null;
  /** Heals its maker over the next seconds. */
  heals: boolean;
}

/** An event and when, in seconds after the press, the server would send it. */
export interface Step {
  at: number;
  event: Event;
}

// Copied from crates/game/src/combat/defs.rs: what the kit the client gets does not say.
const EXPLODES: Partial<Record<ProjectileKind, number>> = { Bomb: 3.5, Fireball: 3.0, Roots: 2.5 };
const LANDING_NOVA: Record<string, number> = { "Barbarian:1": 3.0 };
const DEPLOYS: Record<string, DeployableKind> = { "Engineer:1": "Turret", "Ranger:3": "Trap" };
const HEALS = new Set(["Engineer:3", "Druid:3"]);
const MUZZLE = 0.8;
const TRAP_RADIUS = 1.6;
const TURRET_SHOT = { speed: 24, range: 16 };

export function classMove(cls: ClassId, slot: number, info: SkillInfo): MoveSpec {
  const key = `${cls}:${slot}`;
  const m = info.motion;
  const v = info.volley;
  return {
    skill: { type: "Class", class: cls, slot },
    name: info.name,
    anim: info.anim,
    windup: info.windup,
    lock: info.lock,
    area: info.area,
    heavy: info.heavy,
    dash: m?.type === "Dash" ? { distance: m.distance, duration: m.duration } : null,
    teleport: m?.type === "Teleport" ? m.distance : 0,
    shots: v ? { kind: v.kind, count: v.count, spread: v.spread, speed: v.speed, range: v.range, burst: EXPLODES[v.kind] ?? 0 } : null,
    nova: info.area?.type === "Circle" ? info.area.radius : (LANDING_NOVA[key] ?? 0),
    deploy: DEPLOYS[key] ?? null,
    heals: HEALS.has(key),
  };
}

const arc = (range: number, half_angle: number): Area => ({ type: "Arc", range, half_angle });
const circle = (radius: number): Area => ({ type: "Circle", radius });

function monster(
  kind: MonsterKind,
  special: boolean,
  name: string,
  anim: Anim,
  windup: number,
  lock: number,
  area: Area | null,
  heavy: boolean,
  extra: Partial<MoveSpec> = {},
): MoveSpec {
  return {
    skill: { type: "Monster", kind, special },
    name,
    anim,
    windup,
    lock,
    area,
    heavy,
    dash: null,
    teleport: 0,
    shots: null,
    nova: area?.type === "Circle" ? area.radius : 0,
    deploy: null,
    heals: false,
    ...extra,
  };
}

const bolts = (count: number, spread: number, speed: number) => ({ kind: "Bolt" as const, count, spread, speed, range: 18, burst: 0 });

// Copied from crates/game/src/monsters/defs.rs.
export const MONSTER_MOVES: Record<MonsterKind, { attack: MoveSpec; special: MoveSpec | null }> = {
  SkeletonMinion: { attack: monster("SkeletonMinion", false, "Slash", "Slash", 0.4, 0.8, arc(2.4, 0.9), false), special: null },
  SkeletonRogue: { attack: monster("SkeletonRogue", false, "Stab", "Stab", 0.25, 0.5, arc(2.2, 0.7), false), special: null },
  SkeletonWarrior: {
    attack: monster("SkeletonWarrior", false, "Chop", "Chop", 0.5, 0.9, arc(2.8, 1.0), false),
    special: monster("SkeletonWarrior", true, "Shield Bash", "Stab", 0.35, 0.7, arc(2.6, 0.8), true),
  },
  SkeletonMage: {
    attack: monster("SkeletonMage", false, "Bolt", "Cast", 0.6, 0.9, null, false, { shots: bolts(1, 0, 14) }),
    special: null,
  },
  Necromancer: {
    attack: monster("Necromancer", false, "Dark Bolts", "Cast", 0.5, 0.8, null, false, { shots: bolts(3, 0.25, 15) }),
    special: monster("Necromancer", true, "Chill", "CastLong", 0.5, 0.9, circle(4.5), true),
  },
  SkeletonGolem: {
    attack: monster("SkeletonGolem", false, "Smash", "Chop", 0.7, 1.2, arc(3.8, 1.0), true),
    special: monster("SkeletonGolem", true, "Slam", "Spin", 0.8, 1.4, circle(5), true),
  },
  OrcRaider: { attack: monster("OrcRaider", false, "Chop", "Chop", 0.4, 0.75, arc(2.6, 0.9), false), special: null },
  OrcBrute: {
    attack: monster("OrcBrute", false, "Cleave", "Chop", 0.65, 1.1, arc(3.4, 1.0), true),
    special: monster("OrcBrute", true, "Stomp", "Spin", 0.5, 1.0, arc(3.2, 1.2), true),
  },
  PlantWarrior: {
    attack: monster("PlantWarrior", false, "Spear", "Stab", 0.4, 0.8, arc(3.0, 0.5), false),
    special: monster("PlantWarrior", true, "Thorn Shot", "Throw", 0.45, 0.8, null, true, {
      shots: { kind: "Thorn", count: 1, spread: 0, speed: 18, range: 16, burst: 0 },
    }),
  },
  Werewolf: {
    attack: monster("Werewolf", false, "Claw", "Slash", 0.25, 0.55, arc(2.4, 1.0), false),
    special: monster("Werewolf", true, "Pounce", "Chop", 0.1, 0.5, { type: "Line", length: 6, width: 1.5 }, true, {
      dash: { distance: 6, duration: 0.3 },
    }),
  },
  BlackKnight: {
    attack: monster("BlackKnight", false, "Dark Slash", "Slash", 0.5, 0.9, arc(3.6, 1.0), true),
    special: monster("BlackKnight", true, "Whirlwind", "Spin", 0.4, 1.0, circle(4.5), true),
  },
};

/** Where the maker of `move` ends up going along `dir`: a dash straight at the target stops at arm's length. */
export function landing(move: MoveSpec, gap: number, dir = { x: 0, z: 1 }): { x: number; z: number } {
  const reach = move.dash?.distance ?? 0;
  const length = dir.z > 0.99 ? Math.min(reach, gap - 1.2) : reach;
  return { x: dir.x * length, z: dir.z * length };
}

/**
 * The events the server would send for `move`, made by `caster` standing at the origin and
 * facing `dir`, with `target` standing `gap` metres along +Z.
 */
export function moveEvents(
  move: MoveSpec,
  caster: number,
  target: number,
  gap: number,
  ids: { next(): number },
  dir = { x: 0, z: 1 },
): Step[] {
  const steps: Step[] = [];
  const at = (t: number, event: Event) => steps.push({ at: t, event });
  const hit = (t: number) =>
    at(t, {
      type: "Damage",
      target,
      attacker: caster,
      source: move.skill,
      flags: move.heavy ? HIT.heavy | HIT.knockback : 0,
      amount: 12,
      x: 0,
      z: gap,
    });
  at(0, { type: "Action", id: caster, anim: move.anim, skill: move.skill, windup: move.windup, lock: move.lock, area: move.area, dir_x: dir.x, dir_z: dir.z });
  const go = move.windup + (move.dash?.duration ?? 0);
  const end = landing(move, gap, dir);
  if (move.shots) {
    const { kind, count, spread, speed, range, burst } = move.shots;
    for (let i = 0; i < count; i++) {
      const offset = count > 1 ? -spread + (2 * spread * i) / (count - 1) : 0;
      const dx = Math.sin(offset);
      const dz = Math.cos(offset);
      const id = ids.next();
      at(move.windup, { type: "Shot", id, owner: caster, kind, x: dx * MUZZLE, z: dz * MUZZLE, dir_x: dx, dir_z: dz, speed, range });
      if (Math.abs(offset) < 1e-6) {
        const t = move.windup + (gap - MUZZLE) / speed;
        at(t, { type: "ShotEnded", id, x: 0, z: gap, burst });
        hit(t);
      } else {
        at(move.windup + range / speed, { type: "ShotEnded", id, x: dx * (MUZZLE + range), z: dz * (MUZZLE + range), burst: 0 });
      }
    }
  } else if (move.nova > 0) {
    at(go, { type: "Burst", owner: caster, source: move.skill, x: end.x, z: end.z, radius: move.nova });
    if (Math.hypot(end.x, gap - end.z) <= move.nova + 0.5) hit(go);
  } else if (move.area?.type === "Arc" || (move.area?.type === "Line" && move.heavy)) {
    hit(go);
  }
  if (move.deploy) {
    const id = ids.next();
    const [x, z] = [0, 1.5];
    at(move.windup, { type: "Deployed", id, kind: move.deploy, x, z });
    if (move.deploy === "Trap") {
      at(move.windup + 1, { type: "Burst", owner: caster, source: move.skill, x, z, radius: TRAP_RADIUS });
      at(move.windup + 1, { type: "Undeployed", id });
    } else {
      for (const k of [1, 2, 3]) {
        const shot = ids.next();
        const t = move.windup + k;
        const lands = t + (gap - z) / TURRET_SHOT.speed;
        at(t, { type: "Shot", id: shot, owner: caster, kind: "TurretShot", x, z, dir_x: 0, dir_z: 1, ...TURRET_SHOT });
        at(lands, { type: "ShotEnded", id: shot, x: 0, z: gap, burst: 0 });
        hit(lands);
      }
      at(move.windup + 4, { type: "Undeployed", id });
    }
  }
  if (move.heals) for (const k of [1, 2]) at(move.windup + k, { type: "Healed", target: caster, amount: 10, x: 0, z: 0 });
  return steps.sort((a, b) => a.at - b.at);
}
```

- [ ] **Step 4: Run the test**

Run: `cd client && npx vitest run src/gallery`
Expected: PASS.

- [ ] **Step 5: The page**

`client/fx.html` (Vite serves it in dev; `vite build` builds only `index.html`):

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>FightWorld effects</title>
    <style>
      body { margin: 0; background: #1d2a1d; color: #eee; font: 13px system-ui, sans-serif; overflow: hidden; }
      canvas { display: block; width: 100vw; height: 100vh; }
      #panel { position: fixed; top: 0; left: 0; bottom: 0; width: 280px; overflow: auto; background: rgba(0, 0, 0, 0.6); padding: 8px; box-sizing: border-box; }
      #panel h2 { font-size: 12px; margin: 10px 0 4px; color: #ffd166; }
      #panel button { margin: 2px; font-size: 12px; }
    </style>
  </head>
  <body>
    <canvas id="stage"></canvas>
    <div id="panel"></div>
    <script type="module" src="/src/gallery/main.ts"></script>
  </body>
</html>
```

`client/src/gallery/main.ts`:

```ts
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { loadAssets } from "../assets/load";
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
import { FxKit } from "../render/fx/kit";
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
    renderer.setSize(window.innerWidth, window.innerHeight, false);
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
  };
  window.addEventListener("resize", resize);
  resize();

  const assets = await loadAssets();
  const heightAt = () => 0;
  const fx = new FxKit(scene, heightAt);
  const effects = new Effects(scene, heightAt, assets.props);
  const bodies = new Map<number, Body>();
  // Mutable `me`: the View button switches whose telegraphs these are.
  const stage = { me: NOBODY, actor: (id: number) => bodies.get(id) };
  const combat = new CombatFx(fx, stage);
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

  const play = (spec: MoveSpec, view: EntityView, toward = { x: 0, z: 1 }) => {
    reset();
    place(CASTER, view, 0, 0, 0);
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
        body.view.playAction(event.anim, event.windup, event.lock);
        combat.action(event.id, event.skill, event.windup, event.area, Math.atan2(event.dir_x, event.dir_z), clock);
        if (move?.dash) {
          const to = landing(move, GAP, dir);
          glides.push({ body, from: { x: body.x, z: body.z }, to, start: clock + move.windup, end: clock + move.windup + move.dash.duration });
        }
        if (move && move.teleport > 0) {
          const to = { x: body.x + dir.x * move.teleport, z: body.z + dir.z * move.teleport };
          glides.push({ body, from: { x: body.x, z: body.z }, to, start: clock + move.windup, end: clock + move.windup });
        }
        break;
      }
      case "Damage": {
        const target = bodies.get(event.target);
        if (!target) break;
        const feel = hitFeedback(event, stage.me, settings, 0);
        target.view.flash(feel.flash);
        target.view.react(feel.react);
        combat.hit(event);
        if ((event.flags & HIT.knockback) !== 0) {
          glides.push({ body: target, from: { x: target.x, z: target.z }, to: { x: target.x, z: target.z + 2 }, start: clock, end: clock + 0.15 });
        }
        break;
      }
      case "Burst":
        combat.burst(event);
        break;
      case "Healed":
        combat.healed(event);
        break;
      default:
        effects.handle(event, stage.me);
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
  button(viewRow, "Speed 1×", (b) => {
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
      const go = () => play(spec, assets.monsters(kind));
      plays.set(`${kind}:${key}`, go);
      button(row, spec.name, go);
    }
  }

  // ?play=Mage:2 plays a move once everything has loaded; ?speed=0.25 slows time.
  const params = new URLSearchParams(window.location.search);
  speed = Number(params.get("speed") ?? 1) || 1;
  plays.get(params.get("play") ?? "")?.();

  let last = performance.now();
  const frame = (now: number) => {
    requestAnimationFrame(frame);
    const dt = ((now - last) / 1000) * speed;
    last = now;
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
    for (const body of bodies.values()) {
      body.view.object.position.set(body.x, 0, body.z);
      body.view.object.rotation.y = body.facing;
      body.view.update(dt);
    }
    combat.update(clock);
    effects.update(dt);
    fx.update(dt, camera, window.innerHeight * renderer.getPixelRatio());
    controls.update();
    renderer.render(scene, camera);
  };
  requestAnimationFrame(frame);
}

void main();
```

- [ ] **Step 6: Typecheck, build and look**

Run: `cd client && npm run typecheck && npm run build && ls dist`
Expected: PASS; `dist` holds `index.html` and `assets/` but no `fx.html`.

Start the dev server with `preview_start` `{ name: "client-dev" }`, then navigate the Browser pane to `http://localhost:5173/fx.html?speed=0.25`. Check `read_console_messages` for errors (expect none). Click and screenshot, at least:
- Skeleton Golem → Slam: a red circle fills from the rim inward, flashes, a dust ring and cracks burst.
- Click "Telegraphs: someone else's" to switch to "mine", then Knight → Whirlwind: a faint white outline only, then the steel-blue swirl.
- Knight → Slash: no telegraph, a white swipe of the arc's shape.
- Mage → Frost Nova: ice ring and shards; the target turns blue for a moment.
- Mage → Blink: purple puffs where the mage leaves and where it lands.
- Barbarian → Leap Chop: a red line telegraph, then a dust crater where the leap lands.

Fix anything that looks wrong (for example a decal hidden under the ground, or particles too small to see) in the recipe or kit before committing.

- [ ] **Step 7: Commit**

```bash
git add client/fx.html client/src/gallery
git commit -m "Add a dev-only effects gallery that plays every move on dummy fighters"
```

---

### Task 6: Projectiles: models, glows, trails, spins, launches, impacts and explosions

**Files:**
- Modify: `tools/import-assets/import.mjs` (adventurers: `arrow_bow`); run it (adds `client/public/assets/models/adventurers/arrow_bow.*`, updates `manifest.json`)
- Modify: `client/src/render/effects.ts` (projectiles by `PROJECTILE_CUES`)
- Modify: `client/src/game/game.ts`, `client/src/gallery/main.ts` (`new Effects(fx, …)`)
- Test: `client/src/render/effects.test.ts`

**Interfaces:**
- Consumes: `PROJECTILE_CUES`, `ShotLook` (Task 3); `FxKit` (`play`, `fallback`, `trails`), `Ribbon`, `fxTexture` (Task 2).
- Produces: `Effects(fx: FxKit, scene, heightAt, props)`; `spinStep(spin, dt)`.

- [ ] **Step 1: Write the failing test**

`client/src/render/effects.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { spinStep } from "./effects";

describe("spinStep", () => {
  it("turns a shot end over end by its turns per second", () => {
    expect(spinStep(3, 0.5)).toBeCloseTo(3 * Math.PI);
    expect(spinStep(0, 1)).toBe(0);
  });
});
```

Run: `cd client && npx vitest run src/render/effects.test.ts`
Expected: FAIL — `spinStep` is not exported.

- [ ] **Step 2: Import the arrow**

In `tools/import-assets/import.mjs`, add `"arrow_bow",` to the `adventurers` names after `"bow_withString",`. Then:

Run: `node tools/import-assets/import.mjs && git status --short client/public/assets`
Expected: `Copied … files`; new `models/adventurers/arrow_bow.gltf` and `arrow_bow.bin`, and `manifest.json` modified (it gains `"arrow_bow"`). The ranger texture it uses is already there for the bow.

- [ ] **Step 3: Projectiles by cue**

Replace `client/src/render/effects.ts`:

```ts
import * as THREE from "three";
import { PROJECTILE_CUES, type ShotLook } from "../feel/projectiles";
import type { Event } from "../protocol/Event";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { Volley } from "../protocol/Volley";
import type { FxKit } from "./fx/kit";
import { fxTexture } from "./fx/textures";
import type { Ribbon } from "./fx/trails";
import { ADOPT_SECONDS, FADE_SECONDS, MUZZLE, ORPHAN_SECONDS, matchShot, volleyDirs } from "./ownShots";
import type { PropLibrary } from "./props";

/** Height above the ground at which shots fly. */
const SHOT_HEIGHT = 1.3;

/** Radians a shot spinning `spin` turns per second turns in `dt` seconds. */
export function spinStep(spin: number, dt: number): number {
  return spin * Math.PI * 2 * dt;
}

interface Flying {
  kind: ProjectileKind;
  /** Turned along the flight. */
  object: THREE.Group;
  /** The look inside it, which may spin. */
  body: THREE.Object3D;
  trail: Ribbon | null;
  x: number;
  z: number;
  dirX: number;
  dirZ: number;
  speed: number;
  left: number;
  /** Drawn this far off its path, easing away over `blend` seconds after a predicted shot is claimed. */
  offX: number;
  offZ: number;
  blend: number;
}

/** A projectile launched for the player's predicted move, waiting for the server's. */
interface OwnShot extends Flying {
  seq: number;
  travelled: number;
  age: number;
  /** Seconds of fading left, once it fades. */
  fading: number | null;
  dropped: boolean;
}

type ShotEvent = Extract<Event, { type: "Shot" }>;

/** Sets the opacity of everything drawn in `object`. */
function setOpacity(object: THREE.Object3D, opacity: number): void {
  object.traverse((node) => {
    const material = (node as Partial<THREE.Mesh>).material as THREE.Material | undefined;
    if (material) material.opacity = opacity;
  });
}

/** Projectiles and deployables: what combat adds to the scene besides characters and effects. */
export class Effects {
  private fx: FxKit;
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;
  private props: PropLibrary;
  private shots = new Map<number, Flying>();
  private own: OwnShot[] = [];
  private deployed = new Map<number, THREE.Object3D>();
  private box = new THREE.BoxGeometry(1, 1, 1);

  constructor(fx: FxKit, scene: THREE.Scene, heightAt: (x: number, z: number) => number, props: PropLibrary) {
    this.fx = fx;
    this.scene = scene;
    this.heightAt = heightAt;
    this.props = props;
  }

  /** A `kind` of shot flying along (dirX, dirZ); `fadeable` ones get materials of their own. */
  private launch(kind: ProjectileKind, dirX: number, dirZ: number, fadeable: boolean) {
    const cue = PROJECTILE_CUES[kind];
    const body = this.look(cue.look, fadeable);
    const object = new THREE.Group();
    object.add(body);
    object.rotation.y = Math.atan2(dirX, dirZ);
    this.scene.add(object);
    const trail = cue.trail ? this.fx.trails.add(cue.trail.color, cue.trail.width, cue.trail.opacity) : null;
    return { kind, object, body, trail };
  }

  private look(look: ShotLook, fadeable: boolean): THREE.Object3D {
    if (look.type === "model") {
      const model = this.props.get(look.name);
      if (!model) return this.boxLook(0x8a5a2b, [0.08, 0.08, 1.1], fadeable);
      const copy = model.clone();
      copy.rotation.y = look.turn;
      if (fadeable) {
        copy.traverse((node) => {
          if (!(node instanceof THREE.Mesh)) return;
          const own = (node.material as THREE.Material).clone();
          own.transparent = true;
          own.userData.owned = true;
          node.material = own;
        });
      }
      return copy;
    }
    if (look.type === "glow") {
      const group = new THREE.Group();
      for (const [color, scale] of [
        [look.color, look.size * 2.2],
        [0xffffff, look.size * 0.7],
      ] as const) {
        const material = new THREE.SpriteMaterial({
          map: fxTexture("glow"),
          color,
          transparent: true,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        });
        material.userData.owned = true;
        const sprite = new THREE.Sprite(material);
        sprite.scale.setScalar(scale);
        group.add(sprite);
      }
      return group;
    }
    return this.boxLook(look.color, look.size, fadeable);
  }

  private boxLook(color: number, size: readonly [number, number, number], fadeable: boolean): THREE.Mesh {
    const material = new THREE.MeshLambertMaterial({ color, transparent: fadeable });
    material.userData.owned = true;
    const mesh = new THREE.Mesh(this.box, material);
    mesh.scale.set(...size);
    return mesh;
  }

  /** Takes a shot out of the scene; its trail fades on its own. */
  private end(shot: Flying): void {
    this.scene.remove(shot.object);
    shot.trail?.release();
    shot.object.traverse((node) => {
      const material = (node as Partial<THREE.Mesh>).material as THREE.Material | undefined;
      if (material?.userData.owned) material.dispose();
    });
  }

  /** Launches what a predicted move of the player fires, from (x, z) facing `facing`, before the server says so. */
  launchOwn(seq: number, volley: Volley, x: number, z: number, facing: number): void {
    const mx = x + Math.sin(facing) * MUZZLE;
    const mz = z + Math.cos(facing) * MUZZLE;
    const cue = PROJECTILE_CUES[volley.kind];
    if (cue.launch) this.fx.play(cue.launch, { x: mx, z: mz, facing });
    for (const dir of volleyDirs(facing, volley.count, volley.spread)) {
      const shot: OwnShot = {
        ...this.launch(volley.kind, dir.x, dir.z, true),
        x: mx,
        z: mz,
        dirX: dir.x,
        dirZ: dir.z,
        speed: volley.speed,
        left: volley.range,
        offX: 0,
        offZ: 0,
        blend: 0,
        seq,
        travelled: 0,
        age: 0,
        fading: null,
        dropped: false,
      };
      this.own.push(shot);
      this.position(shot);
    }
  }

  /** The server refused the move: its shots fade instead of waiting to be claimed. */
  dropOwn(seq: number): void {
    for (const shot of this.own) {
      if (shot.seq !== seq) continue;
      shot.dropped = true;
      shot.fading ??= FADE_SECONDS;
    }
  }

  /** The server's shot takes over a predicted one: its id and path, keeping how far it has flown. */
  private adopt(i: number, event: ShotEvent): void {
    const [shot] = this.own.splice(i, 1);
    if (!shot) return;
    const travelled = Math.min(shot.travelled, event.range);
    const x = event.x + event.dir_x * travelled;
    const z = event.z + event.dir_z * travelled;
    setOpacity(shot.object, 1);
    shot.object.rotation.y = Math.atan2(event.dir_x, event.dir_z);
    this.shots.set(event.id, {
      kind: shot.kind,
      object: shot.object,
      body: shot.body,
      trail: shot.trail,
      x,
      z,
      dirX: event.dir_x,
      dirZ: event.dir_z,
      speed: event.speed,
      left: event.range - travelled,
      offX: shot.x - x,
      offZ: shot.z - z,
      blend: ADOPT_SECONDS,
    });
  }

  handle(event: Event, me: number): void {
    switch (event.type) {
      case "Shot": {
        const claimed = event.owner === me ? matchShot(this.own, event.kind, event.dir_x, event.dir_z) : -1;
        if (claimed >= 0) {
          this.adopt(claimed, event);
          break;
        }
        const facing = Math.atan2(event.dir_x, event.dir_z);
        const launch = PROJECTILE_CUES[event.kind].launch;
        if (launch) this.fx.play(launch, { x: event.x, z: event.z, facing });
        const shot: Flying = {
          ...this.launch(event.kind, event.dir_x, event.dir_z, false),
          x: event.x,
          z: event.z,
          dirX: event.dir_x,
          dirZ: event.dir_z,
          speed: event.speed,
          left: event.range,
          offX: 0,
          offZ: 0,
          blend: 0,
        };
        this.shots.set(event.id, shot);
        this.position(shot);
        break;
      }
      case "ShotEnded": {
        const shot = this.shots.get(event.id);
        this.shots.delete(event.id);
        if (shot) this.end(shot);
        const cue = shot ? PROJECTILE_CUES[shot.kind] : null;
        const at = { x: event.x, z: event.z, facing: shot ? Math.atan2(shot.dirX, shot.dirZ) : 0, radius: event.burst };
        if (event.burst > 0) {
          if (cue?.burst) this.fx.play(cue.burst, at);
          else this.fx.fallback(at);
        } else if (cue) {
          this.fx.play(cue.impact, at);
        }
        break;
      }
      case "Deployed": {
        const object = event.kind === "Turret" ? this.turret() : this.trap();
        object.position.set(event.x, this.heightAt(event.x, event.z), event.z);
        this.scene.add(object);
        this.deployed.set(event.id, object);
        this.fx.play(event.kind === "Turret" ? "turret-pop" : "trap-set", { x: event.x, z: event.z, facing: 0 });
        break;
      }
      case "Undeployed": {
        const object = this.deployed.get(event.id);
        if (object) this.scene.remove(object);
        this.deployed.delete(event.id);
        break;
      }
    }
  }

  private turret(): THREE.Object3D {
    const model = this.props.get("turret_base");
    if (model) return model.clone();
    return new THREE.Mesh(new THREE.CylinderGeometry(0.5, 0.7, 1.2, 8), new THREE.MeshLambertMaterial({ color: 0x8a8f98 }));
  }

  private trap(): THREE.Object3D {
    const mesh = new THREE.Mesh(
      new THREE.CylinderGeometry(0.9, 0.9, 0.12, 16),
      new THREE.MeshLambertMaterial({ color: 0x6b4a2b }),
    );
    mesh.position.y = 0.06;
    const group = new THREE.Group();
    group.add(mesh);
    return group;
  }

  private position(shot: Flying): void {
    const k = shot.blend / ADOPT_SECONDS;
    const x = shot.x + shot.offX * k;
    const z = shot.z + shot.offZ * k;
    shot.object.position.set(x, this.heightAt(x, z) + SHOT_HEIGHT, z);
    shot.trail?.push(shot.object.position);
  }

  /** Moves a shot along its path and spins it; returns how far it went. */
  private fly(shot: Flying, dt: number): number {
    const step = Math.min(shot.speed * dt, shot.left);
    shot.x += shot.dirX * step;
    shot.z += shot.dirZ * step;
    shot.left -= step;
    shot.blend = Math.max(0, shot.blend - dt);
    shot.body.rotation.x += spinStep(PROJECTILE_CUES[shot.kind].spin, dt);
    this.position(shot);
    return step;
  }

  update(dt: number): void {
    for (const [id, shot] of this.shots) {
      this.fly(shot, dt);
      // The server ends every shot; this only covers an end we never heard about.
      if (shot.left <= 0) {
        this.end(shot);
        this.shots.delete(id);
      }
    }
    this.own = this.own.filter((shot) => {
      shot.travelled += this.fly(shot, dt);
      shot.age += dt;
      if (shot.fading === null && shot.age >= ORPHAN_SECONDS) shot.fading = FADE_SECONDS;
      if (shot.fading !== null) {
        shot.fading -= dt;
        setOpacity(shot.object, Math.max(0, shot.fading / FADE_SECONDS));
      }
      const gone = shot.left <= 0 || (shot.fading !== null && shot.fading <= 0);
      if (gone) this.end(shot);
      return !gone;
    });
  }
}
```

In `client/src/game/game.ts` (`World` case) and `client/src/gallery/main.ts`, pass the kit first: `new Effects(fx, world.scene, world.heightAt, assets.props)` and `new Effects(fx, scene, heightAt, assets.props)`. In game.ts `fx` is created on the line before.

- [ ] **Step 4: Run the tests**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

- [ ] **Step 5: Look in the gallery**

Reload `http://localhost:5173/fx.html?speed=0.25` and play: Ranger Shoot, Power Shot and Multi-shot; Engineer Blast, Deploy Turret and Bomb; Mage Arcane Bolt and Fireball; Rogue Knife Fan; Druid Thorn, Thorn Volley and Entangling Roots; Skeleton Mage Bolt; Plant Warrior Thorn Shot. Screenshot each and check:
- The arrow flies tip first with a thin white trail. **If its fletching leads, set `turn: Math.PI` in `PROJECTILE_CUES.Arrow`** and look again.
- Bolts and fireballs glow with coloured trails; knives tumble; the bomb tumbles with a smoke trail.
- Every projectile puffs where it stops; the bomb, fireball and roots burst; the turret flashes at the muzzle for each shot.

- [ ] **Step 6: Commit**

```bash
git add tools/import-assets/import.mjs client/public/assets client/src
git commit -m "Fly projectiles as models and glows with trails, and puff or burst where they land"
```

---

### Task 7: Statuses on the body

**Files:**
- Create: `client/src/render/fx/statusFx.ts`
- Modify: `client/src/render/reactions.ts` (`wobbleAt`), `client/src/render/entityView.ts`, `client/src/render/characters.ts` (body pivot, `height`, `glow`, `wobble`, `setOpacity`)
- Modify: `client/src/game/game.ts`, `client/src/gallery/main.ts`
- Test: `client/src/render/fx/statusFx.test.ts`, `client/src/render/reactions.test.ts`

**Interfaces:**
- Consumes: `STATUS_CUES`, `statusChanges`, `statusGlow`, `statusOpacity`, `statusesOf`, `Attachment` (Task 3); `FxOutput.play`, `fxTexture` (Task 2); `Glow`, `emissiveFor` (Task 4).
- Produces: `StatusFx(out: Pick<FxOutput, "play">)` with `update(id, view, flags, dt, time)` and `remove(id)`; `makePart(kind, height)`; `WOBBLE`, `wobbleAt(t)`; `EntityView.height`, `glow(glow)`, `wobble(on)`, `setOpacity(opacity)`.

- [ ] **Step 1: Write the failing tests**

`client/src/render/fx/statusFx.test.ts` (only statuses drawn without canvas textures, which tests cannot make):

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { FxId } from "../../feel/fx";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import type { Glow } from "../reactions";
import { StatusFx } from "./statusFx";

class FakeView {
  object = new THREE.Group();
  height = 2;
  glowed: Glow | null = null;
  wobbling = false;
  opacity = 1;

  glow(glow: Glow | null): void {
    this.glowed = glow;
  }

  wobble(on: boolean): void {
    this.wobbling = on;
  }

  setOpacity(opacity: number): void {
    this.opacity = opacity;
  }
}

const as = (view: FakeView) => view as unknown as EntityView;

function setup() {
  const played: FxId[] = [];
  const statuses = new StatusFx({ play: (id) => played.push(id) });
  return { played, statuses };
}

describe("StatusFx", () => {
  it("dresses a body for its statuses and undresses it when they end or it dies", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.rooted | FLAG.blocking, 0.016, 0);
    expect(view.object.children).toHaveLength(2);
    statuses.update(5, as(view), FLAG.blocking, 0.016, 0.016);
    expect(view.object.children).toHaveLength(1);
    statuses.update(5, as(view), FLAG.dead | FLAG.blocking, 0.016, 0.032);
    expect(view.object.children).toHaveLength(0);
  });

  it("keeps what a body wears when its view is rebuilt", () => {
    const { statuses } = setup();
    const old = new FakeView();
    const rebuilt = new FakeView();
    statuses.update(5, as(old), FLAG.rooted, 0.016, 0);
    statuses.update(5, as(rebuilt), FLAG.rooted, 0.016, 0.016);
    expect(old.object.children).toHaveLength(0);
    expect(rebuilt.object.children).toHaveLength(1);
  });

  it("takes everything off a body that leaves", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.rooted, 0.016, 0);
    statuses.remove(5);
    expect(view.object.children).toHaveLength(0);
  });

  it("glows and fades for its statuses, and stops when they end", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.slowed | FLAG.stealth, 0.016, 0);
    expect(view.glowed).toEqual({ color: 0x7fc8ff, level: 0.35 });
    expect(view.opacity).toBe(0.4);
    expect(view.wobbling).toBe(false);
    statuses.update(5, as(view), 0, 0.016, 0.016);
    expect(view.glowed).toBeNull();
    expect(view.opacity).toBe(1);
  });

  it("gives off particles at the status's rate", () => {
    const { statuses, played } = setup();
    const view = new FakeView();
    for (let i = 0; i < 8; i++) statuses.update(5, as(view), FLAG.regen, 0.125, i * 0.125);
    expect(played).toEqual(Array(8).fill("mote"));
  });
});
```

Append to `client/src/render/reactions.test.ts` (import `WOBBLE, wobbleAt`):

```ts
describe("wobbleAt", () => {
  it("sways a dazed body a little, never past WOBBLE", () => {
    let most = 0;
    for (let t = 0; t < 3; t += 0.01) {
      const sway = wobbleAt(t);
      most = Math.max(most, Math.abs(sway.x), Math.abs(sway.z));
    }
    expect(most).toBeGreaterThan(WOBBLE * 0.9);
    expect(most).toBeLessThanOrEqual(WOBBLE);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/fx/statusFx.test.ts src/render/reactions.test.ts`
Expected: FAIL — `./statusFx` not found, `wobbleAt` not exported.

- [ ] **Step 3: The sway**

Append to `client/src/render/reactions.ts`:

```ts
/** How far a dazed body leans at most, in radians. */
export const WOBBLE = 0.12;

/** How a dazed body leans `t` seconds into its sway, about X and Z. */
export function wobbleAt(t: number): { x: number; z: number } {
  return { x: WOBBLE * 0.6 * Math.sin(t * 7 + 1), z: WOBBLE * Math.sin(t * 9) };
}
```

- [ ] **Step 4: What a view can show**

In `client/src/render/entityView.ts`, add `import type { Glow } from "./reactions";` and to `EntityView`:

```ts
  /** How tall the body stands, for what hangs over its head. */
  readonly height: number;
  /** A glow over the body from its statuses; null for none. A flash or tint shows over it. */
  glow(glow: Glow | null): void;
  /** Sways as if dazed, or stops. */
  wobble(on: boolean): void;
  /** How see-through its statuses make it, 1 for solid. */
  setOpacity(opacity: number): void;
```

In `client/src/render/characters.ts`:
- import `wobbleAt` from `./reactions`;
- fields:

```ts
  readonly height: number;
  /** Between `object` (placed and turned by the game) and the model: sways and sinks. */
  private body: THREE.Group;
  private statusGlow: Glow | null = null;
  private wobbling = false;
  private wobbleTime = 0;
  private statusOpacity = 1;
  private shownOpacity = 1;
```

- the materials list remembers transparency: change its type to `{ material: THREE.MeshStandardMaterial; original: Emissive; transparent: boolean }[]` and push `transparent: own.transparent` with each entry;
- in the constructor, replace `this.object = new THREE.Group(); this.object.add(model);` with:

```ts
    this.object = new THREE.Group();
    this.body = new THREE.Group();
    this.object.add(this.body);
    this.body.add(model);
    model.updateMatrixWorld(true);
    const top = new THREE.Box3().setFromObject(model).max.y;
    this.height = Number.isFinite(top) && top > 0.5 ? top : 2;
```

- new methods:

```ts
  glow(glow: Glow | null): void {
    this.statusGlow = glow;
  }

  wobble(on: boolean): void {
    this.wobbling = on;
  }

  setOpacity(opacity: number): void {
    this.statusOpacity = opacity;
  }

  /** Draws every material at `opacity`, see-through below 1. */
  private applyOpacity(opacity: number): void {
    if (opacity === this.shownOpacity) return;
    this.shownOpacity = opacity;
    for (const { material, transparent } of this.materials) {
      const see = transparent || opacity < 1;
      if (material.transparent !== see) {
        material.transparent = see;
        material.needsUpdate = true;
      }
      material.opacity = opacity;
      material.depthWrite = opacity >= 1;
    }
  }
```

- in `showGlow`, pass `this.statusGlow` instead of `null` as the third argument of `emissiveFor`;
- at the end of `update`:

```ts
    this.wobbleTime = this.wobbling ? this.wobbleTime + dt : 0;
    const sway = this.wobbling ? wobbleAt(this.wobbleTime) : { x: 0, z: 0 };
    this.body.rotation.x = sway.x;
    this.body.rotation.z = sway.z;
    this.applyOpacity(this.statusOpacity);
```

- [ ] **Step 5: Status effects**

`client/src/render/fx/statusFx.ts`:

```ts
import * as THREE from "three";
import { type Attachment, STATUS_CUES, type StatusName, statusChanges, statusGlow, statusOpacity, statusesOf } from "../../feel/statuses";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import type { FxOutput } from "./kit";
import { fxTexture } from "./textures";

/** What a body wears for its statuses, and how far along its emissions are. */
interface Worn {
  view: EntityView;
  flags: number;
  parts: Map<StatusName, THREE.Object3D>;
  /** Particles owed but not yet given off, per status. */
  emitted: Map<StatusName, number>;
}

/** Seconds vines take to grow round the feet. */
const VINE_GROW = 0.25;

let vineGeometry: THREE.TorusGeometry | null = null;
let shieldGeometry: THREE.CylinderGeometry | null = null;

function sprite(texture: "star" | "spark", color: number, size: number): THREE.Sprite {
  const material = new THREE.SpriteMaterial({
    map: fxTexture(texture),
    color,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  const s = new THREE.Sprite(material);
  s.scale.setScalar(size);
  return s;
}

/** What a body `height` tall, facing +Z, wears for `kind`. */
export function makePart(kind: Attachment, height: number): THREE.Group {
  const group = new THREE.Group();
  switch (kind) {
    case "stars":
      group.position.y = height + 0.25;
      for (let i = 0; i < 3; i++) {
        const star = sprite("star", 0xffe066, 0.3);
        const a = (i * Math.PI * 2) / 3;
        star.position.set(Math.sin(a) * 0.35, 0, Math.cos(a) * 0.35);
        group.add(star);
      }
      break;
    case "sparks":
      group.position.y = height + 0.1;
      for (let i = 0; i < 4; i++) {
        const spark = sprite("spark", 0xd8ecff, 0.28);
        const a = (i * Math.PI) / 2 + 0.4;
        spark.position.set(Math.sin(a) * 0.4, (i % 2) * 0.15, Math.cos(a) * 0.4);
        group.add(spark);
      }
      break;
    case "vines":
      vineGeometry ??= new THREE.TorusGeometry(0.45, 0.04, 6, 24, Math.PI * 0.7);
      group.position.y = 0.05;
      group.scale.setScalar(0.01);
      for (let i = 0; i < 5; i++) {
        const pivot = new THREE.Group();
        pivot.rotation.y = (i * Math.PI * 2) / 5;
        const vine = new THREE.Mesh(vineGeometry, new THREE.MeshLambertMaterial({ color: i % 2 ? 0x4f7a2a : 0x3d6b22 }));
        // Nearly flat on the ground, curling up at alternate tilts.
        vine.rotation.x = Math.PI / 2 + (i % 2 ? 0.35 : -0.35);
        pivot.add(vine);
        group.add(pivot);
      }
      break;
    case "shield": {
      // The front 120°, as BLOCK_FRONT_HALF_ANGLE in crates/game/src/combat/defs.rs.
      shieldGeometry ??= new THREE.CylinderGeometry(0.95, 0.95, 1.9, 24, 1, true, -Math.PI / 3, (Math.PI * 2) / 3);
      const material = new THREE.MeshBasicMaterial({
        color: 0x9fd4ff,
        transparent: true,
        opacity: 0.28,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
      });
      const shield = new THREE.Mesh(shieldGeometry, material);
      shield.position.y = 0.95;
      group.add(shield);
      break;
    }
  }
  return group;
}

function animatePart(kind: Attachment, part: THREE.Object3D, time: number, dt: number): void {
  switch (kind) {
    case "stars":
      part.rotation.y += 3 * dt;
      break;
    case "sparks":
      part.children.forEach((child, i) => {
        (child as THREE.Sprite).material.opacity = 0.5 + 0.5 * Math.sin(time * 20 + i * 1.7);
      });
      break;
    case "vines":
      part.scale.setScalar(Math.min(1, part.scale.x + dt / VINE_GROW));
      break;
    case "shield":
      ((part.children[0] as THREE.Mesh).material as THREE.MeshBasicMaterial).opacity = 0.25 + 0.05 * Math.sin(time * 6);
      break;
  }
}

/** Takes a part off and frees the materials it made; the geometries are shared. */
function disposePart(part: THREE.Object3D): void {
  part.removeFromParent();
  part.traverse((node) => {
    ((node as Partial<THREE.Mesh>).material as THREE.Material | undefined)?.dispose();
  });
}

/** What statuses look like on a body: what it wears, a glow, a sway, see-through, and what it gives off. */
export class StatusFx {
  private out: Pick<FxOutput, "play">;
  private worn = new Map<number, Worn>();

  constructor(out: Pick<FxOutput, "play">) {
    this.out = out;
  }

  /** Dresses `id`'s body for `flags`. Call once a frame per fighter, after its view is placed; `time` in seconds. */
  update(id: number, view: EntityView, flags: number, dt: number, time: number): void {
    // The dead show none of it.
    const live = (flags & FLAG.dead) !== 0 ? 0 : flags;
    let worn = this.worn.get(id);
    if (!worn) {
      worn = { view, flags: 0, parts: new Map(), emitted: new Map() };
      this.worn.set(id, worn);
    }
    if (worn.view !== view) {
      // A view rebuilt for new gear keeps what the old one wore.
      for (const part of worn.parts.values()) view.object.add(part);
      worn.view = view;
    }
    const { on, off } = statusChanges(worn.flags, live);
    worn.flags = live;
    for (const name of off) {
      const part = worn.parts.get(name);
      if (part) disposePart(part);
      worn.parts.delete(name);
      worn.emitted.delete(name);
    }
    for (const name of on) {
      const kind = STATUS_CUES[name].attach;
      if (!kind) continue;
      const part = makePart(kind, view.height);
      view.object.add(part);
      worn.parts.set(name, part);
    }
    for (const [name, part] of worn.parts) animatePart(STATUS_CUES[name].attach!, part, time, dt);
    view.glow(statusGlow(live, time));
    view.wobble((live & FLAG.staggered) !== 0);
    view.setOpacity(statusOpacity(live));
    const at = { x: view.object.position.x, z: view.object.position.z, facing: 0 };
    for (const name of statusesOf(live)) {
      const emit = STATUS_CUES[name].emit;
      if (!emit) continue;
      let due = (worn.emitted.get(name) ?? 0) + emit.perSecond * dt;
      for (; due >= 1; due -= 1) this.out.play(emit.fx, at);
      worn.emitted.set(name, due);
    }
  }

  /** `id` left: take off whatever it wore. */
  remove(id: number): void {
    const worn = this.worn.get(id);
    if (!worn) return;
    for (const part of worn.parts.values()) disposePart(part);
    this.worn.delete(id);
  }
}
```

- [ ] **Step 6: Run the tests**

Run: `cd client && npx vitest run src/render && npm run typecheck`
Expected: PASS.

- [ ] **Step 7: Wire it in**

`client/src/game/game.ts`: import `StatusFx` from `../render/fx/statusFx`; add `let statuses: StatusFx | null = null;` beside `combat`; in `World`, after `combat = …`: `statuses = new StatusFx(fx);`. In the frame's entity loop, after `entity.view.setDead((entity.flags & FLAG_DEAD) !== 0);`:

```ts
      statuses?.update(id, entity.view, entity.flags, frameDt, now / 1000);
```

In `Despawned`, beside `combat?.forget(msg.id);`: `statuses?.remove(msg.id);`.

`client/src/gallery/main.ts`: import `StatusFx` and `{ STATUS_CUES, type StatusName }` from `../feel/statuses` and `{ FLAG }` from `../ui/status`; after `const combat = …`: `const statuses = new StatusFx(fx);`; after the monster sections:

```ts
  const worn = section("Statuses on the target");
  for (const name of Object.keys(STATUS_CUES) as StatusName[]) {
    button(worn, name, () => {
      bodies.get(TARGET)!.flags ^= FLAG[name];
    });
  }
```

and in `frame`, in the bodies loop after `body.view.object.rotation.y = body.facing;`:

```ts
      statuses.update(id, body.view, body.flags, dt, clock);
```

(iterate `for (const [id, body] of bodies)` there).

- [ ] **Step 8: Look in the gallery**

Reload `http://localhost:5173/fx.html`. Toggle each status on the target, one at a time, and screenshot: stars circle over the head when stunned; staggered sways with sparks; rooted grows vines at the feet; slowed tints blue and drops flakes; blocking shows a pale shield arc in front only; enraged pulses red with embers; regen gives off green motes; protected shimmers; stealth makes the body see-through. Toggle several at once: the parts stack and come off cleanly.

- [ ] **Step 9: Check and commit**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

```bash
git add client/src
git commit -m "Show every status on the body: stars, sparks and sway, vines, frost, shield, pulses and motes"
```

---

### Task 8: Rolls, dust along fast paths, and the slam's own shake

**Files:**
- Create: `client/src/render/fx/pathDust.ts`
- Modify: `client/src/render/clips.ts` (`DODGE_CLIPS`, `MEDIUM_EXTRAS`, `dodgeClip`, `CONTACT`), `client/src/assets/load.ts`
- Modify: `client/src/render/entityView.ts`, `client/src/render/characters.ts` (`playAction` clip)
- Modify: `client/src/render/fx/combat.ts` (`Stage.ids/truth`, dust in `update`)
- Modify: `client/src/feel/hits.ts` (`burstShake`; `hitFeedback` loses bystander shake and its distance argument)
- Modify: `client/src/game/game.ts`, `client/src/gallery/main.ts`
- Test: `client/src/render/fx/pathDust.test.ts`, `client/src/render/clips.test.ts`, `client/src/render/fx/combat.test.ts`, `client/src/feel/hits.test.ts`

**Interfaces:**
- Consumes: `CombatFx`, `Stage` (Task 4); `SnapshotBuffer` (`game/interpolation.ts`); `Vec2`, `SLOT_DODGE` (`game/prediction.ts`).
- Produces: `DUST_MIN_SPEED`, `DUST_MAX_SPEED`, `DUST_SPACING`, `PathDust` (`step(id, at, dt)`, `forget(id)`); `DODGE_CLIPS`, `MEDIUM_EXTRAS`, `dodgeClip(dirX, dirZ, facing)`; `EntityView.playAction(anim, hitAt, lock, clip?)`; `Stage.ids()`, `Stage.truth(id)`; `CombatFx.update(now, dt = 0)`; `burstShake(e, settings, distanceToMe)`; `hitFeedback(e, me, settings)`.

- [ ] **Step 1: Write the failing tests**

`client/src/render/fx/pathDust.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { PathDust } from "./pathDust";

const zs = (points: { x: number; z: number }[]) => points.map((p) => p.z);

describe("PathDust", () => {
  it("lays nothing for a walk", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 1 / 60);
    expect(dust.step(1, { x: 0, z: 7 / 60 }, 1 / 60)).toEqual([]);
  });

  it("puffs every 0.4 m along a dash, from where it starts", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    expect(zs(dust.step(1, { x: 0, z: 1.25 }, 0.05))).toEqual([0, expect.closeTo(0.4), expect.closeTo(0.8), expect.closeTo(1.2)]);
    expect(zs(dust.step(1, { x: 0, z: 2.5 }, 0.05))).toEqual([expect.closeTo(1.6), expect.closeTo(2.0), expect.closeTo(2.4)]);
  });

  it("lays nothing for a blink or a respawn's jump", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    expect(dust.step(1, { x: 0, z: 9 }, 0.05)).toEqual([]);
  });

  it("starts afresh after a pause, and for a body it has forgotten", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    dust.step(1, { x: 0, z: 1.1 }, 0.05);
    dust.step(1, { x: 0, z: 1.15 }, 0.05);
    expect(zs(dust.step(1, { x: 0, z: 2.15 }, 0.05))[0]).toBeCloseTo(1.15);
    dust.forget(1);
    expect(dust.step(1, { x: 0, z: 9 }, 0.05)).toEqual([]);
  });
});
```

Append to `client/src/render/clips.test.ts` (import `DODGE_CLIPS, MEDIUM_ACTIONS, MEDIUM_EXTRAS, dodgeClip, requiredClips` as needed):

```ts
describe("dodgeClip", () => {
  it("rolls forward, back, left or right of where the body faces", () => {
    expect(dodgeClip(0, 1, 0)).toBe("Dodge_Forward");
    expect(dodgeClip(0, -1, 0)).toBe("Dodge_Backward");
    // Facing +Z, the body's right hand is toward -X.
    expect(dodgeClip(-1, 0, 0)).toBe("Dodge_Right");
    expect(dodgeClip(1, 0, 0)).toBe("Dodge_Left");
  });

  it("turns with the body", () => {
    expect(dodgeClip(1, 0, Math.PI / 2)).toBe("Dodge_Forward");
    expect(dodgeClip(0, 1, Math.PI / 2)).toBe("Dodge_Right");
    expect(dodgeClip(0, -1, Math.PI / 2)).toBe("Dodge_Left");
  });

  it("needs every roll in the medium rig's clips", () => {
    const needed = [...requiredClips(MEDIUM_ACTIONS), ...MEDIUM_EXTRAS];
    for (const clip of Object.values(DODGE_CLIPS)) expect(needed).toContain(clip);
  });
});
```

In `client/src/render/fx/combat.test.ts`, give the stage `ids` and `truth`:

```ts
  const fx = new CombatFx(out, { me: ME, actor: (id) => actors.get(id), ids: () => actors.keys(), truth: (id) => actors.get(id) ?? null });
```

and add:

```ts
  it("lays dust along a dash, from where the body is drawn", () => {
    const { out, fx, actors } = setup();
    fx.update(0, 0.05);
    actors.get(GOLEM)!.z = 1.25;
    fx.update(0.05, 0.05);
    const dust = out.played.filter(([id]) => id === "dash-dust").map(([, at]) => at.z);
    expect(dust).toEqual([0, expect.closeTo(0.4), expect.closeTo(0.8), expect.closeTo(1.2)]);
  });
```

Replace `client/src/feel/hits.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { SkillRef } from "../protocol/SkillRef";
import { HEAVY, LIGHT, SLAM } from "./cues";
import {
  type BurstEvent,
  type DamageEvent,
  FLASH_GREY,
  FLASH_WHITE,
  HIT,
  SLAM_RADIUS,
  burstShake,
  healNumber,
  hitFeedback,
  strongestShake,
} from "./hits";
import { defaultSettings } from "./settings";

const ME = 1;
const mine = defaultSettings(false);
const everything = { ...mine, allNumbers: true };
const calm = { ...mine, shake: false };
const WHIRLWIND: SkillRef = { type: "Class", class: "Knight", slot: 2 };
const GOLEM_SLAM: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: true };

function damage(over: Partial<DamageEvent>): DamageEvent {
  return {
    type: "Damage",
    target: 2,
    attacker: ME,
    source: { type: "Class", class: "Knight", slot: 0 },
    flags: 0,
    amount: 14,
    x: 0,
    z: 0,
    ...over,
  };
}

describe("hitFeedback", () => {
  it("styles my hits as dealt, heavy ones bigger", () => {
    expect(hitFeedback(damage({}), ME, mine).number).toEqual({ text: "14", style: "dealt" });
    expect(hitFeedback(damage({ flags: HIT.heavy, source: WHIRLWIND }), ME, mine).number).toEqual({ text: "14", style: "dealt-heavy" });
  });

  it("styles hits on me as taken and blocked hits as blocked", () => {
    expect(hitFeedback(damage({ target: ME, attacker: 7 }), ME, mine).number?.style).toBe("taken");
    expect(hitFeedback(damage({ target: ME, attacker: 7, flags: HIT.blocked }), ME, mine).number?.style).toBe("blocked");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).number?.style).toBe("blocked");
  });

  it("shows others' hits only when asked to", () => {
    const theirs = damage({ attacker: 5, target: 6 });
    expect(hitFeedback(theirs, ME, mine).number).toBeNull();
    expect(hitFeedback(theirs, ME, everything).number).toEqual({ text: "14", style: "other" });
  });

  it("names a shot a block stopped instead of showing a zero", () => {
    const absorbed = damage({ target: ME, attacker: 7, amount: 0, flags: HIT.blocked, source: { type: "Class", class: "Ranger", slot: 0 } });
    expect(hitFeedback(absorbed, ME, mine).number).toEqual({ text: "Blocked", style: "blocked" });
    expect(hitFeedback(absorbed, ME, mine).flash).toBe(FLASH_GREY);
  });

  it("flashes white, or grey when blocked", () => {
    expect(hitFeedback(damage({}), ME, mine).flash).toBe(FLASH_WHITE);
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).flash).toBe(FLASH_GREY);
  });

  it("reacts by flinching, bracing when blocked and reeling when staggered", () => {
    expect(hitFeedback(damage({}), ME, mine).react).toBe("flinch");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).react).toBe("block");
    expect(hitFeedback(damage({ flags: HIT.stagger | HIT.heavy }), ME, mine).react).toBe("stagger");
  });

  it("holds both fighters for the cue's time only when I am involved", () => {
    expect(hitFeedback(damage({}), ME, mine).freeze).toEqual({ ids: [2, ME], seconds: LIGHT.hitStop });
    const spin = damage({ target: ME, attacker: 9, flags: HIT.heavy, source: { type: "Class", class: "Barbarian", slot: 2 } });
    expect(hitFeedback(spin, ME, mine).freeze).toEqual({ ids: [ME, 9], seconds: HEAVY.hitStop });
    expect(hitFeedback(damage({ attacker: 5, target: 6 }), ME, mine).freeze).toBeNull();
  });

  it("holds only the target when the attacker is unknown", () => {
    expect(hitFeedback(damage({ target: ME, attacker: null, source: null }), ME, mine).freeze).toEqual({ ids: [ME], seconds: LIGHT.hitStop });
  });

  it("shakes only for heavy hits involving me, and never when turned off", () => {
    expect(hitFeedback(damage({}), ME, mine).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: WHIRLWIND }), ME, mine).shake).toBe(HEAVY.shake);
    const slamOnMe = damage({ flags: HIT.heavy, source: GOLEM_SLAM, target: ME, attacker: 40 });
    expect(hitFeedback(slamOnMe, ME, mine).shake).toBe(SLAM.shake);
    expect(hitFeedback(slamOnMe, ME, calm).shake).toBe(0);
    expect(hitFeedback(damage({ attacker: 5, target: 6, flags: HIT.heavy, source: WHIRLWIND }), ME, mine).shake).toBe(0);
  });

  it("leaves bystanders to the slam's burst: its hit on someone else does not shake me", () => {
    expect(hitFeedback(damage({ attacker: 40, target: 6, flags: HIT.heavy, source: GOLEM_SLAM }), ME, mine).shake).toBe(0);
  });
});

describe("burstShake", () => {
  const slam: BurstEvent = { type: "Burst", owner: 40, source: GOLEM_SLAM, x: 0, z: 0, radius: 5 };

  it("shakes everyone near a boss's slam, hit or not, fading to nothing at the edge", () => {
    expect(burstShake(slam, mine, 0)).toBeCloseTo(SLAM.shake);
    expect(burstShake(slam, mine, SLAM_RADIUS / 2)).toBeCloseTo(SLAM.shake / 2);
    expect(burstShake(slam, mine, SLAM_RADIUS + 1)).toBe(0);
  });

  it("does not shake for other bursts, or when turned off", () => {
    expect(burstShake({ ...slam, source: WHIRLWIND }, mine, 0)).toBe(0);
    expect(burstShake(slam, calm, 0)).toBe(0);
  });
});

describe("healNumber", () => {
  const heal = { type: "Healed", target: ME, amount: 9, x: 0, z: 0 } as const;
  it("shows my healing in green, and others' only when asked", () => {
    expect(healNumber(heal, ME, mine)).toEqual({ text: "+9", style: "heal" });
    expect(healNumber({ ...heal, target: 3 }, ME, mine)).toBeNull();
    expect(healNumber({ ...heal, target: 3 }, ME, everything)).toEqual({ text: "+9", style: "heal" });
  });
});

describe("strongestShake", () => {
  it("takes the largest, so a hit on three monsters shakes no harder than one", () => {
    expect(strongestShake([0.35, 0.35, 0.35])).toBe(0.35);
    expect(strongestShake([0, 0.2, 0.35, 0.1])).toBe(0.35);
  });
  it("is nothing for no hits", () => {
    expect(strongestShake([])).toBe(0);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/fx src/render/clips.test.ts src/feel/hits.test.ts`
Expected: FAIL — `pathDust`, `dodgeClip`, `burstShake` missing; `ids`/`truth` not in `Stage`.

- [ ] **Step 3: Dust along fast paths**

`client/src/render/fx/pathDust.ts`:

```ts
import type { Vec2 } from "../../game/prediction";

/** A body faster than this (m/s) is dashing, leaping or knocked back; walking never is. */
export const DUST_MIN_SPEED = 10;
/** Faster than this is a blink or a respawn's jump, not a dash. */
export const DUST_MAX_SPEED = 60;
/** Metres between puffs along a path. */
export const DUST_SPACING = 0.4;

/** Lays dust along the paths bodies are drawn dashing along, frame by frame. */
export class PathDust {
  /** Where each body was last frame, and how far it has come since its last puff. */
  private last = new Map<number, { x: number; z: number; carry: number }>();

  /** Where to puff dust for `id`, now drawn at `at`, `dt` seconds after the last call. */
  step(id: number, at: Vec2, dt: number): Vec2[] {
    const prev = this.last.get(id);
    // A body that is not dashing starts its next dash with a puff where it stands.
    const next = { x: at.x, z: at.z, carry: DUST_SPACING };
    this.last.set(id, next);
    if (!prev || dt <= 0) return [];
    const dx = at.x - prev.x;
    const dz = at.z - prev.z;
    const d = Math.hypot(dx, dz);
    const speed = d / dt;
    if (speed < DUST_MIN_SPEED || speed > DUST_MAX_SPEED) return [];
    const points: Vec2[] = [];
    let lastPuff = -prev.carry;
    for (let s = DUST_SPACING - prev.carry; s <= d + 1e-9; s += DUST_SPACING) {
      points.push({ x: prev.x + (dx * s) / d, z: prev.z + (dz * s) / d });
      lastPuff = s;
    }
    next.carry = d - lastPuff;
    return points;
  }

  forget(id: number): void {
    this.last.delete(id);
  }
}
```

In `client/src/render/fx/combat.ts`:
- import `{ PathDust }` from `./pathDust`;
- extend `Stage`:

```ts
export interface Stage {
  readonly me: number;
  actor(id: number): Actor | undefined;
  /** Every fighter on stage. */
  ids(): Iterable<number>;
  /**
   * Where `id` is on the path the server moved it along, as drawn: other fighters where they are
   * drawn, the player 100 ms behind on its own snapshots (it is drawn ahead, where it predicts
   * itself). Null for someone not drawn.
   */
  truth(id: number): { x: number; z: number } | null;
}
```

- add `private dust = new PathDust();`;
- in `forget`, add `this.dust.forget(id);`;
- change `update(now: number)` to `update(now: number, dt = 0)` and append at its end:

```ts
    if (dt <= 0) return;
    for (const id of this.stage.ids()) {
      const at = this.stage.truth(id);
      if (!at) {
        this.dust.forget(id);
        continue;
      }
      for (const p of this.dust.step(id, at, dt)) this.out.play("dash-dust", { x: p.x, z: p.z, facing: 0 });
    }
```

- [ ] **Step 4: Rolls by direction**

In `client/src/render/clips.ts`:

```ts
/** The roll clips, by direction relative to where the body faces. */
export const DODGE_CLIPS = {
  forward: "Dodge_Forward",
  backward: "Dodge_Backward",
  left: "Dodge_Left",
  right: "Dodge_Right",
} as const;

/** Rig_Medium clips beyond its action table. */
export const MEDIUM_EXTRAS: string[] = [DODGE_CLIPS.backward, DODGE_CLIPS.left, DODGE_CLIPS.right];

/** The roll clip for rolling along (dirX, dirZ) while facing `facing` (0 looks along +Z). */
export function dodgeClip(dirX: number, dirZ: number, facing: number): string {
  const fx = Math.sin(facing);
  const fz = Math.cos(facing);
  const ahead = dirX * fx + dirZ * fz;
  // The body's right hand: facing +Z, it is toward -X.
  const right = -dirX * fz + dirZ * fx;
  if (Math.abs(ahead) >= Math.abs(right)) return ahead >= 0 ? DODGE_CLIPS.forward : DODGE_CLIPS.backward;
  return right > 0 ? DODGE_CLIPS.right : DODGE_CLIPS.left;
}
```

and add `Dodge_Backward: 0.15, Dodge_Left: 0.15, Dodge_Right: 0.15,` to `CONTACT` beside `Dodge_Forward`.

`client/src/assets/load.ts`: import `MEDIUM_EXTRAS` and load the medium clips with `[...requiredClips(MEDIUM_ACTIONS), ...MEDIUM_EXTRAS]`.

`client/src/render/entityView.ts`: `playAction(anim: Anim, hitAt: number, lock: number, clip?: string): void;` with the doc line "`clip` plays in place of the action's own clip, when the rig has it (a roll's direction)."

`client/src/render/characters.ts` `playAction`: take `clip?: string` and pick `const name = clip && this.clips.has(clip) ? clip : this.actions[anim];`.

- [ ] **Step 5: The slam's own shake**

In `client/src/feel/hits.ts`:
- `hitFeedback(e: DamageEvent, me: number, settings: Settings): HitFeedback` (drop `distanceToMe`), and replace the shake block with:

```ts
  // A boss's slam shakes bystanders through its burst (burstShake), whether or not it hits them.
  const shake = settings.shake && heavy && involved ? cue.shake : 0;
```

- add:

```ts
/**
 * The shake an area burst gives this client `distanceToMe` metres from its centre: only a boss's
 * slam, felt by everyone near it whether or not it hits them, fading to nothing at SLAM_RADIUS.
 */
export function burstShake(e: BurstEvent, settings: Settings, distanceToMe: number): number {
  const cue = skillCue(e.source);
  if (!settings.shake || cue.shake < BOSS_SHAKE || distanceToMe >= SLAM_RADIUS) return 0;
  return cue.shake * (1 - distanceToMe / SLAM_RADIUS);
}
```

- [ ] **Step 6: Run the tests**

Run: `cd client && npx vitest run && npm run typecheck`
Expected: tests PASS; typecheck FAILS only in `game/game.ts` and `gallery/main.ts` (callers of `hitFeedback` and `Stage`), fixed next.

- [ ] **Step 7: Wire it in**

`client/src/game/game.ts`:
- imports: `burstShake` from `../feel/hits`; `dodgeClip` from `../render/clips`; `SLOT_DODGE` from `./prediction`.
- beside `let you`: 

```ts
  /** Our own snapshots, to sample the path the server moved us along. */
  const selfTruth = new SnapshotBuffer();
```

- `stage` gains:

```ts
    ids: () => entities.keys(),
    truth: (id) => {
      const entity = entities.get(id);
      if (!entity?.view.object.visible) return null;
      if (id !== myId) return { x: entity.x, z: entity.z };
      return selfTruth.sample(performance.now() - INTERP_DELAY_MS);
    },
```

- in the own branch of `Snapshot`, after `youAt = now;`: `selfTruth.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });`
- `beginOwn`: replace the `playAction` line with

```ts
    // A roll plays the clip for its direction: where the player heads, or ahead when standing still.
    const heading = press.moveX !== 0 || press.moveZ !== 0;
    const clip =
      press.slot === SLOT_DODGE
        ? dodgeClip(heading ? press.moveX : Math.sin(facing), heading ? press.moveZ : Math.cos(facing), facing)
        : undefined;
    me.view.playAction(skill.anim, blowAt(skill), skill.lock, clip);
```

- `handleEvent` `Action`: replace the `playAction` line with

```ts
        const actor = entities.get(event.id);
        const roll = event.skill.type === "Class" && event.skill.slot === SLOT_DODGE;
        const clip = roll && actor ? dodgeClip(event.dir_x, event.dir_z, actor.view.object.rotation.y) : undefined;
        actor?.view.playAction(event.anim, event.windup, event.lock, clip);
```

- `showHit`: drop the `me` and `distance` lines and call `hitFeedback(event, myId, settings)`.
- `Burst`:

```ts
      case "Burst": {
        const me = entities.get(myId);
        const distance = me ? Math.hypot(event.x - me.x, event.z - me.z) : Number.POSITIVE_INFINITY;
        batchShakes.push(burstShake(event, settings, distance));
        combat?.burst(event);
        break;
      }
```

- `frame`: `combat?.update(now / 1000, frameDt);`

`client/src/gallery/main.ts`:
- `stage` gains `ids: () => bodies.keys(), truth: (id: number) => bodies.get(id) ?? null`;
- `hitFeedback(event, stage.me, settings)`;
- in `Action`, play the roll's clip: import `dodgeClip`, and

```ts
        const roll = event.skill.type === "Class" && event.skill.slot === 4;
        body.view.playAction(event.anim, event.windup, event.lock, roll ? dodgeClip(event.dir_x, event.dir_z, body.facing) : undefined);
```

- `combat.update(clock, dt);`
- a section for rolls, after the class sections:

```ts
  const rolls = section("Rolls");
  const rogue = () => assets.characters({ class: "Rogue", color_scheme: 0, show_headgear: true, show_back: true });
  for (const [label, toward] of [
    ["Forward", { x: 0, z: 1 }],
    ["Back", { x: 0, z: -1 }],
    ["Left", { x: 1, z: 0 }],
    ["Right", { x: -1, z: 0 }],
  ] as const) {
    button(rolls, label, () => play(classMove("Rogue", 4, KITS.Rogue[4]!), rogue(), toward));
  }
```

- [ ] **Step 8: Check and look**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

In the gallery at `?speed=0.25`: the four rolls play their own clips, each in the direction it moves (**if Left and Right roll the wrong way, swap the two returns in `dodgeClip` and their tests**), with a dust puff and dust along the roll; Knight → Shield Bash lays a dust line that ends where the charge stops, then a shield flash on the target; Skeleton Golem → Smash knocks the target back with a dust skid; Mage → Blink lays no dust.

- [ ] **Step 9: Commit**

```bash
git add client/src
git commit -m "Roll by direction, lay dust along dashes and pushes, and shake for a slam itself"
```

---

### Task 9: Deaths, respawns and level-ups

**Files:**
- Create: `client/src/render/dissolve.ts`
- Modify: `client/src/render/reactions.ts` (`afterDeath`), `client/src/render/clips.ts` (`DEATHS`, `SPAWN`, `MEDIUM_EXTRAS`), `client/src/render/characters.ts`, `client/src/render/monsters.ts`
- Modify: `client/src/game/game.ts`, `client/src/gallery/main.ts`
- Test: `client/src/render/dissolve.test.ts`, `client/src/render/reactions.test.ts`

**Interfaces:**
- Consumes: `CombatFx.respawned`, `CombatFx.levelUp` (Task 4); `CharacterView.body`, `applyOpacity`, `statusOpacity` (Task 7).
- Produces: `DeathStyle`, `SINK_AFTER`, `SINK_SECONDS`, `SINK_DEPTH`, `DISSOLVE_AFTER`, `DISSOLVE_SECONDS`, `CORPSE_SECONDS`, `Remains`, `STANDING`, `afterDeath(t, style)`; `addDissolve(material, amount)`; `DEATHS`, `SPAWN`; `CharacterView(model, clips, actions, death: DeathStyle = "sink")`.

- [ ] **Step 1: Write the failing tests**

Append to `client/src/render/reactions.test.ts` (import the new names):

```ts
describe("afterDeath", () => {
  it("leaves a fallen player lying, then sinks and fades it", () => {
    expect(afterDeath(1, "sink")).toEqual(STANDING);
    const half = afterDeath(SINK_AFTER + SINK_SECONDS / 2, "sink");
    expect(half.sink).toBeCloseTo(SINK_DEPTH / 2);
    expect(half.opacity).toBeCloseTo(0.5);
    expect(afterDeath(10, "sink")).toEqual({ sink: SINK_DEPTH, opacity: 0, dissolve: 0 });
  });

  it("dissolves a monster's corpse before the server takes it away", () => {
    expect(afterDeath(1, "dissolve")).toEqual(STANDING);
    expect(afterDeath(DISSOLVE_AFTER + DISSOLVE_SECONDS / 2, "dissolve").dissolve).toBeCloseTo(0.5);
    expect(afterDeath(CORPSE_SECONDS - 0.5, "dissolve").dissolve).toBe(1);
  });
});
```

`client/src/render/dissolve.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { addDissolve } from "./dissolve";

describe("addDissolve", () => {
  it("crumbles the material by a uniform it shares, keyed so its program is reused", () => {
    const material = new THREE.MeshStandardMaterial();
    const amount = { value: 0.3 };
    addDissolve(material, amount);
    const shader = {
      uniforms: {} as Record<string, THREE.IUniform>,
      vertexShader: "#include <common>\nvoid main() {\n#include <begin_vertex>\n}",
      fragmentShader: "#include <common>\nvoid main() {\n#include <dithering_fragment>\n}",
    };
    material.onBeforeCompile(shader as unknown as THREE.WebGLProgramParametersWithUniforms, {} as THREE.WebGLRenderer);
    expect(shader.uniforms.uDissolve).toBe(amount);
    expect(shader.vertexShader).toContain("vDissolvePos = position;");
    expect(shader.fragmentShader).toContain("discard");
    expect(material.customProgramCacheKey()).toBe("dissolve");
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/reactions.test.ts src/render/dissolve.test.ts`
Expected: FAIL — `afterDeath` and `./dissolve` missing.

- [ ] **Step 3: How remains look**

Append to `client/src/render/reactions.ts`:

```ts
export type DeathStyle = "sink" | "dissolve";
/** A fallen player lies still this long, then sinks out of sight over SINK_SECONDS. */
export const SINK_AFTER = 1.8;
export const SINK_SECONDS = 1;
export const SINK_DEPTH = 0.8;
/** A monster's corpse dissolves from DISSOLVE_AFTER over DISSOLVE_SECONDS: gone before the server despawns it. */
export const DISSOLVE_AFTER = 1.4;
export const DISSOLVE_SECONDS = 2;
/** CORPSE_SECONDS in crates/game/src/world/mod.rs. */
export const CORPSE_SECONDS = 4;

/** How far a body has sunk, how opaque it is and how much of it has dissolved. */
export interface Remains {
  sink: number;
  opacity: number;
  dissolve: number;
}

export const STANDING: Remains = { sink: 0, opacity: 1, dissolve: 0 };

/** How a body looks `t` seconds after it fell. */
export function afterDeath(t: number, style: DeathStyle): Remains {
  if (style === "dissolve") return { ...STANDING, dissolve: Math.max(0, Math.min(1, (t - DISSOLVE_AFTER) / DISSOLVE_SECONDS)) };
  const k = Math.max(0, Math.min(1, (t - SINK_AFTER) / SINK_SECONDS));
  return { sink: k * SINK_DEPTH, opacity: 1 - k, dissolve: 0 };
}
```

`client/src/render/dissolve.ts`:

```ts
import type * as THREE from "three";

/**
 * Makes `material` crumble away as `amount.value` goes from 0 to 1, in blocks fixed to the body
 * (its rest-pose positions), with a glowing edge. Materials sharing the key share one program.
 */
export function addDissolve(material: THREE.Material, amount: { value: number }): void {
  material.onBeforeCompile = (shader) => {
    shader.uniforms.uDissolve = amount;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vDissolvePos;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvDissolvePos = position;");
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
uniform float uDissolve;
varying vec3 vDissolvePos;
float dissolveNoise(vec3 p) { return fract(sin(dot(floor(p * 9.0), vec3(12.9898, 78.233, 37.719))) * 43758.5453); }`,
      )
      .replace(
        "#include <dithering_fragment>",
        `#include <dithering_fragment>
float dissolveAt = dissolveNoise(vDissolvePos);
if (dissolveAt < uDissolve) discard;
if (uDissolve > 0.0 && dissolveAt < uDissolve + 0.08) gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.55, 1.0, 0.6), 0.8);`,
      );
  };
  material.customProgramCacheKey = () => "dissolve";
}
```

- [ ] **Step 4: Fall, sink or dissolve, and rise**

`client/src/render/clips.ts`:

```ts
/** Death clips; Rig_Large has only the first. */
export const DEATHS = ["Death_A", "Death_B"];
/** Getting up out of the ground; Rig_Medium only. */
export const SPAWN = "Spawn_Ground";
```

and make `MEDIUM_EXTRAS` `[DODGE_CLIPS.backward, DODGE_CLIPS.left, DODGE_CLIPS.right, "Death_B", SPAWN]` (`DEATH` stays required for both rigs).

`client/src/render/characters.ts`:
- imports: `DEATHS`, `SPAWN` from `./clips`; `type DeathStyle, STANDING, afterDeath` from `./reactions`; `addDissolve` from `./dissolve`;
- fields: `private deathStyle: DeathStyle;`, `private deathAge: number | null = null;`, `private dissolve = { value: 0 };`
- constructor signature `constructor(model, clips, actions, death: DeathStyle = "sink")`; set `this.deathStyle = death;` and, in the material loop after `node.material = own;`: `if (death === "dissolve") addDissolve(own, this.dissolve);`
- replace `setDead`:

```ts
  setDead(dead: boolean): void {
    if (dead === this.dead) return;
    this.dead = dead;
    if (dead) {
      this.deathAge = 0;
      const deaths = DEATHS.filter((name) => this.clips.has(name));
      this.overlayWith(deaths[Math.floor(Math.random() * deaths.length)] ?? DEATH, FADE, 1);
      return;
    }
    this.deathAge = null;
    this.overlay?.fadeOut(FADE);
    this.overlay = null;
    // Back up out of the ground where the rig can; the finished handler returns to the base.
    if (this.clips.has(SPAWN)) this.overlayWith(SPAWN, QUICK_FADE, 1);
    else this.base.reset().fadeIn(FADE).play();
  }
```

- in `update`, replace `this.applyOpacity(this.statusOpacity);` with:

```ts
    if (this.deathAge !== null) this.deathAge += dt;
    const remains = this.deathAge === null ? STANDING : afterDeath(this.deathAge, this.deathStyle);
    this.body.position.y = -remains.sink;
    this.dissolve.value = remains.dissolve;
    this.body.visible = remains.opacity > 0 && remains.dissolve < 1;
    this.applyOpacity(this.statusOpacity * remains.opacity);
```

`client/src/render/monsters.ts`: `return new CharacterView(model, clips[template.rig], actions, "dissolve");`

- [ ] **Step 5: A light column where someone rises**

In `client/src/game/game.ts` `Snapshot`, at the top of the per-entity loop (after `const returning = …`):

```ts
          const revived = (entity.flags & FLAG_DEAD) !== 0 && (e.flags & FLAG_DEAD) === 0;
          if (revived) combat?.respawned(e.x, e.z);
```

and in the other-fighter branch replace `if (returning) entity.buffer.clear();` with:

```ts
            // Someone back from the dead is drawn where they rose, not slid there from their corpse.
            if (returning || revived) entity.buffer.clear();
```

(The level-up's golden column already plays through `combat.levelUp` since Task 4.)

`client/src/gallery/main.ts`: after the statuses section:

```ts
  const life = section("Life (the caster)");
  button(life, "Fall", () => {
    bodies.get(CASTER)!.flags |= FLAG.dead;
  });
  button(life, "Rise", () => {
    const caster = bodies.get(CASTER)!;
    caster.flags &= ~FLAG.dead;
    combat.respawned(caster.x, caster.z);
  });
  button(life, "Level up", () => combat.levelUp(CASTER));
```

and in `frame`'s bodies loop, before `body.view.update(dt)`: `body.view.setDead((body.flags & FLAG.dead) !== 0);`

- [ ] **Step 6: Check and look**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

In the gallery: Fall with the Knight caster (it plays `Death_A` or `Death_B`, lies 1.8 s, then sinks and fades); Rise (it gets up out of the ground inside a pale column of light); Level up (a golden column with rising sparks). Play any Skeleton Golem move, then Fall: the corpse dissolves in blocks with a green edge and is gone by about 3.4 s. Fall a Skeleton Minion (medium rig) too. Check `read_console_messages` for shader compile errors.

- [ ] **Step 7: Commit**

```bash
git add client/src
git commit -m "Fall with either death, sink or dissolve, and rise and level up in columns of light"
```

---

### Task 10: Verification, docs and handoff

**Files:**
- Modify: `README.md` ("Develop")

- [ ] **Step 1: The whole build**

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
cd client && npm run typecheck && npm test && npm run build
```

Expected: all PASS, no clippy warnings. (`balance_bands`' two Plan 12 bands stay `#[ignore]`d until Plan 15.)

- [ ] **Step 2: Every effect in the gallery**

With `client-dev` running, open `http://localhost:5173/fx.html?speed=0.25` and go through every button once: 35 class moves, every monster attack and special, the four rolls, each status alone, and Fall/Rise/Level up for a player and a monster. For each, confirm in a screenshot that it looks distinct and as the spec's lists say (see Global Constraints). Then with "Telegraphs: mine", play every heavy class skill: a white outline only, no red.

Note anything that reads poorly and fix it in `recipes.ts` or the cue tables (looks only), re-running `npm test` after each fix.

- [ ] **Step 3: Many effects at once**

In the gallery at speed 1, measure frame times while effects pile up. Run with `javascript_tool`:

```js
window.__frames = [];
let t = performance.now();
const tick = (now) => { window.__frames.push(now - t); t = now; if (window.__frames.length < 300) requestAnimationFrame(tick); };
requestAnimationFrame(tick);
const buttons = [...document.querySelectorAll("#panel button")].filter((b) => /Slam|Whirlwind|Fireball|Frost Nova|Bomb|Multi-shot|Knife Fan/.test(b.textContent));
let i = 0;
const spam = setInterval(() => { buttons[i++ % buttons.length].click(); if (i > 40) clearInterval(spam); }, 100);
```

then, after about 5 s:

```js
const f = window.__frames.slice(5); ({ mean: f.reduce((a, b) => a + b, 0) / f.length, worst: Math.max(...f) })
```

Expected: mean near 16.7 ms, worst under 50 ms. Record the numbers for the PR. (This is the gallery, not the 12-bot brawl; that check is Plan 15's.)

- [ ] **Step 4: Document the gallery**

In `README.md` "Develop", after the Vite paragraph:

```markdown
`http://localhost:5173/fx.html` (dev server only, not in the production build) is the effects gallery: dummy fighters play every move, projectile, status, death, respawn and level-up through the game's own effect code. `?play=Mage:2` plays one move on load and `?speed=0.25` slows time.
```

```bash
git add README.md
git commit -m "Document the effects gallery"
```

- [ ] **Step 5: Carry forward**

Update the iteration-2 memory (`iteration-2-carry-forward`): under Plan 15 add that Plan 13's effects were checked only in the gallery — check them in the live game with the `crowd` bots: telegraph timing against the server's release, the own Shield Bash dust line against the eased-back prediction, and frame time with 12 bots fighting (particles, decals, sprite and per-view material counts, the dissolve program). Mention `/fx.html` as the place to look at a single effect.

- [ ] **Step 6: Finish the branch**

Use superpowers:finishing-a-development-branch: push `claude/plan-13-readability` and open a PR to `main` with the gallery screenshots and the frame-time numbers from Step 3.
