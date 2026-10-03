# FightWorld — first iteration design and plan

## Context

FightWorld is a new multiplayer PvPvE fighting game in a cute fantasy world built from KayKit models. The repo (`/Users/hellman/Sources/FightWorld`) holds only a one-line README and a `.gitignore`, so everything is built from scratch. This first iteration is a **friends playtest**: one persistent world, roughly 10–30 concurrent players, one server process, joinable from a browser link. More iterations follow.

Decisions made with the user:

- Browser client (Three.js, TypeScript), authoritative **Rust** server, **Docker-friendly from the start**.
- Thin client: Rust owns all game rules; the client renders, interpolates and predicts only its own movement.
- Top-down / isometric camera with aimed, dodgeable combat.
- Sign-in: Google + GitHub + env-gated dev login, behind a provider trait.
- One persistent character per account in PostgreSQL.
- Gender is a cosmetic label (the Adventurers models have no male/female variants); look = 4 colour schemes + accessory toggles.
- Equipment slots: weapon, off-hand, trinket. Kit: basic attack + 3 skills + dodge.
- Death: drop 50% gold, 50% of unequipped stacks, 1–2 random equipped items.
- Global text chat and a minimap are in scope.

Assets: `/Users/hellman/Documents/The Complete KayKit Collection v7` (CC0). Referred to as `KAYKIT` below.

## Architecture

| Path | Purpose |
|---|---|
| `Cargo.toml` | Workspace root |
| `crates/protocol` | Client↔server message structs (serde, MessagePack via `rmp-serde`); `ts-rs` exports TypeScript types into `client/src/protocol/` |
| `crates/game` | Pure simulation library, no I/O: world gen, entities, movement/collision, combat, skills, monster AI, XP, loot, inventory, shop, clock/weather, leaderboard |
| `crates/server` | `axum` + `tokio` binary: static file serving, OAuth, sessions, WebSocket handling, 20 Hz tick loop, `sqlx` persistence, migrations in `crates/server/migrations/` |
| `client/` | Vite + TypeScript + Three.js; `@msgpack/msgpack` |
| `tools/import-assets/` | Node script copying a curated KayKit subset to `client/public/assets/` and writing `manifest.json`; the subset (about 20–30 MB) is committed |
| `Dockerfile` | Multi-stage: Node builds client → Cargo builds server → slim runtime image |
| `docker-compose.yml` | `server` + `postgres`; `.env.example` documents OAuth client IDs/secrets, `DEV_LOGIN`, `WORLD_SEED`, `DATABASE_URL` |

### Networking

- One WebSocket per player, binary MessagePack frames; cookie-authenticated upgrade.
- Server ticks at 20 Hz and is authoritative for positions, hits, damage, loot and gold.
- Client → server: `Input { seq, move_dir, aim, actions }`, plus discrete commands (pick up, equip, use potion, buy, sell, chat, enter/leave tavern, leave game).
- Server → client: `Welcome` (world seed data: heightmap, object placements, own character), per-tick `Snapshot` limited to an area of interest, and events (damage, death, loot, kill feed, chat, leaderboard, clock/weather, inventory updates).
- Client predicts its own movement with a small TS routine mirroring `crates/game` movement, reconciles on `last_processed_seq`, and interpolates other entities about 100 ms behind.

### Sign-in and persistence

- `AuthProvider` trait with Google (OIDC) and GitHub (OAuth2) implementations using the `oauth2`/`openidconnect` crates, authorization-code flow with PKCE. Dev login only when `DEV_LOGIN=true`.
- Tables: `accounts (provider, subject, …)`, `sessions`, `characters` (class, gender label, colour scheme, accessory toggles, name, level, xp, gold, equipment, inventory as JSONB, kills, dead flag).
- Save on tavern safe exit, death, every 60 s, and graceful shutdown.

### Leaving rules

- Tavern "Leave game": save and disconnect safely.
- Disconnect in the world: character stays, vulnerable, for 10 s; reconnecting resumes. Otherwise, or on deliberate quit, the character dies with normal death drops. XP is awarded to damagers only if health was ≤ 20%.

## World

