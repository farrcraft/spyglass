# m39. Icon sets

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-02
- Completed: 2026-12-03

## Goal

Map icons from a choice of icon set, as [ADR 0084](../../adr/0084-map-icon-sets.md) decided: Pixel, the default; Classic, today's badges; and sets from the icon sets folder. Every place a structure shows (map, legend, Layers, Find, Places, hover card) draws through the set.

## Approach

All in `spyglass-viewer`; exports are untouched ([ADR 0044](../../adr/0044-the-viewer-draws-its-own-map-icons.md)).

- **The format.** `icon_set.rs` reads an icon set from a list of files (name and bytes), not from the file system, so the reader can be fuzzed: `icon-set.json` (`format` 1, `name`, `author`, `license`, `pixelated`, and the `sets`, `structures` and `features` tables) and the images it names. Limits as the ADR says: 512 icons, 256 KB a file, PNG square 8 to 128 pixels, SVG through `resvg`. Anything outside them is skipped and recorded as a problem, never an error for the whole set.
- **Lookup.** `IconSet::structure(id, set) -> Icon`: the set's `structures` entry, else its `sets` entry, else Pixel's, else a dot in `structure_colour(set)`. Features the same way, ending at today's diamonds.
- **Drawing.** A PNG icon is a texture with nearest filtering, drawn at whole multiples of its size (×2 on the map, ×3 in lists and on hover, ×4 in cards; ×3 on the map at Large). An SVG icon is rasterised at the size drawn, as today. The marker layer draws the states over any icon ([viewer-design.md](../../specs/viewer-design.md#map)): Likely muted in a dashed ring, In your world with a blue corner, Done faded, the hover halo.
- **Pixel.** 23 PNG files at 12 × 12 (21 structure families, the seed and the Minecraft world) and an `icon-set.json`, in `crates/spyglass-viewer/icons/pixel/`, embedded. Original art, drawn for spyglass in a Minecraft-like style: each structure in its own material, a one-pixel dark outline. None of it is traced from the game's textures or another tool.
- **Classic.** Today's SVG badges, as a built-in set whose icons draw the badge in the set's color. Its candidates become a badge in the dashed ring, like every set's.
- **The folder.** `icon-sets/` beside `spyglass-data.json` ([ADR 0048](../../adr/0048-the-viewer-keeps-user-data-in-a-file-of-its-own.md)), read at start and on Reload.
- **The setting.** `icon_set` and `icon_size` in the viewer's settings, Pixel and Normal by default. Chosen in Settings › Appearance, a section added to today's Settings window and moved into the new dialog by [m39-first-run-and-settings](m39-first-run-and-settings.md). Each set shows a preview strip, its author and license, and how many icons it covers ("19 of 21 · 2 use Pixel's"). **Open icon sets folder**, **Reload**.

## Tasks

- [x] Draw the Pixel set's PNG files (24: 22 families, the seed and the world) and write its manifest.
- [x] `icon_set.rs`: the reader, limits, problems, and lookup with fallback.
- [x] Textures for PNG icons with nearest filtering at whole scales; SVG icons through the existing loader.
- [x] Classic as a set.
- [x] Every structure and feature drawing goes through the chosen set: map markers, legend, Layers rows, Places, hover card. Locate results show no icons today; Find's lists get them with [m39-layers-and-find](m39-layers-and-find.md).
- [x] The state overlays (Likely, In your world, Done, hover) drawn over any icon.
- [x] The icon sets folder, Reload, and the Appearance section with previews and coverage.
- [x] The setting, kept with the other settings; Pixel the default.
- [x] A fuzz target, `icon_set`, over the reader ([ADR 0036](../../adr/0036-fuzzing-with-cargo-fuzz.md)), added to `cargo xtask fuzz`.
- [x] A guide page, "Make an icon set": the folder, the manifest, the fallback, the limits, and that spyglass ships only its own sets and a set copied from another tool or the game is for its maker's own use.

## Verification

- Tests: Pixel covers every family Classic covers and every structure set in the 26.3 bundle; the fallback order; a manifest over each limit is read with the right problems; a set with a missing file still loads.
- The fuzz target runs clean for its first hour.
- By eye: the same map in Pixel, Classic, and a test set from the folder; icons crisp at 100%, 125% and 150% display scales.

## Durable outputs

- [x] [viewer-design.md](../../specs/viewer-design.md): the Appearance section and the icon states marked as built.
- [x] The icon set format documented in the guide page, matching the ADR.
- [x] [render.md](../../specs/render.md) still says exports keep their markers.

## Notes

- 2026-12-02: the Pixel art is the design canvas's reviewed 12 × 12 grids, written to PNG unchanged. The canvas has 21 families; the nether fossil, which Classic covers too, is drawn here in the same style (bone arches on soul sand). Its manifest names 20 structure sets, and fortresses and bastions under `structures`, since they share `nether_complexes`. The seed and world pictures are in the folder for the shell plan's world switcher, not in the manifest.
- 2026-12-02: sizes follow the canvas's mockups rather than this plan's first guess: ×2 in lists, the legend and the hover card (24 points), ×3 only for the hovered map marker. ×1 from 1:16 to 1:64, dots past it as before. At 125% display scale ×2.5 rounds down to ×2, so pixels stay whole. The spec's Map section records it.
- 2026-12-02: everything a structure icon draws goes through one painter, so a done marker's fade applies to PNG, SVG and badge alike; SVG pictures are loaded through egui's loader and painted as textures rather than with `Image::paint_at`, which uses the `Ui`'s painter and missed the fade. Likely starts use a muted copy of each PNG (most colour taken out), made with its texture.
- 2026-12-02: the reader is egui-free so the fuzz target compiles it from the viewer's source (`#[path]`), the viewer being a program. It splits its input at `\xff\x00\xff` into the manifest and image files. SVG files are checked with `resvg`'s parser, the version egui_extras already draws with, now a direct dependency of the viewer and the fuzz crate.
- 2026-12-02: the fuzzer's first run ran out of memory in its first minutes, parsing an SVG arc of radius 2 × 10^55: `resvg` (through kurbo) cuts an arc into pieces as many as the sixth root of its radius over the tolerance, here about a billion. The viewer's own drawing would do the same. The reader now refuses SVG files with a number over a million before parsing, and files with filters or patterns after, which the guide page says; only files that pass are ever drawn.
- 2026-12-02: with that fix the fuzzer ran clean for its hour: 904,164 runs, a corpus of 2,045 inputs.
- 2026-12-02: review fixes. The folder reader read every file in a set's folder up front, with a 256 KB stand-in for each one too large (up to 256 MB for a folder of large files), and one unreadable stray file failed the whole set. The reader now asks for files by name (`IconSet::read_with`), so only files the manifest names are read, and a file that's too large or can't be read is that file's problem. Set cards are keyed by their choice, not their name, so two sets with one name don't share an id.
- 2026-12-02: checked by eye (`run-viewer`, seed 12345, 26.3, 1:4): Pixel on the map at 100% (crisp at ×2, enlarged 3×), the Appearance cards, Classic at Large, and a test set from the folder (a PNG for villages, an SVG for ancient cities, a missing igloo file listed as its one problem, "2 of 22 · 20 use Pixel's"), with likely rings on unconfirmed starts. Not yet checked at 125% and 150% display scales. The bundle tests pass on 26.3 and 26.4-snapshot-9.
- 2026-12-03: checked by eye at 120% and 150% (egui's zoom, Ctrl =, which sets points per pixel as a display scale does; 125% isn't one of its steps): Pixel icons crisp on the map and in the legend, ×2 at 120% and ×3 at 150%, as `pixel_side` rounds. `snapped`'s test covers 1.25. Today's toolbar clips at both (Open save under Share, Export past the edge); the shell plan's top bar replaces it.
