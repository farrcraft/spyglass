# 0085. The viewer's typefaces and line icons

- Status: Accepted
- Date: 2026-12-01
- See also: [0045](0045-viewer-icons-are-svgs.md), [0038](0038-how-release-archives-are-built.md), [0084](0084-map-icon-sets.md)

## Context

The viewer uses egui's built-in fonts: Ubuntu-Light for text and Hack for monospace. The [viewer design](../specs/viewer-design.md#visual-system) sets a type scale (title, heading, body, small, label, mono) in two weights, and asks for numbers (seeds, coordinates, scores) in a monospace face with clear digits and a slashed zero. Ubuntu-Light has one light weight, so headings can only be bolded by egui faking it, and its digits are proportional, so columns of coordinates don't line up.

The design also gives tools and actions (rail items, search, share, settings, copy, close) line icons, distinct from the pixel art of Minecraft things ([ADR 0084](0084-map-icon-sets.md)). Today the viewer has none: those controls are words.

Anything bundled ships in every release archive, which carries the third-party licenses cargo-about collects from crates ([ADR 0038](0038-how-release-archives-are-built.md)). Fonts and icons aren't crates, so cargo-about doesn't see them.

## Decision

We will embed two typefaces in the viewer with `include_bytes!`, from `crates/spyglass-viewer/fonts/`:

- **Inter** 4.1, Regular and SemiBold, static TTFs, for the interface.
- **JetBrains Mono** 2.304, Regular, for numbers.

Both are under the SIL Open Font License 1.1, and their license texts sit beside them. egui doesn't read a variable font's weight axis, so each weight is its own font family. Screens ask for a named text style, never a size or a family.

We will draw the viewer's own line icons, as SVGs in `crates/spyglass-viewer/icons/ui/`, on the 24-unit grid with 2-unit strokes that the structure glyphs use, and draw them with the existing loader ([ADR 0045](0045-viewer-icons-are-svgs.md)).

Release archives gain `FONT-LICENSES.txt`, the two fonts' license texts, beside `THIRD-PARTY-LICENSES.html`.

## Consequences

- One type scale in two real weights, and digits that line up in every table.
- The viewer binary grows by about 1.1 MB, the three font files. The repo holds them as binaries, each under the large-file hook's 1 MB.
- Every glyph outside the fonts' coverage (CJK in a world's name, say) falls back to egui's fonts, which stay installed after ours.
- The icons need no license and match the structure glyphs, but someone has to draw each one; a new control may wait on its icon.
- `cargo xtask dist` checks the font licenses are in every archive. Updating a font means updating its license text too.

## Alternatives considered

- **egui's fonts:** nothing to ship, but one light weight and proportional digits, which the type scale and the tables need.
- **System fonts:** no binary growth, but different on every platform, and egui has no reliable way to find them.
- **Inter's variable font:** one file for every weight, but egui can't use the weight axis.
- **An icon library (Lucide, ISC; Phosphor, MIT, through `egui-phosphor`):** hundreds of icons at once. But a third style beside our structure glyphs, a license to carry for files cargo-about doesn't see (or a new crate), for the 25 or so icons the viewer needs.
