# 0083. Area statistics on a fixed grid

- Status: Accepted
- Date: 2026-11-27

## Context

"How much of this area is each biome, and how many of each structure are in it?" has no answer in spyglass today. A search can ask whether one biome covers a share of a place (`biome B covers P% …`), and `find` lists places one target at a time, but nothing tallies everything in an area for a seed, or side by side for a list of seeds. The Cubiomes Viewer's analysis tabs do: biome cell counts at a scale, biome centers with their sizes, and structure counts and positions by type, exported as CSV. When an area is large, it samples cells at random ([prior-art.md](../research/prior-art.md#cubiomes-compared)).

Several things pull against each other:

- **Reproducibility.** The same request should give the same numbers on every run, machine and front end. The CLI, `--json` and the viewer must agree (the milestone's exit criteria), and a CSV someone shares should be checkable.
- **Agreement with what already exists.** `covers` samples a place on a grid of spacing `step` at height `y` ([search.md](../specs/search.md#biome-sampling)), and the map samples each pixel's corner quart ([render.md](../specs/render.md#biomes)). A share that differs from both for the same place and step would be a third answer to one question.
- **Ties.** Some quarts' biome lookups are tied between candidates, and the game's answer there depends on the order it has looked biomes up in ([biome-lookup.md](../specs/biome-lookup.md#ties)). A count has to put a tied sample somewhere, or say it couldn't.
- **Cost.** A biome sample is cheap at a fixed height, but a surface sample needs its column's terrain height, and features place chunks at about 30 ms each. Large areas need a bound that doesn't make the answer depend on luck.
- **Patches.** "How big is this mushroom island, and where is its middle?" needs a rule for which samples belong together and which point is the center. A ring-shaped patch's mean lies outside it.

## Decision

We will compute area statistics over the same fixed grid that `covers` uses, never at random, and count each sample as the map draws it.

- **The grid** is the search's: for a box, the points `min + step·(i, j)` inside it, and for a disc, the points `centre + step·(i, j)` inside it. One module holds it for both `covers` and the statistics. Each sample is the biome of the quart containing its block at a fixed `y` (64 by default), or at its column's `WORLD_SURFACE_WG` height kept below the top of the level, the two ways the map draws biomes.
- **The step** is 1 to 4,096. Without one it is 16, doubled until the grid fits the limit: 1,048,576 samples at a fixed height, 16,384 at the surface, the search's limit for terrain grids. A step given that doesn't fit is an error naming the smallest power-of-two step that does. The answer always states the step and height it used.
- **Counted as the map draws.** A tied sample counts for the first biome of its tie, the one the map draws, so a share is exactly a count over the map's pixels at `scale = step`. Each biome also carries its `certain` count (its samples that aren't tied) and its `possible` count (samples where it's any candidate), and `covers` holds in the best case exactly when `possible` reaches its percentage, in the worst when `certain` does.
- **Counts, not fractions.** The answer gives sample counts and the total; front ends divide. Nothing is rounded in the library.
- **Patches** are samples the map draws as one of the asked-for biomes, joined to their neighbours `step` apart along x or z, never diagonally, as flower fields are joined ([search.md](../specs/search.md#flower-fields)). A patch's **center** is its sample nearest the mean of its samples, the first in grid order on a tie, compared in integers by cross-multiplying. A patch that reaches the area's edge is marked, since it may go on outside.
- **Structures, features and slime chunks count by position.** A start counts when its locate position is in the area, a feature when its position is, and a slime chunk when its center block (`16c + 8`) is. The chunks searched are widened by each set's locate offset, so no start whose position is inside is missed.
- **Many seeds** run in parallel on the current rayon pool, one seed per task and each seed sequential within, with results in the order given ([ADR 0063](0063-threads-within-library-queries.md)).

## Consequences

- A request has one answer. Two runs, two machines, the CLI and the viewer give the same counts, and a test can compare them exactly rather than within a tolerance.
- The statistics, `covers` and the map agree by construction: they share the grid, and the shares are a count of what the map shows. Moving the search's grid into a shared module is part of the work, with the search's tests as its check.
- Large areas lose detail rather than certainty. A coarse step can miss a small biome between grid points, as `covers` can; the answer's step says how coarse it was, and a smaller step over a smaller area is the remedy. Random sampling would at least give every point a chance; this gives none to points off the grid.
- Counting ties as the map draws them puts each tied sample under one candidate when the game may show another, about 1 cell in 1,200 on 26.3. `certain` and `possible` bound it, at the cost of three numbers per biome to explain in the guide and the CSV.
- Side-by-side patches split an island joined only at a corner into two, and the center is a grid point rather than the true centroid. Both are what a player sees on the map at that step.
- Counting structures by position means a structure whose pieces reach into the area but whose start position is outside isn't counted. That matches `locate` and the search, which also measure from the start's position.
- Features stay slow: each candidate chunk is placed, so a large area with features takes minutes, and there is no limit that would make it fast. The spec and the guide give the cost.

## Alternatives considered

- **Random sampling for large areas, as the Cubiomes Viewer does:** an estimate that changes between runs unless the random seed is fixed, and even then differs from `covers` and the map. Fixing the generator's seed would make it reproducible, but still a third set of samples with no reason to prefer it.
- **Building on `BiomeMap` at `scale = step`:** the map's scales are powers of two up to 256 and its areas boxes, so radii and other steps would need a second path. The shared grid gives the same samples where the two overlap, which the tests check.
- **Splitting a tied sample between its candidates (½ each, or by some weight):** fractional counts the game never gives, which no map pixel shows and no `covers` constraint uses. Certain and possible counts say the same thing in whole samples.
- **Joining patches diagonally (eight neighbours):** joins biomes the map shows as separate and makes patch sizes depend more on the step. Flower fields already join side to side, and one rule for both is easier to explain.
- **The mean as a patch's center:** can fall outside the patch, in another biome or the sea, which is no use as a place to go. The nearest sample is always in the patch, and close to the mean in the compact patches most people ask about.
- **Counting structures whose bounds touch the area:** needs each start's pieces, which for jigsaws costs a layout per start, and gives counts that `locate` and the search don't use.
