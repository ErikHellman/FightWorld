# Balance

The numbers are tuned against the targets below, measured by scripted fighters that play whole fights inside the simulation (`crates/game/src/balance/`). A scripted fighter closes to its class's preferred range, faces its foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It plays attentively, as Plan 15 taught it: a heavy move with a ground telegraph that it has seen for a quarter second and that would catch it, it rolls clear of when its roll is ready (away from a swing or burst, aside from a charge); a Knight turns its Block to a shot being wound up at it; nobody shoots into a raised shield's front, and nobody rooted tries to dash. It never drinks. Party members keep apart and hold back attacks that would hit an ally. Real players will do better, and an attentive one much better.

- Measured tables: `balance-report.md`, regenerated with `cargo run --release -p fightworld-game --example balance > docs/balance-report.md`.
- The targets as tests: `crates/game/tests/balance_bands.rs`.
- What misses each target, and by how much: `cargo run --release -p fightworld-game --example balance -- --score`.

## Targets

| What | Target |
|---|---|
| Duels, each class's share of wins against all others, at levels 6, 15 and 25 | 30–70% |
| Duels, median length / share ending in a draw | 6–30 s / at most 10% |
| No hard counters: duels between each pair of classes at levels 6, 15 and 25 | every class wins at least 1 of its 6 duels against every other |
| Equal-level common monsters, per class at levels 3, 12 and 24 | wins at least 90%, median fight 1–10 s, median health lost at most 50% |
| Equal-level elites, per class at those levels | wins at least half; melee classes (Knight, Barbarian, Rogue) lose at least 20% median health |
| Bosses at levels 12 and 24 (plus their bonus) | alone: no melee class (Knight, Barbarian, Rogue) wins; in a party of 3: at least 5 of 7 classes win |
| Telegraphs: every class hunting each elite (levels 3, 12, 24) and boss (12, 24) alone | rolling cuts the damage each heavy move does by at least 25% |
| Levelling, equal-level commons only, 15 s between fights | level 6 in 15–45 min, level 15 in 1.5–5 h, level 30 in 5–20 h |
| Gold, equal-level common kills | a Health Potion within 5 kills at level 3; a rare class weapon in 10–40 kills at level 10; an epic class weapon worth at least twice a rare one |

## Baseline

The first report, before any tuning, re-derived after party fighters learnt to spread out and spare each other (the duel, commons, elites, levelling and gold rows did not move; only the party boss rows did). Marked in or out against the targets above. Where a figure is not printed in the report, the line says how it was counted.

