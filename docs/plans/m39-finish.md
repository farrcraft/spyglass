# m39. Finishing the viewer experience

- Status: In progress
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: —

## Goal

What the earlier plans left, and the milestone's exit criteria checked one by one: **Show** in toasts, **Stop** for the jobs that lack it, the controls' heights and corners, the tests the criteria name, an audit of the 26 findings and of the vocabulary, cold-start timing against the milestone's start, and [viewer-design.md](../specs/viewer-design.md) made Stable. No new screens.

## Approach

[viewer-design.md](../specs/viewer-design.md#feedback) and [its visual system](../specs/viewer-design.md#visual-system). The viewer only; no library changes are expected.

- **Show in toasts.** A toast for a saved file (the map image, or markers and seeds exported) gets **Show**, which opens the file's folder with the file selected where the platform can (`explorer /select,` on Windows, `open -R` on macOS, the folder on Linux). The toast type gains an action beside Undo and Details. A failure to open the folder answers with its own toast.
- **Stop for the other jobs.** Best flower height (`layers_panel.rs`, "Working out the heights…") gets **Stop**, like the area count's: dropping the job keeps the height as it was. Listing the game versions (in Settings and the welcome card) is a short fetch and stays without Stop, as the spec's list of long jobs doesn't name it; it gives up after a timeout with a reason. Every `style::progress` call either can stop or has a comment saying why not.
- **Heights and corners.** The spec's sizes as `style.rs` tokens: controls 32 high, small ones 26; corners 8 for controls, 10 for floating cards, 12 for popovers and dialogs; spacing on a 4-pixel grid. Today `interact_size.y` is 24 and corners are 4 to 12 set one by one (18 places outside `style.rs` set a size or corner), so each moves to a named token. Taller controls take room: each panel and dialog is checked by eye at 1400 × 900 and at the narrowest window, and a panel that no longer fits uses the small height where the spec allows it.
- **Off controls say why: a test.** Clippy already refuses `add_enabled` and `add_enabled_ui`, so every control that can be off goes through `style::add_or` or `style::enabled_or`. A test lists those call sites by scanning the viewer's sources and checks each passes a reason that isn't empty, and that nothing else turns a control off (`set_enabled`, `disable`). The criterion asks for a list, so the test prints it on failure.
- **Every action that answers: tests.** `every_copy_and_export_answers_with_a_toast` covers copies and exports. Add tests for each deletion that answers with Undo (a recent seed, closing a Minecraft world, a marker, a place not done, unpinning) that call the handler, take the toast's Undo and check what came back, and for the two confirmations (forgetting a pinned world, removing a game version).
- **The findings audit.** Each of the 26 findings, checked in the running viewer against the plan that covered it, with the result in this plan's notes. Findings covered only "in part" (H1, L3, L4, L5, D1) get a pass over every panel, not only the ones their plans named. Anything left is fixed here or deferred in the milestone's notes with a reason.
- **The vocabulary audit.** Every user-visible string in `spyglass-viewer` against [the vocabulary](../specs/viewer-design.md#vocabulary): the words to avoid, searched for in the sources; and every setting with one home ("Done", terrain checking).
- **Timing.** `cargo xtask viewer-timing`, every scenario, twice each, at a97ac04 (the milestone's first commit) and at this plan's end, back to back on one machine, since runs vary by about a fifth. A slower scenario is looked into before the milestone closes.

## Tasks

- [x] **Show** in the toasts for saved files; opening the folder per platform; a failure answers.
- [x] **Stop** for best flower height; a reason for each progress without Stop.
- [x] Control heights, corners and spacing as tokens; every hand-set size and corner moved to them; panels checked by eye.
- [x] The test listing every control that can be off and its reason.
- [x] Tests for each deletion's Undo and each confirmation.
- [ ] The findings audit, in the notes; fixes or deferrals.
- [ ] The vocabulary audit; fixes.
- [ ] `cargo xtask viewer-timing` before and after, in the notes.
- [ ] The guide's viewer pages against the viewer; screenshots retaken where the heights changed what they show.
- [ ] The milestone's exit criteria ticked, and the milestone and this plan moved to `completed/`.

## Verification

- Tests: the off-controls list; each deletion's Undo; Show's folder command for each platform (the command built, not run); best height stopped keeps the old height.
- `cargo xtask check`.
- `cargo xtask viewer-timing`: no scenario slower than at a97ac04.
- By eye, with the `run-viewer` skill: every panel, Settings and the welcome card at 1400 × 900 and at the narrowest window; the first-time walkthrough again, since the controls' sizes change.

## Durable outputs

- [ ] [viewer-design.md](../specs/viewer-design.md): Feedback and the visual system marked as built, the "Still to come" lines gone, and the spec's status Stable.
- [ ] The user guide's viewer pages match the viewer.

## Notes

- **Show** is built in `reveal.rs`, which also opens the icon sets folder now. The commands are built apart from running them and tested for each platform; Explorer's `/select,"path"` goes through `raw_arg`, since Explorer reads its own command line.
- **Stop for best height** needed one library call after all: `Stopping::flower_heights`, so Stop ends the work rather than only dropping its answer. Starting best height no longer clears the last answer, so a stopped run leaves the heights that were there.
- **The version list** stays without Stop. `spyglass_extract::manifest` now gives the manifest and version JSON fetches 30 seconds in all ([data-sources.md](../specs/data-sources.md#chain-of-trust)); before, a stalled connection showed the progress line for ever.
- **Heights and corners.** `style.rs` has `CONTROL_HEIGHT` (32) and `SMALL_HEIGHT` (26), and corners `CONTROL_CORNER` 8, `CARD_CORNER` 10, `POPOVER_CORNER` 12, with `INNER_CORNER` 6 for a segment, chip or strip inside a control or card, `SMALL_CORNER` 4 for keycaps, and `ROUND` for pills, switches and bars. `style::button` is a control's height, `style::small_button` the small one (it replaced `.small()`), `style::text_box` and `style::combo_box` a control's height; egui's own controls and rows are small (`interact_size.y`). `style::card()` replaced four panels' own card frames. Item spacing is 8 × 4, menus' margin 8.
- **By eye**, 1400 × 900: Layers, Find, Places, Area, Settings and the welcome card fit. Two fixes from it: the version picker's combo box was shorter than Get beside it (now `style::combo_box`), and two buttons' `min_size(w, 0)` undid their height. At 640 × 400 the legend, stepping left of the map's edge controls, covered the scale bar; it now goes above the bar when they'd meet.
- **Off controls.** `off_controls.rs` lists the 25 calls to `style::add_or` and `style::enabled_or`, each with its reason and, where the reason is a variable, what the `let` before it sets it to; it fails on a reason that's `None` or empty as written, and on `add_enabled`, `add_enabled_ui`, `set_enabled` or `.disable()` anywhere but `enabled_or`, and prints the list when it fails. `enabled_or` already refused an empty reason as it runs. The list turned up "Stopping" in Settings beside "Stopping…" on the welcome card; both are "Stopping…" now.
- **Deletions.** `app/deletions.rs` deletes a marker, marks a place not done, unpins, removes a recent seed and closes a Minecraft world (a save written in the test, read against the fixture bundle), takes each toast's Undo and checks what came back. Forgetting a world with markers and removing a game version draw a frame of their question with nothing clicked and check nothing went; Forget's ask-or-act choice is `ask_to_forget` now, out of the panel's drawing.
