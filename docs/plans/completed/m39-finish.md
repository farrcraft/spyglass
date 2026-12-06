# m39. Finishing the viewer experience

- Status: Done
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: 2026-12-05

## Goal

What the earlier plans left, and the milestone's exit criteria checked one by one: **Show** in toasts, **Stop** for the jobs that lack it, the controls' heights and corners, the tests the criteria name, an audit of the 26 findings and of the vocabulary, cold-start timing against the milestone's start, and [viewer-design.md](../../specs/viewer-design.md) made Stable. No new screens.

## Approach

[viewer-design.md](../../specs/viewer-design.md#feedback) and [its visual system](../../specs/viewer-design.md#visual-system). The viewer only; no library changes are expected.

- **Show in toasts.** A toast for a saved file (the map image, or markers and seeds exported) gets **Show**, which opens the file's folder with the file selected where the platform can (`explorer /select,` on Windows, `open -R` on macOS, the folder on Linux). The toast type gains an action beside Undo and Details. A failure to open the folder answers with its own toast.
- **Stop for the other jobs.** Best flower height (`layers_panel.rs`, "Working out the heights…") gets **Stop**, like the area count's: dropping the job keeps the height as it was. Listing the game versions (in Settings and the welcome card) is a short fetch and stays without Stop, as the spec's list of long jobs doesn't name it; it gives up after a timeout with a reason. Every `style::progress` call either can stop or has a comment saying why not.
- **Heights and corners.** The spec's sizes as `style.rs` tokens: controls 32 high, small ones 26; corners 8 for controls, 10 for floating cards, 12 for popovers and dialogs; spacing on a 4-pixel grid. Today `interact_size.y` is 24 and corners are 4 to 12 set one by one (18 places outside `style.rs` set a size or corner), so each moves to a named token. Taller controls take room: each panel and dialog is checked by eye at 1400 × 900 and at the narrowest window, and a panel that no longer fits uses the small height where the spec allows it.
- **Off controls say why: a test.** Clippy already refuses `add_enabled` and `add_enabled_ui`, so every control that can be off goes through `style::add_or` or `style::enabled_or`. A test lists those call sites by scanning the viewer's sources and checks each passes a reason that isn't empty, and that nothing else turns a control off (`set_enabled`, `disable`). The criterion asks for a list, so the test prints it on failure.
- **Every action that answers: tests.** `every_copy_and_export_answers_with_a_toast` covers copies and exports. Add tests for each deletion that answers with Undo (a recent seed, closing a Minecraft world, a marker, a place not done, unpinning) that call the handler, take the toast's Undo and check what came back, and for the two confirmations (forgetting a pinned world, removing a game version).
- **The findings audit.** Each of the 26 findings, checked in the running viewer against the plan that covered it, with the result in this plan's notes. Findings covered only "in part" (H1, L3, L4, L5, D1) get a pass over every panel, not only the ones their plans named. Anything left is fixed here or deferred in the milestone's notes with a reason.
- **The vocabulary audit.** Every user-visible string in `spyglass-viewer` against [the vocabulary](../../specs/viewer-design.md#vocabulary): the words to avoid, searched for in the sources; and every setting with one home ("Done", terrain checking).
- **Timing.** `cargo xtask viewer-timing`, every scenario, twice each, at a97ac04 (the milestone's first commit) and at this plan's end, back to back on one machine, since runs vary by about a fifth. A slower scenario is looked into before the milestone closes.

## Tasks

- [x] **Show** in the toasts for saved files; opening the folder per platform; a failure answers.
- [x] **Stop** for best flower height; a reason for each progress without Stop.
- [x] Control heights, corners and spacing as tokens; every hand-set size and corner moved to them; panels checked by eye.
- [x] The test listing every control that can be off and its reason.
- [x] Tests for each deletion's Undo and each confirmation.
- [x] The findings audit, in the notes; fixes or deferrals.
- [x] The vocabulary audit; fixes.
- [x] `cargo xtask viewer-timing` before and after, in the notes.
- [x] The guide's viewer pages against the viewer; screenshots retaken where the heights changed what they show.
- [x] The milestone's exit criteria ticked, and the milestone and this plan moved to `completed/`.

## Verification

- Tests: the off-controls list; each deletion's Undo; Show's folder command for each platform (the command built, not run); best height stopped keeps the old height.
- `cargo xtask check`.
- `cargo xtask viewer-timing`: no scenario slower than at a97ac04.
- By eye, with the `run-viewer` skill: every panel, Settings and the welcome card at 1400 × 900 and at the narrowest window; the first-time walkthrough again, since the controls' sizes change.

## Durable outputs

- [x] [viewer-design.md](../../specs/viewer-design.md): Feedback and the visual system marked as built, the "Still to come" lines gone, and the spec's status Stable.
- [x] The user guide's viewer pages match the viewer.

## Notes

- **Show** is built in `reveal.rs`, which also opens the icon sets folder now. The commands are built apart from running them and tested for each platform; Explorer's `/select,"path"` goes through `raw_arg`, since Explorer reads its own command line.
- **Stop for best height** needed one library call after all: `Stopping::flower_heights`, so Stop ends the work rather than only dropping its answer. Starting best height no longer clears the last answer, so a stopped run leaves the heights that were there.
- **The version list** stays without Stop. `spyglass_extract::manifest` now gives the manifest and version JSON fetches 30 seconds in all ([data-sources.md](../../specs/data-sources.md#chain-of-trust)); before, a stalled connection showed the progress line for ever.
- **Heights and corners.** `style.rs` has `CONTROL_HEIGHT` (32) and `SMALL_HEIGHT` (26), and corners `CONTROL_CORNER` 8, `CARD_CORNER` 10, `POPOVER_CORNER` 12, with `INNER_CORNER` 6 for a segment, chip or strip inside a control or card, `SMALL_CORNER` 4 for keycaps, and `ROUND` for pills, switches and bars. `style::button` is a control's height, `style::small_button` the small one (it replaced `.small()`), `style::text_box` and `style::combo_box` a control's height; egui's own controls and rows are small (`interact_size.y`). `style::card()` replaced four panels' own card frames. Item spacing is 8 × 4, menus' margin 8.
- **By eye**, 1400 × 900: Layers, Find, Places, Area, Settings and the welcome card fit. Two fixes from it: the version picker's combo box was shorter than Get beside it (now `style::combo_box`), and two buttons' `min_size(w, 0)` undid their height. At 640 × 400 the legend, stepping left of the map's edge controls, covered the scale bar; it now goes above the bar when they'd meet.
- **Off controls.** `off_controls.rs` lists the 25 calls to `style::add_or` and `style::enabled_or`, each with its reason and, where the reason is a variable, what the `let` before it sets it to; it fails on a reason that's `None` or empty as written, and on `add_enabled`, `add_enabled_ui`, `set_enabled` or `.disable()` anywhere but `enabled_or`, and prints the list when it fails. `enabled_or` already refused an empty reason as it runs. The list turned up "Stopping" in Settings beside "Stopping…" on the welcome card; both are "Stopping…" now.
- **Deletions.** `app/deletions.rs` deletes a marker, marks a place not done, unpins, removes a recent seed and closes a Minecraft world (a save written in the test, read against the fixture bundle), takes each toast's Undo and checks what came back. Forgetting a world with markers and removing a game version draw a frame of their question with nothing clicked and check nothing went; Forget's ask-or-act choice is `ask_to_forget` now, out of the panel's drawing.
- **Vocabulary.** The words to avoid, searched for in every string in `spyglass-viewer`. Fixed: "save" and "Open save…" where a Minecraft world was meant (a world that moved, Export's reason, reading failures, the World panel's tally, a portal's name, now "portal #1 in your world"); the map's tooltips, the hit card's match and the container window gave positions as `352, -144` or `352 64 -144`, and now use the status bar's `x 352  z −144`; a structure's tooltip said "unless confirmed" (now "checked with terrain"), a feature's "neighbours"; a biome share's hover said "one of the candidates"; the toast's × said "Dismiss" and the portal card's said "Hide", where every other card's × says "Close". Kept: "Saved" and the file's path in an export's toast (a file saved, not the old sense); "bundle" in the command bar's search words for Get a game version, which help it be found; the link's and the CLI's own words in exported commands (`--centre`, `confirm`). One home each: Done is a switch in Layers (Places lists what's done), terrain checking is Layers' switch, which Seeds follows unless its own checkbox differs, as the spec says.
- **Timing.** `cargo xtask viewer-timing`, 26.3, seed 0, at a97ac04 and at this plan's end (the vocabulary fixes in the tree), alternating, on one machine. Seconds to a full window, before | after:

  | Scenario                          | a97ac04                                                              | end                                                                  |
  | --------------------------------- | -------------------------------------------------------------------- | -------------------------------------------------------------------- |
  | 1. 1:4, biomes at y 64            | 0.23, 0.25                                                           | 0.25, 0.23                                                           |
  | 2. 1:4, surface biomes            | 8.89, 9.89                                                           | 8.54, 8.55                                                           |
  | 3. 2, relief, swamp huts checked  | 8.06, 8.80                                                           | 8.82, 8.57                                                           |
  | 4. 1:16, villages                 | 0.25, 0.25                                                           | 0.26, 0.26                                                           |
  | 5. 2 while a search runs          | 16.5, 30.5                                                           | 33.7, 28.5                                                           |
  | 6. 1:2, every feature             | not full in 180 s, both                                              | not full in 180 s, both                                              |
  | 7. 1:1 surface and relief; to 1:4 | 2.22 + 7.47, 2.38 + 7.77, then 2.07 + 7.71, 2.05 + 7.76, 2.10 + 6.72 | 2.46 + 9.94, 2.11 + 8.98, then 2.00 + 7.76, 2.02 + 7.82, 2.03 + 7.82 |
  | 8. underground at y 0; to 1:1     | 16.25 + 2.07, 16.26 + 2.05                                           | 17.00 + 2.05, 14.92 + 1.99                                           |
  | 9. 1:2, every feature; out to 1:8 | 0.25, 0.23, 0.25, 0.23, 0.22                                         | 0.26, 0.27, 0.21, 0.23, 0.25                                         |

  None is slower. Scenario 7's zoom out looked slower in the first two runs, so 7 and 9 ran three more times each, alternating: the same. Scenario 5 varies with the search beside it, as before. Scenario 6 isn't full within 180 s before or after, so it says nothing about this milestone. Memory is the same but for scenario 9, whose peak was 353 MB in all five runs before and 377 to 435 MB after. The time to fill is unchanged, and the peak tracks how much feature work ran before the zoom stopped it (435 MB with 2.4 s of feature jobs, 380 MB with 0.8 s); what keeps it isn't found yet.

- **Findings audit.** Each finding, in the running viewer (`run-viewer`, seed 12345, 26.3, 1400 × 900 and 640 × 400) unless it says otherwise. Every one is resolved; none is deferred.
  - **S1** (shell): five rail items, the same with or without a Minecraft world. **S2** (layers-and-find): Structures first, the other sections folded with their summaries. **S3** (shell, first-run): the switcher holds the seed, Random, the version, pinned and recent seeds and Minecraft worlds; Settings gets versions. **S4** (layers-and-find, places-area-world): one Done switch in Layers, one terrain checking setting (see Vocabulary). **S5** (shell): the height slider is on the map's edge.
  - **H1** (foundations, layers-and-find, places-area-world; this pass over every panel): no grey paragraphs under controls in Layers, Find, Places, Area or Settings; what's left is an empty state's one line or a primary button's one line on what it does, and the rest is behind "i". **H2** (foundations): Search seeds, Find, Find nearest, Count and Get it are the one primary button each. **H3** (shell): one toast, bottom center, with its ×. **H4** (foundations): one menu style, Stop everywhere, Settings a button.
  - **L1** (places-area-world): pinned seed, recent, Minecraft world, In your world. **L2** (foundations): Certain, Likely and No; an area count's tie hover said "candidates" (fixed). **L3** (layers-and-find; this pass): none of bundle, jigsaw, carvers, lookup history, reported, Start at index or Skip evaluating is shown; the `/locate` line is "Minecraft's /locate gives x … z, n blocks away", as the spec words it. **L4** (layers-and-find, places-area-world; this pass): names in Layers, Find's lists, Area's bars, the legend and the tooltips, ids in what's typed and as the muted line under a tooltip's name. **L5** (places-area-world; this pass): positions were still `352, -144` in the hit card's match and a marker's tooltip, `352 64 -144` in a feature's and container's tooltips and the container window, and `-824 -368` in a portal's link area card; all are the status bar's `x 352  z −144` now. The × that says "Close" everywhere also closes toasts and the link area card.
  - **F1** (foundations): Copy coordinates answers "Copied -824 ~ -368". **F2** (shell): a new seed keeps the old map until its tiles arrive, with "Drawing, n tiles left"; opening a Minecraft world shows the loading card (its plan's check; not repeated here). **F3** (foundations): the off-controls test. **F4** (places-area-world): the deletions' tests. **F5** (foundations, layers-and-find, first-run, this plan): one progress style; Stop on every long job; the version list's fetch gives up after 30 s. **F6** (shell): the hit card's ×.
  - **D1** (layers-and-find, command-bar): Find › Nearest, the command bar's Find nearest ("Village · structure · from the view's center") and the right-click menu's Find nearest from here…. **D2** (command-bar): the keyboard list from Keys, `?` or the status bar; it didn't close on Esc, as Settings and the command bar do (fixed). **D3** (places-area-world): Shift-drag counts anywhere, and the keyboard list says so. **D4** (shell): the switcher lists worlds by name, with how long ago they were played, and a recent seed's × removes it.
  - **R1**, **R2** (first-run-and-settings): its plan's walkthrough, with screenshots; not repeated here.
  - Found on the way: Settings' picker and the welcome card called 26.4-rc-1 a snapshot, where the list of versions on this computer calls it a pre-release; all three use one word for a version's kind now.
- **The guide.** Its viewer pages, read against the viewer's strings. Fixed: Loot is **Layers › Features and loot**, not a section of its own; World and Nether portals said "save" where a Minecraft world is meant; Nether portals named the right-click item **Add a portal here**, which is **Add a Nether portal**. Every viewer screenshot is retaken from its caption at 1400 × 900, all 13, since the controls' heights moved everything in the panels: the map's look, the counts and the answers are as before. Area's rectangle came out at -808, -732 to 1328, 1340 (a Shift-drag starts a few pixels in), so its caption says so, with Forest at 11.0%; Nearest's caption gives positions as the viewer does now.
- **By eye while retaking them**: in Seeds' options, the seeds box was a control's height among drag values a small one high, and so was Layers' **Ring those holding** in its row; both use a new `style::small_text_box` now, as do the **Only seeds from** boxes. The panel header's **+ Marker** and **Command** were `.small()` buttons with an icon and nothing setting their height, under the small one; they're the small height now. Still as before: Layers › Overlays in the Nether cuts **Open a Minecraft world** short beside the Generated chunks row's "i".
- **The changelog** had no entry for the redesign itself, only for the library calls and this plan's changes; it has one now, under Unreleased.