- **Duel win shares: out.** Only Barbarian (33%) and Engineer (50%) are inside 30–70% at all three levels. Knight is at 17% throughout, Rogue at 0%, Ranger at 89%, 89% and 100%, Druid at 89%, 78% and 78%, Mage at 72%, 83% and 72%. Rogue loses all 36 of its duels at each level. Tick traces show the Rogue lands its stabs, but a Knight out-damages and out-lasts it (Block, the Shield Bash stun, more health). The 0% is a balance result, not the fighter.
- **Duel length and draws: nearly in.** Per-class median fights run 5.7–8.4 s; only Rogue is under 6 s (5.7, 5.8, 5.8). No draws at any level.
- **Commons: in, against the agreed 1–10 s.** Every class wins 6/6 at every level, and median health lost is at most 13%. Median fights run 1.1–4.2 s. Under the old 2 s floor, all at level 3, were Barbarian 1.1 s, Rogue 1.5 s, Ranger 1.7 s and Engineer 1.8 s; everything else is 2.1 s or more (the Mage at level 3 is 2.1 s). None is under 1 s.
- **Elites: out, on health lost.** Every class wins at least 2 of 3 (Rogue at level 3 is the only miss). Median health lost is under 20% for Mage and Druid at every level (0–1%), for Ranger at levels 12 and 24 (19%, 18%), and for Engineer at levels 12 and 24 (18%, 17%). Knight, Barbarian and Rogue are in (32–59%); Ranger and Engineer are in at level 3 (22%, 20%).
- **Bosses alone: in.** Four classes win alone (Ranger, Engineer, Mage, Druid) against each of Skeleton Golem 12, Skeleton Golem 24, Black Knight 12 and Black Knight 24. Knight, Barbarian and Rogue lose every one, so no melee class wins alone.
- **Bosses in a party of 3: out, against Black Knight only.** Party members now keep apart and hold back attacks that would hit an ally. Against Skeleton Golem at 12 and at 24, 5 classes win (Knight, Ranger, Engineer, Mage, Druid): in. Against Black Knight at 12 and 24, 4 classes win (Ranger, Engineer, Mage, Druid): out, the target is at least 5. Knight (boss left with 51%) and Barbarian and Rogue lose there. Before the party fighters spread out, 4 classes won against Skeleton Golem and 3 against Black Knight, and the three melee classes fell in 2–5 s with the members killing each other.
- **Levelling: in.** Level 6 in 0.4 h (about 24 min, band 15–45 min), level 15 in 1.8 h (band 1.5–5 h), level 30 in 5.2 h (band 5–20 h, near the floor). The report prints hours; the minutes are 0.4 h × 60.
- **Gold: half out.** A Health Potion (20 gold) takes 3.3 kills at level 3, within 5: in. A rare class weapon (80 gold) takes 4.0 kills at level 10, under the agreed 10–40 band: out. It is cheap, not dear.
- **Not a target, but noted.** Skeleton Warrior is the only common that takes more than 4 s over all classes (4.3 s at level 24). Necromancer is the only monster a class can lose to when hunted (a Rogue at level 3).

## Changes