- Generated in `crates/game` from `WORLD_SEED`; identical across restarts. About 500 × 500 units, heightmap on a 2-unit grid from layered noise (gentle hills).
- 2–3 carved creeks, wadeable at reduced speed, with bridges (`building`/neutral `bridge_A/B`); one animated water shader surface.
- Border: dense instanced tree ring plus a hard collision boundary.
- Buildings from `KAYKIT/KayKit Medieval Hexagon Pack 1.0.1/Assets/gltf/buildings/` with `hexagons_medieval_Summer.png`, scaled about 3.5×: home_A/B, windmill, watermill, church, shrine, blacksmith, market, well, towers, tavern. Crypt, graves, fences, scarecrow from `KAYKIT/KayKit Halloween Bits 1.0/Assets/gltf/`.
- Nature from `KAYKIT/KayKit Forest Nature Pack 1.0/Assets/gltf/Color1/` (trees, bushes, rocks, grass), all instanced.
- Farm dressing: `building_grain`, haybale, wheelbarrow, trough (Hexagon props), carrot/lettuce/dirt_plot (Mystery Series 6, Farmers), flax flowers (Mixed Bag) plus instanced procedural flowers.
- Layout zones: central village with tavern, farm, temple, graveyard with crypts, scattered homesteads. Buildings are solid colliders.
- Tavern: door trigger moves the player to a separate interior zone built from `KAYKIT/KayKit Dungeon Pack 1.1/Assets/gltf/` (floor_wood, walls, bartop, keg, tables, candles). No combat or damage inside, no monsters, innkeeper NPC with shop, safe "Leave game". 3 s spawn protection on exit and on respawn.
- Camera: follow camera turned with Shift + mouse, scroll zoom, occluding trees/roofs fade.
- Clock: 24 real minutes per day (dawn 3, day 12, dusk 3, night 6), server-owned; client blends sun, sky, fog, and lights windows/torches at night. Night slightly raises monster spawn rate and level.
- Rain: random, 3–6 minutes, a few times per hour; particles and darker light; cosmetic.

## Gameplay

### Characters

- Models: `KAYKIT/KayKit Adventurers 2.0/Characters/gltf/{Knight,Barbarian,Rogue,Ranger,Engineer,Mage,Druid}.glb`; colour schemes from `Textures/*_alt_A/B/C.png`; accessory toggles hide named mesh parts (helmet, hat, cape, etc.).
- Animations retargeted by bone name from `KAYKIT/KayKit Character Animations 1.1/Animations/gltf/Rig_Medium/` (General, MovementBasic, MovementAdvanced, CombatMelee, CombatRanged) and `Rig_Large/` for large monsters. Weapons attach to `handslot.l` / `handslot.r`.

| Class | Type | Weapon / off-hand | Skills (level 1 / 3 / 6) |
|---|---|---|---|
| Knight | Melee | Sword / shield | Shield Bash, Whirlwind, Block |
| Barbarian | Melee | Axe / second axe | Leap Chop, Spin, War Cry |
| Rogue | Melee | Dagger / smoke bomb | Dash Stab, Smoke Bomb, Knife Fan |
| Ranger | Ranged | Bow / quiver | Power Shot, Multi-shot, Snare Trap |
| Engineer | Ranged | Blunderbuss / wrench | Deploy Turret, Bomb, Field Repair |
| Mage | Magic | Staff / spellbook | Fireball, Frost Nova, Blink |
| Druid | Magic | Druid staff / potion | Thorn Volley, Entangling Roots, Healing Bloom |

- Health plus one resource bar (stamina/mana); dodge roll with brief invulnerability.
- Controls: WASD, mouse aim, LMB attack, RMB/Q/E skills, Space dodge, F interact/pick up, 1–2 potions, I inventory, Tab leaderboard, M minimap size, Enter chat.
- Melee = server-side arc checks; ranged and magic = server-simulated projectiles. Free-for-all: everything can hit every player and monster.
- Class, skill, item and monster definitions live as data tables in `crates/game/src/data/`.

### Monsters

- Skeletons (`KAYKIT/KayKit Skeletons 1.1/characters/gltf/`): Minion, Rogue, Warrior, Mage around graveyard/crypts; Necromancer elite; Skeleton_Golem boss (Rig_Large).
- Mystery Series: OrcRaider (assign `orc_texture_A.png` manually) and OrcBrute in the wilds, PlantWarrior near the forest edge, Werewolf at night only, BlackKnight rare roaming boss.
- Level rises with distance from the village; population scales with players online (about 40–60).
- AI: wander near spawn → target nearest player in aggro range → chase and attack until one is dead → pick a new target. Retarget only if the target enters the tavern or leaves.

