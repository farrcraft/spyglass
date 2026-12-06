# m39. Foundations

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-01
- Completed: 2026-12-01

## Goal

The pieces every later plan builds with: the visual system, line icons, toasts, one progress style, reasons on every control that's off, and the certainty words and marks. Screens keep their layout in this plan; they take on the new look and feedback. Covers findings H1 (in part), H2, H4, L2, F1, F3 and F5 (progress) of the milestone, and its exit criteria on toasts and on reasons.

## Approach

Governed by [viewer-design.md](../../specs/viewer-design.md#visual-system) and its [feedback](../../specs/viewer-design.md#feedback) section. All in `spyglass-viewer`; no library changes.

- **Tokens.** `style.rs` keeps its role as the only place colors are named ([style.rs](../../../crates/spyglass-viewer/src/style.rs)'s rule), with the spec's values. New names: `TEXT_2`, `TEXT_3`, `LINE_STRONG`, `CERTAIN`, `LIKELY`, `IN_WORLD`. The colors defined outside it today move in: the query editor's id and number colors, the map's hatch and empty colors, the portal, container and pin colors.
- **Type.** Inter (Regular, SemiBold) and JetBrains Mono (Regular), static TTFs embedded with `include_bytes!` from `crates/spyglass-viewer/fonts/`, with their OFL texts. egui doesn't read variable-font weights, so each weight is its own `FontFamily::Name`. Named `TextStyle`s for title, heading, body, small, label and mono, so screens ask for a style, never a size.
- **Line icons.** About 25 tool icons (rail items, search, share, settings, copy, close, chevrons, pin, folder) as SVGs in `crates/spyglass-viewer/icons/ui/`, drawn by the existing loader ([ADR 0045](../../adr/0045-viewer-icons-are-svgs.md)), tinted like today's glyphs.
- **Widgets** in `style.rs`: `button(kind)` for primary, secondary, ghost and danger; `switch`; `segmented` (the dimension switch, Find's modes, Area's choices); `pill`; `info` (an "i" whose hover holds the explanation a hint line gives today); `progress` (a thin bar, a line of what's happening, Stop).
- **Reasons.** `style::enabled_or(ui, Option<Reason>, add)`: disabled with the reason on hover, or beside the control where the spec says so. `Reason` can't be empty. `clippy.toml` disallows `egui::Ui::add_enabled` and `add_enabled_ui` in the viewer, with the helper's one use under `#[expect]`, so every disabled control goes through it ([ADR 0068](../../adr/0068-float-functions-and-more-clippy-lints.md) set up `disallowed-methods`).
- **Toasts.** `app/toast.rs`: a `Toasts` queue of `Toast { text, kind, action }`, where `kind` is done, info or failure, and `action` is Undo (with what to restore), Show (a path) or Details (text). One shows at a time, bottom center over the map, for 4 seconds, 8 with Undo. Every copy and export answers through it (F1), and the receipts of the notices row (export results, copied commands, import and export notes) move to it. Errors that block the map stay in the notices row until [m39-shell](m39-shell.md) gives them the map card.
- **Progress.** Seed search, find in a seed, the area count and best flower height use `style::progress`. Locate and getting a game version gain Stop in later plans; this plan gives them the same look.
- **Certainty.** `Certainty { Certain, Likely, No, InYourWorld }` maps the library's answers (certain starts, candidates, the save's starts, a constraint's best and worst case) to one word and one mark, used in tooltips, the locate table, the hit card and the flower key (L2).
- **Primary actions.** Each panel's one main action uses the primary button (H2): Search, Find, Count, Best height; Extract already does.

## Tasks

- [x] Tokens in `style.rs`, and every color outside it moved in.
- [x] Fonts embedded and named text styles; bold text in real SemiBold.
- [x] Every screen's hand-set sizes (`.size(n)`, 32 of them) switched to the named styles.
- [x] Decide the line icons' source in the ADR below (our own), and add the SVGs.
- [x] Widgets: buttons, switch, toggle row, segmented, paused pill, info, progress.
- [x] `enabled_or` (and `add_or` for one widget); every `add_enabled` moved to it, with a reason; the clippy rule.
- [x] Toasts; every copy, export and import answers through them; the notices row keeps only blocking errors, save notes and user data problems.
- [x] One progress style for search, find, count and best height.
- [x] `Certainty`, and its words and marks everywhere an answer's sureness shows.
- [x] Primary buttons for each panel's main action.
- [x] The guide's viewer pages updated where a word or a control changed, and their screenshots retaken.

## Verification

- Tests: each text token's contrast against its backgrounds (4.5:1, computed); `Certainty` from each library answer; the toast queue (one at a time, newest wins, Undo restores and expires).
- A test that each copy and export action produces a toast, by calling the handlers.
- `cargo clippy` with the new rule passes, so no control is disabled without a reason.
- `cargo xtask viewer-timing`: cold starts no slower (fonts load once).
- By eye, with the `run-viewer` skill: every tab before and after.

## Durable outputs

- [x] ADR: the viewer's typefaces (Inter, JetBrains Mono, embedded, OFL) and line icons (source and license), and how their licenses ship in release archives.
- [x] [viewer-design.md](../../specs/viewer-design.md): the visual system and feedback sections marked as built.
- [x] Release archives carry the fonts' OFL texts beside the other notices.

## Notes

- 2026-12-01: completed. `cargo xtask viewer-timing 1 4`, twice each, before the fonts (a97ac04) and after: the window was covered in 1.4 to 2.3 s and 3.2 to 3.6 s before, 1.7 to 2.0 s and 1.6 to 1.8 s after, with memory unchanged (about 270 MB), so the fonts cost nothing measurable. The one verification left, a test that calls each copy and export handler, needs an `App` built without eframe's creation context and moves to [m39-shell](m39-shell.md) with the top bar rewrite.

- 2026-12-01: guide and spec. The viewer page says copies answer with a message and off controls say why; switches replace "untick" and "the checkbox" (viewer, flower farms); paused layers are tagged "Zoom to 1:N"; Count's Stop is in area statistics. `viewer-search.png` (its card said Maybe and Met) and `viewer-zoom.png` (the paused tag) are retaken; the other six show only the old styling and are retaken with the shell plan's layout. The spec's visual system and feedback sections each open with what's built and what's still to come: the control heights and corners (32 and 26) aren't in this plan's tasks, and are left for the shell plan, which rebuilds the controls they apply to.

- 2026-12-01: certainty in (`certainty.rs`, with tests from each library answer). Certain is a filled dot, Likely a ring (as the map rings likely markers), No a dash, In your world a blue square; the word follows in the label style and its color, with the meaning on hover. It replaces Candidate, Possible, Saved, Met and Maybe in the hover card, container window, locate table and hit card, and the Area tab's `*` on tied biome shares. The flower key and Best height say "12% certain · up to 30%" rather than certain and possible. The CLI keeps its own words (candidate, possibly met); the guide's answers page now says how the viewer's map onto them, and the viewer, area statistics, flower farms and worlds pages use the new words. The legend's certainty key comes with the map edges in the shell plan. Checked by eye: a Likely village's hover card and a locate's table.

- 2026-12-01: one progress style. Find, Count, Best height, a locate, an extraction and getting the list of game versions use `style::progress`, as the seed search did. Find fills its bar by places checked; the others don't know how far they are, so theirs moves. Count's Stop is in its progress line, and Count is off while it runs; Find's and the seed search's Stop stay on their run buttons until Find is rebuilt. The spinners left are short waits in the toolbar, status bar and query editor (loading, exporting, drawing, checking the query), which the shell plan re-homes. Checked by eye on the Area tab.

- 2026-12-01: sizes in. Every hand-set size is gone: text asks for a style (`.small()`, `.heading()`, `style::label` for group and column labels, `style::mark` for Yes, Likely and No), and painters and measurements ask `style::font`. `clippy.toml` disallows `RichText::size` and `FontId`'s constructors, with the type scale's one use under `#[expect]`. Sizes moved to the nearest step: section titles 14.5 to 15, tab names 13.5 to 13, the query editor 13 to 12.5, map labels and the legend 12.5 to 12, small mono 11 and 11.5 to 12.5, and the zoom buttons' + and − 17 to the heading's 15. Checked by eye on the Layers and Search tabs.

- 2026-12-01: reasons in. `style::enabled_or` takes `Option<&str>` rather than a `Reason` type; it debug-asserts the reason isn't blank. All 19 places that turned a control off now say why on hover, among them Export ("Nothing to export until the map draws", F3), Search (the query's own error, so a folded query still explains itself, F3), Previous and Next, Extract, and the layers past their zoom or outside the Overworld. `clippy.toml` disallows `egui::Ui::add_enabled` and `add_enabled_ui`; the helper's one use is under `#[expect]`.

- 2026-12-01: toasts in (`app/toast.rs`), with four tests of the queue. `export_note`, `data_note` and the Area tab's copied note are gone; the seed copies (toolbar, hit card) and Copy coordinates, which said nothing before, now answer too. Coordinates copy as `x ~ z`, ready for `/tp`. Still open: a test that calls each copy handler, which needs an `App` built without eframe's creation context. That split comes with the shell plan's top bar rewrite; until then the handlers were checked by eye.

- 2026-12-01: widgets in. Layer toggles became switch rows (`style::toggle`), all through `zoom::checkbox` or the Layers panel's own rows; structures keep checkboxes. The pill has one tone, paused, until another is needed. The seed search's progress uses `style::progress`; its Stop stays on the run button until Find is rebuilt.

- 2026-12-01: fonts in ([ADR 0085](../../adr/0085-viewer-typefaces-and-line-icons.md)). egui's `RichText::strong` only brightens the color, so bold text goes through `style::strong` and the `Inter SemiBold` family. The 30 line icons are in `icons/ui/`; their Rust names come with the first screen that draws them. Release archives gain `FONT-LICENSES.txt`.

- 2026-12-01: tokens kept today's names where the meaning held (`MUTED` is the spec's Text 2, `GOOD` its Certain, `BORDER` its Line strong) and added `LINE`, `FAINT`, `LIKELY` and `IN_WORLD`, so screens didn't churn. Colors computed from data (biome, structure and marker colors) stay where they're computed; only fixed colors moved, under a "what the map draws" heading in `style.rs`. A test checks every text color's contrast on every background.