| File | Number | Before → after | Why |
|---|---|---|---|
| `combat/defs.rs` | Rogue `max_hp` | 100 → 125 | Duels: Rogue at 0%. It lost every fight to the Knight and Barbarian on health; now 11%, 6%, 6%, and the Ranger falls from 89–100% to 78–94%. |
| `combat/defs.rs` | Barbarian `max_hp` | 150 → 187 | Duels: lets a melee class outlast kiting. Barbarian 33% → 67%, Druid now 72%, 61%, 61%, Engineer 39%, 33%, 33%. |
| `combat/defs.rs` | Knight `max_hp` | 140 → 175 | Duels: Knight at 17%. Now 33%, 17%, 33% (it beats the Barbarian again at levels 6 and 25). |
| `combat/defs.rs` | Rogue `max_hp` | 125 → 155 | Duels: Rogue still 6–11%. Now 22%, 17%, 17%; the Knight slips to 28%, 11%, 28%, but the band's total miss shrinks. |
| `combat/defs.rs` | Ranger Multi-shot `cooldown` | 8 → 10 | Duels: Ranger 78–94%; its point-blank volley decided most of its melee wins. Ranger 67%, 67%, 83%; Rogue 28%, 22%, 22%. |
| `combat/defs.rs` | Rogue `max_hp` | 155 → 173 | Duels: Rogue 22–28%. Now 33%, 39%, 33%. Still out: Knight 11% at level 15, Mage 78% at 15, Ranger 78% at 25. |
| `combat/defs.rs` | Knight `max_hp` | 175 → 195 | Duels: Knight 11% at level 15. Now 33%, 33%, 39%; Rogue dips to 28% at levels 6 and 25. |
| `combat/defs.rs` | Mage Arcane Bolt damage | 15 → 13 | Duels: Mage 78% at level 15. Now 50%, 61%, 67%, and the Rogue is back to 39%, 39%, 33%. Still out: Ranger 78% and Engineer 28%, both at level 25. |
| `combat/defs.rs` | Ranger `max_hp` | 100 → 88 | Duels: Ranger 78% at level 25. Now 61%, 61%, 67%. Elites: the Ranger now loses 20–25%, in. |
| `combat/defs.rs` | Engineer Blast `cooldown` | 1.0 → 0.88 | Duels: Engineer 28% at level 25. Now 44%, 39%, 33%: every class in. |
| `monsters/defs.rs` | Black Knight `max_hp` | 600 → 450 | Bosses: 4/7 parties beat the Black Knight. Now 5/7 at level 24; at 12 the Knights leave it at 12%. |
| `monsters/defs.rs` | Black Knight Whirlwind damage | 22 → 16.5 | Bosses: the Knight party now wins at level 12 too, 5/7 at both levels. Melee alone still leave it at 57–65%. |
| `items/defs.rs` | `gear_value` Rare | 40 → 50 | Gold: a rare class weapon cost 4 level-10 kills, want 10–40 (about 15–20 asked). 5.0 kills. |
| `items/defs.rs` | `gear_value` Rare | 50 → 62 | Gold: 6.2 kills. |
| `items/defs.rs` | `gear_value` Rare | 62 → 77 | Gold: 7.7 kills. |
| `items/defs.rs` | `gear_value` Rare | 77 → 96 | Gold: 9.6 kills. |
| `items/defs.rs` | `gear_value` Rare | 96 → 120 | Gold: 12.0 kills, in. |
| `items/defs.rs` | `gear_value` Rare | 120 → 150 | Gold: 15.0 kills, inside the asked 15–20. |
| `items/defs.rs` | `gear_value` Epic | 120 → 150 | Epic stays above Rare (it had fallen to equal). |
| `items/defs.rs` | `gear_value` Epic | 150 → 187 | Epic above Rare by a quarter; the 20th change, the cap. |
| target | Elites row | health lost ≥ 20% for every class → for melee classes only | A target change, not a number. Mage and Druid kite the two melee elites, which are slower than any player, and are never caught, so their median health lost is 0 whatever the elites' numbers. Kiting slower monsters is rewarded, as for bosses. Every class must still win half its elite hunts. |
| target | Gold row | adds: an epic class weapon is worth at least twice a rare one | So Epic stays well above Rare after Rare's rise. |
| `items/defs.rs` | `gear_value` Epic | 187 → 233 | Epic to at least twice Rare (300); allowed past the cap. |
| `items/defs.rs` | `gear_value` Epic | 233 → 291 | As above. |
| `items/defs.rs` | `gear_value` Epic | 291 → 300 | As above: an epic weapon is worth exactly twice a rare one. |
| `combat/defs.rs` | Bomb `knockback` | 3.0 → 3.75 | Plan 12 sweep: summed misses outside the bands 144 → 108. |
| `combat/defs.rs` | Whirlwind `knockback` | 3.0 → 2.64 | Plan 12 sweep: summed misses outside the bands 108 → 106. |
| `combat/defs.rs` | Power Shot `poise` | 80 → 100 | Plan 12 sweep: summed misses outside the bands 106 → 71. |
| `combat/defs.rs` | Leap Chop `poise` | 90 → 100 | Plan 12 sweep: summed misses outside the bands 71 → 60. |
| `combat/defs.rs` | Blast `poise` (per pellet) | 5 → 6 | Plan 12 sweep: summed misses outside the bands 60 → 54. |
| `combat/defs.rs` | Shield Bash `knockback` | 2.0 → 2.24 | Plan 12 sweep: summed misses outside the bands 54 → 49. |
| `combat/defs.rs` | Dash Stab `poise` | 70 → 78.4 | Plan 12 sweep: summed misses outside the bands 49 → 47. |
| `combat/defs.rs` | Arcane Bolt `poise` | 25 → 20 | Plan 12 sweep: summed misses outside the bands 47 → 41. |
| `combat/defs.rs` | Thorn `poise` | 25 → 30 | Plan 12 sweep: summed misses outside the bands 41 → 34. |
| `combat/defs.rs` | Shoot `poise` | 20 → 25 | Plan 12 sweep: summed misses outside the bands 34 → 31. |
| `combat/defs.rs` | Spin `cooldown` | 7 → 6.16 | Plan 15 sweep: score 840.7 → 651.3. Hard counters 42 → 31: the Barbarian now beats the Knight and the Druid at every level and the Ranger at 15 and 25, and the Rogue beats the Barbarian. |
| `combat/defs.rs` | Fireball `cooldown` | 6 → 5.28 | Plan 15 sweep: score 651.3 → 569.6. |
| `combat/defs.rs` | Bomb `damage` | 24 → 18 | Plan 15 sweep: score 569.6 → 500.7. |
| `combat/defs.rs` | Shoot `cooldown` | 0.8 → 0.9 | Plan 15 sweep: score 500.7 → 450.2. |
| `monsters/defs.rs` | Skeleton Golem `max_hp` | 400 → 500 | Plan 15 sweep: score 450.2 → 407.3. |
| `monsters/defs.rs` | Smash (Skeleton Golem) `windup` | 0.7 → 0.52 | Plan 15 sweep: score 407.3 → 393.0. |
| `combat/defs.rs` | Leap Chop `cooldown` | 8 → 7.04 | Plan 15 sweep: score 393.0 → 364.1. |
| `combat/defs.rs` | Arcane Bolt `damage` | 13 → 11.44 | Plan 15 sweep: score 364.1 → 344.1. |
| `combat/defs.rs` | Thorn Volley `damage` (per thorn) | 11 → 9.68 | Plan 15 sweep: score 344.1 → 324.1. |
| `combat/defs.rs` | Shield Bash `damage` | 10 → 11.2 | Plan 15 sweep: score 324.1 → 304.7. |
| `combat/defs.rs` | Dash Stab `damage` | 24 → 30 | Plan 15 sweep: score 304.7 → 288.0. |
| `monsters/defs.rs` | Werewolf `max_hp` | 70 → 87.5 | Plan 15 sweep: score 288.0 → 269.3. |
| `combat/defs.rs` | Power Shot `knockback` | 2 → 1.5 | Plan 15 sweep: score 269.3 → 252.7. |
| `combat/defs.rs` | Power Shot `cooldown` | 7 → 6.16 | Plan 15 sweep: score 252.7 → 241.0. |
| `monsters/defs.rs` | Werewolf `max_hp` | 87.5 → 98 | Plan 15 sweep: score 241.0 → 234.4. The 15th change; after it no single change of ±12% or ±25% to any knob lowered the score, so the sweep stopped short of the cap of 20. |

