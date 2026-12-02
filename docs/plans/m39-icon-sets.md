# m39. Icon sets

- Status: Draft
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: —
- Completed: —

## Goal

Map icons from a choice of icon set, as [ADR 0084](../adr/0084-map-icon-sets.md) decided: Pixel, the default; Classic, today's badges; and sets from the icon sets folder. Every place a structure shows (map, legend, Layers, Find, Places, hover card) draws through the set.

## Approach

All in `spyglass-viewer`; exports are untouched ([ADR 0044](../adr/0044-the-viewer-draws-its-own-map-icons.md)).

- **The format.** `icon_set.rs` reads an icon set from a list of files (name and bytes), not from the file system, so the reader can be fuzzed: `icon-set.json` (`format` 1, `name`, `author`, `license`, `pixelated`, and the `sets`, `structures` and `features` tables) and the images it names. Limits as the ADR says: 512 icons, 256 KB a file, PNG square 8 to 128 pixels, SVG through `resvg`. Anything outside them is skipped and recorded as a problem, never an error for the whole set.
- **Lookup.** `IconSet::structure(id, set) -> Icon`: the set's `structures` entry, else its `sets` entry, else Pixel's, else a dot in `structure_colour(set)`. Features the same way, ending at today's diamonds.
- **Drawing.** A PNG icon is a texture with nearest filtering, drawn at whole multiples of its size (×2 on the map, ×3 in lists and on hover, ×4 in cards; ×3 on the map at Large). An SVG icon is rasterised at the size drawn, as today. The marker layer draws the states over any icon ([viewer-design.md](../specs/viewer-design.md#map)): Likely muted in a dashed ring, In your world with a blue corner, Done faded, the hover halo.
- **Pixel.** 23 PNG files at 12 × 12 (21 structure families, the seed and the Minecraft world) and an `icon-set.json`, in `crates/spyglass-viewer/icons/pixel/`, embedded. Original art, drawn for spyglass in a Minecraft-like style: each structure in its own material, a one-pixel dark outline. None of it is traced from the game's textures or another tool.
- **Classic.** Today's SVG badges, as a built-in set whose icons draw the badge in the set's color. Its candidates become a badge in the dashed ring, like every set's.
- **The folder.** `icon-sets/` beside `spyglass-data.json` ([ADR 0048](../adr/0048-the-viewer-keeps-user-data-in-a-file-of-its-own.md)), read at start and on Reload.
- **The setting.** `icon_set` and `icon_size` in the viewer's settings, Pixel and Normal by default. Chosen in Settings › Appearance, a section added to today's Settings window and moved into the new dialog by [m39-first-run-and-settings](m39-first-run-and-settings.md). Each set shows a preview strip, its author and license, and how many icons it covers ("19 of 21 · 2 use Pixel's"). **Open icon sets folder**, **Reload**.

## Tasks

- [ ] Draw the Pixel set's 23 PNG files and write its manifest.
- [ ] `icon_set.rs`: the reader, limits, problems, and lookup with fallback.
- [ ] Textures for PNG icons with nearest filtering at whole scales; SVG icons through the existing loader.
- [ ] Classic as a set.
- [ ] Every structure and feature drawing goes through the chosen set: map markers, legend, Layers rows, locate results, Places, hover card.
- [ ] The state overlays (Likely, In your world, Done, hover) drawn over any icon.
- [ ] The icon sets folder, Reload, and the Appearance section with previews and coverage.
- [ ] The setting, kept with the other settings; Pixel the default.
- [ ] A fuzz target, `icon_set`, over the reader ([ADR 0036](../adr/0036-fuzzing-with-cargo-fuzz.md)), added to `cargo xtask fuzz`.
- [ ] A guide page, "Make an icon set": the folder, the manifest, the fallback, the limits, and that spyglass ships only its own sets and a set copied from another tool or the game is for its maker's own use.

## Verification

- Tests: Pixel covers every family Classic covers and every structure set in the 26.3 bundle; the fallback order; a manifest over each limit is read with the right problems; a set with a missing file still loads.
- The fuzz target runs clean for its first hour.
- By eye: the same map in Pixel, Classic, and a test set from the folder; icons crisp at 100%, 125% and 150% display scales.

## Durable outputs

- [ ] [viewer-design.md](../specs/viewer-design.md): the Appearance section and the icon states marked as built.
- [ ] The icon set format documented in the guide page, matching the ADR.
- [ ] [render.md](../specs/render.md) still says exports keep their markers.

## Notes
