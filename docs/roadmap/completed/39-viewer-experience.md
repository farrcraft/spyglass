# 39. Viewer experience

- Status: Completed
- Depends on: [13](13-viewer-redesign.md), [32](32-viewer-polish.md)
- Plans, in order: [m39-foundations](../../plans/completed/m39-foundations.md) (done), [m39-icon-sets](../../plans/completed/m39-icon-sets.md) (done), [m39-shell](../../plans/completed/m39-shell.md) (done), [m39-layers-and-find](../../plans/completed/m39-layers-and-find.md) (done), [m39-places-area-world](../../plans/completed/m39-places-area-world.md) (done), [m39-command-bar](../../plans/completed/m39-command-bar.md) (done), [m39-first-run-and-settings](../../plans/completed/m39-first-run-and-settings.md) (done), [m39-finish](../../plans/completed/m39-finish.md) (done)

## Goal

The viewer looks good, feels polished, and is easy to understand and use. A first-time user gets game data, finds a village near spawn and marks it without reading a hint. The design is [viewer-design.md](../../specs/viewer-design.md); this milestone builds it.

## Background

A UX review of 0.6.0 walked every surface of the running viewer and read every control and string in its code. It found 26 problems, 7 of them high (H), 14 medium (M) and 5 low (L). Each has an id, used by the plans:

### Where things live

- **S1 (H)** Six panel tabs wrap onto two rows, and the World tab appears and disappears with a save.
- **S2 (H)** Layers is one long scroll of eight sections, and Structures, the most used, is last.
- **S3 (M)** Five toolbar controls (Seed, Random, Worlds, Version, Open save) answer one question, "which world am I looking at?". Worlds and Open save are two doors to it, and the version list can't add a version.
- **S4 (M)** "Done things" (Layers) and "Show done things on the map" (Markers) are one setting in two places. "Confirm with terrain" in Layers and in Search are two settings with one name.
- **S5 (M)** The height slider also drives caves and flowers, but lives under Biomes, and turns off without saying why.

### Hierarchy and polish

- **H1 (H)** Everything is the same size and weight, with grey hint paragraphs under most controls: nine in Layers, the longest four lines.
- **H2 (M)** Main actions look different from tab to tab: Search, Find and Extract are amber; Count, Best height and Export image are plain.
- **H3 (M)** Notices stack in a row under the toolbar and push the layout down. Errors, warnings and receipts are mixed; "Details" works only on hover; "Dismiss" clears some lines and not others.
- **H4 (L)** The same job drawn different ways: Settings is a text label among buttons; three menu styles; "■ Stop" and "Stop".

### Language

- **L1 (H)** "Saved" means a named seed, a structure the user's world has generated, and a Minecraft save.
- **L2 (M)** Six ways to say how sure an answer is: Certain/Candidate, Likely, Possible, Met/Maybe/No, certain/possible percentages, an asterisk.
- **L3 (M)** Internal words reach the user: bundle, jigsaw, carvers, lookup history, /locate gives, reported, Start at index, Skip evaluating.
- **L4 (M)** Raw ids are asked for with no help (`minecraft:diamond`, `#minecraft:is_ocean`) and shown where names belong ("plains").
- **L5 (L)** Six coordinate formats; Centre and center; Clear, Dismiss and Hide for the same act.

### Feedback and safety

- **F1 (H)** Copy seed, Copy coordinates and the hit card's Copy seed say nothing; other copies answer in three different places.
- **F2 (H)** While a world loads, the map is blank: no message and no controls.
- **F3 (M)** Export, and Search when its query section is folded, turn off without a reason.
- **F4 (M)** Delete marker and Forget this world act at once, with no undo.
- **F5 (M)** Long jobs show progress five ways; locate and getting a game version can't be stopped; Settings can't be closed while a version is fetched.
- **F6 (L)** The search hit card can't be closed.

### Discoverability

- **D1 (H)** Finding the nearest anything is only in right-click submenus; the Locate tab has no controls.
- **D2 (M)** Keyboard shortcuts hide in tooltips.
- **D3 (M)** Shift-drag counts a rectangle only in the Area tab, and only shows there.
- **D4 (L)** Open save lists folder names, not world names, and recent seeds can't be removed.

### First run

- **R1 (M)** The first screen leads with a folder choice, not the one action, and doesn't say what will happen.
- **R2 (L)** Once data arrives, nothing orients a new user.

## Scope

Everything in [viewer-design.md](../../specs/viewer-design.md):

- **Foundations**: the visual system (tokens, Inter and JetBrains Mono, one control height, primary/secondary/ghost/danger buttons, switches, pills), line icons for tools, toasts as the one feedback channel, one progress style, and the certainty words and marks.
- **Icon sets** ([ADR 0084](../../adr/0084-map-icon-sets.md)): Pixel as the default, Classic, and sets from a folder.
- **The shell**: the top bar with the world switcher, the rail and foldable panel, the status bar, and the map's edges (zoom, height slider, spawn, a legend that toggles, the loading card).
- **The panels**: Layers reordered, Find (Nearest, In this seed, Seeds), Places, Area and World, with the vocabulary applied.
- **The command bar**, the right-click menu and the keyboard list.
- **First run and Settings**: the welcome card, Settings as a dialog with Game versions and Appearance.
- **The library calls** these need: stopping a locate, completing query ids, finding Java before a download, cancelling an extraction.
- **The user guide**, rewritten where the viewer changed, with new screenshots.

Not in scope:

- What any layer draws, or how answers are computed. No worldgen changes.
- The user data file's format ([user-data.md](../../specs/user-data.md)): new words in the interface, the same file.
- Exports: images keep the library's markers ([ADR 0044](../../adr/0044-the-viewer-draws-its-own-map-icons.md)). Icon sets in exports are under the roadmap's not yet planned work.
- Light theme, translations.

## Exit criteria

- [x] Every finding above is resolved, or deferred in this milestone's notes with a reason.
- [x] A first-time walkthrough, from no game data to a marked village near spawn, needs no hint text, recorded with screenshots in the plan.
- [x] Every copy, export and deletion answers with a toast, and deletions can be undone; a test covers each action that answers.
- [x] Every control that can be off says why; a test lists the viewer's disabled controls and checks each has a reason.
- [x] The vocabulary of [viewer-design.md](../../specs/viewer-design.md#vocabulary) is applied, and no setting has two homes.
- [x] The viewer's cold-start scenarios (`cargo xtask viewer-timing`) are no slower than before the milestone.
- [x] [viewer-design.md](../../specs/viewer-design.md) is Stable, and the user guide's viewer pages match the viewer, with new screenshots.

## Notes

- **Memory in scenario 9**, left as a [follow-up](../README.md#follow-ups): `cargo xtask viewer-timing` scenario 9 peaks at 377 to 435 MB after the milestone, against 353 MB before. Its time to fill and every other scenario's memory are unchanged, and the exit criterion is about speed, so it doesn't hold the milestone; finding what keeps the memory means bisecting dist builds across the milestone's plans.