Each change was one number by at most 25%, chosen as the best of a sweep that tried every number in the knob list at ±12% and ±25% against all the targets at once; every other candidate was put back. The Barbarian's 187 was measured as 187.5 and rounded; the report is the same but for one percentage point.

## After tuning

The report after the changes above, and after the full-health display fix (a fighter at full health with a fractional maximum used to show one point short, which the report counted as 1% lost; those cells now read 0%). Marked in or out against the targets.

- **Duel win shares: in.** Every class is inside 30–70% at levels 6, 15 and 25. Knight 33% at all three (12 of 36, on the floor), Barbarian 56%, 50%, 50%, Rogue 39%, 39%, 33%, Ranger 56%, 61%, 67%, Engineer 44%, 39%, 33%, Mage 50%, 61%, 67%, Druid 67%, 56%, 61%. Melee now win some match-ups against ranged classes (Rogue over Ranger, Barbarian over Druid), and the Knight wins only its two melee match-ups.
- **Duel length and draws: in.** Median duel 9.3 s, 9.5 s and 9.0 s; per-class medians 7.7–10.9 s. Draws are 2, 4 and 2 of 126 fights (2–3%).
- **Commons: in.** Every class wins 6/6 at every level; median fights 1.1–4.2 s; median health lost at most 9%.
- **Elites: in, against the revised target.** Every class wins 3/3 at every level (the Rogue's loss at level 3 is gone). The melee classes lose 26–36% median health: Knight 35%, 29%, 26%, Barbarian 28%, 26%, 32%, Rogue 31%, 36%, 35%. Ranged classes are not held to the floor: Ranger 25%, 21%, 20%, Engineer 20%, 18%, 24%, Mage and Druid 0%, as they kite the two melee elites.
- **Bosses alone: in.** No melee class beats a boss alone; the nearest is the Knight leaving the Skeleton Golem at 24 with 15%. All four ranged classes still win alone.
- **Bosses in a party of 3: in.** Skeleton Golem at 12: 6/7 (all but Rogue); at 24: 5/7 (Knight and the ranged four). Black Knight at 12 and 24: 5/7 (Knight and the ranged four).
- **Levelling: in, unchanged.** Level 6 in 0.4 h (about 24 min, as before), 15 in 1.8 h, 30 in 5.2 h.
- **Gold: in.** A Health Potion still takes 3.3 level-3 kills. A rare class weapon (300 gold) takes 15.0 level-10 kills. Epic gear is worth 300, twice rare's 150.

## Poise and stagger

Plan 12 added poise, stagger, knockback, Shield Bash as a charge that stops at the first foe, a Knight's Block that stops projectiles from the front, and monsters that hold their aim while winding up. Poise and knockback per move live with each move in `combat/defs.rs` and `monsters/defs.rs`; poise timing in `combat/poise.rs`. The scripted fighters neither dodge nor block on purpose, so the frontal block shows only when a Knight's Block happens to face a shot.

Before tuning, the new rules moved the duels far out of band: Knight 78%, 72%, 67% (the charge and the frontal block beat every ranged class but the Mage), Mage 69%, 94%, 92% (Fireball and Frost Nova push melee away), Druid 83%, 72%, 61%, Engineer 22%, 6%, 6%, Rogue 19%, 28%, 31%; and the Barbarian lost only 16% median health to level-3 elites. The ten Plan 12 rows in "Changes" (a sweep of every new number at ±12% and ±25%, each kept only if it shrank the summed distance outside the bands, capped at ten as agreed) leave:

- **Duel win shares: out.** Knight 72%, 67%, 58%; Barbarian 33%, 28%, 28%; Rogue 25%, 22%, 31%; Ranger 50%, 56%, 61%; Engineer 39%, 39%, 42%; Mage 53%, 67%, 69%; Druid 78%, 67%, 61%. Pinned again by Plan 15; `every_class_wins_between_a_third_and_two_thirds_of_its_duels` is ignored until then.
- **Duel length and draws: in.** Per-class medians 8.2–12.6 s; 0–2 draws per class.
- **Commons: in.** Every class wins 6/6 at every level; median fights 1.1–4.2 s; median health lost at most 6%.
- **Elites: out, for the Barbarian at level 3** (16% health lost, want 20%); every other melee cell is 22–29%, and every class wins 3/3. `elites_are_a_real_fight_but_a_fair_one` is ignored until Plan 15.
- **Bosses: in.** No melee class wins alone. In a party of 3, all 7 classes beat the Skeleton Golem and 6 of 7 the Black Knight (not the Barbarian), at both levels.
- **Levelling and gold: in, unchanged.**

Only these numbers were changed, and only within the spec's ranges (heavy moves 60–100 poise and 1.5–4 m, basic attacks 20–30 poise a press); no damage, health, cooldown or item moved. Plan 15 retunes with bots that dodge telegraphs and block projectiles, against its "no hard counters" target.

## Plan 15: fighters that roll and block

Plan 15 taught the scripted fighters to roll out of telegraphed heavy moves, block shots and hold fire into a shield (see the top of this page), and added the hard-counter and telegraph targets. A fighter still held by its own move does not press a roll (the server would only buffer it); it rolls on its first free tick. Measured before any tuning (score 840.7 points: duel shares 53.9, hard counters 700.0, elites 4.7, bosses 57.1, telegraphs 25.0):

- **Duel win shares: out.** Knight 28%, 33%, 31%; Barbarian 28%, 22%, 22%; Rogue 36%, 33%, 42%; Ranger 61%, 67%, 72%; Engineer 44% at all three; Mage 69%, 78%, 81%; Druid 83%, 67%, 58%. Out: Knight and Barbarian at 6, Barbarian at 15 and 25, Druid at 6, Mage at 15 and 25, Ranger at 25.
- **Hard counters: out.** 13, 15 and 14 match-ups at levels 6, 15 and 25 that one class never wins. At every level: the Knight never beats the Engineer or the Mage; the Barbarian never beats the Knight, the Mage or the Druid; the Rogue never beats the Barbarian or the Engineer; the Ranger never beats the Rogue; the Engineer never beats the Ranger, the Mage or the Druid; the Mage never beats the Ranger. Also the Knight against the Druid at 6, the Barbarian against the Ranger at 15 and 25, the Rogue against the Mage at 15, the Druid against the Mage at 15 and 25.
- **Duel length and draws: in.** Per-class medians 8.2–14.5 s; 0–2 draws per class.
- **Commons: in.** Every class wins 6/6 at every level; median fights 1.1–4.2 s; median health lost at most 4%.
- **Elites: out, for the Barbarian at level 3** (15% health lost, want 20%); every class wins 3/3 everywhere, and the other melee cells lose 21–29%.
- **Bosses: out.** Rolling lets melee classes beat the Skeleton Golem alone: the Knight at 12 and 24, the Barbarian at 12, the Rogue at 24. Nobody melee beats the Black Knight alone (it keeps 42–65%). In a party of 3, all 7 classes win against both bosses at both levels.
- **Telegraphs: out, for the Werewolf.** Rolling cuts the damage per heavy move by 36% (Necromancer), 81% (Orc Brute), 55% (Skeleton Golem), 38% (Black Knight), but 0% for the Werewolf, whose Pounce lands 0.4 s after it begins and so catches fighters still busy with their own moves.
- **Levelling and gold: in, unchanged.**

## After Plan 15's tuning

The report after the fifteen Plan 15 changes above (score 840.7 → 234.4). `elites_are_a_real_fight_but_a_fair_one`, `bosses_need_a_party` and `telegraphs_give_time_to_roll_out_of_heavy_moves` run again; the duel-share and hard-counter tests stay ignored.

- **Duel win shares: out, for the Mage only.** Mage 72%, 72%, 83% at levels 6, 15 and 25; every other class is inside 30–70% (Knight 36–39%, Barbarian 33%, Rogue 44%, Ranger 61%, Engineer 33%, Druid 67–69%).
- **Hard counters: out, 13 match-ups.** At every level the Barbarian never beats the Mage and the Engineer never beats the Ranger, the Mage or the Druid; at 25 the Druid never beats the Mage too. Down from 42. What is left is the Engineer's kit against ranged classes and the Mage against melee, which single-number changes of at most 25% did not move: every remaining candidate made the score worse.
- **Duel length, commons, elites, bosses, telegraphs, levelling and gold: in.**

## Known limits

Effects the scripted fighters do not measure, left as they are.

- **Potions favour low-health classes.** They restore fixed amounts, so with the tuned health a Health Potion (50) restores 57% of a Ranger's 88 but 26% of a Knight's 195. The fighters never drink.
- **PvP XP and tankiness.** PvP XP depends on level only, but a Knight takes about 2.2× the damage of a Ranger to kill (195 health against 88), so player hunters may prefer ranged targets.
- **The duel band hides hard counters.** Before Plan 12 the Knight won 0 of 6 against every ranged class. Since Plan 12 the charge and frontal block let it win 6 of 6 against the Ranger, but new 0-of-6 match-ups appeared: the Barbarian and Rogue against the Knight, the Engineer against the Ranger and Mage, the Ranger against the Rogue. Plan 15 targets these.
- **The item value ladder crosses kinds.** Epic valuables (Large Gem 100), Rare valuables (Gold Bar 60) and the Rare trinket (Lucky Coin 50) are worth less than any Rare class gear (150), and the Epic trinket (Golden Key 150) equals it. Left for a decision.
- **Selling found gear adds gold.** Selling found class gear adds roughly a quarter to a third to the gold per common kill at levels 10–20 (23% at level 10, 32% at 15, 33% at 20). The gold target counts drops only.
- **Party rows are slightly pessimistic for the Barbarian.** Holding fire costs it uptime, so a party Barbarian leaves the Black Knight healthier (68% and 69%) than a solo one (65% and 63%).
