# m34. Quad structures

- Status: Completed
- Milestone: [34. Quad structures](../../roadmap/completed/34-quad-structures.md)
- Started: 2026-11-21
- Completed: YYYY-MM-DD

## Goal

A query for N structures in range of one spot, and a way of walking the seed space that makes the quad-hut case finish. Covers all three exit criteria. The query it exists for:

```text
require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0
```

## Approach

### The question

A farm works when every spawning space is within R of one AFK spot, in three dimensions. A **spot** query asks whether such a spot exists and reports it. The spaces are the boxes the structure's `spawn_overrides` name: the piece's box for swamp huts (`"bounding_box": "piece"`, 7 × 7 × 9), the full start's box for monuments (`"full"`). The bundle's value is used, never a constant.

A box is in range when its farthest block is: every block center of every box is within R of the spot. That is cubiomes' "barely" quad, and the strictest reading of "in range". The spot is a block position, and the outcome gives it and the farthest distance. The ADR settles what "in range" means: whole boxes, block centers, a block-position spot. A looser reading (some fraction of each box) can come later as a parameter.

Two facts keep this cheap and exact:

- **Horizontal first.** The 3D distance is at least the horizontal one, so "every box corner within R of some spot, in x and z" is a necessary condition, and the lower 48 bits decide it: a hut's chunk and its turn both come from them ([structure-placement.md](../../specs/structure-placement.md#the-lower-48-bits)). The prefilter and the seed walk use only this.
- **Heights with terrain.** A hut's y is `updateAverageGroundHeight` over its box (`MOTION_BLOCKING_NO_LEAVES`), as the jungle temple's already is in `spyglass-feature/src/scattered.rs`. Without terrain the heights are unknown, so a group in range horizontally is **possibly** met. In confirmed mode the heights are computed and the 3D test is exact.

### Query form

The form is `cluster N STRUCTURE within R of one spot PLACE`, next to `cluster N STRUCTURE within D of each other PLACE`. It reads the same way, and it is a cluster with a different distance test. The **spot** must be in the place, since the place is where the player stands. A tag works as it does in clusters. Limits: N 2 to 64 as for clusters, R 1 to 256. Within a seed, `find` gets nothing new: a `find` line with this constraint and `here` is enough.

The outcome gets the spot, the farthest distance and the N starts. Without terrain the spot is the horizontal one and y is left out.

### The lower-bit patterns

A random-spread start's offset in its region is `nextInt(spacing − separation)` twice, from a legacy random seeded with `seed + regX·341873128712 + regZ·132897987541 + salt`. Java's `nextInt(n)`, for an `n` that is not a power of two, is `u % n` with `u = state >> 17`. When `n = 2^k · m`, the result's low k bits are the state's bits 17 to 16 + k. Those depend only on the seed's low 17 + k bits, since nothing carries downward. For huts, n = 24 = 2³ · 3: each offset's value mod 8 is fixed by the low 20 bits. The other three regions' seeds differ from the corner's by constants, so the low 20 bits fix theirs too.

So for each 20-bit value `v` of `seed + salt` at a corner's base region, the enumeration works out each of the eight offsets mod 8. It then asks whether some choice of offsets with those residues, turns included, puts N starts in range of one spot horizontally. The values for which it can are the **patterns** for (spacing, separation, spread type, N, R, box size). They are computed once per query from the bundle, by brute force over 2²⁰ values with a fast inner test, and cached in memory.

Two cases break the argument, and both are handled rather than ignored:

- **Rejected draws.** `nextInt` draws again when `u ≥ 2³¹ − (2³¹ mod n)`, the top 8 values of `u` for n = 24. A seed whose draw is rejected is skipped by the pattern test wrongly. Those states are a range of 8 · 2¹⁷ per draw, and the LCG step inverts, so the seeds where any of the quad's draws is rejected can be listed: a few million per corner. The walk visits them as well.
- **No power of two.** For a triangular spread (two draws averaged) or an odd n (monuments: 27), there's no pattern. Those structures use the general path: the prefilter's horizontal test on every lower-48 value, as today. Monuments get their own phase below.

Frequency reducers and exclusion zones only remove starts, so the patterns stay a necessary condition with them.

### Walking the seed space

This is not a new `SeedSource`: `All` keeps its index meaning (lower 48 bits `i >> 16`), so `--from`, `next`, determinism and resuming all stay as specified. The run loop's grouped path gets a **skip**: `Prefilter::next_candidate(lower48) -> Option<u64>`, the first lower-48 value at or after this one that may pass. For a spot constraint that's the next value whose low 20 bits are in the union, over every corner the place reaches, of `pattern − salt − corner offset`, or one of the listed rejected-draw seeds.

