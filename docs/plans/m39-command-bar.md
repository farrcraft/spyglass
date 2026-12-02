# m39. Command bar

- Status: Draft
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: —
- Completed: —

## Goal

The command bar (`Ctrl K`), the regrouped right-click menu, and the keyboard list: everything the viewer can do, findable by typing, with every shortcut shown where it applies. Covers findings D1 (finishing it) and D2.

## Approach

[viewer-design.md](../specs/viewer-design.md#command-bar), [the map's right-click menu](../specs/viewer-design.md#map) and [Keyboard](../specs/viewer-design.md#keyboard). All in `spyglass-viewer`.

- **One table of commands** (`app/commands.rs`): each command has a name, a group (Go to, Find nearest, Layers, Actions, Seed search examples), an optional key, whether it needs the pointer, and what it does. The command bar, the right-click menu, the keyboard list and tooltips all read it, so a key is defined once and shown everywhere it applies.
- **Sources.** Go to parses `x z` and `x y z` (today's go-to parser). Find nearest lists Find › Nearest's targets and runs there. Layers lists structures, biomes to highlight and layers. Actions include copy seed, copy view link, get a game version, open a Minecraft world, Settings. Examples are the In this seed presets.
- **Matching**: words in any order, the start of a word scoring higher than the middle, recent commands first on an empty bar. Our own code; no dependency for a few hundred items.
- **The bar**: grows into a list under itself, groups with headings, arrows and Enter, Esc. The right-click menu's **Find nearest from here…** opens it aimed from that block.
- **Right-click menu**: the spec's groups, each item with its key; the three Nearest submenus go.
- **Keys**: `F` (find nearest from the pointer) and `D` (mark done) are new; `[` folds the panel; `?` and the rail's Keys open the list. No key fires while a text field has focus.

## Tasks

- [ ] The command table, with every action that has a key today.
- [ ] Matching, with tests.
- [ ] The command bar's list, groups, keys and aiming from a block.
- [ ] The right-click menu regrouped, with keys; the Nearest submenus removed.
- [ ] `F`, `D`, `[` and `?`; the keyboard list.
- [ ] The guide: a keyboard page, and the viewer page's section on finding things.

## Verification

- Tests: matching ranks the expected command first for a set of typed strings; every key in the table is handled, and no two commands share a key in the same context; the keyboard list and the menu show the table's keys.
- By eye: locating an ancient city by typing only; every menu item's key shown.

## Durable outputs

- [ ] [viewer-design.md](../specs/viewer-design.md): command bar, menu and keyboard marked as built.

## Notes
