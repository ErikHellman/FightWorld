# FightWorld — iteration 2: fight feel

## Context

The first iteration (`2026-10-03-fightworld-design.md`) is fully built by Plans 1–9: one persistent world for a friends playtest of 10–30 players, an authoritative Rust server and a Three.js client. Its combat rules are solid: every skill has a server-side wind-up, lock and cooldown, presses are buffered, dodges have invulnerability, and stun, root and slow exist. What sits on top is thin:

- One yellow damage number style for everything; no hit flash, shake, hit-stop, knockback or hit reaction.
- One pale ring for every area effect (Frost Nova looks like Whirlwind); projectiles are coloured boxes; Block, Stealth, Slow, Root and Stun show only as nameplate text.
- No sound at all; the KayKit collection has none.
- Your own swing or dodge waits a full round trip for the server's `Action` event; clips are not synced to when damage lands; other fighters' events play 100 ms ahead of their interpolated bodies.
- Monsters telegraph only through their attack clip.
- Duels pass the 30–70% band, but the Knight wins 0 of 6 against every ranged class.

Iteration 2 makes fights feel good, in PvP and PvE equally.

Decisions made with the user:

- Same audience and deployment as iteration 1: friends playtest, one world, one server.
- Four pillars, all in scope: impact and readability, responsiveness, sound, combat depth.
- Rules stay server-authoritative. Client prediction is cosmetic: your own animation, effects and motion start at once, but damage, hits and positions remain server truth.
- The server sends facts, the client owns the look and sound through data tables (approach 1 of 3: richer events plus a client cue table; inferring from snapshots and server-sent presentation cues were rejected).
- Combat depth is a poise and stagger system with knockback, committed monster attacks and two Knight changes. Parries, timed blocks, projectile deflection and combo windows are not.
- Sound comes from curated CC0 packs, committed like the KayKit subset.

### Success

- Pressing a button shows your action on the same frame.
- Every hit is seen and heard; who hit whom, how hard and whether it was blocked read at a glance.
- Every skill and status has its own look.
- A dangerous monster attack can be seen coming in time to dodge.
- No class wins 0 of 6 duels against another.
- Verified as iteration 1 was: tests, socket bots, the balance harness and a Browser pane playtest.

### Out of scope

New classes, monsters or items; parties and trading; touch controls; music (its own spec, `2026-10-05-fightworld-music-design.md`, built as Plan 16 after Plan 15); parries, timed blocks, projectile deflection, combo windows; the potion and economy items under "Known limits" in `docs/balance.md`.

## Protocol (`crates/protocol`)

The server sends facts it already knows. It never sends art or sound names.

- `Event::Action { id, anim }` becomes `Action { id, anim, skill: SkillRef, windup: f32, area: Option<Area>, dir_x: f32, dir_z: f32 }`.
  - `SkillRef` names the move: `Class { class: ClassId, slot: u8 }` (0 attack, 1–3 skills, 4 dodge) or `Monster { kind: MonsterKind, special: bool }`.
  - `Area` is the effect's real shape, filled by the server from the `Effect`: `Arc { range, half_angle }`, `Circle { radius }` or `Line { length, width }` (dashes). `None` for projectiles, self statuses and deploys.
- `Event::Damage { target, amount, x, z }` gains `attacker: Option<EntityId>`, `source: Option<SkillRef>` and `flags: u8` with `HIT_HEAVY`, `HIT_BLOCKED`, `HIT_STAGGER` (this hit staggered the target) and `HIT_KNOCKBACK`. `attacker` and `source` are `None` when the attacker has left the game (a trap or turret outliving its owner).
- New `Event::Healed { target, amount, x, z }` for Healing Bloom, Field Repair, regen and potions.
- Snapshot entity flags widen from `u8` to `u16`. `FLAG_HINDERED` splits into `FLAG_ROOTED` and `FLAG_SLOWED`; `FLAG_STAGGERED` and `FLAG_REGEN` are added. Persistent status visuals come from these flags, so they are right for a client that joins mid-fight.
- `SkillInfo` (sent in `Welcome`) gains `windup`, `lock`, `lock_move` and `motion: Option<Motion>` where `Motion` is `Dash { distance, duration }` or `Teleport { distance }`.
- `SelfState` gains `action_seq: u32`: the input `seq` that started the player's current or latest action.
- `ts-rs` exports the new types as before.

## Combat depth (`crates/game`, built test-first)

### Poise and stagger

