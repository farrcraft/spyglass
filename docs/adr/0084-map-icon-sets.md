# 0084. Map icon sets: Pixel, Classic and sets from a folder

- Status: Accepted
- Date: 2026-12-01
- See also: [0044](0044-the-viewer-draws-its-own-map-icons.md), [0045](0045-viewer-icons-are-svgs.md), [0048](0048-the-viewer-keeps-user-data-in-a-file-of-its-own.md), [0036](0036-fuzzing-with-cargo-fuzz.md)

## Context

The viewer draws its own map icons ([ADR 0044](0044-the-viewer-draws-its-own-map-icons.md)): a white line pictogram per structure family on a badge in its set's colour, kept as SVGs and drawn by `egui_extras` ([ADR 0045](0045-viewer-icons-are-svgs.md)). A design review of the whole viewer found those badges harder to tell apart at a glance than the pixel-art icons people know from the game and from tools such as Chunkbase. It proposed original pixel art: 12 × 12, each structure in its own material (prismarine for a monument, sculk for an ancient city), with a one-pixel dark outline so it reads on any biome.

People differ on which look they want, and some will want a look we can't ship. A set matching another tool's icons, or made from the game's textures, isn't ours to distribute, but a player may want one on their own machine. Players with data packs and mods also see structures no built-in set knows.

ADR 0045 ruled out PNG sprites as blurry at the display scales egui supports. That holds for vector-style icons. Pixel art is the exception: drawn at whole multiples of its size with nearest-neighbour filtering, a PNG is exact, and an SVG of it would only be a slower way to draw the same squares.

## Decision

We will make the viewer's map icons a choice of icon set, in Settings › Appearance, kept in the viewer's settings:

- **Pixel**, built in and the default: original 12 × 12 pixel art, drawn at ×2 on the map and ×3 in lists and on hover.
- **Classic**, built in: today's SVG badges, unchanged.
- **Sets from a folder**: each set is a folder in `icon-sets/`, beside `spyglass-data.json` ([ADR 0048](0048-the-viewer-keeps-user-data-in-a-file-of-its-own.md)). It holds images and an `icon-set.json` manifest. The manifest gives `format` (1), `name`, `author`, `license`, `pixelated`, and maps game ids to files in three tables: `sets` (structure sets, such as `minecraft:villages`), `structures` (one structure, overriding its set) and `features` (placed features). Any namespace may appear, so data-pack and mod structures can have icons too.

Images are PNG (square, 8 to 128 pixels) or SVG (the paths, lines and circles `resvg` draws, as Classic's are). A `pixelated` set's PNG files are drawn at whole multiples with no smoothing. A structure's icon is the set's entry for the structure, else for its structure set, else Pixel's, else a dot in its set's `structure_colour`. A set supplies one picture per icon. The viewer draws what a marker means over any set's picture: the dashed ring of a likely start, the blue corner of one the user's world has generated, the fade of a done place, and the hover halo.

The Pixel set is itself a set in this format, embedded in the viewer with `include_bytes!`, so the built-in and third-party sets share one loader and its tests. Icon sets stay in the viewer. Exports keep the library's markers, as ADR 0044 decided.

## Consequences

- Each user picks a look, and a set from the folder can fill gaps the built-in sets leave, such as data-pack structures. A set that copies another tool's or the game's art stays on its user's machine: spyglass ships, hosts and links only its own two sets, and the user guide says so.
- The icon sets folder is a new reader of untrusted files. It reads at most 512 icons and 256 KB per file, SVG files only without filters, patterns or numbers over a million (an arc's cost grows with its radius), and skips anything malformed, listing it in Settings, instead of failing. The manifest, PNG and SVG readers join the fuzz targets ([ADR 0036](0036-fuzzing-with-cargo-fuzz.md)).
- The manifest is a format we now keep stable: a change that breaks sets raises `format`, and the viewer keeps reading older formats or says why it can't.
- PNG decoding uses the workspace's `png` 0.18, which the library already uses: the viewer adds it to its dependencies, but no new crate enters the build.
- Every surface that shows a structure (map, legend, Layers list, Find results, Places, hover card) draws through the set, so each needs one icon lookup instead of the badge code. Tests check that Pixel covers every structure family Classic does.
- The viewer and an export now differ in look more than before. ADR 0044 already accepted that difference, and render.md names it.
- Two built-in sets to keep up as structures are added in new game versions, instead of one.

## Alternatives considered

- **Replace Classic with Pixel, no setting:** simpler, but takes away a look some users know, and gives no way to cover mod structures or a personal preference.
- **Built-in sets only:** no untrusted reader to fuzz. But the requests it can't meet (a familiar look, data-pack structures) are the ones a setting is for.
- **Pixel art as SVG `rect`s, keeping ADR 0045's single format:** one loader, but a much larger file per icon, slower to rasterise, and no pixel editor writes it.
- **Pixel art as text grids in Rust:** readable in a diff, but third-party sets would still need image files, leaving two paths for one job.
- **A TOML or RON manifest:** fine formats, but the viewer's other user-made file is JSON, and JSON is what icon makers will most likely know.
- **Icon sets in exports too:** one look everywhere. But [render.md](../specs/render.md) defines exports pixel by pixel and they're tested to be tile-independent. Every set would need pixel-exact placement rules. Left as a future opportunity in the roadmap.
