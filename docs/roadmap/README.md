# Roadmap

Milestones in order. Each has its own file with goal, scope and exit criteria. Completed milestones move to [completed/](completed/). See [development-process.md](../development-process.md) for how milestones turn into plans and code.

The milestones build toward the goals in the [README](../../README.md#goals): constraint search with ranking, visual preview, existing world saves, all three dimensions, and a library that the CLI and GUI share.

| #   | Milestone                                                                             | Delivers                                                                   | Status      |
| --- | ------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- | ----------- |
| 01  | [Extractor and oracle harness](completed/01-extractor-and-oracle.md)                  | Game data for 26.3 and a ground-truth reference.                           | Completed   |
| 02  | [RNG, noise and biomes](completed/02-rng-noise-biomes.md)                             | Exact Overworld biomes.                                                    | Completed   |
| 03  | [Structure placement and locate queries](completed/03-structure-placement.md)         | "Where is X in this seed?", the public API and the `spyglass` CLI.         | Completed   |
| 04  | [World saves](completed/04-world-saves.md)                                            | The same answers for your own worlds.                                      | Completed   |
| 05  | [Viewer MVP](completed/05-viewer-mvp.md)                                              | Map preview with selectable layers; image export.                          | Completed   |
| 06  | [Seed search](completed/06-seed-search.md)                                            | Required and preferred constraints, ranked results.                        | Completed   |
| 07  | [Terrain, structure validity, jigsaw](completed/07-terrain-and-validity.md)           | Confirmed structures, heights and exact bounds.                            | Completed   |
| 08  | [Nether, End and multiple versions](completed/08-dimensions-and-versions.md)          | All three dimensions; more than one game version.                          | Completed   |
| 09  | [Fast density evaluation](completed/09-fast-density.md)                               | Cheap terrain: density programs where they pay.                            | Completed   |
| 10  | [Hardening](completed/10-hardening.md)                                                | Safe on hostile saves and packs; prompt stops; accurate docs.              | Completed   |
| 11  | [Releases](completed/11-releases.md)                                                  | Downloadable, versioned builds for Windows, Linux and macOS.               | Completed   |
| 12  | [First run](completed/12-first-run.md)                                                | Game data from the viewer, beside the binaries, with no terminal.          | Completed   |
| 13  | [Viewer redesign](completed/13-viewer-redesign.md)                                    | A designed layout, map controls and icons, and visible loading.            | Completed   |
| 14  | [Viewer performance](completed/14-viewer-performance.md)                              | A full map in less time, measured; faster rendering in the library.        | Completed   |
| 15  | [Nearest locate](completed/15-nearest-locate.md)                                      | The nearest structure, beside `/locate`'s answer.                          | Completed   |
| 16  | [Search within a seed](completed/16-search-within-a-seed.md)                          | Places in one seed that fit a query, nearest first.                        | Completed   |
| 17  | [Markers and saved seeds](completed/17-markers-and-saved-seeds.md)                    | Your own pins, done structures, saved seeds and shared views.              | Completed   |
| 18  | [Surface rules, ore veins, caves, carvers](completed/18-surface-veins-and-carvers.md) | A chunk's blocks before features, and layers to show them.                 | Completed   |
| 19  | [Features](completed/19-features.md)                                                  | Dungeons, geodes, wells, fossils and lava lakes, certain or not.           | Completed   |
| 20  | [Loot](completed/20-loot.md)                                                          | What's in the chests, and searching for it.                                | Completed   |
| 21  | [Faster queries](completed/21-faster-queries.md)                                      | Single queries on every core, cheaper biome searches, a profiler.          | Completed   |
| 22  | [User guide](22-user-guide.md)                                                        | A user guide on GitHub Pages, published with each release.                 | In progress |
| 23  | [Parity tooling](completed/23-parity-tooling.md)                                      | A checked crate order; version diffs mapped to the code that ports them.   | Completed   |
| 24  | [Java's `Math`](completed/24-java-math.md)                                            | `Math` as HotSpot computes it, so every build gives the game's answers.    | Completed   |
| 25  | [What a save knows](completed/25-what-the-save-knows.md)                              | Generated chunks on the map; structures and opened loot from the save.     | Completed   |
| 26  | [Data packs](completed/26-data-packs.md)                                              | Answers for worlds whose data packs change generation.                     | Completed   |
| 27  | [Decoration order](completed/27-decoration-order.md)                                  | Whether the order around the spawn is knowable, and a third answer if so.  | Completed   |
| 28  | [Review fixes](completed/28-review-fixes.md)                                          | The 2026-11-13 review's findings on milestones 23 to 26, fixed.            | Completed   |
| 29  | [Flower fields](completed/29-flower-fields.md)                                        | Which flower bone meal grows at any block and height; fields to search.    | Completed   |
| 30  | [Nether portal linking](completed/30-portal-linking.md)                               | Where a portal leads, where to build one so it links, and a save's links.  | Completed   |
| 31  | [What spyglass read from a save](completed/31-save-inspector.md)                      | A save's settings, packs and holdings, and how answers used them.          | Completed   |
| 32  | [Viewer polish](completed/32-viewer-polish.md)                                        | Clear zoom limits, stopped and reused work on zoom, a foldable panel.      | Completed   |
| 33  | [Feature heights](completed/33-feature-heights.md)                                    | Searches for features at some heights, such as a dungeon near the surface. | Completed   |
| 34  | [Quad structures](completed/34-quad-structures.md)                                    | Quad-hut searches over all seeds, in under an hour; monuments deferred.    | Completed   |
| 35  | [Logic in queries](completed/35-logic-in-queries.md)                                  | Any-of groups, lists of targets and nested anchors in search queries.      | Completed   |
| 36  | [Area statistics](completed/36-area-statistics.md)                                    | Biome shares, patches and structure counts over an area, for many seeds.   | Completed   |
| 37  | [1.21 versions](37-1-21-versions.md)                                                  | 1.21.1 and the last 1.21 release, from obfuscated jars.                    | Planned     |
| 38  | [Features in biomes](completed/38-features-in-biomes.md)                              | Features in a biome, such as a shallow dungeon on a mushroom island.       | Completed   |
| 39  | [Viewer experience](completed/39-viewer-experience.md)                                | A viewer that looks good, feels polished and is easy to use; icon sets.    | Completed   |
| 40  | [Viewer finish](40-viewer-finish.md)                                                  | The viewer matching its design in the details: sizes, padding, alignment.  | Planned     |

## Follow-ups

Open items from completed milestones, too small for a plan:

- **08:** each new 26.4 snapshot, pre-release, release candidate and the release, added by [the guide](../adding-a-version.md). 26.4-snapshot-7 was the first added from the guide as written (exit criterion 3).
- **11:** the first-run guide followed on a clean macOS and Linux machine (exit criterion 2).
- **11:** reproducibility on Linux and macOS: two builds of one commit compared, the result recorded in [ADR 0038](../adr/0038-how-release-archives-are-built.md) (exit criterion 3).
- **21:** biome presence within 500 at 5 ms or less, missed at about 6 ms; and whether the `nearest_feature`, one-thread tile and `chunk_blocks` medians meet their targets, timed on a quieter machine ([results](completed/21-faster-queries.md#results)).
- **39:** `cargo xtask viewer-timing` scenario 9 (every feature kind and every container at 1:2, zoomed out to 1:8) peaks at 377 to 435 MB, against 353 MB before the milestone, with the same time to fill. The peak tracks how much feature work runs before the zoom stops it; what keeps the memory isn't found ([notes](completed/39-viewer-experience.md#notes)).

## Not yet planned

Work that completed milestones deferred, waiting for a milestone of its own:

- **The final spawn block:** needs generated blocks (the surface and features), not only the generator's heights ([spawn.md](../specs/spawn.md)). Surface rules are now [18](completed/18-surface-veins-and-carvers.md)'s and features [19](completed/19-features.md)'s; what's left is for after them.
- **Quad monuments:** a once-only scan of all 2⁴⁸ lower-48 values for monument quad bases (about a day on 16 threads), cached next to the bundles, and the 90% and 95% spawning shares ([ADR 0081](../adr/0081-quad-monuments-wait-for-a-base-list.md)). Milestone [34](completed/34-quad-structures.md) left them out.
- **Icon sets beyond the viewer:** [ADR 0084](../adr/0084-map-icon-sets.md) keeps icon sets in the viewer. Later: icon sets in exports (`spyglass render` and Export image), which needs pixel-exact placement in [render.md](../specs/render.md); icons for the viewer's other markers (spawn, containers, portals); and installing a set from a zip file, in Settings.
- **More game versions:** Chunkbase covers Java back to 1.7 and Bedrock. Older 1.18+ versions are a matter of [the guide](../adding-a-version.md) and version switches, once [37](37-1-21-versions.md) handles obfuscated jars; pre-1.18 and Bedrock stay out of scope (below).

## Stretch

- GPU computation, only if [the assessment](../research/gpu-and-simd.md)'s conditions change: the placement search a GPU does well is already cheap on the CPU, and the floating-point stages can't match the game bit for bit on one.

## Out of scope for now

- **Bedrock Edition:** closed-source, with a different RNG and placement.
- **Pre-1.18 versions:** a different biome system.