### Experience

- `share = base(victim) × (own damage ÷ total player damage) × clamp(1 + 0.2 × (victim level − own level), 0, 2)`.
- Damage contributions are tracked per victim and cleared when the victim is out of combat for 30 s.
- XP to next level: `100 × level^1.5`; cap 30.

### Loot, inventory, economy

- Items: class weapons and off-hands in three rarity tiers (models from Adventurers `Assets/gltf/` and `KayKit Fantasy Weapons Bits 1.0`), trinkets, health/resource potions in four sizes, sell-only valuables (`KayKit Resource Bits 1.0` gems/bars). Coins and chests from the Dungeon Pack.
- World drops last 2 minutes, free for all. Any item can be carried and sold; only class items can be equipped.
- Inventory 16 slots, potions stack to 5, gold separate.
- Innkeeper sells potions and basic-to-mid weapons/off-hands; buys anything at 50% value.

### Death

- Drop 50% of gold (coin pile), half of unequipped stacks at random, 1–2 random equipped items; a lost weapon is replaced by the class starter weapon.
- Respawn after 5 s at a random safe spot, full health, 3 s protection; level and XP kept.

### HUD and screens

- Screens: sign-in, character creation (class, gender label, colour scheme, accessories, name, live 3D preview), game.
- HUD: health/resource/XP bars, skill bar with cooldowns, gold, clock and weather, kill feed, nameplates with health bars, floating damage numbers, inventory/equipment panel, shop panel.
- Leaderboard: collapsible, top 20 characters by level then XP with class, kills and online marker; pushed live on change.
- Minimap: terrain tint, creeks, buildings, tavern marker, nearby players and monsters.
- Chat: global text channel, length-limited and rate-limited server-side.

### Out of scope

Parties, player trading, sound, touch controls, Microsoft/Apple/Facebook sign-in, multiple worlds.

## Implementation order

Process first: after approval, save this design to `docs/superpowers/specs/2026-10-03-fightworld-design.md`, commit it, then use the `superpowers:writing-plans` skill to produce the detailed task plan. Game logic in `crates/game` is built test-first.

1. **Scaffold**: Cargo workspace, three crates, Vite client, `.gitignore`, Dockerfile, docker-compose with Postgres, health endpoint, static serving.
2. **Assets**: `tools/import-assets` and manifest; client loader with GLB caching, texture swap, animation retargeting, hand-slot attachment.
3. **Protocol and connection**: message types, `ts-rs` export, WebSocket handshake, dev login, tick loop, a player moving on flat ground with prediction and interpolation.
4. **World**: terrain, creeks, forest border, building/prop placement and colliders; client terrain mesh, water, instancing, isometric camera with occlusion fade.
5. **Auth and persistence**: OAuth providers, sessions, migrations, character creation screen, load/save.
6. **Combat**: stats, basic attacks, projectiles, 7 classes × 3 skills, dodge, damage events, death and respawn.
7. **Monsters**: spawner, AI, monster definitions, night scaling.
8. **Progression and loot**: XP sharing, levelling, drops, inventory, equipment, death drops, leave rules with reconnect grace.
9. **Tavern**: interior zone, safe-zone rules, shop, safe exit, spawn protection.
10. **World life and HUD**: clock, lighting, rain, leaderboard, kill feed, minimap, chat.
11. **Polish and verify**: bot integration test, balance pass, README with run and OAuth setup instructions.

## Verification

- `cargo test --workspace`: unit tests for XP sharing and level factor, death drops, leave rule (above and below 20% health, reconnect grace), monster targeting, inventory limits and stacking, shop pricing, world-gen determinism; integration test with scripted WebSocket bots (join, fight, die, loot).
- `cargo clippy --workspace` and `cargo fmt --check`.
- `npm run typecheck` and `npm test` in `client/` (prediction/reconciliation, protocol decode).
- `docker compose up --build`, then open the game in the Browser pane with dev login in two tabs: create characters of different classes, fight each other and monsters, check XP split, pick up and sell loot in the tavern, verify safe exit vs. quitting in the world, watch the day/night cycle and rain, check leaderboard live updates, chat and minimap.
- Google and GitHub sign-in need the user's own OAuth app credentials in `.env`; verified once those are supplied.
