# m39. Layers and Find

- Status: Draft
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: —
- Completed: —

## Goal

The Layers panel reordered, with Structures first and one home for each setting, and the Find panel: Nearest with controls of its own, In this seed, and Seeds, with a query editor that completes ids. Covers findings S2, S4 (terrain checking), H1 (hints become "i"), L3 and L4 (in these panels), D1 (in part; the command bar finishes it), F5 (stopping a locate), and the vocabulary in these panels.

## Approach

[viewer-design.md](../specs/viewer-design.md#layers) and [its Find section](../specs/viewer-design.md#find). Two library additions; the rest is the viewer.

- **Layers** (`side_panel.rs`, split into `layers_panel.rs`): the spec's six groups in its order, switches for layers and checkboxes for structures, an "i" for each explanation that's a hint line today, folded summaries. Structures shows its first rows and "Show all". **Check with terrain** is one setting: the map's `confirm`, which Find › Nearest and In this seed use, and which a seed search starts from (S4). The Done switch lives only in Overlays.
- **Find** (`find_panel.rs`, from `search_panel.rs` and the Locate tab): the three modes on a `style::segmented`, the rail's count from the active one.
  - **Nearest**: a target list built from the loaded game (structures by family, the five feature kinds, biomes, the Loot item), each with its icon; **From** the view's center or a picked block; **Find nearest**; numbered results and matching pins; the `/locate` line when it differs; **Clear**; **Stop** while running. The right-click submenus stay until [m39-command-bar](m39-command-bar.md) replaces them.
  - **In this seed** and **Seeds**: the query editor, options (Seeds' as one summary line with **Edit**), the primary button, one progress style, results; for Seeds, the score bar, Continue, and Pin on the hit card. The spec's words replace "reported", "Start at index", "Skip evaluating", "Seed range and start" (L3).
- **Query editor**: completes ids as the user types, showing each id's name (Tab accepts); marks an error on its line; Search says why it's off beside itself, also when folded (F3).
- **Library: stopping a locate.** `locate_structure`, `nearest_structure`, `locate_biome`, `nearest_feature` and `nearest_container` take a stop signal, as the map calls do since [ADR 0078](../adr/0078-map-calls-can-be-stopped.md), and give up within a fraction of a second. The viewer passes one and raises it on Stop or a new find.
- **Library: completing query ids.** A function in `spyglass-search` that, given the loaded game, the query text and a cursor position, returns the ids that fit there (structures, structure tags, biomes, biome tags, features, items), each with its display name. It reads the grammar the parser already has, so it suggests only what would parse. The CLI can use it later for shell completion.

## Tasks

- [ ] Layers: six groups in order, switches and checkboxes, "i" for explanations, summaries, "Show all".
- [ ] One Check with terrain; search's option an override that starts from it.
- [ ] Done in Overlays only.
- [ ] Library: stop signals on the locate and nearest calls, with tests that they stop.
- [ ] Find › Nearest: target list with icons, From and Pick, results with pins, `/locate` line, Clear, Stop.
- [ ] Find › In this seed and Seeds: options summary, progress, results, score bars, Continue, Pin.
- [ ] Library: query completion, with tests over each kind of id and position.
- [ ] Query editor: completion popup, error line marks, reasons on Search and Find.
- [ ] The guide: maps, seed search, search in a seed and answers pages, with new screenshots.

## Verification

- Tests: each completion kind and position; completions all parse when accepted; a stopped locate returns within half a second; the search's terrain checking starts from the map's.
- `cargo xtask check`; no oracle comparison is needed, since stopping only ends loops early and completion doesn't change answers. `cargo xtask bench` shows locates no slower with the stop checks.
- By eye: a find from the panel alone, with no right-click; a seed search start to finish.

## Durable outputs

- [ ] [locate.md](../specs/locate.md): locates and nearest finds can be stopped.
- [ ] [search.md](../specs/search.md): query completion, what it suggests where.
- [ ] [viewer-design.md](../specs/viewer-design.md): Layers and Find marked as built.

## Notes
