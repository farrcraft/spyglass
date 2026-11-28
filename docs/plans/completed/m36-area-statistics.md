# m36. Area statistics

- Status: Completed
- Milestone: [36. Area statistics](../../roadmap/completed/36-area-statistics.md)
- Started: 2026-11-27
- Completed: 2026-11-28

## Goal

One call that answers "what's in this area?" for a seed, and the same answer side by side for many seeds:

```sh
spyglass stats --seed 42 --min -1000,-1000 --max 1000,1000 --step 16
spyglass stats --seeds best.txt --centre 0,0 --radius 1500 --patches minecraft:mushroom_fields --csv
```

For an area and a step, the answer has:

- each biome's share of the samples;
- the structures by type, with their positions and certainty;
- when asked, features and slime chunks;
- when asked, the patches of chosen biomes, each with its size and center.

This plan covers all three exit criteria:

1. On 26.3, a seed's biome shares equal a count over the same samples from the biome map, and its structures equal `locate`'s starts in the area.
2. The CLI, `--json` and the viewer panel give the same numbers for the same area and step.
3. Statistics for 100 seeds over a 2,000 × 2,000 area at step 16 finish in a time recorded in the bench.

## Approach

### The decision first

[ADR 0083](../../adr/0083-area-statistics-on-a-fixed-grid.md), "Area statistics on a fixed grid", records the rules before code depends on them:

