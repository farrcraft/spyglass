# m38. Features in biomes

- Status: Completed
- Milestone: [38. Features in biomes](../../roadmap/completed/38-features-in-biomes.md)
- Started: 2026-11-21
- Completed: 2026-11-21

## Goal

`in biome B` on feature counts, feature clusters and `find` lines' feature targets, with chunks outside the biome skipped before placing. Covers all three exit criteria. The query it exists for:

```text
# A dungeon near the surface of a mushroom island, where hostile mobs don't spawn.
require biome minecraft:mushroom_fields within 2000 of spawn
require feature minecraft:monster_room within 2000 of spawn in biome minecraft:mushroom_fields at y 50 to 100
```

The first line is the cheap gate: biome presence at step 16 rejects most seeds before any chunk is scanned. The second line is exact.

## Approach

### Semantics

- A feature is **in biome B** when the biome at its own block (`Session::biome_at_block`: the zoomed biome, as the game's `Level.getBiome` gives it and as mob spawning reads it) is B or in tag B. A dungeon's block is its spawner's. That matters at depth: under an island at y 20 the biome can be a cave biome.
- **Ties:** when the block's lookup ties, the feature is in B in the best case if some candidate is, and in the worst case only if every one is. A feature in B only in the best case is uncertain, so a count is possibly met through it, a `find` target from it is uncertain, and certain mode doesn't count it. This follows the feature certainty rules in [search.md](../../specs/search.md#outcomes); the table gets a row.
- Checked apart from the place and the heights, as heights are now. The place still decides distance and scoring.

### Grammar and syntax tree (`spyglass-search`)

- `[count] "feature" FEATURE place [ "in" "biome" BIOME ] [ heights ]`, and the same for clusters and `find feature`. After a place, `in` can only start the biome filter, since a box's `in` comes first. So the grammar stays LL(1).
- `Kind::Features`, `Kind::FeatureCluster` and `Target::Feature` gain `biome: Option<String>` (a full id or `#` tag). The canonical text writes `in biome B`, after a space, after the place and before the heights.
- **Limits:** a feature place with a biome may be up to `MAX_FEATURE_BIOME_SIDE` on a side, a new constant. It is 4,096 (a radius of 2,047), from the measurement below. Without a biome, the place keeps `MAX_FEATURE_SIDE`.

### Resolving and evaluating (`spyglass`)

- Resolving turns B into a biome matcher in the feature's dimension, as biome constraints do (tags nested, optional and missing), and rejects a biome the dimension can't have.
- **The pre-scan** is the chunk filter passed to `Session::each_feature`. Chunk `[cx, cz]` is kept only when it touches the place and some quart the zoom could pick for a block in it, at the heights, could be B in the best case. The zoom moves a block by up to one quart corner, so the quarts are `4cx − 1 ..= 4cx + 4` on each axis and `(A − 2) >> 2 ..= ((B − 2) >> 2) + 1` in y, or the whole build height without `at y`. The exact bounds come from `block_quart` and are tested against it, not taken from this plan. Lookups are shared across neighboring chunks, as milestone 21's "each quart once per query" does.
- **The per-feature check:** each feature that passes the place and heights is looked up with `biome_at_block` and counted in the cases it holds in. The evaluator's `features` helper does this, so counts, clusters and the fast path share it, and the `find` path does the same for targets.
- **Order:** a feature constraint with a biome is still checked after terrain, ordered by its place's size like any feature constraint.
- **Fast path:** a required count stops at N found, as it does now. A seed whose pre-scan keeps no chunk fails without placing.

### The pre-scan, measured

Prototyped on 26.3 and timed on one thread, as a search runs its checks, for `minecraft:mushroom_fields`. Every variant keeps the same chunks.

| Place                       | Heights   | Plain, chunk by chunk | Plain, columns once, y inner | Bounded   | Climate alone | Kept chunks    |
| --------------------------- | --------- | --------------------- | ---------------------------- | --------- | ------------- | -------------- |
| seed 1, 511 of -640,1824    | 50 to 100 | 0.84 s                | 0.45 s (y outer 1.6 s)       | 0.16 s    | 0.14 s        | 1,069 of 3,316 |
| seed 1, 511 of -640,1824    | any       | 4.3 s                 | 2.8 s                        | 1.1 s     | 0.50 s        | 1,069 of 3,316 |
| seeds 0, 1, 3, 2,000 of 0,0 | 50 to 100 |                       | 10 to 17 s (y outer 30–48 s) | 2.5–3.1 s | 2.2–2.6 s     | 573, 133, 0    |
| seeds 0, 1, 3, 2,000 of 0,0 | any       |                       | 72 to 108 s                  | 12–16 s   | 7–9 s         | 573, 133, 0    |

- **Columns once, y innermost:** the zoom reaches 6×6 quart columns per chunk, so neighboring chunks share most of them, and the sampler's memo computes each y-independent subtree once per column (`Sampler::sample`). That's already in the code, so nothing about the data has to be assumed.
- **The bound** is what pays. In a column, after one tree lookup, the nearest point of its biome is the **hint**. At each y, the hint's fitness bounds the minimum from above, and the least fitness of B's points is B's exact best. When B's best is above the hint's, B can't be at the minimum, ties included, so no lookup is needed. A real lookup runs only where the bound fails, and its winner becomes the next hint. That's about 1,000 times fewer lookups (1,819 instead of 11 million for seed 1 at 2,000). It's exact: on seed 1's island the marked columns equal the plain scan's at both heights.
- What's left is the climate samples, which the bound can't avoid. A further cut would mean assuming how depth varies with y, which is the data's business. So it stops here.
- **Placing the kept chunks** is now the larger cost, at 40 to 50 ms a chunk on one thread: 53 s for seed 1's island (1,069 chunks), 6.5 s and 23 s for seeds 1 and 0 at 2,000. Seed 1's island counts two dungeons, at -596,55,1971 (likely) and -764,56,2031 (certain), the two milestone 33 found with `here`. The y 64 sample and the spawner's block agree there.
- **The limit:** a feature place with a biome may be 4,096 blocks on a side (a radius of 2,047), where the pre-scan is about 3 s a seed with heights and 16 s without. Placing dominates past that, and it depends on how much of the place is B, which no limit can bound. The spec says so, as it does for loot.

## Tasks

- [x] Prototype and time the pre-scan on 26.3 for a radius of 2,000 at y 50 to 100: naive, then with columns. Record the numbers here and pick `MAX_FEATURE_BIOME_SIDE`.
- [x] ADR: features in biomes ([0079](../../adr/0079-features-in-biomes.md)). Covers the semantics (the feature's own block, zoomed), ties, why `in biome` and not a biome anchor, and the larger limit. It amends ADR 0057.
- [x] Syntax tree, parser, canonical text and limits, with unit tests (errors at the right column, round trip, tags).
- [x] Resolve the biome matcher, with errors for a biome the dimension can't have.
- [x] The pre-scan chunk filter: each quart column once, y innermost, with the fitness bound, its zoom bounds tested against `block_quart`. The bound lives in `spyglass-biome` beside the search tree, with a test that it never misses a biome the plain lookup finds.
- [x] Per-feature biome check with ties in the evaluator's `features` helper and the `find` path.
- [x] Cost order and the fast path's early failure for an empty pre-scan: no change needed. A chunk the scan skips is never placed, so an empty scan fails without placing, and the scan is lazy, so the fast path scans only around what it places. The order stays by the place's size, since how many chunks the scan keeps isn't known in advance.
- [x] Integration tests on the real bundle (`feature_search.rs`): counts and `find` targets against `features_in` filtered by `biome_at_block`, the pre-scan never dropping a counted feature (every chunk placed versus filtered), ties and certain mode, and the fast path against `evaluate` in both modes.
- [x] Viewer preset rewritten to `find feature minecraft:monster_room within 2047 in biome minecraft:mushroom_fields at y 50 to 100`, so it no longer needs the view centered on an island. Add a seed-search preset if the Search tab has them.
- [x] Bench line for the mushroom-island seed search, and its rate: `search, dungeon on a mushroom island, all threads`, 0.4 seeds/s on 26.3 (64 checked, 4 reported).
- [x] Spec (grammar, limits, canonical form, certainty table, feature cost, an example), user guide (`seed-search.md`, `search-in-seed.md`), changelog.

## Verification

- `cargo nextest run -p spyglass-search`: parsing, errors, round trip, limits with and without a biome.
- `cargo test --release -p spyglass --test feature_search -- --ignored`: on seeds with a mushroom island (seed 1's near -640,1824 among them), the count with `in biome` equals the plain loop, and the filtered placing equals placing every chunk in the place. The fast path agrees with `evaluate`, confirmed or not, certain or not.
- By hand: seed 1's island with the new `find` query gives the same two dungeons (y 55 and 56) as the `here` form from milestone 33, unless the per-block biome differs from the y 64 sample. If it does, explain the difference.
- `cargo xtask bench`: the new line, then a seed search over an unrestricted range that reports hits.
- `cargo xtask check`, and `cargo xtask oracle-test`, since the pre-scan reads worldgen.

## Durable outputs

- [x] [search.md](../../specs/search.md): grammar, limits, canonical form, positions, certainty, feature cost, example.
- [x] [ADR 0079](../../adr/0079-features-in-biomes.md), amending [ADR 0057](../../adr/0057-features-in-the-search-language.md).
- [x] [features.md](../../specs/features.md#ruling-out), if the pre-scan is described as a kind of ruling out: it isn't, since it filters by the query, not by what the terrain allows; it's in search.md's feature cost.

## Notes

- 2026-11-21: `spyglass search --range 0..199` for the query in the goal reported 10 or more seeds, all met (86, 132, 140 and 174 among them; seed 132's dungeon is at -87,510), in 7 min 16 s on 16 threads: about 2 s a seed. `feature_search.rs` passes: around seed 1's island, 14 of 19 dungeons in the disc are in mushroom fields at any height, and 2 of 2 at y 50 to 100; the fast path agrees with `evaluate` for three `in biome` queries in both modes, and one around the origin with no mushroom fields took 0.1 s, nothing placed. The first bench run was stopped by the machine running low on memory, not by the bench; the second gave 0.4 seeds/s over 64 seeds of the full range, 4 reported, in line with the 2 s a seed above.
- 2026-11-21: the pre-scan is in. `spyglass_biome::ColumnScan` holds the bound, tested against every quart's lookup on the fixture (ties included) and on 26.3, across seed 1's island. `search::in_biome::BiomeChunks` scans columns lazily as `each_feature` asks about chunks, with the zoom's reach tested against `BiomeZoom::quart`. `find` around seed 1's island, warm: 6 to 9 s with `in biome` at 511, against 16 to 17 s for the `here` form; 19.8 s at 2,047, the same two dungeons. A cold first run took 20.8 s at 511, so timings here are noisy. The scan runs on one thread inside `find`, which is fine at these sizes.
- 2026-11-21: grammar, resolution and the per-feature check are in, without the pre-scan yet (so a place in a biome still places every chunk). A feature in B only in the best case comes back with `certain: false`, in the constraint's matches and as a `find` target, since that's what makes it count only in the best case. The size error without a biome now says `in biome` allows up to 4,096. By hand, `find feature minecraft:monster_room within 511 in biome minecraft:mushroom_fields at y 50 to 100` around seed 1's island gives the two dungeons the `here` form gave, the first possibly met, in 15.6 s.
- 2026-11-21: the pre-scan prototype (an ignored unit test in `spyglass`, not committed) settled the design: shared columns, y innermost, with the fitness bound; the limit is 4,096 on a side. Numbers [above](#the-pre-scan-measured). In `find`, where one seed is searched, the columns can be split by rows across threads.
- 2026-11-21: decided with the user that a feature's biome is its own block's (zoomed), not the surface above it. The pre-scan prototype comes first.
- Without `at y`, the larger limit still applies: the pre-scan is about 5 times slower over the whole build height (12 to 16 s at a radius of 2,000), which is no more than placing the chunks it keeps.
- Considered: `within R of biome B place`, a biome anchor like the structure anchor. It's more general, but it's a nested anchor ([35](../../roadmap/completed/35-logic-in-queries.md)), its anchor grid needs its own `at y` and `step`, which clash with a feature's heights, and it answers "near the biome", not "in it". `in biome` answers the question that was asked.
