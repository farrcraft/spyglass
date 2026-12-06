# m39. Command bar

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: 2026-12-04

## Goal

The command bar (`Ctrl K`), the regrouped right-click menu, and the keyboard list: everything the viewer can do, findable by typing, with every shortcut shown where it applies. Covers findings D1 (finishing it) and D2.

## Approach

[viewer-design.md](../../specs/viewer-design.md#command-bar), [the map's right-click menu](../../specs/viewer-design.md#map) and [Keyboard](../../specs/viewer-design.md#keyboard). All in `spyglass-viewer`.

- **One table of commands** (`app/commands.rs`): each command has a name, a group (Go to, Find nearest, Layers, Actions, Seed search examples), an optional key, whether it needs the pointer, and what it does. The command bar, the right-click menu, the keyboard list and tooltips all read it, so a key is defined once and shown everywhere it applies.
- **Sources.** Go to parses `x z` and `x y z` (today's go-to parser). Find nearest lists Find › Nearest's targets and runs there. Layers lists structures, biomes to highlight and layers. Actions include copy seed, copy view link, get a game version, open a Minecraft world, Settings. Examples are the In this seed presets.
- **Matching**: words in any order, the start of a word scoring higher than the middle, recent commands first on an empty bar. Our own code; no dependency for a few hundred items.
- **The bar**: grows into a list under itself, groups with headings, arrows and Enter, Esc. The right-click menu's **Find nearest from here…** opens it aimed from that block.
- **Right-click menu**: the spec's groups, each item with its key; the three Nearest submenus go.
- **Keys**: `F` (find nearest from the pointer) and `D` (mark done) are new; `[` folds the panel; `?` and the rail's Keys open the list. No key fires while a text field has focus.

## Tasks

- [x] The command table, with every action that has a key today.
- [x] Matching, with tests.
- [x] The command bar's list, groups, keys and aiming from a block.
- [x] The right-click menu regrouped, with keys; the Nearest submenus removed.
- [x] `F`, `D`, `[` and `?`; the keyboard list.
- [x] The guide: a keyboard page, and the viewer page's section on finding things.

## Verification

- Tests: matching ranks the expected command first for a set of typed strings; every key in the table is handled, and no two commands share a key in the same context; the keyboard list and the menu show the table's keys.
- By eye: locating an ancient city by typing only; every menu item's key shown.

## Durable outputs

- [x] [viewer-design.md](../../specs/viewer-design.md): command bar, menu and keyboard marked as built.

## Notes

- 2026-12-04: the table is `app/commands.rs`: each `Command` with its name, keys as shown, the key it handles (`Press`: a key, Ctrl and a key, or the platform's copy, which egui reports as a Copy event rather than `C`) and where it works (`Scope`: anywhere, with no text field focused, or also with the pointer over the map). `commands::pressed` turns a frame's input into commands, so every key in the table is handled by construction; `App::command_keys` runs them before anything is drawn, with the pointer and what's under it (`App::pointed`, new) as the map left them last frame. Arrows, `+` `−`, Shift-drag and Ctrl V stay with the map's own input and are rows only. M, G, N, P and `[` moved from the map and the rail into the table. `Ctrl C` copies the pointer's coordinates, which the spec's menu named and no key did.
- 2026-12-04: matching is `commands::score` and `ranked`: every typed word must be in the name or the entry's other words (ids, a few synonyms for Actions); a whole word counts 3, its start 2, inside it 1, doubled in the name with one more for its first word. Each group keeps its best six; groups are ordered by their best score, ties in the spec's order, so typing a biome's name leads with Find nearest and then Highlight.
- 2026-12-04: the bar is `app/command_bar.rs`, which took the field from `topbar.rs`. The list is an area under the field (520 wide, at most 420 tall), with the map dimmed behind it, drawn from the list's own layer since a layer no area shows isn't drawn. The arrows are consumed before the field sees them. A click outside the field and the list closes it; the narrow window's popover ignores clicks so a click in the list still lands. Recent commands are kept in the settings (`recent_commands`), five at most; a Go to isn't kept. Fold the panel and Keyboard shortcuts are Actions too, after the spec's, since their keys are quicker. Find nearest's targets are Find › Nearest's (`nearest_targets`, factored out of its list).
- 2026-12-04: the right-click menu is the spec's, with the block's biome under its position (the status bar's way, so Biomes at the surface counts). What the click was on comes first, then the block's items. Copy view link left the menu: it's in Share. `Target::structure` is now test-only, since only the Nearest submenus used it.
- 2026-12-04: by eye at 1400 × 900, seed 12345 on 26.3, 1:4, ancient cities and igloos on: `Ctrl K` on an empty bar (Actions, then the examples); "ancient" listing Find nearest › Ancient city, then Hide Ancient city, and Enter finding the nearest from the view's center in Find › Nearest; the right-click menu as the mockup has it, with Plains; Find nearest from here… opening the bar aimed from that block, "igl" and Enter finding from there; `?` opening the list from the table; `[` folding the panel; `G` and `1000 -500` listing Go to. The map dims behind the list.
- 2026-12-04: verification. The tests are `the_command_meant_comes_first`, `a_words_start_counts_more_than_its_middle`, `every_word_must_fit`, `a_group_lists_at_most_its_share`, `recent_keeps_the_latest_first`, `no_two_commands_share_a_key`, `every_command_has_one_row` and `keys_fire_only_in_their_scope` (the table and matching), and `running_a_row_does_it_and_remembers_it`, `a_find_aimed_from_a_block_starts_there` and `the_empty_bar_lists_recent_first` (the bar). The keyboard list and the menu read the table's keys, so they can't differ from it.
