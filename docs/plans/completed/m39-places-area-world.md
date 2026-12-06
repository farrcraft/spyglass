# m39. Places, Area and World

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: 2026-12-04

## Goal

The remaining panels: Places (pinning, markers, portals, done), Area, and World with its summary first. Covers findings L1, F4, D3, L4 and L5 (in these panels), H1 (World's file-and-field text folded away), and the milestone's criterion that deletions can be undone.

## Approach

[viewer-design.md](../../specs/viewer-design.md#places), [Area](../../specs/viewer-design.md#area) and [World](../../specs/viewer-design.md#world). All in `spyglass-viewer`; the user data file's format doesn't change ([user-data.md](../../specs/user-data.md)).

- **Places** (`places_panel.rs`, from `markers_panel.rs`): **This seed** with Pin (naming it) and Unpin, in place of "Name it to keep it in Worlds" (L1); Markers with **+ Marker**; Portals, the Nether portal markers with whether each links; Done. Empty states that invite the next step.
- **Marker editor**: beside the marker on the map rather than a window; the eight colors named on hover; Pin or Nether portal; Done; Delete; Copy `/tp`.
- **Undo.** Deleting a marker, unmarking done and unpinning answer with a toast and Undo, holding what was removed until the toast goes. Forgetting a pinned seed's markers asks first, since it removes many things at once (F4).
- **Area** (`area_panel.rs`): **Count in** (Visible map or Rectangle), **For** (This seed, Pinned, Results), **What to count**, **Detail** (today's step, named by how fine it is), **Count** as the primary button, **Copy command** in the header. Patches are chosen as chips, typed as ids with the query editor's completion and shown as names (L4). Results show names, with biome bars in each biome's color. Shift-drag draws the rectangle from any panel, and the rectangle shows whichever panel is open (D3).
- **World** (`world_panel.rs`): the spec's five parts in order. Today's per-value file and field text moves under "Where each answer comes from", folded. Warnings become short sentences, the serious first. An empty state when no Minecraft world is shown.
- **Coordinates** in these panels use the spec's one format (L5).

## Tasks

- [x] Places: This seed with Pin and Unpin, Markers, Portals, Done, empty states.
- [x] Marker editor beside the marker.
- [x] Undo for deleting a marker, unmarking done and unpinning; a confirmation for forgetting a pinned seed's markers.
- [x] Area: the new sections, patches as id chips with completion, names in results, biome bars.
- [x] Shift-drag from any panel; the rectangle shown in all.
- [x] World: summary first, notes as sentences, details folded, empty state.
- [x] The guide: your worlds, portals and area statistics pages, with new screenshots.

## Verification

- Tests: Undo restores a deleted marker, an unmarked done place and an unpinned seed exactly, in the user data; the area rectangle persists across panel switches; World's summary for a save with warnings, one without, and one spyglass can't answer.
- The user data file written before and after this plan reads the same in both builds.
- By eye: the first-run walkthrough's last step, marking a village, from Places and from the map.

## Durable outputs

- [x] [viewer-design.md](../../specs/viewer-design.md): Places, Area and World marked as built.
- [x] [area-statistics.md](../../specs/area-statistics.md) unchanged; the guide's words for its options updated.

## Notes

- 2026-12-04: Places is `app/places_panel.rs` (was `markers_panel.rs`). At its top a card for the world shown: unpinned, **Pin** and a name box whose hint is the name Pin gives when it's left blank ("Seed 12345", or a Minecraft world's folder name); pinned, its name (edited in place, renaming quietly), **Unpin** and **Forget…**. Markers, Portals and Done are sections (`places.markers`, `places.portals`, `places.done`) of whole-row buttons: a click goes there and, for a marker, opens its editor. Portal markers moved out of Markers into Portals, each with a pill saying whether it links ("Links", "New portal", "Depends", "Too low"), worked out by `group_links`, the one portal's part of what the map's portal layer already did. A Done row's × unmarks it. **+ Marker** is the panel's header action.
- 2026-12-04: Undo holds what was removed in the toast (`toast::Undo::Marker`, `Done`, `Unpin`), keyed by world, so it puts it back even after the world shown changed. A restored marker is the deleted one with a later `modified` (`WorldData::restore_marker`), so a merge with a file written while it was deleted keeps it. Forget asks first, in a modal that counts what goes, unless there's nothing but the name; it has no Undo.
- 2026-12-04: by eye at 1400 × 900, seed 12345 on 26.3 with three markers, a portal marker and a done village: the panel as the mockup has it, × on the village and its Undo, Unpin and its Undo, and Forget's question.
- 2026-12-04: the marker editor is a card beside its marker (`marker_editor`), right of it unless there's no room, kept inside the map and following it as the map moves. It has the mockup's parts: what it is and its position, the name, the eight colors named on hover, Pin or Nether portal (a portal's height, axis, size and **Show its link area**), a Done switch, then **Delete**, **Copy /tp** (`x y z` with a height, else `x ~ z`) and **Done**. Done, Enter in the name, Esc or a click elsewhere on the map closes it; "Go to it" went, since it's beside the marker. By eye: from a Places row, Delete and its Undo, a portal's editor, Copy /tp's toast, and a click on the map closing it.
- 2026-12-04: Area (`area_panel.rs`) is the mockup's: **Count in** (the rectangle kept while the visible map is counted, so switching back doesn't lose it; a Shift-drag picks Rectangle), **For** with counts, **What to count**, **Detail** (Automatic, or a named step from every block to every 256), **Count**, and **Command** in the header. `StatsJob.structures` is now an `Option`, so structures off counts none; the command can't say none and counts every one, a superset. Patches are chips from **+ Biome**, a filter over the dimension's biomes and the game's biome tags (from the completer's vocabulary), rather than the query editor's box: picking from names reads better than typing ids, and ids and `#tags` still narrow it. Results show the largest ten biomes as bars, then **Show all**. By eye at 1400 × 900, seed 12345 on 26.3, 1:8: a rectangle, patches of Ocean, slime chunks, the count, Show all, and Command's toast.
- 2026-12-04: a Shift-drag draws Area's rectangle from any panel (`AreaState::start_drag`, `drag_to`, `end_drag`) and opens Area when it ends, so what was drawn can be counted; the rectangle is drawn on the map whenever it's what Area counts, whichever panel is open. By eye at 1400 × 900, seed 12345 on 26.3, 1:8: a Shift-drag from Places opened Area with the rectangle, and it stayed on the map with Find open.
- 2026-12-04: World (`world_panel.rs`) is the spec's five parts. Each dimension's word comes from `dimension_answer`: **Not answered** when a warning blocks it, **May differ** when one that isn't a note is about it or the whole world, else **Exact**. The mockup showed a modded world as Exact everywhere; it's **May differ** here, since mods can change generation. Notes are `notes`: the viewer's own sentence for each warning (`sentence`), blocking first, then warnings, then notes, with one pack error in several dimensions merged into one sentence (Terralith's world had the same error three times). The rail's badge and the top bar's chip both count these (`App::world_warnings`), so they agree with the panel; the chip used to read `save_details`, which closing a world didn't clear, so it stayed after the world closed. **Close world** in the header (`App::close_world`) shows the seed alone, with the switcher's Undo toast. "This map so far" moved into Where each answer comes from. The fold ids are now `world.packs` and `world.sources`; the old `world.settings` and `world.dimensions` ids in a settings file are ignored.
- 2026-12-04: by eye at 1400 × 900 on 26.3: the empty state; Terralith Test, which spyglass can't show (three Not answered, the merged pack error first, Close); Spyglass test in the End (May differ for the mod pack and mods, Go to player, both folds open); Portal Link Test closed with Close world, the chip and badge gone, and Undo reopening it.
- 2026-12-04: the guide. The viewer page's "Markers and done places" is now "Your places" (links fixed): Pin, Unpin and Forget…, + Marker, the editor beside its marker, Portals' pills, Done's ×, and which removals have Undo. Nether portals says the editor rather than the marker's window, and where Show its link area is. Area and World were updated with their commits. `viewer-markers.png` is retaken with the Places panel and Base's editor open (seed 12345, 26.3, 1:4, its caption's markers); `viewer-area.png` is new, in What's in an area: a Shift-drawn rectangle counted with slime chunks. By eye at 1400 × 900 while taking them: clicking Base's row centered the map and opened its editor, the portal marker read New portal with no Nether portals, and the Shift-drag opened Area with the rectangle. Your own worlds has no screenshot: World needs a save, and a shot of one of ours couldn't be retaken by others.
- 2026-12-04: verification. The tests are `undo_puts_back_a_deleted_marker_an_undone_place_and_a_name` and `a_removed_world_comes_back_whole` (user data), `a_drag_draws_the_rectangle_and_counts_it` and `the_rectangle_counts_only_when_chosen` (Area), and World's `a_world_without_warnings_is_exact_everywhere`, `a_world_with_warnings_says_where_answers_may_differ` and `a_world_spyglass_cant_answer_says_why_first`. The file's format didn't change, so a file from before reads the same; the screenshots' `spyglass-data.json`, written by hand to the spec, loaded as written.
