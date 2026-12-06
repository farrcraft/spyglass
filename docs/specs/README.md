# Specs

Behavior spyglass must match. Update a spec in the same change as the code that implements or alters it.

A spec is **Stable** when the behavior it describes is implemented and checked: against the game through the [oracle](oracle.md) for worldgen, by tests otherwise. A stable spec can still grow in scope; its status line says what it covers so far. A spec is **Draft** while that behavior is still being built or isn't checked yet.

| Spec                                             | Covers                                                                     | Status |
| ------------------------------------------------ | -------------------------------------------------------------------------- | ------ |
| [data-sources.md](data-sources.md)               | Where game data comes from, and the extractor.                             | Stable |
| [oracle.md](oracle.md)                           | The ground-truth harness: probes, golden files, `/locate` checks.          | Stable |
| [bundle-format.md](bundle-format.md)             | Version bundles on disk; NBT.                                              | Stable |
| [rng.md](rng.md)                                 | The game's random sources.                                                 | Stable |
| [noise.md](noise.md)                             | Perlin, octave and normal noise.                                           | Stable |
| [density-functions.md](density-functions.md)     | Density-function graphs, in all three dimensions.                          | Stable |
| [terrain.md](terrain.md)                         | Heights and block columns before chunks exist; the aquifer.                | Stable |
| [biome-lookup.md](biome-lookup.md)               | Biomes at quart resolution, in all three dimensions.                       | Stable |
| [structure-placement.md](structure-placement.md) | Structure placement and checks, in all three dimensions.                   | Stable |
| [spawn.md](spawn.md)                             | The world spawn's origin.                                                  | Stable |
| [locate.md](locate.md)                           | `/locate structure` and `/locate biome`.                                   | Stable |
| [cli-json.md](cli-json.md)                       | The `spyglass` command's JSON output.                                      | Stable |
| [data-packs.md](data-packs.md)                   | Data packs over the bundle: the game's rules, and what spyglass applies.   | Draft  |
| [world-saves.md](world-saves.md)                 | Reading world saves and judging whether spyglass can answer.               | Stable |
| [render.md](render.md)                           | Map images: sampling, colours, layers.                                     | Stable |
| [search.md](search.md)                           | Seed search: the query language, dimensions, scoring, seed order.          | Stable |
| [area-statistics.md](area-statistics.md)         | Biome shares, structures and patches over an area, for one seed or many.   | Stable |
| [material.md](material.md)                       | The material rule: a chunk's blocks after the noise fill, before carvers.  | Draft  |
| [carvers.md](carvers.md)                         | Carvers: the caves and canyons cut after the material rule.                | Draft  |
| [features.md](features.md)                       | Decoration: the feature order, seeds, placement modifiers and tries.       | Draft  |
| [flowers.md](flowers.md)                         | The flower bone meal grows on grass at a block, and its odds.              | Draft  |
| [portals.md](portals.md)                         | Nether portals: the target, the search for a portal, entering, the border. | Draft  |
| [providers.md](providers.md)                     | Int, float and height providers.                                           | Draft  |
| [user-data.md](user-data.md)                     | The viewer's markers, done places and saved worlds; the view text.         | Stable |
| [viewer-design.md](viewer-design.md)             | The viewer's layout, words, controls, feedback and look.                   | Draft  |
