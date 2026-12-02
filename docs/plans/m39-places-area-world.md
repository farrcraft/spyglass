# m39. Places, Area and World

- Status: Draft
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: —
- Completed: —

## Goal

The remaining panels: Places (pinning, markers, portals, done), Area, and World with its summary first. Covers findings L1, F4, D3, L4 and L5 (in these panels), H1 (World's file-and-field text folded away), and the milestone's criterion that deletions can be undone.

## Approach

[viewer-design.md](../specs/viewer-design.md#places), [Area](../specs/viewer-design.md#area) and [World](../specs/viewer-design.md#world). All in `spyglass-viewer`; the user data file's format doesn't change ([user-data.md](../specs/user-data.md)).

- **Places** (`places_panel.rs`, from `markers_panel.rs`): **This seed** with Pin (naming it) and Unpin, in place of "Name it to keep it in Worlds" (L1); Markers with **+ Marker**; Portals, the Nether portal markers with whether each links; Done. Empty states that invite the next step.
- **Marker editor**: beside the marker on the map rather than a window; the eight colors named on hover; Pin or Nether portal; Done; Delete; Copy `/tp`.
- **Undo.** Deleting a marker, unmarking done and unpinning answer with a toast and Undo, holding what was removed until the toast goes. Forgetting a pinned seed's markers asks first, since it removes many things at once (F4).
- **Area** (`area_panel.rs`): **Count in** (Visible map or Rectangle), **For** (This seed, Pinned, Results), **What to count**, **Detail** (today's step, named by how fine it is), **Count** as the primary button, **Copy command** in the header. Patches are chosen as chips, typed as ids with the query editor's completion and shown as names (L4). Results show names, with biome bars in each biome's color. Shift-drag draws the rectangle from any panel, and the rectangle shows whichever panel is open (D3).
- **World** (`world_panel.rs`): the spec's five parts in order. Today's per-value file and field text moves under "Where each answer comes from", folded. Warnings become short sentences, the serious first. An empty state when no Minecraft world is shown.
- **Coordinates** in these panels use the spec's one format (L5).

## Tasks

- [ ] Places: This seed with Pin and Unpin, Markers, Portals, Done, empty states.
- [ ] Marker editor beside the marker.
- [ ] Undo for deleting a marker, unmarking done and unpinning; a confirmation for forgetting a pinned seed's markers.
- [ ] Area: the new sections, patches as id chips with completion, names in results, biome bars.
- [ ] Shift-drag from any panel; the rectangle shown in all.
- [ ] World: summary first, notes as sentences, details folded, empty state.
- [ ] The guide: your worlds, portals and area statistics pages, with new screenshots.

## Verification

- Tests: Undo restores a deleted marker, an unmarked done place and an unpinned seed exactly, in the user data; the area rectangle persists across panel switches; World's summary for a save with warnings, one without, and one spyglass can't answer.
- The user data file written before and after this plan reads the same in both builds.
- By eye: the first-run walkthrough's last step, marking a village, from Places and from the map.

## Durable outputs

- [ ] [viewer-design.md](../specs/viewer-design.md): Places, Area and World marked as built.
- [ ] [area-statistics.md](../specs/area-statistics.md) unchanged; the guide's words for its options updated.

## Notes
