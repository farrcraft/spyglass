# 0079. Features in biomes

- Status: Accepted
- Date: 2026-11-21

## Context

"A dungeon near the surface of a mushroom island", where hostile mobs don't spawn, is a search players ask for. Within one seed it's a `find` query: `find feature minecraft:monster_room within 511 at y 50 to 100` with `require biome minecraft:mushroom_fields within 0 of here`, run with the view on an island ([ADR 0047](0047-search-within-a-seed.md)). The seed search can't say it:

- **Nothing ties a feature to a biome.** A query can ask for mushroom fields near the spawn and for a dungeon near the spawn, but not for the dungeon to be on the island. `here` exists only in `find`, and structure anchors only in structure and slime counts ([search.md](../specs/search.md#grammar)).
- **The place is too small.** [ADR 0057](0057-features-in-the-search-language.md) caps a feature place at 1,024 blocks on a side, because every chunk in it is placed, at 40 to 50 ms a chunk on one thread. Mushroom islands are rarely within 511 blocks of the spawn.
- **Biomes are three-dimensional.** Under an island, a dungeon at y 20 can be in a cave biome. Mob spawning reads the biome at the block, through `BiomeManager`'s seed-dependent zoom, not the quart's biome or the one at y 64.
- **A biome scan isn't free either.** Finding the chunks where a block could be in the biome, over a radius of 2,000 at y 50 to 100, takes 10 to 17 s a seed with plain lookups, even sharing quart columns between chunks.

## Decision

We will add `in biome B` after the place of a feature count, a feature cluster and a `find` line's feature target, before its heights:

```text
require feature minecraft:monster_room within 2000 of spawn in biome minecraft:mushroom_fields at y 50 to 100
```

- A feature is in B when the biome at its own block (`Session::biome_at_block`, the zoomed biome) is B or in tag B. Where that block's lookup ties, it's in B in the best case if some candidate is, and in the worst case only if every candidate is. A feature in B only in the best case is uncertain.
- Before placing, a chunk is skipped when no quart the zoom could pick for its blocks, at the feature's heights (or the whole build height), could be B. The scan looks up each quart column once, y innermost, and skips a lookup when the nearest point of B is farther than a point already known (the last winner's nearest point), which bounds the minimum from above. Ties are kept, and the skipped chunks are exactly the plain scan's.
- A feature place with `in biome` may be up to 4,096 blocks on a side (a radius of 2,047). Without it, 1,024 stays the limit.

## Consequences

- Every query written before keeps its meaning and canonical text. No new keyword: `in` and `biome` already are.
- The mushroom-island search runs over all seeds. Pair it with a cheap `require biome` line and most seeds never reach the scan. The scan takes about 3 s at a radius of 2,000 with heights and 12 to 16 s without. Placing the chunks it keeps then takes seconds to a minute, depending on how much of the place is B. No limit can bound that, so a common biome in a large place is slow. The spec says so.
- The `find` preset no longer needs the view centered on an island.
- The bound is new code in `spyglass-biome`, beside the search tree. It needs its own test that it never skips a quart whose lookup has B among its candidates.
- The per-block biome can differ from the y 64 sample `here` queries use, so the two forms can disagree on a deep feature. That's intended: the block's biome is the one the game reads.
- What's left of the scan's cost is climate sampling. Cutting it further would mean assuming how depth varies with y, which is the data's business, so it isn't done.

## Alternatives considered

- **A biome anchor, `within R of biome B place [sampling]`**, like the structure anchor: more general, but it's a nested anchor (the [roadmap](../roadmap/README.md) has those for later). Its grid needs its own `at y` and `step`, which clash with a feature's heights, and it answers "near the biome" rather than "in it".
- **The biome at y 64 above the feature**, as `within 0 of here` samples it: matches what `find` queries say today, but it's wrong for deep features, and it isn't the biome mob spawning reads.
- **A sampled grid instead of an exact scan**, at a step like biome constraints: cheaper, but a small patch between samples would be missed, and the skipped chunks would no longer be a sound filter of the exact answer.
- **Raising the limit without a biome:** the cost is every chunk in the place, minutes a seed at 1,024 already.
- **Plain lookups in the scan:** 10 to 17 s a seed at a radius of 2,000, against about 3 s with the bound, for the same chunks.
