# 33. Feature heights

- Status: Completed
- Depends on: [16](16-search-within-a-seed.md), [19](19-features.md)
- Plans: [m33-feature-heights](../../plans/completed/m33-feature-heights.md)

## Goal

Searches can ask for features at some heights, such as a dungeon whose spawner is near the surface of a mushroom island, where hostile mobs don't spawn. Today the search language treats features as horizontal points ([search.md](../../specs/search.md#positions-and-regions)): a query can find the dungeons on an island, but not tell a shallow one from one 100 blocks down.

## Scope

- `at y A [to B]` after the place of a feature count, a feature cluster and a `find` line's feature target. Only features whose y is in the range count.
- Both ends checked against the dimension's build height.
- The canonical text writes the range lower first, and `to B` only when it differs.
- `spyglass find` shows each feature's height in its text output.
- A viewer preset for a shallow dungeon on a mushroom island.
- The spec and the user guide updated.

Not in scope:

- Heights relative to the surface (`below surface`): the absolute range answers the mushroom-island case, where the surface is near sea level.
- Ruling chunks out by height before placing them: a try's height is known only once it's drawn.

## Exit criteria

1. The new forms parse, round-trip through the canonical text, and give errors at the right column.
2. A feature count's answers, a `find` line's targets and the seed search's fast path agree with `features_in` filtered by height, on the real bundle.