- Every fighter has a hidden poise meter: 100 for players (Knight 140), per-monster values in `monsters/defs.rs`. It refills fully 2 s after the last poise damage.
- Every `SkillDef` gains `poise` (poise damage per hit) and `knockback` (metres). Starting values: basic attacks 20–30 poise and 0 knockback; heavy skills 60–100 poise and 1.5–4 m knockback. Heavy skills: Shield Bash, Whirlwind, Leap Chop, Spin, Dash Stab, Power Shot, Bomb, Fireball, Frost Nova, and every monster smash and special. A hit from a heavy skill sets `HIT_HEAVY`.
- At 0 poise a fighter is staggered for 0.6 s: a wind-up or dash in progress is cancelled (as stun does today), it cannot act, and it moves at 30%. Poise then refills, and it cannot be staggered again for 2 s.
- Bosses (Skeleton Golem, Black Knight) and the Necromancer have 300–500 poise; monsters with a `limit` are staggered for 1.5 s instead, a window for a group that pressures them together. Other monsters stagger like players.
- Stun (Shield Bash, monster arcs) stays separate and unchanged.

### Knockback

- Pushes the target directly away from the hit's origin over 0.15 s, through the existing movement collision: a wall or building stops it. It never moves anyone across the tavern door trigger.
- A knocked-back fighter is not otherwise disabled.

### Block and dodge

- Block takes ×0.3 poise damage and halves knockback, as it takes ×0.3 damage.
- Dodge invulnerability ignores damage, poise and knockback.

### Committed monster attacks

- Once a monster's wind-up starts, its facing and aim lock until the effect fires. A sideways step or a dodge during the telegraph avoids a smash. Monster AI treats stagger like stun: it stops, then resumes its target.

### The Knight

- **Shield Bash becomes a charge:** `Dash { distance: 5.0, duration: 0.2, invulnerable: false, then: Some(arc …stun 1.2) }`, cooldown 7 s and wind-up 0.2 s unchanged.
- **Block is frontal and stops projectiles:** a projectile hitting a blocking Knight within its front 120° is absorbed (no damage, no poise, the projectile ends). Hits from behind pass at ×0.3 as before. Melee from the front stays ×0.3.

## Responsiveness (client)

### Predicted action start

- On a press the client checks locally, from `SkillInfo`, the last `SelfState` and the time since: unlocked, off cooldown, affordable, not stunned, staggered or locked by its own previous action. If all hold it plays the clip and cast cue at once and records the prediction against the input `seq`. If not, it does nothing locally; the server buffers the press as today and the clip plays when `Action` arrives.
- When the acknowledged input `seq` passes a predicted action's `seq` and `action_seq` never took that value, the server refused it: the clip blends back to idle within 0.1 s and the cooldown display snaps back. A confirmed action plays on; its own `Action` event is not replayed.

### Predicted motion

- The TypeScript predictor mirrors server dashes and teleports (Dodge, Leap Chop, Dash Stab, Shield Bash, Blink) with the collision routine it already shares with `crates/game` movement, and applies `lock_move` while locked. Knockback and stagger are not predicted; they arrive through reconciliation.
- A Rust test writes input sequences and expected positions to `client/src/game/__fixtures__/motion.json`; a TS test replays them and must match within 0.01 m. A second Rust test fails if the committed fixture is stale.

### Animation timing

- Each clip is time-scaled so its contact frame (a fraction per clip in the cue table) lands at `windup`, and the rest fills `lock − windup`.

### Remote fighters

- `Action`, `Damage`, `Healed`, `Shot` and impact effects for other fighters are queued and played when the 100 ms interpolated timeline reaches them. Damage numbers sit at the interpolated position.

### Own projectiles

- On release a cosmetic projectile launches from the player's hand. When the server's `Shot` arrives the projectile adopts its id and path, blending over about 80 ms. With no `Shot` within 300 ms it fades out.

### Hit-stop

- Visual only; the simulation never pauses. When a hit dealt or taken by the player lands, both fighters' animation mixers freeze for 50 ms (normal) or 90 ms (heavy).

## Cue tables (`client/src/feel/`)

Plain data, no game rules.