- **A grid, never random.** Samples are the points a `covers` constraint uses ([search.md](../../specs/search.md#biome-sampling)), so the same request gives the same numbers on every run and platform, and `covers` and the statistics never disagree. The Cubiomes Viewer samples at random when an area is large ([prior-art.md](../../research/prior-art.md#cubiomes-compared)); spyglass coarsens the step instead.
- **Counted as the map draws.** A tied sample counts for the biome the map draws, the first of its tie ([biome-lookup.md](../../specs/biome-lookup.md#ties)). The answer also gives each biome's certain and possible counts, so nothing is hidden.
- **Patches join side to side**, as flower fields do: samples `step` apart along x or z, never diagonally.
- **What's left out:** charts, and statistics across the whole seed space (the milestone's exclusions).

It is proposed, then accepted before the library code lands.

### The request

`spyglass::stats` gets one request type, `AreaRequest`. It is `#[non_exhaustive]`, built with `AreaRequest::new(area)` and setters, so new fields don't break callers ([ADR 0077](../../adr/0077-open-ended-public-enums-are-non-exhaustive.md)). Its fields:

- **`area`:** `StatsArea::Box { min, max }` (blocks, both corners included) or `StatsArea::Disc { centre, radius }`. These are the search's places, so the search's `Area` and its `grid` move out of `search/evaluate.rs` into a module both use. The search keeps its behavior; its tests confirm it.
- **`step`:** `Option<u32>`, 1 to 4,096. Without one, the step is 16, doubled until the grid fits the sample limit (below). With one that doesn't fit, it's an error that names the smallest power-of-two step that does.
- **`biome_height`:** `BiomeHeight::At(y)` (default 64, within the dimension's build height), or `BiomeHeight::Surface`, each sample at its column's `WORLD_SURFACE_WG` height kept below the top of the level, as `Session::surface_biome_at`. These are the two ways the map draws biomes ([render.md](../../specs/render.md#biomes)).
- **`structures`:** which structures to count: a list of `StructureQuery`, or every structure the dimension generates by default.
- **`confirm`:** decide starts with the seed's terrain, as confirmed locate does.
- **`features`:** a list of `FeatureQuery`, none by default.
- **`slime_chunks`:** whether to count them. Overworld only: asking in another dimension is an error, as locate's is.
- **`patches`:** a list of `BiomeQuery` (an id, a tag or a list) whose patches to find, none by default.

**Limits.**

- A grid of at most 1,048,576 samples at a fixed height (1,024 × 1,024), and 16,384 at the surface, the search's limit for terrain grids, since each sample needs its column's height.
- A box at most 65,536 blocks on a side and a radius at most 32,767, as a search's places.
- Features have no limit of their own, as `features_in` has none, but each candidate chunk is placed at about 30 ms. The spec gives the cost, and the guide and the viewer warn before a large area.

### The answer

`Session::area_statistics(&AreaRequest) -> Result<AreaStatistics>`, and the same on `Stopping` for the viewer ([ADR 0078](../../adr/0078-map-calls-can-be-stopped.md)). `AreaStatistics` is `#[non_exhaustive]` and holds:

- **What was used:** the area, the step chosen, the biome height (a y, or "surface"), and the sample count.
- **Biomes:** one `BiomeShare` per biome with a sample, most samples first, then by id. Each holds:
  - `samples`: the samples the map draws as it;
  - `certain`: those of them that aren't tied;
  - `possible`: the samples where it's one of the candidates.

  Its share is `samples / total`, given in the answer as a count, so front ends do the division and nothing is rounded twice.

- **Structures:** one entry per structure id with a start, in the bundle's order, each with its starts (`StructureStart`: chunk, position, certainty) in set then chunk order. A start counts when its locate position is in the area: inside the box, or `isqrt(dx² + dz²) ≤ radius`. The chunks asked about are the ones the area touches, widened by each set's locate offset, so a start whose chunk is outside but whose position is inside counts.
- **Features:** per `FeatureQuery`, its certain and likely answers in the area, as `features_in` gives them, filtered by position as structures are.
- **Slime chunks:** the chunks whose center block (`16c + 8`) is in the area.
- **Patches:** per `BiomeQuery`, each patch of samples the map draws as one of its biomes, joined side to side. A `BiomePatch` holds:
  - its size in samples, and in blocks (`samples × step²`);
  - how many of its samples are certain;
  - its bounding box;
  - its **center**: the patch's sample nearest the mean of its samples, the first in grid order on a tie. It's always in the patch, unlike the mean of a ring-shaped one.

  Patches come largest first. A patch that reaches the area's edge says so, since it may go on outside.

Patches use the same samples as the shares: asking for them costs a pass over the samples already looked up, not another lookup.

**Exactness.** Every count is integer arithmetic over the grid. The center's mean is a sum of `i64` coordinates compared by cross-multiplying, so no float decides it. Biome samples are `Session::biome_at` (or the surface lookup), so the shares are as exact as the map.

### Many seeds

`World::area_statistics_for(seeds: &[i64], request) -> Vec<Result<AreaStatistics>>`, one entry per seed in the order given:

- Seeds run in parallel on the current rayon pool, as [ADR 0063](../../adr/0063-threads-within-library-queries.md) has every library query do. Each seed's own work is sequential, since seeds are the unit of parallel work. A test checks that one thread and many give the same answers.
- Each seed binds its own session and drops it when done, so memory stays at a session per thread.
- A stoppable form, on a `Stop`, for the viewer.
- Structure queries and feature queries are resolved once, for the world, not per seed.

### The CLI

`spyglass stats` (`crates/spyglass-cli/src/stats.rs`):

- **The area:** `--min X,Z --max X,Z`, or `--centre X,Z` (alias `--center`) with `--radius R`.
- **Sampling:** `--step N`, and `--y Y` or `--surface`.
- **What to count:** `--structures` (ids or tags, repeatable; all by default), `--confirm`, `--feature` (repeatable), `--slime`, `--patches` (repeatable).
- **Seeds:** `--seed` (repeatable) or `--world`, as other commands; `--seeds FILE`, one per line, as `spyglass search` takes them. A search's results feed it through `spyglass search --json`, whose seeds a `--seeds` file can hold once `search` can print them alone: `spyglass search … --seeds-only > best.txt`.
- **Output:**
  - Text: the sampling used, then for one seed a table of biomes (share, samples, certain), structures by type with counts and positions, and patches. For many seeds, one line per seed with its biome shares, structure counts and largest patch.
  - `--json`: the `AreaStatistics` of each seed, as the cli-json spec gives it.
  - `--csv`: one row per seed and one column per biome (share in samples), per structure (count) and per patch biome (count and largest size), headers first; with `--csv-positions`, one row per structure start instead, `seed,structure,x,z,certain`. RFC 4180 quoting, `,` separators and `.` decimals, so every locale's spreadsheet reads it the same.

### The viewer

A new **Area** tab in the side panel:

- **The area:** the visible map, or a rectangle dragged with Shift held (a plain drag still pans). The rectangle shows on the map until cleared.
- **Settings:** step (with the chosen one shown when it's automatic), the height the map is drawing at, the structure layers' structures, optional features, slime chunks and patch biomes.
- **Seeds:** this seed, the saved seeds, or the search's results.
- **Results:** for one seed, a table of biomes with their color swatches, structures by type, and patches. Clicking a patch or a structure row centers the map on it. For many seeds, a table of one row per seed; clicking a row opens that seed.
- **Copy command:** the `spyglass stats` line that gives the same numbers: the area, step and height written out, not "visible".
- It runs off the UI thread, is stopped when the request changes, and yields to the map as the search does ([ADR 0046](../../adr/0046-the-viewers-search-yields-to-the-map.md)).

## Tasks

- [x] ADR 0083: a fixed grid, counted as the map draws, patches joined side to side, the sample limits. Accepted before the library work.
- [x] Move the search's `Area` and `grid` into a module `covers` and statistics share; the search's tests unchanged.
- [x] `AreaRequest`, `StatsArea`, `BiomeHeight`, the automatic step and the limits, each error with a test.
- [x] Biome shares at a fixed y and at the surface, with `samples`, `certain` and `possible`.
- [x] Structures by type, with the locate-offset widening and the position filter.
- [x] A test that a start whose chunk is outside the area but whose position is inside counts. The fixture's sets have no locate offset, so it needs one that does, or a 26.3 case at an area's edge.
- [x] Features and slime chunks.
- [x] Patches: joining, sizes, certainty, bounds, the center rule and edge flag, with hand-made grids (a ring, two touching diagonally, one sample, a tie on the center).
- [x] `Stopping::area_statistics`.
- [x] `World::area_statistics_for`: parallel, in order, stoppable; one thread and many agree.
- [x] Fixture tests: shares against `biome_map` at `scale = step` on an aligned box, the share against `covers` (the constraint holds in the best case exactly when `possible` reaches its percentage, and in the worst when `certain` does), and structures against `structures_in`.
- [x] The ignored 26.3 test (exit criterion 1): shares against a biome map count, and structures against `locate`'s starts in the area, in all three dimensions; registered in `cargo xtask oracle-test`.
- [x] CLI: `spyglass stats`, text, `--json` and `--csv`, and `spyglass search --seeds-only`.
- [x] Viewer: the Area tab, Shift-drag rectangle, seeds from saved seeds and search results, the copy-command button.
- [x] A test that the viewer's request, the copied command's parse and the CLI's give the same `AreaStatistics` for the same area (exit criterion 2).
- [x] Bench: `area_statistics` for one seed over 2,000 × 2,000 at step 16, and `area_statistics_for` 100 seeds, recorded below (exit criterion 3).
- [x] Spec, guide and changelog (below).

## Verification

- **Hand-made cases:** the automatic step, every limit and error, patch shapes, the center rule, the position filter at a disc's edge and a box's corners.
- **Against the map:** on the fixture and on 26.3, each biome's `samples` equals a count of `BiomeMap::biome` over a map at `scale = step` whose pixels are the grid, and `possible` a count over `candidates`. At the surface, against `surface_biome_map`.
- **Against the search:** `covers` and the statistics agree for the same place and step, on the fixture's seeds.
- **Against locate:** structures equal `structures_in`'s starts filtered by position, and on 26.3 `locate`'s starts in the area, confirmed and not.
- **Front ends:** the CLI's `--json` and the viewer's request give equal answers; the CSV parses back to the JSON's counts.
- **No regressions:** the search suites and `cargo xtask oracle-test --game-version 26.3`; `cargo xtask bench` lines for `covers` searches take no longer after the move.

## Durable outputs

- [x] ADR 0083, accepted.
- [x] A new spec, `docs/specs/area-statistics.md`: the request, the grid and limits, how samples, starts, features and slime chunks are counted, patches and their centers, many seeds, and testing. `search.md`'s biome sampling section links to it as the shared grid.
- [x] `docs/specs/cli-json.md`: `stats`, and `search --seeds-only`; the CSV columns in the new spec.
- [x] `docs/guide/src/`: a new page on area statistics (CLI and viewer), linked from `SUMMARY.md`, and `viewer.md`'s Area tab and Shift-drag.
- [x] `docs/research/prior-art.md`: the analysis tabs moved out of "what cubiomes has that spyglass doesn't".
- [x] `CHANGELOG.md`: `Session::area_statistics`, `World::area_statistics_for`, `spyglass stats`, `--seeds-only`, the Area tab.

## Notes

- 2026-11-28: completed. Two things were left:
  - **The edge test:** `a_start_counts_by_its_position_not_its_chunk` gives the fixture's towers a locate offset of a whole chunk, so a start's position is the next chunk's corner. A box of that next chunk counts the start, and a box of the start's own chunk doesn't. Without the offset widening, the test fails at its first assertion.
  - **No regression in `covers`:** timed against the commit before the move (`6db631f`), dist builds on 26.3, alternating. "Evaluate biome coverage, 1000 step 32" took 6.45 ms on average before and 6.43 ms after, over four alternating rounds of 30 runs a side. The other biome lines were within their noise.
- 2026-11-27: implemented. What came up:
  - **Results:** on 26.3, a dist build on 16 threads, `area_statistics` over 2,000 × 2,000 at step 16 (15,876 samples, every structure) takes 79 ms a seed from a new session, and `area_statistics_for` 100 seeds 1.32 s (exit criterion 3). The ignored 26.3 test passes in all three dimensions in 181 s, nearly all of it confirmed `structures_in` per structure by hand.
  - **The CLI's text** lists only the first 8 starts of each structure, since mineshafts alone are 40 to 70 in such an area; `--json` and `--csv --csv-positions` have them all.
  - **A start that may be several structures** counts under each, so an unconfirmed ruined portal start counts under all six variants. `--confirm` settles most of them.
  - **Exit criterion 2** is checked by a pair of tests that share one literal command: the viewer's `the_copied_command_is_the_cli_s` asserts its job copies it, and the CLI's `json_is_the_library_s_answer` runs it and compares the JSON with the library's answer for the same request. Neither crate can depend on the other.
  - **The viewer:** the Area tab widened the side panel when long structure names showed in a grid, which moved the map; rows are now one truncated label each, and a biome's tie count moved into its hover, marked `*`. Checked by eye with the run-viewer skill, which gained a `drag` action (with `-Shift`) for the rectangle.
  - **`--patches`** takes ids and tags, not `a | b` lists: lists are the query language's, and the request takes `BiomeQuery`s, which a tag already covers.
  - **Ties depend on lookup history, not the platform:** ADR 0083 said otherwise in its first draft and was corrected before code relied on it.
- 2026-11-27: ADR 0083 written, proposed.
- 2026-11-27: drafted. Shares count tied samples as the map draws them, not split between candidates, so exit criterion 1 is an equality rather than a tolerance; `certain` and `possible` carry the uncertainty.
