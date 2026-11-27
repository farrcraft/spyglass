# 36. Area statistics

- Status: In progress
- Depends on: [16](completed/16-search-within-a-seed.md), [17](completed/17-markers-and-saved-seeds.md)
- Plans: [m36-area-statistics](../plans/m36-area-statistics.md)

## Goal

"How much of this area is each biome, and how many of each structure are in it?" gets an answer, for one seed and side by side for a list of seeds. Today a query can ask whether one biome covers a share of an area (`covers`), and `find` lists places one target at a time, but nothing tallies everything in an area. The Cubiomes Viewer's analysis tabs do: biome cell counts, biome centers with their sizes, and structure counts and positions by type, per seed, exported as CSV ([prior-art.md](../research/prior-art.md#cubiomes-compared)).

## Scope

- **`Session::area_statistics`** in the library: for an area (a rectangle or a radius around a point) and a step, each biome's share of the samples, the structures by type with their positions and certainty, and, when asked, features and slime chunks. Biomes are counted at the area's own height as the map draws them, and the answer says which height and step it used.
- **Biome patches:** each patch of a chosen biome in the area, with its size in samples and its center. It uses the same samples, so asking for a mushroom island's size costs nothing more.
- **Many seeds:** the same statistics for a list of seeds (given, saved seeds, or a search's results), in parallel, one row each.
- **`spyglass stats`**, with `--json` and `--csv`, and a viewer panel for the visible area or a dragged rectangle, which can copy the command that gives the same numbers.
- Large areas sample on a grid with a coarser step rather than at random, so the same request gives the same numbers every time. The spec says how a step's samples are placed and counted.
- The spec, the user guide and the bench get the new operation.

Not in scope:

- Charts. The CSV goes to a spreadsheet, and the viewer panel is a table.
- Statistics across the whole seed space, such as how rare a biome is. That's a sampling study, not a question about a seed.

## Exit criteria

1. On 26.3, a seed's biome shares equal a count over the same samples from the biome map, and its structures equal `locate`'s starts in the area.
2. The CLI, `--json` and the viewer panel give the same numbers for the same area and step.
3. Statistics for 100 seeds over a 2,000 × 2,000 area at step 16 finish in a time recorded in the bench table.
