# Area statistics

Status: stable. Implemented in `spyglass` (`Session::area_statistics`, `World::area_statistics_for`), the CLI's `spyglass stats` and the viewer's Area tab, and checked by tests against the biome map, `covers` and `structures_in` on the fixture worlds, and against the biome map and `locate` on the real game. These are spyglass's own statistics, not the game's. The decisions behind them are [ADR 0083](../adr/0083-area-statistics-on-a-fixed-grid.md).

For an area and a step, area statistics give:

- each biome's share of the samples;
- the structure starts by structure, with their positions and certainty;
- when asked, features, slime chunks, and the patches of chosen biomes.

## The request

| Field          | Meaning                                                                                                                                                                             |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `area`         | A box, `min` to `max` in blocks with both corners included (whichever way round they're given), or a disc, the blocks at most `radius` from `centre` (`isqrt(dx² + dz²) ≤ radius`). |
| `step`         | The grid's spacing in blocks, 1 to 4,096; or automatic ([below](#the-step)).                                                                                                        |
| `biome_height` | `y` (default 64), within the dimension's build height; or the surface ([below](#samples)).                                                                                          |
| `structures`   | Structure ids and tags to count. By default, every structure the dimension generates.                                                                                               |
| `confirm`      | Decide each start with the seed's terrain, as confirmed locate does ([locate.md](locate.md#confirmed-mode)).                                                                        |
| `features`     | Feature queries to count; none by default.                                                                                                                                          |
| `slime_chunks` | Whether to count slime chunks. Only in the Overworld: asking elsewhere is an error.                                                                                                 |
| `patches`      | Biome ids and tags whose patches to find; none by default.                                                                                                                          |

### Limits

- A box at most 65,536 blocks on a side, and a radius at most 32,767, as a search's places ([search.md](search.md#limits)). A disc that reaches past the edge of 32-bit coordinates is an error.
- A grid of at most 1,048,576 samples at a fixed height, and 16,384 at the surface, where each sample needs its column's terrain height ([terrain.md](terrain.md)), as a search's terrain grids.
- Features have no limit of their own. Each chunk a feature could be in is placed, at about 30 ms each on one thread ([features.md](features.md)), so a large area with features takes minutes.

Errors are `Error::InvalidArea` with a message, except a query resolved in another world, which is `Error::OtherWorld`.

## The grid

The samples are the points a `covers` constraint uses for the same place and step ([search.md](search.md#biome-sampling)), from the same code:

- **A box:** the points `(min x + step·i, min z + step·j)` inside it.
- **A disc:** the points `centre + step·(i, j)` inside it.

They're in grid order: z, then x.

### The step

A step given must be 1 to 4,096, and its grid must fit the limit. If it doesn't, the error names the smallest power-of-two step that does. Without a step, it's 16, doubled until the grid fits; 4,096 always does. The answer gives the step used.

### Samples

Each sample is the biome of the quart containing its block ([biome-lookup.md](biome-lookup.md)):

- at height `y`, as the map's biome layer at that height ([render.md](render.md#biomes)); or
- at the surface: the column's `WORLD_SURFACE_WG` height, kept below the top of the level, as the map's surface biomes (`Session::surface_biome_map`).

For a box whose corner is on the step's grid and a power-of-two step of at least 4 and at most 256, the samples are the pixels of a map of the box at `scale = step`, so the counts below are a count over that map.

## Biomes

A tied cell's lookup has several candidates, and the game's answer depends on the order it has looked biomes up in ([biome-lookup.md](biome-lookup.md#ties)). Each biome with a sample gets three counts:

| Count      | Samples                                                                                             |
| ---------- | --------------------------------------------------------------------------------------------------- |
| `samples`  | Those the map draws as it: where it's the only candidate, and where it's first of a tie.            |
| `certain`  | Those where it's the only candidate.                                                                |
| `possible` | Those where it's a candidate, tied or not. A biome with none drawn but some possible is listed too. |

So `certain ≤ samples ≤ possible`, and the `samples` of every biome add up to the grid's. A biome's share is `samples` over the grid's samples. The answer holds counts, and front ends divide: the CLI and viewer print shares rounded down, to two decimals and one.

For one biome, a `covers P%` constraint over the same place and step holds in the best case exactly when `100 · possible ≥ P · samples in the grid`, and in the worst when `certain` does.

Biomes are listed most `samples` first, then most `possible`, then in the world's biome order.

## Structures

The starts counted are those `structures_in` finds ([locate.md](locate.md#structures)) whose position, the one `/locate` reports, is in the area. That's the chunk's corner plus the set's locate offset, so each set is asked about the chunks whose positions can be in the area: the area's bounds less the offset, in chunks.

A start lists the structures that may start there. It's counted under each of them that was asked for, so a start that may be one of six ruined portals counts under all six. Under a structure, a start is **certain** when that structure certainly starts there (`StructureStart::starting`). With `confirm`, only ties and platform-dependent ring positions stay uncertain.

Structures are listed in the world's structure order, those with no start in the area left out. Each one's starts are in set order, then in each set's chunk order.

## Features and slime chunks

- **Features:** `features_in` over the chunks the area's bounds touch, with the default options ([locate.md](locate.md#features)), keeping those whose position is in the area. Each keeps its own certain and likely flags.
- **Slime chunks:** the chunks whose center block, `(16x + 8, 16z + 8)`, is in the area, z then x.

## Patches

A patch of a biome query (an id or a tag) is a set of samples the map draws as one of its biomes, joined to their neighbours `step` apart along x or z, never diagonally, as flower fields are ([search.md](search.md#flower-fields)). Each patch has:

| Field        | Meaning                                                                                                                                             |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `samples`    | How many samples it has.                                                                                                                            |
| `blocks`     | `samples × step²`.                                                                                                                                  |
| `certain`    | How many of its samples aren't tied.                                                                                                                |
| `centre`     | Its sample nearest the mean of its samples, the first in grid order on a tie. Compared exactly, as `(n·x − Σx)² + (n·z − Σz)²` in 128-bit integers. |
| `min`, `max` | The box around its samples.                                                                                                                         |
| `at_edge`    | Whether one of its samples has a neighbour on the lattice that isn't in the area: the patch may go on outside.                                      |

The center is always in the patch, unlike the mean of a ring-shaped one. Patches are listed largest first, then by their first sample in grid order. Finding them reads the samples already looked up, so they cost no more lookups.

## Many seeds

`World::area_statistics_for` takes a list of seeds and gives each one's statistics in the order given. Seeds run in parallel on the calling thread's rayon pool, or rayon's global pool, one seed per task. Each seed's own work runs on that task's thread, as a search's checks do ([ADR 0063](../adr/0063-threads-within-library-queries.md)). One thread and many give the same answers. The stoppable form gives `Error::Stopped` for each seed not finished when the stop is raised ([ADR 0078](../adr/0078-map-calls-can-be-stopped.md)).

A seed's statistics take about 80 ms for 2,000 × 2,000 blocks at step 16 (15,876 samples) with every structure counted, and 100 seeds about 1.3 s on 16 threads, on 26.3 (`cargo xtask bench`).

## Front ends

- **`spyglass stats`** takes the area as `--min` and `--max` or `--centre` and `--radius`, then `--step`, `--y` or `--surface`, `--structures`, `--confirm`, `--features`, `--slime` and `--patches`. Its seeds are `--seed` (repeatable), `--seeds` (a file, one per line), or `--world`. A save answers from its own chunks where it holds them ([ADR 0071](../adr/0071-answers-from-a-save.md)). `--json` is in [cli-json.md](cli-json.md#stats).
- **`--csv`** prints a header row, then a row per seed: `seed`, `samples`, then a column per biome that any seed has (`biome <id>`, its `samples`), per structure that any seed has (`structure <id>`, its starts), per feature asked for (`feature <id>`, its answers), `slime chunks` if asked for, and per patch biome `patches <id>` and `largest patch <id>` (the largest's samples). Biomes and structures are in the world's order. `--csv --csv-positions` prints a row per start instead: `seed,structure,x,z,certain`. Fields with a comma, quote or line break are quoted as RFC 4180 says; numbers are integers.
- **The viewer's Area tab** counts the visible map's blocks, or a rectangle dragged with Shift held, at the map's height, for the seed shown, the saved seeds or the last search's results. Its "Copy command" gives the `spyglass stats` command for the same request, which gives the same numbers.

## Testing

- The grid's size, counted without listing it, equals the listed grid's, for boxes and discs at many steps.
- Hand-made patches: side-to-side joining, diagonal neighbours apart, a ring's center in the ring, a disc's rim at the edge, a tie on the center.
- On the fixture worlds, with and without ties: shares and possible counts against a biome map at `scale = step`, and at the surface against `surface_biome_map`; best and worst `covers 100%` satisfactions against `possible` and `certain`; structures against `structures_in` filtered by position; slime chunks by their center; many seeds against one at a time, on one thread and many, and stopped.
- On the real game (ignored, `cargo xtask oracle-test`), in each dimension: shares against the biome map, and every structure's starts against `structures_in` with `locate`'s nearest certain start among them when it's in the area.
- The CLI's `--json` against the library; its CSV and positions against its JSON; the command the viewer copies, run by the CLI, against the library.
