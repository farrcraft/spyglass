# m39. Layers and Find

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-03
- Completed: 2026-12-04

## Goal

The Layers panel reordered, with Structures first and one home for each setting, and the Find panel: Nearest with controls of its own, In this seed, and Seeds, with a query editor that completes ids. Covers findings S2, S4 (terrain checking), H1 (hints become "i"), L3 and L4 (in these panels), D1 (in part; the command bar finishes it), F5 (stopping a locate), and the vocabulary in these panels.

## Approach

[viewer-design.md](../../specs/viewer-design.md#layers) and [its Find section](../../specs/viewer-design.md#find). Two library additions; the rest is the viewer.

- **Layers** (`side_panel.rs`, split into `layers_panel.rs`): the spec's six groups in its order, switches for layers and checkboxes for structures, an "i" for each explanation that's a hint line today, folded summaries. Structures shows its first rows and "Show all". **Check with terrain** is one setting: the map's `confirm`, which Find › Nearest and In this seed use, and which a seed search starts from (S4). The Done switch lives only in Overlays.
- **Find** (`find_panel.rs`, from `search_panel.rs` and the Locate tab): the three modes on a `style::segmented`, the rail's count from the active one.
  - **Nearest**: a target list built from the loaded game (structures by family, the five feature kinds, biomes, the Loot item), each with its icon; **From** the view's center or a picked block; **Find nearest**; numbered results and matching pins; the `/locate` line when it differs; **Clear**; **Stop** while running. The right-click submenus stay until [m39-command-bar](m39-command-bar.md) replaces them.
  - **In this seed** and **Seeds**: the query editor, options (Seeds' as one summary line with **Edit**), the primary button, one progress style, results; for Seeds, the score bar, Continue, and Pin on the hit card. The spec's words replace "reported", "Start at index", "Skip evaluating", "Seed range and start" (L3).
- **Query editor**: completes ids as the user types, showing each id's name (Tab accepts); marks an error on its line; Search says why it's off beside itself, also when folded (F3).
- **Library: stopping a locate.** `locate_structure`, `nearest_structure`, `locate_biome`, `nearest_feature` and `nearest_container` take a stop signal, as the map calls do since [ADR 0078](../../adr/0078-map-calls-can-be-stopped.md), and give up within a fraction of a second. The viewer passes one and raises it on Stop or a new find.
- **Library: completing query ids.** A function in `spyglass-search` that, given the loaded game, the query text and a cursor position, returns the ids that fit there (structures, structure tags, biomes, biome tags, features, items), each with its display name. It reads the grammar the parser already has, so it suggests only what would parse. The CLI can use it later for shell completion.

## Tasks

- [x] Layers: six groups in order, switches and checkboxes, "i" for explanations, summaries, "Show all".
- [x] One Check with terrain; search's option an override that starts from it.
- [x] Done in Overlays only.
- [x] Library: stop signals on the locate and nearest calls, with tests that they stop.
- [x] Find › Nearest: target list with icons, From and Pick, results with pins, `/locate` line, Clear, Stop.
- [x] Find › In this seed and Seeds: options summary, progress, results, score bars, Continue, Pin.
- [x] Library: query completion, with tests over each kind of id and position.
- [x] Query editor: completion popup, error line marks, reasons on Search and Find.
- [x] The guide: maps, seed search, search in a seed and answers pages, with new screenshots.

## Verification

- Tests: each completion kind and position; completions all parse when accepted; a stopped locate returns within half a second; the search's terrain checking starts from the map's.
- `cargo xtask check`; no oracle comparison is needed, since stopping only ends loops early and completion doesn't change answers. `cargo xtask bench` shows locates no slower with the stop checks.
- By eye: a find from the panel alone, with no right-click; a seed search start to finish.

## Durable outputs

- [x] [locate.md](../../specs/locate.md): locates and nearest finds can be stopped.
- [x] [search.md](../../specs/search.md#completion): query completion, what it suggests where.
- [x] [viewer-design.md](../../specs/viewer-design.md): Layers and Find marked as built.

## Notes

- 2026-12-03: Layers is `app/layers_panel.rs`. Structures is open by default and the other five groups start folded, each with a summary ("2 on · 11 in view", "Relief, Ore veins", "2 on · Zoom to 1:4", "Off"). Every layer row is `zoom::layer` with a `zoom::Row`: its label, an "i", and a switch, or in the switch's place why it can't show here ("Overworld only", "Open a Minecraft world", "Not under a ceiling"). The hint lines are gone; what they said is behind each "i". Structures lists the first 8 families plus any with something chosen, then **Show all 18**; its fold is kept as `layers.structures.all`. A family's disclosure reads "2 of 5 kinds" when some are chosen. "Variants" became "kinds", "carver caves" "carved caves", "At the surface" "Biomes at the surface", and "lookup history" left the tied cells' explanation.
- 2026-12-03: Check with terrain is the map's `confirm`, in Structures. In this seed always follows it (`find_options` takes it); a seed search's `SearchSettings::terrain` is `None` to follow it, or an override for seed searches, which the search's checkbox sets only when it differs from the map ("as the map", "this search only"). The old `search.confirm` is dropped from saved settings, so a search that had it off follows the map, which is on by default.
- 2026-12-03: Done is only in Layers › Overlays; Places' Done section lists the done places without the switch.
- 2026-12-03: the panel's scroll area keeps 10 points clear on its right for the scroll bar, which floated over the switches.
- 2026-12-03: the five locates are on `Stopping`. Their slow loops are in `spyglass-structure` and `spyglass-biome`, which ADR 0078 left unchanged, so they ask a callback (`Starts::until`, `Biomes::find_closest_biome_3d_until`): [ADR 0086](../../adr/0086-locates-can-be-stopped.md), Proposed. Most locates on 26.3 finish in well under a tenth of a second; of the slow ones, the nearest snowy village from 5000, −7000 (0.4 s) stopped 0.3 ms after its stop, mushroom fields from the origin (0.13 s) 6 µs, the nearest desert well 8 ms and the nearest diamond 23 ms.
- 2026-12-03: `cargo xtask bench` on 26.3, before the stop checks and after (a second run with nothing else running): structure locates the same to within 0.2 ms; `locate_biome cherry_grove` 40 ms before, 41 and 56 ms in the two runs after; `nearest_feature monster_room` 1.14 s before, 1.24 and 1.21 s after; `nearest_container saddle` 13.4 s before, 14.2 and 13.7 s after. The checks are an atomic load per ring, chunk or column, so the spread looks like run-to-run noise, but one run each way can't show that. Rerun before and after together if a locate seems slower.
- 2026-12-03: Find › Nearest is `app/nearest_panel.rs`. Its target list groups structures by family (a family is found as one query, `StructureQuery::with` over its kinds), the five feature kinds, the Loot item when one is ringed, and biomes, with icons and a filter. **From** is the view's center at the map's height, or a block picked with **Pick…** (the map's next click picks it, with a crosshair, and does nothing else); changing dimension goes back to the center. Results are numbered rows (`Found::rows`: the nearest, with the likely ones nearer than it first) and numbered pins (`markers::numbered_pin`); `/locate`'s answer, where it's elsewhere, is a line under the list (`Found::locate_answer`) and an unnumbered pin. A new find, Stop, or changing dimension raises the running find's stop. The right-click menu's Nearest items also set the panel's target.
- 2026-12-04: In this seed and Seeds are still `app/search_panel.rs`. The query is no longer a folding section; under it a line says "1 required · 1 preferred" or what's wrong. The options are one line ("Keep the best 20 · stop after 60 s · all seeds · terrain checked"), with **Edit** and **Done** kept as the folds `find.seeds.options` and `find.this_seed.options`; the old `search.options` and `search.range` folds are no longer read. "Start at index" became **Skip the first** N seeds, "Seed range" **Only seeds from** one to another, "reported" "fit", "Skip evaluating" a second **Stop** ("Checking the best seeds found · Stop again to skip"), and "Presets" **Examples**. A finished search says what it did ("Looked at 165,648 seeds in 40 s · 1,328 fit · stopped by you", or time's up, seed limit reached, no seeds left), with **Continue** after it and **Search again** as the primary button. Seed rows are rank, seed, a bar against the best score and the score, in columns sized to the longest seed so they fit the panel. Clicking a row gives its list the keyboard (`list_keys`), so the arrows and N and P step through it rather than pan the map, until Esc or a click elsewhere.
- 2026-12-04: **Pin** on the hit card names the seed for the query's first `#` comment, its first sentence cut to 60 characters, or "Seed N" without one (`search_panel::pin_name`); the card then says "Pinned", with the name on hover. No Undo yet: unpinning's Undo is [m39-places-area-world](m39-places-area-world.md)'s.
- 2026-12-04: by eye at 1400 × 900, seed 12345 on 26.3: the options line and its editor, a seed search run, stopped and listed with bars, ↓ stepping from #1 to #2, Pin, and In this seed with the double witch huts example (0 of 6 huts within 4096 have another within 200; the CLI's `find` agrees).
- 2026-12-04: query completion is in two parts rather than one function in `spyglass-search`, since the ids come from the game: `spyglass_search::expected` gives what fits at the cursor (keywords and kinds of id), from the parser itself run with a stand-in word at the cursor that matches nothing, so it notes each keyword and id it tries there; `spyglass::Vocabulary` (`Game::vocabulary`) holds the game's ids and tags by kind and completes against what's typed, with names. On 26.3 every id and tag it holds resolves; building it opens all three dimensions and loads their features (about 3 s, 6 s cold), and a completion over the 1,894 items takes 0.6 ms. `require any` at the end of a line now says `of` is expected there, rather than blaming `any`.
- 2026-12-04: the query editor is `app/query_editor.rs`, one `Completer` for both editors. The vocabulary is gathered on its own thread the first time an editor shows for a game; until then nothing completes. Typing opens the list, Ctrl+Space reopens it; Up, Down, Tab and Esc go to the list before the text box sees them, and Enter accepts only once something of the word is typed, so Enter at the end of a line still starts a new one. Accepting adds a space (not after `{` or `}`) and closes the list. A list that only repeats the word as typed isn't shown. Errors carry their line and column (`QueryError`), shown as "Line 2: ...", with the column underlined: the word there, the line's last word when the line ended too soon, or the whole line for a name the game doesn't have. `style::reason` puts why a button is off on a line under it. By eye at 1400 x 900, seed 12345 on 26.3: `prefer biome che` lists `minecraft:cherry_grove` (Cherry grove) and a tag, Tab accepts it, `w` then offers `within`, and after a `find` line `within 300 of` offers `spawn`, `here` and the structures.
- 2026-12-04: the guide's viewer pages already followed each change; the CLI pages now say where their options are in the viewer (**Check with terrain** for `--confirm`, Seeds' **Edit** for the search options, a second **Stop** for a second Ctrl-C) and that **Find › Nearest** shows `/locate`'s answer. All eight viewer screenshots are retaken from their captions, and Locating has a new one of **Nearest** with `/locate`'s answer elsewhere. By eye while retaking them: in the Nether, Layers › Overlays cuts **Open a Minecraft world** short on the Generated chunks row, where the "i" takes the room.
