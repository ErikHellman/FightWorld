# FightWorld — music (Plan 16)

## Context

Iteration 2 (`2026-10-04-fightworld-iteration-2-fight-feel-design.md`) is built as Plans 10–15 and leaves music out of scope. Plan 14 adds sound: a Web Audio mixer in `client/src/audio/` (master → effects, ambience and interface buses), volume sliders in the settings panel, mute when the tab is hidden, and an audio context that starts on the first click. Plan 13 adds a dev-only effects gallery at `/fx.html`.

The world has no music. It should have music that fits the cute, toy-like KayKit look and changes with where you are, the time of day, the weather and what is happening around you.

Decisions made with the user:

- Music is Plan 16, built after Plan 15 merges.
- Songs are composed as data (chords, hooks, drum patterns) and played live by a small Web Audio synth in the client. No audio files, no new dependency. Curated CC0 tracks were rejected: no freely licensed music in the wanted style exists (the closest is cute chiptune and JRPG music from Komiku, Juhani Junkala and HydroGene), and none comes with stems, so it could only change by crossfading whole tracks.
- Style: bright, cute synth-pop with a K-pop lean. Four-chord progressions, a punchy kick and clap, plucks, chimes, a bouncy bass and a hook you can hum.
- Music changes by area, time of day, rain, and four situations: danger and fighting, a boss nearby, a busy tavern, death and stingers.
- The server sends facts, the client owns the music, as with iteration 2's cue tables.

### Success

- Every area sounds different, and you can tell day from night and dry from rain by ear.
- A fight is heard building before and while it happens, and the music settles after it.
- A boss nearby is unmistakable.
- The user approves every song in a listening review.
- Music costs no frame time: within 1 ms of music off with 12 bots fighting on screen.

### Out of scope

Vocals; recorded audio; a song editor; a title-screen theme; per-player song choice; positional music; server-side music state.

## Protocol (`crates/protocol`, `crates/game`)

- `WorldData.zones: Vec<ZoneInfo>`, where `ZoneInfo { kind: ZoneKind, x, z, radius }` and `ZoneKind` is Village, Farm, Temple, Graveyard, Homestead or Tower. Filled from `ZONES` in `crates/game/src/zones.rs`.
- No other change. The client already has `WorldData.radius`, the tavern room (`inRoom()` in `client/src/world/tavern.ts`), the sky clock and rain, every `Damage` and `Died` event with positions, and the `Entity` map with bodies, flags and positions.
- Test: `WorldData.zones` matches `ZONES` in order, kind and size. The ts-rs bindings are regenerated.

## Areas (`client/src/music/area.ts`)

The first rule that matches picks the area:

