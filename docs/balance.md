# Balance

The numbers are tuned against the targets below, measured by scripted fighters that play whole fights inside the simulation (`crates/game/src/balance/`). A scripted fighter closes to its class's preferred range, faces its foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It never dodges or drinks, so classes are compared on their kits alone. Party members keep apart and hold back attacks that would hit an ally. Real players will do better, and an attentive one much better.

- Measured tables: `balance-report.md`, regenerated with `cargo run --release -p fightworld-game --example balance > docs/balance-report.md`.
- The targets as tests: `crates/game/tests/balance_bands.rs`.

## Targets

| What | Target |
|---|---|
| Duels, each class's share of wins against all others, at levels 6, 15 and 25 | 30–70% |
| Duels, median length / share ending in a draw | 6–30 s / at most 10% |
| Equal-level common monsters, per class at levels 3, 12 and 24 | wins at least 90%, median fight 1–10 s, median health lost at most 50% |
| Equal-level elites, per class at those levels | wins at least half, median health lost at least 20% |
| Bosses at levels 12 and 24 (plus their bonus) | alone: no melee class (Knight, Barbarian, Rogue) wins; in a party of 3: at least 5 of 7 classes win |
| Levelling, equal-level commons only, 15 s between fights | level 6 in 15–45 min, level 15 in 1.5–5 h, level 30 in 5–20 h |
| Gold, equal-level common kills | a Health Potion within 5 kills at level 3; a rare class weapon in 10–40 kills at level 10 |

## Baseline

The first report, before any tuning, re-derived after party fighters learnt to spread out and spare each other (the duel, commons, elites, levelling and gold rows did not move; only the party boss rows did). Marked in or out against the targets above. Where a figure is not printed in the report, the line says how it was counted.

- **Duel win shares: out.** Only Barbarian (33%) and Engineer (50%) are inside 30–70% at all three levels. Knight is at 17% throughout, Rogue at 0%, Ranger at 89%, 89% and 100%, Druid at 89%, 78% and 78%, Mage at 72%, 83% and 72%. Rogue loses all 36 of its duels at each level. Tick traces show the Rogue lands its stabs, but a Knight out-damages and out-lasts it (Block, the Shield Bash stun, more health). The 0% is a balance result, not the fighter.
- **Duel length and draws: nearly in.** Per-class median fights run 5.7–8.4 s; only Rogue is under 6 s (5.7, 5.8, 5.8). No draws at any level.
- **Commons: in, against the agreed 1–10 s.** Every class wins 6/6 at every level, and median health lost is at most 13%. Median fights run 1.1–4.2 s. Under the old 2 s floor, all at level 3, were Barbarian 1.1 s, Rogue 1.5 s, Ranger 1.7 s and Engineer 1.8 s; everything else is 2.1 s or more (the Mage at level 3 is 2.1 s). None is under 1 s.
- **Elites: out, on health lost.** Every class wins at least 2 of 3 (Rogue at level 3 is the only miss). Median health lost is under 20% for Mage and Druid at every level (0–1%), for Ranger at levels 12 and 24 (19%, 18%), and for Engineer at levels 12 and 24 (18%, 17%). Knight, Barbarian and Rogue are in (32–59%); Ranger and Engineer are in at level 3 (22%, 20%).
- **Bosses alone: in.** Four classes win alone (Ranger, Engineer, Mage, Druid) against each of Skeleton Golem 12, Skeleton Golem 24, Black Knight 12 and Black Knight 24. Knight, Barbarian and Rogue lose every one, so no melee class wins alone.
- **Bosses in a party of 3: out, against Black Knight only.** Party members now keep apart and hold back attacks that would hit an ally. Against Skeleton Golem at 12 and at 24, 5 classes win (Knight, Ranger, Engineer, Mage, Druid): in. Against Black Knight at 12 and 24, 4 classes win (Ranger, Engineer, Mage, Druid): out, the target is at least 5. Knight (boss left with 51%) and Barbarian and Rogue lose there. Before the party fighters spread out, 4 classes won against Skeleton Golem and 3 against Black Knight, and the three melee classes fell in 2–5 s with the members killing each other.
- **Levelling: in.** Level 6 in 0.4 h (about 25 min, band 15–45 min), level 15 in 1.8 h (band 1.5–5 h), level 30 in 5.2 h (band 5–20 h, near the floor). The report prints hours; the minutes are 0.4 h × 60.
- **Gold: half out.** A Health Potion (20 gold) takes 3.3 kills at level 3, within 5: in. A rare class weapon (80 gold) takes 4.0 kills at level 10, under the agreed 10–40 band: out. It is cheap, not dear.
- **Not a target, but noted.** Skeleton Warrior is the only common that takes more than 4 s over all classes (4.3 s at level 24). Necromancer is the only monster a class can lose to when hunted (a Rogue at level 3).

## Changes

| File | Number | Before → after | Why |
|---|---|---|---|
