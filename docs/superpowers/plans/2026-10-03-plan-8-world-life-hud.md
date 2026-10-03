# FightWorld Plan 8: World life and HUD

## Context

Plans 1–7 are implemented and merged (walking skeleton → tavern). No Plan 8 document exists yet; earlier plans deferred a fixed list of things to it, and the spec's implementation step 10 ("World life and HUD") names the rest:

- **Bridges** over the creeks (deferred from Plan 2: needs deck-height walking).
- **Clock, lighting and rain** on the client (the server already runs a `Clock`; night already affects monsters).
- **Leaderboard, kill feed, minimap, chat** (deferred from Plans 4, 6, 7; `kills` is already tracked and saved).

Spec: `docs/superpowers/specs/2026-10-03-fightworld-design.md` ("World" → creeks/bridges, clock, rain; "HUD and screens" → clock and weather, kill feed, leaderboard, minimap, chat; "Controls" → Tab, M, Enter). The bot integration test, balance pass and final README polish remain Plan 9 (spec step 11).

On approval I save this plan as `docs/superpowers/plans/2026-10-03-plan-8-world-life-hud.md` (same convention as Plans 1–7), then execute it inline, task by task, test-first, one commit per task, with a whole-branch review at the end.

## Scope decisions

- **Bridges:** one per creek, at the creek point nearest the village that is clear of zones and buildings, laid across the creek. A bridge is an oriented rectangle: inside it nobody wades (full speed) and the client draws everyone at deck height. No railing colliders; stepping off the side just puts you in the water. Monsters use the same movement step, so they cross too.
- **Weather:** rain lasts 3–6 min, dry spells 8–20 min (about three showers an hour). It has its own `Rng`, so existing deterministic tests keep their random streams. Cosmetic only.
- **Sky sync:** static phase lengths go in `WorldData.day`; a small `ServerMsg::Sky { seconds, raining }` is sent on join, every 5 s, and at once when rain starts or stops. The client runs the clock forward itself between messages.
- **Night lights:** warm glow sprites on every building, plus a pool of 4 point lights that sit on the buildings nearest the player. No per-window emissive work (the hexagon models share one texture).
- **Chat:** one global channel. Server cleans (control/invisible characters dropped, whitespace collapsed, 200 chars max, empty dropped) and rate-limits (burst of 4, one more every 2 s; excess silently dropped). Dead and tavern players may chat. Keyboard only.
- **Leaderboard:** top 20 by level, then XP, then name; shows class, kills, online marker. The server seeds it at start with the stored top 40 characters, keeps online players' rows live, and rebroadcasts at most once a second and only when the top 20 changed. A re-rolled character's row is removed.
- **Kill feed:** client-only, built from the `Died` events everyone already receives: every player death ("Ada was slain by Bo" / "by an Orc Brute" / "Ada died") and player kills of the Necromancer, Skeleton Golem and Black Knight. Five lines, each fading after 8 s.
- **Minimap:** whole world, top-right. Static layer drawn once (height tint, forest ring, creeks, bridges, buildings, gold tavern marker); live layer shows the player's arrow and the players and monsters in the latest snapshot. M cycles small → large → hidden. In the tavern the arrow sits on the tavern building.
- **Controls:** Enter chat, Tab leaderboard, M minimap; on a pad, Select/Share toggles the leaderboard. While typing, game keys are ignored.

## Global constraints (carried over)

- The client decides nothing about gameplay. `World` stays deterministic. Events reliable, snapshots droppable.
- Movement rules exist twice (`crates/game/src/map.rs` ↔ `client/src/game/prediction.ts`); the bridge rule changes both together, with a shared test vector.
- New models are appended to `MODELS`; assets come through `tools/import-assets/import.mjs` and are committed with the regenerated `manifest.json`.
- `cargo test -p fightworld-protocol` regenerates `client/src/protocol/*.ts`; commit the result.
- Numbers live in one place: day lengths in `clock.rs`, weather in `weather.rs`, chat limits in `chat.rs`; the client reads what it needs from the wire.

## Tasks

### Task 1 — Bridges
- `crates/protocol/src/lib.rs`: `Bridge { model: u16, x, z, rot, half_length, half_width, base, deck: f32 }`; `WorldData.bridges: Vec<Bridge>`.
- New `crates/game/src/bridges.rs`: `place(creeks, terrain, zones) -> Vec<Bridge>` (reuse the nearest-to-village ordering from `layout.rs` `watermill`), `on_bridge(bridges, x, z) -> bool`. `base` = higher bank height at the two ends; `deck` = base + the model's deck height (measured from the glTF bounds during import and kept as a constant beside the model).
- `map.rs`: generate bridges after terrain, pass to `layout::generate` (its `free` rejects spots on a bridge, so the watermill and scatter stay off); `in_creek` is false on a bridge; `to_world_data` sends them. `models.rs`: append `building_bridge_A`.
- `tools/import-assets/import.mjs`: add the hexagon `buildings/neutral` source with `building_bridge_A`.
- Client: `world/bridges.ts` (`onBridge`, mirror), `prediction.ts` (`MoveEnv.bridges`, no wading on a bridge), `scene.ts` `heightAt` returns `deck` on a bridge, new `render/bridges.ts` draws each at `base`.
- Tests: `crates/game/tests/bridges.rs` (one per creek, clear of zones, spans the water, no wading on it, wading beside it, deterministic, nothing placed on it); `client/src/world/bridges.test.ts`; a Predictor test crossing at full speed.