- `skillCues[SkillRef]`: clip and contact fraction, cast effect, impact effect, sound ids for wind-up, release and impact, shake strength, hit-stop length, whether to draw a telegraph.
- `projectileCues[ProjectileKind]`: model or mesh, trail, impact effect, sound ids.
- `statusCues[flag]`: looping body effect, optional sound.
- `hitCues`: damage number style per flag combination.
- A client test walks every `ClassId` × slot and every `MonsterKind` × {attack, special where defined} and fails on a missing cue. A Rust test checks every arc, nova and dash effect fills `Area`.
- A missing cue in production falls back to the shared ring and a generic hit sound.

## Readability (client)

### Effects kit

- Grows from `client/src/render/effects.ts`. No particle library; textures are drawn procedurally on canvases.
- Pooled pieces: ground decals (arc, circle, line) with a fill-progress shader; GPU point particle bursts (velocity, gravity, size and fade over life); ribbon trails; camera-facing sprites; per-fighter tint and emissive pulse.
- Fixed caps: 2,000 particles, 64 decals. A full pool drops its oldest effect.

### Telegraphs

- When an `Action` carries an `Area` and its cue says telegraph, a ground decal of that exact shape fills from edge to centre over the wind-up and flashes on release.
- Red for any other fighter's attack; a faint white outline for the player's own.
- Drawn for every monster heavy attack and special and every player heavy skill. Basic attacks get none.

### Hits

- An 80 ms white flash on whatever was hit; grey when blocked.
- Damage numbers only for hits involving the player: dealt white-gold (larger when heavy), taken red, blocked grey with a shield glyph, healing green. A setting shows all numbers.
- Camera shake with a decaying, capped trauma value, only on heavy hits the player takes or deals and on boss slams within 15 m. A setting turns it off.
- A hit with no stagger plays `Hit_A` or `Hit_B` as a short upper-body overlay that does not interrupt the fighter's own clip. A stagger plays a full-body hit reaction.

### Skills and projectiles

- Each skill has its own cast and impact effect, for example: Frost Nova an icy ring, shards and a blue tint on those hit; Whirlwind and Spin a swirl of streaks; Leap Chop a dust crater; Shield Bash a dust line and a shield flash; Fireball an ember trail and explosion; Blink puffs at both ends; Smoke Bomb a grey cloud; Healing Bloom green petals; the turret a muzzle flash.
- Arrows use `KAYKIT/KayKit Adventurers 2.0/Assets/gltf/arrow_bow.gltf` with a thin trail; bolts and fireballs glow with trails; knives spin; every projectile has an impact puff.

### Statuses

From snapshot flags: Stunned circling stars; Staggered a wobble with dizzy sparks; Rooted vines at the feet; Slowed a frost tint and drifting flakes; Blocking a translucent shield arc in front (matching the frontal rule); Enraged a red pulse; Regen rising green motes; Protected a soft shimmer. Nameplate text stays.

### Animation

- Dodges use the clip matching their direction (`Dodge_Forward`, `_Backward`, `_Left`, `_Right`) and a dust puff.
- Deaths play `Death_A` or `Death_B`, then sink and fade; monster corpses dissolve.
- Respawns play `Spawn_Ground` in a light pillar. Level-ups get a golden column.

## Sound

### Sources and import

- Kenney *RPG Audio*, *Impact Sounds*, *Interface Sounds* and *Foley Sounds*; CC0-tagged OpenGameArt sets for magic, monster voices and ambience. The first sound task lists exact packs and URLs; they are downloaded only after the user says yes then, or the user drops them in a folder.
- `tools/import-assets` gains a sound step: copy a curated subset from the local pack folder, convert with `ffmpeg` to `.mp3`, normalise loudness, write `client/public/assets/sounds/sounds.json` mapping sound ids (`hit.blade.heavy`, `cast.frost`, `amb.rain`, …) to 1–4 variants. Committed, about 6 MB.
- `client/public/assets/sounds/CREDITS.md` records each file's pack, author and licence.
- Tests: every sound id in the cue tables exists in `sounds.json`; every file in `sounds.json` exists.

### Mixer (`client/src/audio/`, Web Audio)

- Master → effects, ambience and interface buses, each with its own volume.
- The listener is the player's character. Sounds pan by screen-relative x and fade with distance, silent past 40 m; sounds involving the player bypass the fade.
- Each play picks a random variant with ±8% pitch and ±2 dB.
- 32 voices at most; when full the quietest, oldest voice not involving the player is dropped. At most 4 voices per sound id.
- The audio context starts on the first click (sign-in or character screen). Blocked audio stays silent until then. A missing or failed file warns once per id and plays nothing.

### What makes sound