1. **Tavern:** `inRoom()`.
2. **Inside a zone circle:** Village, Farm, Temple or Graveyard by the zone's kind; Homestead and Tower count as Meadow.
3. **Forest edge:** distance from the village centre at least `radius − 40` (the server's ForestEdge spawn band).
4. **Wilds:** distance at least 70 m.
5. **Meadow:** everything else, the countryside around the village.

A new area takes over after 3 s inside it, so walking along a zone's rim does not flip the music. Entering or leaving the tavern switches at once.

## Songs (`client/src/music/songs/`, one file per song)

| Song | Mood | About |
|---|---|---|
| Village | Bubblegum pop, major, claps | 118 bpm |
| Meadow | Breezy, ukulele-like pluck, whistle lead | 104 bpm |
| Farm | Bouncy shuffle, marimba, cowbell | 110 bpm |
| Temple | Dreamy bells, airy pad, pentatonic | 90 bpm |
| Graveyard | Spooky-cute, minor, swung, music box and pizzicato | 100 bpm |
| Wilds | Driving adventure synth-pop | 124 bpm |
| Forest edge | Mysterious, dorian, marimba and a flute-like lead | 96 bpm |
| Tavern | City-pop and lo-fi keys, walking bass, brushes | 92 bpm |
| Boss | High-energy K-pop drop, supersaw, four on the floor | 140 bpm |

A song is data:

- Tempo, key and scale, optional swing.
- Sections A (verse) and B (chorus), each a chord progression and a bar count.
- A day palette and a night palette, each mapping instrument roles (`pad`, `keys`, `pluck`, `lead`, `bass`, `arp`, `drums`) to instruments.
- Layers, each with a role, a lowest intensity (1–3), an optional section, and tags: `sparkle` (dropped at night and in rain) and `drums`.
- Drums written as 16-step strings per bar (`x...x...x...x...`); hooks written as note strings; bass, arpeggio and chord parts generated from the chords by named pattern rules such as `root-eighths`, `octave-bounce`, `up-down` and `stab-offbeat`; Plan 16 fixes the full set.
- An optional half-time drum pattern for night, and an optional 1-bar pickup that opens the song.

## Synth (`client/src/music/synth/`)

- Instruments built from Web Audio nodes: pluck, supersaw pad, FM bell, FM electric piano, bass (saw plus a sine sub), music box, flute-like sine. Drums: a kick (a falling sine), and clap, snare, hat and shaker from shaped noise.
- A lookahead scheduler wakes every 25 ms and schedules notes 100 ms ahead at exact audio-clock times.
- 64 music voices at most; when full, a new note is skipped rather than cutting a sounding one.
- At the fight level, the pad and bass duck briefly on every kick (sidechain pump).
- A shared low-pass filter and reverb send sit on the music bus; the conductor moves them.

## Conductor (`client/src/music/conductor.ts`)

- **Intensity.** Calm (1) plays the soft layers. Danger (2) adds drums, bass and the arpeggio. Fight (3) plays everything and moves to section B, where the hook is.
- **On the beat.** Layers fade in or out over one bar, starting at the next bar. Section changes wait for the next 4-bar phrase. A song change starts at the next bar and crossfades over 2 s; at most two songs play at once.
- **Night.** The night palette swaps in at a phrase boundary when `skyAt().night` passes 0.6, and back when it falls below 0.4. Night drops `sparkle` layers and uses half-time drums where the song has them. `night` also lowers the filter and raises the reverb, smoothly, through dawn and dusk.
- **Rain.** The eased rain value (`game.ts`, 8 s fade) lowers the filter, raises the reverb and drops `sparkle` layers.

## Situations (`client/src/music/situation.ts`, pure)

Read each frame from the `Entity` map and the event stream in `client/src/game/game.ts`:

- **Danger:** a living monster within 6 m, or within 15 m and nearer than it was 1 s ago.
- **Fight:** you dealt or took damage, or any `Damage` event landed within 25 m. Lasts 8 s after the last such hit, then intensity steps down one level per bar.
- **Boss:** a living SkeletonGolem or BlackKnight within 40 m switches to the Boss song; it switches back past 55 m. When the boss dies, a victory flourish plays and the area song returns.
- **Busy tavern:** the tavern song's intensity is the crowd, not combat. Alone → 1, 2–4 players → 2, 5 or more → 3.
- **Death:** while your dead flag is set, only the area song's hook plays, on the music box, alone, at 60% tempo. Respawning brings the area song back with its pickup.
- **Stingers:**
  - Level-up: a 2-bar fanfare in the current key, on the next beat, with the rest of the music ducked 6 dB under it. While music volume is above 0 it replaces Plan 14's level-up sound.
  - New area: the new song opens with its pickup motif.

## Mixer and settings

- A `music` bus joins Plan 14's master, default volume 50%.
- The settings panel gains a music volume slider, stored like the other settings in `client/src/feel/settings.ts`.
- Music starts on entering the world, once the audio context runs, and honours Plan 14's mute when hidden.

## Jukebox (`/music.html`, dev only)

Following Plan 13's `/fx.html`: pick an area, and set night, rain, intensity, boss, death and tavern crowd size; fire the level-up stinger. Lets the user hear every song and arrangement without playing, and the Browser pane can drive it (no pointer lock needed).

## Testing

- `crates/game`: the zones test above.
- Client (Vitest, pure logic, Plan 14's fake `AudioContext`):
  - Areas: every zone kind, the tavern, the forest-edge and wilds band edges, the 3 s dwell.
  - Situations: an approaching monster, the 8 s fight decay, the 40/55 m boss hysteresis, the crowd thresholds, death and respawn.
  - Conductor: layer changes land on bars and section changes on phrases; the night hysteresis; at most two songs during a crossfade.
  - Songs: every area has a song; every layer's role has an instrument in both palettes; step strings are 16 long; notes and chords parse.
  - Scheduler: no note is scheduled twice; the 64-voice cap holds.
  - Settings: music volume persists, and a blocked store falls back to the default.

## Implementation order

Process: the user reviews this spec. Plan 16 is written with `superpowers:writing-plans` once Plan 15 is merged, so it can build on Plan 14's mixer as built.

16. **Music:** zones in `WorldData`, areas, synth and scheduler, song format and validation, the nine songs, conductor and situations, stingers, music bus and slider, the jukebox, then a listening review in which the user approves or revises each song.

## Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`.
- `cd client && npm run typecheck && npm test && npm run build`.
- The Browser pane on `/music.html`: no console errors; the user listens to every song by day, by night and in rain, at each intensity.
- `docker compose up --build`, the Browser pane with dev login, plus `crowd` with 12 bots. Check:
  - Music builds into a fight and settles after it.
  - The Boss song plays near the Black Knight and gives way to the victory flourish.
  - The tavern song fills as players come in.
  - Crossing into a new area changes the song on the beat.
  - Frame time with music on is within 1 ms of music off.
- The README gains the music volume setting.