### Task 2 — Weather and the sky on the wire
- New `crates/game/src/weather.rs`: `Weather::step(dt, rng)`, `raining()`; unit tests for durations and frequency over a simulated day. `World` owns it (`raining()`, `set_raining` for tests).
- Protocol: `DayLengths { dawn, day, dusk, night }`, `WorldData.day`, `ServerMsg::Sky { seconds, raining }`.
- `game_loop.rs`: send `Sky` in `welcome`, every 100 ticks, and when `raining` flips. Tests in its `mod tests` using the existing `game()` / `received()` helpers.

### Task 3 — Day, night and rain on the client
- `game/dayClock.ts`: runs the server's time forward; `render/sky.ts`: pure `skyAt(seconds, day, rain)` → sky/fog colour, sun and hemisphere intensity, `night` 0..1 (keyframed through dawn/day/dusk/night, eased rain darkening). Both unit-tested.
- `scene.ts`: `setSky(look)`; `setIndoors` keeps overriding it inside the tavern. `water.ts` gets a light uniform (its shader is unlit).
- `render/rain.ts` (streaks in a box around the camera, off indoors), `render/nightLights.ts` (glow sprites + 4 pooled point lights).
- `ui/hud.ts`: clock line (`clockText`: 24 game hours, dawn at 05:00, with a sun/moon/rain mark), tested in `ui/clock.test.ts`.

### Task 4 — Chat
- New `crates/game/src/chat.rs`: `clean_message(raw) -> Option<String>` (shares the invisible-character rules of `clean_name` in `world/mod.rs`), `ChatBudget`. Unit tests.
- Protocol: `ClientMsg::Chat { text }`, `ServerMsg::Chat { from, text }`. `ws.rs` maps to a new `Command::Chat`; `game_loop.rs` cleans, limits and broadcasts. Tests: delivered to everyone, cleaned, flood dropped, budget returns.
- Client: `ui/chat.ts` (log bottom-left, input on Enter, Esc cancels), `Input.typing` gate in `game/input.ts`, wiring in `game/game.ts`. Text is set with `textContent` only.

### Task 5 — Leaderboard
- New `crates/game/src/leaderboard.rs`: `Board` (`upsert`, `set_online`, `remove`, `top(n)`), ordering tests incl. ties.
- Protocol: `LeaderboardEntry { name, class, level, xp, kills, online }`, `ServerMsg::Leaderboard { entries }`.
- `store.rs`: `top_characters(limit)` for memory and Postgres (+ `tests/store.rs`); `lib.rs` `build` loads it and hands it to `spawn_game`.
- `game_loop.rs`: rows keyed by account; join/takeover → online, departure → offline with final progress, re-roll kick → removed; once a second compare the top 20 with what was last sent. Sent in `welcome`. Tests for each transition.
- Client: `ui/leaderboard.ts`, Tab / pad Select in `input.ts` and `bindings.ts`.

### Task 6 — Kill feed and minimap (client only)
- `ui/killFeed.ts` with pure `killLine(victim, killer)`; hooked into the `Died` case in `game.ts`.
- `ui/minimap.ts` with pure `toMap(x, z, extent, size)`; static layer from `WorldData`, live layer each frame; M cycles sizes.
- Vitest for both pure functions; `style.css` for all new panels.

### Task 7 — Docs and end-to-end check
- README: bridges, day/night and rain, chat, leaderboard, kill feed, minimap, new keys in the controls table.
- One `crates/server/tests/ws.rs` test: two sockets, one chats, both receive it; both got `Sky` and `Leaderboard` on join.

## Review focus

1. Prediction on and around a bridge: no rubber-banding entering, crossing or stepping off the side.
2. Chat abuse: floods, 1 KB frames, control/bidi characters, HTML — nothing reaches other clients uncleaned, and nothing is rendered as markup.
3. Leaderboard through reconnects, takeovers from a second window, forfeits and re-rolls: no duplicate or ghost rows, online marker correct.
4. Sky indoors: entering and leaving the tavern at night or in rain shows the right look both ways.
5. `Sky`/`Leaderboard`/`Chat` messages use the reserved queue slots; a slow client must not be starved of them or flooded by them.

## Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`.
- `cd client && npm run typecheck && npm test && npm run build`.
- Browser pane, server run from this worktree with `DEV_LOGIN=true WORLD_SEED=1` (the committed `.claude/launch.json` points at the main checkout, so I use an uncommitted worktree entry): two tabs with different classes — cross a bridge without slowing; chat both ways; Tab shows both characters and updates on a level-up and a kill; kill feed line on a death; minimap shows creeks, bridges, tavern and the other player, M cycles; force dusk/night and rain with a temporary short-day env override (dev only, not committed) to see the sky blend, lights, rain and the HUD clock; walk into the tavern at night and back out.