- Combat: every swing and cast on wind-up and release; impacts by kind (blade, blunt, arrow, magic, blocked, heavy); stagger, dodge, death, respawn, level-up.
- Monsters: a few voice barks per kind for aggro, attack and death.
- Interface: buttons, inventory moves, coins on pickup and sale, chat ping, potion drink.
- Footsteps for the player and nearby fighters on grass, stone and wood (terrain zone, wood indoors).
- Ambience: birds by day, crickets by night, a rain loop, tavern murmur and fireplace; loops crossfade with the server's clock and weather.

### Settings panel

Opened from the HUD and the tavern: master, effects, ambience and interface volume; mute when the tab is hidden; camera shake on/off; all damage numbers on/off. Stored in `localStorage` (per-browser convenience; reads and writes wrapped so a blocked store falls back to defaults).

## Rebalance

- The Plan 9 harness (`crates/game/src/balance/`) gains: a bot dodges a telegraphed heavy attack aimed at it when its dodge is ready; a Knight bot blocks toward a foe winding up a projectile; bots do not fire projectiles into a Block's front.
- Every target in `docs/balance.md` stays. Two are added and pinned in `crates/game/tests/balance_bands.rs`:
  - **No hard counters:** every class wins at least 1 of 6 duels against every other class at levels 6, 15 and 25.
  - **Telegraphs work:** against each boss and elite, a dodging bot takes at least 25% less damage from heavy attacks than a non-dodging one.
- Rules as in Plan 9: one number per change, at most 25%, in the file that owns it; at most 20 kept changes, then stop and ask; never an item `key` or a spec formula. `docs/balance.md` and `docs/balance-report.md` are updated.

## Testing

- `crates/game`, test-first: poise damage and refill; stagger cancelling a wind-up and a dash; the 2 s stagger immunity; boss stagger length; knockback stopped by colliders and never crossing the tavern door; Block's poise and knockback reduction; frontal block absorbing a projectile from the front but not from behind; Shield Bash charging then stunning; monster facing locked during wind-up so a sidestep avoids an arc; every arc, nova and dash filling `Area`; `Damage` flags matching outcomes; `Healed` events.
- `crates/server/tests/bots.rs`: the match scenario also checks `attacker`, `source`, `HIT_STAGGER` and `HIT_KNOCKBACK` on a heavy hit, and `action_seq` on a refused press.
- Client: Rust↔TS motion fixture parity; cue completeness; sound id coverage; prediction refusal rollback; remote event replay delay; effect pool caps; mixer voice and per-id limits and the 40 m fade against a fake `AudioContext`; settings persistence.

## Playtest tooling

`cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12` connects the Plan 9 scripted socket bots to a running server with dev login, so fights can be checked solo.

## Implementation order

Process: the user reviews this spec, then `superpowers:writing-plans` writes Plan 10. Each later plan is written when the one before it is merged. Game logic in `crates/game` is built test-first.

10. **Feedback foundation:** protocol changes (fields and flags for stagger and knockback are added here and first set in Plan 12), cue tables, hit flash, hit-stop, shake, damage numbers by type, hit reactions, settings panel (shake and numbers toggles).
11. **Responsiveness:** predicted action start and refusal, predicted dashes and teleports with the Rust↔TS fixture, clip time-scaling, remote event replay delay, own projectiles.
12. **Poise and stagger:** poise, stagger, knockback, Block changes, committed monster attacks, the Knight's charge and frontal block; the motion fixture gains the charge.
13. **Readability:** effects kit, telegraphs, a distinct effect per skill and status, projectile models and trails, dodge, death, respawn and level-up effects.
14. **Sound:** pack list and import, mixer, cue wiring, footsteps, ambience, volume settings, credits.
15. **Rebalance and verify:** harness updates, new targets, tuning, the `crowd` example, README, playtest.

## Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`.
- `cd client && npm run typecheck && npm test && npm run build`.
- `docker compose up --build`, then the Browser pane with dev login in two tabs plus `crowd` with 12 bots. Check:
  - Actions start on the press, and a refused press rolls back.
  - Telegraphs can be dodged.
  - Stagger and knockback read clearly.
  - A Knight closes on a Ranger.
  - Every skill and status looks distinct.
  - Sound pans, and the voice limits hold in a brawl.
  - The settings work and persist.
  - The frame rate holds at 60 fps with 12 bots fighting on screen, with no frame over 50 ms.
- The README gains the settings, sound credits and the `crowd` example.
