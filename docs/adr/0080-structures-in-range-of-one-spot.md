# 0080. Structures in range of one spot

- Status: Accepted
- Date: 2026-11-21
- Amends: [0020](0020-search-query-language.md) (a cluster form) and [0021](0021-search-engine.md) (a skip in the prefilter)

## Context

A quad witch hut farm needs every hut's spawning space within 128 blocks of one AFK spot, in three dimensions. The search language can ask for `cluster 4 minecraft:swamp_hut within D of each other`, but pairwise distance is the wrong question: four huts every two within 200 of each other can still leave no spot in range of all four, and a looser distance admits more groups that don't work.

The query is also too slow to finish. It runs through the placement prefilter at about 5 million lower-48 values a second, so all 2⁴⁸ would take more than a year. cubiomes makes it feasible by restricting the lower 20 bits first ([prior-art.md](../research/prior-art.md#cubiomes-compared)): a random-spread start's offset is `nextInt(spacing − separation)`, and for huts that bound is 24 = 2³ · 3, so each offset's value mod 8 comes from bits 17 to 19 of the LCG state, which depend only on the low 20 bits of `seed + salt`. Only a few 20-bit values allow a quad. cubiomes keeps hand-made lists of them, but spacing, separation and salt are bundle data here ([ADR 0026](0026-how-game-versions-coexist.md)), so the lists have to come from the bundle.

Two things make the argument incomplete. `nextInt` draws again when its first draw lands in the top `2³¹ mod n` values, and a redrawn offset no longer follows the low bits. And monuments (triangular spread, bound 27) have no power of two to work with.

The seed sources ([ADR 0021](0021-search-engine.md), [search.md](../specs/search.md#seed-sources)) define an index per seed that `--from`, `next`, determinism and resuming all rely on.

## Decision

We will add a spot form to clusters, and make the prefilter able to skip ahead in the existing walk.

- **The form** is `cluster N STRUCTURE within R of one spot PLACE`, beside `… within D of each other PLACE`. N is 2 to 64 and R 1 to 256. The spot must be in the place.
- **What "in range" means.** Each start's spawning space is the box its set's `spawn_overrides` names in the bundle: the piece's box (`"piece"`, a hut's 7 × 7 × 9) or the whole start's (`"full"`). A box is in range when every block center in it is within R of the spot: its farthest block is. The spot is a block position. Distance is `dx² + dy² + dz²` between block positions, in 64 bits, against R². The outcome gives the spot, the farthest distance and the N starts; ties between spots go to the least y, then z, then x.
- **Without terrain** a start's height is unknown, so a group in range horizontally is possibly met, and the spot has no y. With terrain the heights are the game's (for huts, `updateAverageGroundHeight` over the box), and the test is exact.
- **Patterns from the bundle.** For a random-spread linear set whose bound `spacing − separation` is even, spyglass enumerates, once per query, the low-bit values of `seed + salt` at a corner's base region for which some offsets with those residues, in any turns, put N starts in range of one spot horizontally. They're a necessary condition, so frequency reducers and exclusion zones (which only remove starts) don't change them. They're cached in memory, never in a file or the repo.
- **Rejected draws are listed, not ignored.** The seeds where any of a corner's draws is redrawn are found by inverting the LCG, and the walk visits them too.
- **A skip, not a new seed source.** `Prefilter::next_candidate(lower48)` gives the first lower-48 value at or after its argument that may pass. The run loop jumps to it and counts the values in between as prefiltered. `All` keeps its index, so `--from`, `next`, determinism and resuming don't change, and results with the skip equal results without it.
- **Other sets use the general path**: a triangular spread, an odd bound or a tag spanning several sets gets the prefilter's horizontal test on every lower-48 value, with no skip. Monuments' 48-bit bases are measured in this milestone; whether they're precomputed into a local cache file or deferred is a decision of its own.

## Consequences

- The quad-hut search fits the hour. A prototype found 44 patterns for huts at R 128, all 28 of cubiomes' "barely" list among them, and every one with real quads at 48 bits. Its fast test ran at 176 million candidates a second on one thread, and one corner's whole 44 · 2²⁸ candidates took 9.3 s on 16 threads, about 8 minutes for the 50 corners within 2,000 of 0,0.
- spyglass finds quads that cubiomes' lists miss (16 of the 44 patterns), and the lists follow the bundle if a version changes the placement.
- The definition is the strictest reading: a farm a player builds with part of a hut out of range isn't found. A looser one (a share of each box) would be a parameter later, not a change of meaning.
- The patterns cost about half a second per query, every time it's parsed. A query with a spawn anchor reaches about four times the corners, about half an hour.
- Exit-criterion speed is for placement values only. Each passing lower-48 value still costs 65,536 full seeds' biome checks, so an exhaustive run with swamps checked is much longer than an hour; a seed budget finds the first hits quickly.
- Rejected draws add a second, listed set of candidates and their own test to keep correct.
- `cluster … of one spot` adds the keywords `one` and `spot`, so ids with those names need their namespace.

## Alternatives considered

- **Pairwise clusters with a larger distance:** already expressible and wrong both ways, since it admits groups with no common spot and rejects some that have one.
- **A new seed source that enumerates only pattern seeds:** the milestone's first idea. It needs a second index scheme to explain, test and resume, and constraints other than the spot one would see a different order. The skip gives the same walk over the existing index.
- **cubiomes' lists as constants:** they're version data in Rust, and they miss real quads under this definition.
- **Box edges instead of block centers (cubiomes' 8 × 8 × 10):** whether a block can spawn a mob is a question about that block, and its center is the natural point to measure. Edges would reject some groups that every block of fits.
- **A continuous spot:** a player stands at a block, and an integer spot keeps the test exact and the outcome reproducible.
