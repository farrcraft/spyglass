# 38. Features in biomes

- Status: Completed
- Depends on: [19](19-features.md), [33](33-feature-heights.md)
- Plans: [m38-features-in-biomes](../../plans/completed/m38-features-in-biomes.md)

## Goal

The seed search can find "a mushroom island with a dungeon near its surface". [33](33-feature-heights.md) answers it within one seed: `find feature minecraft:monster_room within 511 at y 50 to 100` with `require biome minecraft:mushroom_fields within 0 of here`, after the view is centered on an island. A seed search can't tie the two together. A query can ask for mushroom fields within 3,000 of the spawn and for a shallow dungeon within 511 of it, but not for the dungeon to be on the island. Mushroom islands are rarely within 511 of the spawn, and a feature's place is capped at 1,024 blocks on a side because every chunk in it is placed.

## Today

- A feature count, cluster or `find` target is limited to a disc or box ([search.md](../../specs/search.md#grammar)). Structure anchors (`within R of STRUCTURE place`) are for structure and slime counts only.
- `here` exists only in `find` queries, so "near a biome" works only around targets in one seed.
- `Session::each_feature` already takes a chunk filter, which today is "touches the place".

## Scope

- **`in biome B`** after a feature's place, before its heights: `require feature minecraft:monster_room within 3000 of spawn in biome minecraft:mushroom_fields at y 50 to 100`. A feature counts only when the biome at its own block is B. B is an id or a `#` tag, as for biome constraints. Feature counts, feature clusters and `find` lines' feature targets take it.
- **Certainty from ties.** A feature whose biome ties between candidates, some of them B, is uncertain: counted in the best case, not in the worst, as biome presence is.
- **Chunks outside the biome aren't placed.** Before placing, a chunk is skipped when no block it could decorate at the feature's heights can be in B. This is cheap next to placing, and it's what makes a larger place affordable.
- **A larger place with a biome**, up to a limit set by measuring the biome pre-scan, not by the chunks placed. A place without `in biome` keeps its 1,024-block limit.
- The canonical text, error columns, `--json`, the viewer's presets (the mushroom-island preset no longer needs the view centered on an island), the spec, a new ADR and the user guide.

Not in scope:

- `in biome` on structures and loot. Structures already have biome presence nearby, and loot can follow once this is measured.
- Biome anchors (`within R of biome B`). That's a nested anchor, for [35](../35-logic-in-queries.md).
- Heights relative to the surface, as in [33](33-feature-heights.md).

## Exit criteria

1. The new form parses, round-trips through the canonical text, and gives errors at the right column, tags and ties included.
2. On the real bundle, a feature count's answers with `in biome` equal `features_in` over the same place filtered by `Session::biome_at_block` at each feature. The pre-scan never skips a chunk holding a counted feature, and the fast path agrees with `evaluate` in both modes.
3. A seed search for the mushroom-island dungeon finds seeds across an unrestricted range, at a rate recorded in the bench table.