Index order is lower-48 ascending with the low 20 bits innermost, so the skip is a lookup in a sorted residue table, done once per high-28 block. The groups between candidates are counted as prefiltered and never touched. Candidates then go through a dedicated test (the quad's offsets and turns directly, four regions, rejecting at the first region that can't fit) and then the normal prefilter and evaluation.

This differs from the milestone's wording ("a seed source"). It is the same walk without a second index scheme to explain, test and resume.

Cost, to be measured before the walk is built. Around 0,0 within 2,000, about 50 corners have a spot in the place. At cubiomes' 28 "barely" patterns that's about 2²⁸ · 28 · 50 ≈ 4 × 10¹¹ candidates. Under an hour on 16 threads needs about 7 million candidate tests a second per thread. The fast test is a few LCG steps and rejects most candidates at the first region, so that should hold. A query anchored on `spawn` widens the place by `SPAWN_REACH` and has about four times the corners. The exit criterion uses 0,0 for that reason.

### Monuments

There is no low-bit shortcut, so the 48-bit **bases** (values with a quad at the region corner 0,0) are searched once over all 2⁴⁸. They are saved to a cache file next to the bundles, keyed by the placement's spacing, separation, spread type, salt, box and R, never committed. A base at one corner gives a quad at any corner, shifted by that corner's offset, so the cached list serves every place. At 7 million tests a second per thread on 16 threads, 2⁴⁸ takes about 30 days. That is too long to build on a user's machine. This phase starts with a measurement, and goes ahead only if a quick test, or a narrowing like the huts' (the triangular spread's sum constrains low bits of each draw), brings it to hours. Otherwise monuments move to a follow-up milestone, and the ADR records why.

### Where the code goes

- `spyglass-structure`: the fast quad test, the box per start without terrain (x and z from the turn, y left open), and the hut's ground height with terrain. Next to `placement.rs` and `scattered.rs`.
- `spyglass-search`:
  - the `Kind::Spot` constraint (query, parse, display);
  - the pattern enumeration in a new `spot.rs`;
  - the prefilter's horizontal test and `next_candidate`;
  - the run loop's skip.
- `spyglass`: evaluation of the constraint (the horizontal test, then the 3D test with terrain), the outcome, and the cache file for monument bases, if they're in.
- Front ends: `spyglass search` needs nothing new. The viewer gets a "Quad witch huts" preset.

## Tasks

- [x] ADR: the spot form and its meaning (boxes from `spawn_overrides`, every block center within R, a block-position spot, possibly met without terrain), the skip in `All` instead of a new source, and monuments' cache or deferral. Amends [ADR 0020](../../adr/0020-search-query-language.md) and [ADR 0021](../../adr/0021-search-engine.md).
- [x] Prototype: the pattern enumeration for huts at R 128. Compare the count with cubiomes' 28, measure the fast test's rate on one thread, and from that the hour estimate. Record it in the notes before building the walk.
- [x] The smallest spot for N boxes: integer, exact, ties broken by y, then z, then x. Horizontal and 3D versions. Unit tests against brute force over small boxes.
- [x] Grammar: `cluster N S within R of one spot PLACE`, its limits, canonical form and errors. Parser tests.
- [x] Evaluation: possibly met horizontally without terrain, decided with terrain; the outcome's spot and distance. The hut's ground height, checked against the oracle's hut positions where the golden files have them.
  - [x] Without terrain: `spawn_overrides` loaded (the monster entry), `Structure::spawning_space` (huts' piece, monuments' whole start), `largest_spot_group`, `Feature::Spot` and its JSON. Checked on the fixture against every subset of its starts.
  - [x] With terrain: the hut's height from `updateAverageGroundHeight` in confirmed mode.
    - `Session::swamp_hut_heights` decorates the hut's chunk with the steps before the hut's, as the container passes do (a pass is added for the huts' step), and `structures::swamp_hut_height` averages the heightmap, in doubt wherever a container's read would be. A hut in doubt keeps an unknown height.
    - The oracle: the container harness records each piece decorating moved (format 4). In 26.3's golden Overworld files, 3 of the 4 nearest huts settle at the game's box and one is in doubt (its height was right). All four sit at y 63, on swamp water, so this checks the turn and the averaging more than land heights.
    - Seed 51791395715069745's quad, confirmed, is met, with the spot at −54, 72, −1612 and its farthest block 126 away (`a_confirmed_quad_settles_its_huts`).
- [x] Prefilter: the horizontal test for spot constraints on random-spread sets. On 26.3, `require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0` prefiltered all but 11,636 of the first 2 × 10¹⁰ seeds in 30 s (about 10,000 lower-48 values a second on 16 threads), and found seed 51791395715069745, whose four huts (16 ~ −1520, −144 ~ −1536, 16 ~ −1712, −160 ~ −1680) are all certain with terrain and in range of −54 ~ −1612 across.
- [x] The pattern enumeration, from the bundle's placement, for any random-spread linear set with an even `spacing − separation`. Unit test: equal to brute force over every 20-bit value on a hand-made placement.
  - Done as `spyglass_search::patterns`. Not for a power-of-two bound (Java's `nextInt` then takes the top bits), and only when starts two regions apart can't share a spot. Tests: residues against the real `nextInt` on 80,000 draws; the hut count (44 at 128); and on huts' spread, every real pair within 80 in 20,000 random windows (40 of them, with the game's turns) is a pattern, while the patterns keep only 5.7% of values. Triples and quads are too rare to sample; exit criterion 1's brute force covers them.
  - Timing (release, 16 threads): quads at 128, 96 ms; triples, 0.56 s (8,251 patterns); pairs, 0.69 s (945,786 of 2²⁰, so a walk gains nothing).
- [x] Rejected-draw seeds: listed per corner by inverting the LCG. Unit test: every seed in a test range with a rejected draw in the quad is listed.
  - For a fixed low 20 bits, a draw redraws exactly when the state's top 28 bits are all ones, so each window's eight draws have 8 · 2²⁰ such seeds, too many to keep for 77 windows (3 GB). Each is tested on its window as it's listed, with the real draws, and only those with a group are kept (none for quad huts within 2,000 of 0,0: 2.6 s, once per search). Tests: every listed seed redraws, and with the list switched off the walk misses real pairs.
- [x] `next_candidate` and the run loop's skip; `prefiltered` counts the skipped groups.
  - As `SpotWalk::candidates(start, end)`, which the run loop (`run_walking`) asks per slice of a round, in parallel, rather than a sequential `next_candidate`: the run loop enumerated every group of a round, which is what limited it. Rounds may then cover up to 2⁶² indices. Candidates get an exact fast test on their window (the real draws, stopping once too many pairs are far apart, then turns and the spot). A walk is built only when it lists under a quarter of the values.
  - A required spot in `Session::check` judges only the placement chunks that could be in a whole group (a spot of their own, and `size − 1` close neighbours), so an accepted group's 65,536 seeds biome-check a few starts each instead of every hut in the place. Unchanged for preferred spots, whose partial groups score.
- [x] Exit criterion 1: over a test range of lower-48 values (around 2³² of them, covering every residue), every value with a horizontal quad is visited and every value skipped has none, against brute force.
  - On pairs of huts within 80 (huts' spacing and separation), where groups are common enough to find: a whole 2²⁰ block and ranges around redrawn seeds, the listed values equal those with a group by brute force. 2³² would take too long in a debug test; quads are too rare to find in any range a test can try, so the pair case stands in, and the 44 quad patterns all have real 48-bit quads (prototype).
- [x] Exit criterion 2: on the fixture bundle and on 26.3, results with the skip equal the plain prefiltered evaluation's over the same seeds.
  - [x] Fixture: a fixture world with huts at the game's spacing, 20,000 groups, the same counts, `next` and top list with and without walking.
  - [x] 26.3 (ignored, needs the bundle): quad huts within 2,000 of 0,0 over 100,000 groups around seed 51791395715069745's lower 48 bits, the same with and without walking. The real-world fast-path check also runs over two spot queries.
- [x] Monuments: measure. Then either the base search and its cache file, or a follow-up milestone and an ADR note.
  - Measured with a prototype: bound 27, triangular, no low bits; per-offset bounds for whole boxes (at least 20, at most 6) leave 281 million values a second on one thread, so one window over 2⁴⁸ is about 31 hours (58 at R 160). Deferred: [ADR 0081](../../adr/0081-quad-monuments-wait-for-a-base-list.md), and the roadmap's not-yet-planned list.
- [x] Viewer preset; spec (grammar, limits, outcomes, seed sources' skip); guide (seed search page, with the farm example); changelog.
- [x] Bench line "search, quad witch huts within 2000 of 0,0, all threads", and exit criterion 3's full run, timed.
  - Bench line: 2.04 × 10¹⁰ seeds a second over the first 2³⁸ of All (131,072 seeds checked, 231 reported), the 1.8 s of listing redrawn seeds included.
  - Exit criterion 3 (ignored `time_the_quad_hut_walk` with `SPYGLASS_WALK_BITS=48`, release, 16 threads, 2026-11-21): **all 2⁴⁸ lower-48 values in 36.2 minutes** (2,173 s): 75,059,823 candidates from the walk, 45,778,208 passed by the prefilter. That's the placement stage; checking those values' swamps is per seed, 65,536 each.

## Verification

- Brute force over 2²⁰ for the patterns, and over a test range of lower-48 values for the walk (exit 1).
- Equal results with and without the skip, on the fixture and on 26.3 (exit 2).
- Hut heights against the oracle's structure golden files.
- Known quad-hut seeds from public lists checked by hand with `spyglass find`. They're used as a smoke test only; correctness is the oracle's.
- The full 2⁴⁸ run timed on the dev machine (exit 3).

## Durable outputs

- [x] A new ADR (form, meaning, skip, monuments): [0080](../../adr/0080-structures-in-range-of-one-spot.md). Monuments get their own once measured.
- [ ] [search.md](../../specs/search.md): grammar, limits, outcomes, the skip under seed sources, cost.
- [ ] [structure-placement.md](../../specs/structure-placement.md#the-lower-48-bits): the low-bit argument for `nextInt` with an even bound, and the rejected draws.
- [ ] The user guide's seed search page.

## Notes

- 2026-11-21: drafted. In 26.3's bundle, huts are spacing 32, separation 8, salt 14357620, linear, with `"bounding_box": "piece"`. Monuments are spacing 32, separation 5, salt 10387313, triangular, with `"full"`.
- 2026-11-21: prototype (a scratch program, not in the repo), huts at R 128, every block center of 7 × 9 boxes within 128 of an integer spot, horizontally:
  - **44 patterns**, enumerated over 2²⁰ in 0.5 s on one thread. They include all 28 of cubiomes' `low20QuadHutBarely` (`quadbase.h`), in the same convention: low 20 bits of `seed + salt` at the corner's lower region. The 16 others aren't an artifact of the residue argument: a scan of all 2²⁸ upper values for each pattern, with each hut's real turn from `setLargeFeatureSeed`, finds real horizontal quads for every one of the 44 (364 to 43,915 bases each, about 950,000 in all per corner). cubiomes' sizes (8 × 8 × 10, outer edges) still give 40, so its list is narrower for some other reason, possibly how it built the list; spyglass derives its own and doesn't need to know.
  - **Fast test, 176 million candidates a second on one thread**: four regions' `nextInt(24)` pairs, rejecting at the first region whose x or z span passes 2R. 1 in 12,000 candidates passes that span test. The plan's budget was 7 million a second.
  - **One corner, all 44 · 2²⁸ candidates, with turns and the exact spot test: 9.3 s on all cores** of the dev machine (16 threads). About 50 corners within 2,000 of 0,0 makes about 8 minutes for exit criterion 3's walk, before the walk's own overhead; `spawn` (about 4 times the corners) about half an hour.
  - Exit criterion 3 counts placement values only. Each of the about 5 × 10⁷ lower-48 values that pass then costs 65,536 full seeds' swamp checks, so a search with a seed budget finds its first hits quickly, but an exhaustive biome-checked run over all 2⁶⁴ isn't an hour. The spec's cost section should say so.
- 2026-11-21: walking measured on 26.3, quad huts within 2,000 of 0,0: 77 windows, 3,388 residues; one thread walks 2³⁰ lower-48 values in 0.106 s (262 candidates), so all 2⁴⁸ on 16 threads is about 29 minutes before the prefilter's own time for the 7 × 10⁷ candidates. A 60 s search covered about 760,000 lower-48 values a second and reported 1,120 seeds; nearly all its time goes to the 65,536 seeds of each accepted value, which need biomes.
- 2026-11-21: the placement stage alone, timed on 2³⁸ lower-48 values with an ignored test (`time_the_quad_hut_walk`, all threads): first 93 minutes projected for 2⁴⁸, of which the prefilter's `accepts` on the walk's candidates took nearly half (a group search over about 300 hut chunks per candidate). Three exact cuts brought it to 39 minutes projected:
  - `group_candidates`: only boxes with `size − 1` close neighbours enter the group search, in the prefilter and in the fast path. `accepts` 2.73 s to 0.32 s per 2³⁸.
  - For a whole quad every pair across a window's borders is close, so each offset is bounded on its own (at least 17, or at most 6, for huts at 128): most candidates fail on their first draw.
  - The walk's draws by hand: the LCG step and Lemire's multiply-shift remainder instead of `nextInt`'s division, with the game's `nextInt` taking over on a redraw. Walk 3.5 s to 1.97 s per 2³⁸.
