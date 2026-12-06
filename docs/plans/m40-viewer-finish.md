# m40. Viewer finish

- Status: Draft
- Milestone: [40. Viewer finish](../roadmap/40-viewer-finish.md)
- Started: 2026-12-05
- Completed:

## Goal

Every finding from the 2026-12-05 comparison of the running viewer with its mockups, fixed or closed with a recorded decision: the four problems the user named, the other drifts, the missing pieces and the bugs. Covers all of the milestone's exit criteria.

The evidence for each finding is on the design canvas, page "4 · Shipped vs. mockup" (<https://claude.ai/artifact/4YQHkYFZ7Lu9KSraZ6qviw>): a summary board, a close-ups board for the four named problems (mockup drawn with its own CSS beside 2–3× crops), and one board per screen with numbered pins on the screenshot. The mockups are the "After" boards on page 3; their shared stylesheet, `project/ui.css` on the canvas, holds the exact sizes quoted here.

## Approach

[viewer-design.md](../specs/viewer-design.md), mainly [Visual system](../specs/viewer-design.md#visual-system), [Map](../specs/viewer-design.md#map), [Panels](../specs/viewer-design.md#panels) and [Keyboard](../specs/viewer-design.md#keyboard). The viewer crate only.

Most drifts have one of four causes, so fix the cause in `style.rs` first and the screens follow:

1. **Sizing comes from egui, not the system.** Wherever a control is egui's own (`ui.button`, `egui::Button::new`, `ComboBox`, `Slider`), it takes egui's 26-px height and look. The design's 32-px controls hold only where `style::button`, `style::text_box` and `style::combo_box` are used.
2. **Things fill their row.** A `Frame` placed in a row that centers or justifies its items takes the row's full height, while its label stays top-left. This is behind the keycaps and some of the off-center text.
3. **Hierarchy is heavier than designed.** Section titles, amber kinds text and the amber-tinted command-bar row give the eye more to land on than the mockups do.
4. **Segmented switches hug their labels** instead of spanning the panel.

Where a finding says **Decide**, either match the mockup or keep what shipped and update the spec. Record which in the notes.

Line numbers are as of 83b9db5.

### The four named problems

- **N1. Command bar text sits high.** Placeholder and typed text sit about 4 px above the middle of the 34-px field, so they don't line up with the search icon, which is centered. Cause: the bar's `TextEdit` (`app/command_bar.rs:229`, `Frame::NONE`) has no minimum height and no vertical alignment. Fix: give it `min_size(vec2(0, 32))` and `align(Align2::LEFT_CENTER)` with no vertical margin, as `style::text_box` already does, or build it on `style::text_box` with the frame off. Check the popover form (`command_icon`) too.
- **N2. Keycaps stretch to their row.** In the bar, Ctrl K is 31 px tall where the mockup's is about 18 (11-px text, 1 × 5 px padding), with the text low. In the command list and its footer (Enter, ↑ ↓, Esc), caps are 22–30 px. In the Keyboard sheet they're 24 px, with the letter low and to the left. Cause: `style::kbd` (`style.rs:786`) is a `Frame` around a `Label`. Fix: measure the text, `allocate_exact_size`, and paint the cap: a 1-px line with a 2-px bottom edge (the mockup's `.kbd`), the text centered. Also make the bar's keycap read `commands::keys(Command::Bar)` rather than its own `"Ctrl K"` (see B2).
- **N3. Too little room around button text.** Buttons have 8 px on each side everywhere (`BUTTON_PADDING`, `style.rs:103`). The mockup has 12 for a 32-px button and 9 for a 26-px small one. Buttons made with `egui::Button::new` or `ui.button` are 26 px tall, even beside 32-px fields. Seen on: Open a world… (World), Open icon sets folder and Reload (Appearance), Get it (Game versions, beside a 32-px select), Open a world folder… (world switcher), Command (Area), Pin and + Marker (Places), Pick… (Find › Nearest), Stop (Seeds), Random and Go to player. Fix: set the padding to 12 × 6 and 9 for small buttons; move each plain button onto `style::button` or `small_button` by kind. Add a test that scans the viewer's sources for `egui::Button::new` and `ui.button(` outside `style.rs`, like the test for controls that are off, with a list of allowed exceptions (icon buttons, painted rows).
- **N4. Zoom and height are oversized.** The map's control column is 72 px wide (`EDGE_WIDTH` 62, `map/controls.rs:12`, sized so "Surface" fits) where the mockup's is 40. Zoom is 72 × 80, with 26-px buttons, 15-px glyphs and no rules. The mockup's is 40 × 94: + and − in 36-px cells with 18-px glyphs, and 1:4 in a 22-px cell between two rules. The height control is egui's vertical `Slider`: a hollow white knob wider than its dark rail, "y 64" on top, and the full word Surface. The mockup has a HEIGHT caption, a 150-px, 4-px amber track, a 16-px white knob in a 3-px amber ring, "y 64" under the track, and a 32 × 22 SURF button. When the height is unused, the whole card dims and reads as broken. Spawn is 72 × 36 where the mockup's is 40 × 40. Fix: paint the column at 40 px: zoom as three cells; height as a painted track that keeps the slider's drag, keyboard and hover text, with SURF and "Surface" on hover; spawn at 40 × 40. Keep the slider's shortening in small windows (`HEIGHT_SLIDER`, `EDGE_REST`, `LEGEND_ROOM`), retuned for the new sizes.

### Shared pieces

- **S1. Primary label alignment.** Find nearest and Search seeds are left-aligned, while Area's Count is centered as the mockup has it. Center the label in every full-width primary button.
- **S2. Segmented switches span the panel.** Find's mode switch and Area's Count in and For switches hug their labels. In the mockup (`.tabs2`), the choices share the full width. Add a full-width form of `style::segmented`; the dimension switch in the top bar stays as it is.
- **S3. Section titles. Decide.** Section titles are 15 px SemiBold, sentence case, chevron on the left. The mockup's are 11-px spaced capitals in the muted color, chevron on the right (`.group-head h3`). Shipped, they're the loudest thing in the panel. Either match the mockup, or keep them and lighten the rest; record the choice in the spec.
- **S4. Kinds text.** A family's kinds are amber text ("18 kinds"). The mockup has a neutral pill, and the spec's disclosure reads "2 of 5 kinds" when only some are on. Amber is for selection and the main action. Make it a `style::pill` in the muted color, saying "2 of 5 kinds" when mixed.
- **S5. Command list's chosen row.** It's tinted amber (`ACCENT_SOFT`). The mockup uses the neutral raised gray (`.mi.hl`). Use `RAISED`.

### Map

- **M1. Certainty key under the legend (missing).** The spec says "Under it, the certainty key (Certain, Likely)". The legend ends at World spawn. Add the key row: Certain as a filled dot, Likely as a dashed ring.
- **M2. Footprint square around ancient cities. Decide.** Ancient cities draw a dark square around their icon at 1:4. The mockup shows icons alone. Find what draws it (bounds or the hover ring), then keep it and style it, or drop it.
- **M3. Nearest's pins. Decide.** The pins are amber teardrops with a number. The mockup has dark numbered circles on a stem, with the selected one amber. Matters once results have a selected row (P3).
- **M4. Not captured: check against the mockups.** The hover card, the loading card, the error toast with Details, the Undo toast, the marker editor, the search hit card, and first run while it's getting a version. Screenshot each, compare, and add findings here.

### Panels

- **P1. Find › Nearest picker.** Before a choice, it's a small egui combo ("Choose… ▾"), indented 24 px from the label. After, the icon sits outside the combo. The mockup has a full-width, 36-px select with the icon inside. Use `style::combo_box` at full width with the icon in the selected text, and match the filterable list's width to the field.
- **P2. Find › Nearest From.** "The view's center" is plain text beside Pick…. The mockup shows a field with the crosshair icon and the center's coordinates ("x 0 z 0"), with Pick… beside it at the same height.
- **P3. Find › Nearest results.** A row is a bare rank and uneven columns, with no selected row. The mockup has a four-column grid: numbered badge, `x z`, distance right-aligned, certainty. Clicking a row selects it and tints it, with its pin amber.
- **P4. /locate line.** A plain line with an "i". The mockup sets it in a small card with a terminal icon. Low priority.
- **P5. Seeds results.** Ranks sit about 4 px above the seed's baseline, and seeds are centered in their column. Align rank, seed and score on one baseline, seed left-aligned.
- **P6. Seeds scores of 0. Check.** Mid-search, ranks 10 and below show a score of 0. If these are seeds not yet scored, show a dash or "scoring…". If they truly score 0, say why. Find out which.
- **P7. Rail badge while running.** Find's badge becomes a spinner arc that overlaps the icon. Keep badges in the top-right corner, clear of the icon, as the mockup's are.
- **P8. World switcher.** The PINNED SEEDS heading starts 6 px further right than RECENT and YOUR MINECRAFT WORLDS; give them one left edge. Copy sits outside the seed field, where the mockup puts it inside, at the field's right end.
- **P9. Places.** "+ Marker" has no M keycap; the mockup and spec show `M` on it. Compare the pinned card with the mockup once a seed is pinned (the capture showed the unpinned card).
- **P10. Area.** The hint under Count in is indented 18 px from the label's edge. "Detail" sits about 6 px above its select's text; center them on one line and use a compact 28-px select. "Largest patches of" shows no chosen biome and no **+ Biome** until opened; the mockup shows the chips and **+ Biome** in the row. (The header's **Command** is the spec's choice; leave it.)
- **P11. World.** The seed wraps onto its own line under the world's name and source; keep them on one line by shortening the source or moving the seed to its own row with Copy. The height card shows in the End; hide it where nothing uses the height, rather than dimming it (with N4). The map has no "You were here" marker at the player and no Generated legend; the mockup has both. Check whether they exist and weren't on screen, or are missing.
- **P12. Settings › Game versions.** Get it is 26 px beside a 32-px select (N3). A two-line amber warning sits under the select ("This build of spyglass wasn't checked against…"). The mockup says "not checked" in the option and keeps the card calm. Move the long text behind an "i" or onto one short line.
- **P13. Settings › Appearance.** The chosen set's radio is a bare dot with no ring; use an amber ring around an amber dot, like the mockup's. The icon strips are a flat dark bar, where the mockup shows them over a slice of map. Use a map tile the viewer has drawn, never an image from the game. The "Map icons" heading, the "Make your own icon set" link (to the guide's page) and the "Add an icon set" heading are missing. Open icon sets folder and Reload are tight (N3).
- **P14. First run.** "Saved in empty" names the data folder by its last part. When it's the default folder, say "Saved next to spyglass", as the mockup and spec do; otherwise, show the folder's path on hover.

### Bugs

- **B1. The Keyboard sheet stays open.** It stays open while the world switcher, a panel or a world opens around it, and was seen over the World panel and under the switcher. Opening any other popover, dialog or panel should close it, and Esc should too.
- **B2. Shortcut labels say Ctrl on macOS.** The keys work: `commands::pressed` matches `Modifiers::COMMAND`, which is Cmd on macOS, and copy and paste are the platform's own events. But the labels are fixed text: `commands.rs:101` (Ctrl K), `:107` (Ctrl C), `:114` (Ctrl V), `command_bar.rs:173` (the bar's own "Ctrl K") and `first_run.rs:468` ("Type a name with Ctrl K."). Fix: keep the modifier apart from the key in the table (`Press::Ctrl(Key)` already says which), and build the label at run time, with "⌘K" on macOS and "Ctrl K" elsewhere (egui's `ModifierNames` can format both). Every place that shows keys reads it from the table: the bar, the command list, the right-click menu, the Keyboard sheet, tooltips and first run. The query editor's Ctrl+Space stays Ctrl on every platform, since egui reads Ctrl there. Check, and say so in the sheet if it does.

## Tasks

- [x] N2: `style::kbd` at its own size with a bottom edge; every caller checked (bar, list, footer, sheet, menus, Places).
- [x] N1: the command bar's text centered in the field and the popover form.
- [x] N3: button padding 12 × 6 (9 small); each plain egui button moved onto `style`'s helpers; the source-scanning test with its exceptions.
- [x] S1: primary labels centered in full-width buttons.
- [x] S2: a full-width segmented switch; Find and Area use it.
- [x] S3: decide on section titles; apply; update the spec if they stay.
- [x] S4: kinds as a muted pill, "2 of 5 kinds" when mixed.
- [x] S5: the command list's chosen row in `RAISED`.
- [x] N4: the 40-px map column: painted zoom, painted height track with SURF, 40 × 40 spawn; small-window shortening retuned; height hidden where unused.
- [x] M1: the certainty key under the legend.
- [x] M2: decide on the ancient city square; apply.
- [x] M3: decide on Nearest's pins; apply with P3.
- [x] P1 to P3: Find › Nearest's picker, From field and results grid with a selected row.
- [x] P4: the /locate line as a card.
- [x] P5, P6: Seeds results aligned; the zero scores explained or replaced.
- [x] P7: the rail's running badge clear of the icon.
- [x] P8: the world switcher's headings aligned; Copy inside the seed field.
- [x] P9: M on + Marker; the pinned card compared.
- [x] P10: Area's hint, Detail row and biome chips.
- [x] P11: World's header line, the height card in the End, the player marker and Generated legend.
- [x] P12: Game versions' warning made calm.
- [x] P13: Appearance's radio, strips over a drawn map tile, headings and link.
- [x] P14: first run's "Saved next to spyglass".
- [x] B1: the Keyboard sheet closes when anything else opens, and on Esc.
- [x] B2: shortcut labels per platform from the table; a test; the guide's keyboard page notes ⌘ on macOS.
- [x] M4: screenshot the states not yet captured, compare, add findings, fix.
- [ ] Retake the comparison screenshots on the canvas and the close-ups; record what's left as decisions.
- [x] The guide's screenshots retaken where the viewer's look changed.
- [ ] The milestone's exit criteria ticked; milestone and plan moved to `completed/`.

## Verification

- Tests: no plain egui buttons outside `style.rs` except listed ones; `kbd`'s size doesn't depend on its row (laid out in a tall centered row, it stays at its text's height); shortcut labels are "⌘K" with macOS's modifier names and "Ctrl K" otherwise, and no label in the command table spells out Ctrl; the Keyboard sheet closes when the world switcher or Settings opens.
- By eye, with the `run-viewer` skill, at 1400 × 900 and at the narrowest window: each screen beside its mockup on the canvas, and new 3× crops of the command bar, keycaps, buttons and the map column next to the close-ups board's.
- `cargo xtask check`. `cargo xtask viewer-timing`, to confirm the painted controls cost nothing measurable.
- On macOS, if one is available: the labels say ⌘, and ⌘K, ⌘C and ⌘V work. Otherwise, the test on the label builder.

## Durable outputs

- [x] [viewer-design.md](../specs/viewer-design.md): the map column's sizes in Map; the keycap and button padding in the visual system; the decisions from S3, M2 and M3; Keyboard notes that Ctrl is ⌘ on macOS.
- [x] The user guide's keyboard page: ⌘ on macOS.

## Notes

- 2026-12-05: Guide screenshots retaken with the `run-viewer` skill from each caption's settings: viewer-overworld, -area, -markers, -search, -find, -nether, -zoom, -relief and -loot. The search, Find and loot results came out as before; Area's Shift-drag lands a few blocks off, so its caption now gives the rectangle drawn (-784, -712 to 1324, 1336) and Forest's 10.9%. viewer-welcome was left: a new shot differs from it only in anti-aliasing. viewer-getting wasn't retaken: it needs a real download from Mojang, so whether it still matches is unchecked. Seen while taking them: In this seed's list showed a 0 score on every row, where Seeds shows a dash and drops the column when nothing scores; the user chose to make it match, and it does.
- 2026-12-05: `cargo xtask check` passes. `cargo xtask viewer-timing` runs clean: the window is covered in about 0.1 s and full in about 0.3 s, with textures at 0.3 ms a job, so the painted controls cost nothing visible. Still open for the exit criteria: the canvas's comparison page and close-ups retaken (criteria 1 and 2), and ⌘ confirmed on a real Mac (criterion 3; the label test covers it until then).
- 2026-12-05: Guide screenshots: viewer-nearest and viewer-settings-versions retaken, since their captions described what's gone (the /locate line, the amber warning). The rest still show the earlier styling (button padding, section heads, the map column) and are to be retaken: viewer-overworld, -area, -markers, -search, -find, -nether, -zoom, -relief, -loot, -welcome, -getting.
- 2026-12-05: M4 done. Captured the hover card, the marker editor, the Undo toast, the error toast with Details, and the search hit card; only the toasts have mockups, so the rest were checked against the spec and the design system. Fixed: a marker's hover card drew over its own open editor; the hover card lacked the spec's distance from the view's center and right-click hint, and a chip over the hovered icon repeated its name; the toast's Undo wasn't amber as the mockup's; a lone user-data problem read "Format is missing", with no subject, and now says what was being read. Not captured: the loading card (tiles draw within a second, so it went by), and first run while getting a version, which needs a real download from Mojang; both were checked in code only.
- 2026-12-05: P9 done. The pinned card had Unpin and Forget… stacked at the right and its seed line in the small proportional font (`.small()` replaces mono); both buttons now sit on the name's row, the seed line is mono, and the mockup's help line is under it.
- 2026-12-05: P1 to P4 and M3 done. The picker is a painted field (`style::paint_field`) with the icon inside, opening `Popup::menu` at its width; From is a field with the `center` crosshair, its coordinates alone when the words don't fit. Rows are painted in four columns; the chosen row is kept by its block, so a new find never inherits it, and tints `ACCENT_SOFT`. Pins are dark numbered circles on a stem, amber when chosen; with amber taken by the choice, certainty is the outline, solid or dashed as in the legend's key. The /locate answer is a card with the `command` icon, both icons already drawn and unused.
- 2026-12-05: P5, P6 done. Each seed row is painted: rank, seed and score in one font on one centered line, the seed left-aligned. The zeros are real: a live hit is scored, and 0 is a seed meeting every required line and no preferred one (search spec, Scoring). They show as a dash, said on hover; with no score above 0 the score column and bars go.
- 2026-12-05: P11 done. Neither the player marker nor a Generated legend existed: both are added, the legend's colors from the library (`generated_colours`). The header drops the version when the launcher names it and truncates; the seed already had its row with Copy. The certainty key shows only with structure rows.
- 2026-12-05: P10 done. Help under a control that isn't a checkbox is `style::help`, on the control's edge; `style::hint` keeps the checkbox indent. Selects beside a label are `style::compact_combo_box` (28 px). The patch chips and + Biome always show; adding a biome ticks the box.
- 2026-12-05: P13 done. The strips use the tile at the view's center as last drawn at its own scale, a band from its middle so it isn't stretched; with none drawn yet they keep the dark bar.
- 2026-12-05: M1, P7, P8, P12 done; P9's keycap done (the pinned card still to compare). P14 needed no change: the code already says "next to spyglass" for the default folder and "in your user folder" for that one, with the path on hover; the capture's "in empty" was a test folder named `empty`. Buttons can carry a keycap (`StyledButton::keycap`, a custom atom painted with the keycap's painter). The running badge is a disc where a count's pill goes, the spinner inside it. The unchecked-version note in Settings is an "i" beside Get it; first run keeps its short line.
- 2026-12-05: B1 done. The sheet notes what was open around it when it opened (the panel, Settings, the switcher, the command bar, any menu or popover, the world) and closes when any of that changes; Esc already closed it. Seen closing when the switcher opened.
- 2026-12-05: B2 done. The table's rows hold the key ("K") and whether it's pressed with the command modifier; `Spec::keys` names it with egui's `ModifierNames` for the platform (`cfg!(target_os = "macos")`), so the bar, the list, the right-click menu, the Keyboard sheet, tooltips and first run all say ⌘K on macOS. The query editor's Ctrl+Space turned out to be `Modifiers::COMMAND` too, so it's Cmd+Space on a Mac, not Ctrl as the plan guessed; the guide says so. Not checked on a Mac: none here; the label test covers both platforms.
- 2026-12-05: N4 done. The column is painted: zoom's cells, the height track (drag and click; arrow keys and Page Up/Down with focus, which only Tab gives it, so the map's arrow keys keep working after a drag), SURF, spawn at 40 × 40. A caption style (10/650) joined the type scale for HEIGHT. The track runs 40 to 150; the column fits at 640 × 400. The height card is hidden while nothing uses the height, including the End, whose biomes don't vary with y: the viewer asks the library, `World::biomes_vary_with_height` (a small API addition, since the front end needed the answer; a modded End with multi-noise biomes still gets the card).
- 2026-12-05: M2 revisited: the square is the structure-outline feature (footprints of jigsaw structures and mineshafts at 1:4 or closer, in the guide with a screenshot). The user chose to keep it, lighter: a 1-pixel line in the set's color, partly see-through, without the black under it.
- 2026-12-05: S3, M2 and M3 decided with the user: section titles match the mockup (label style, chevron at the right, no body indent); the ancient city's square goes; Nearest's pins become the mockup's dark numbered circles, the selected one amber.
- 2026-12-05: N1 to N3 and S1 to S5 done. Buttons are `style::StyledButton`, which sets egui's padding around one button (egui pads every button from the style's spacing), with icon forms, a full-width form that centers its text (`add_sized`), and `style::menu_button`. Ghost buttons now keep their padding and frame under the pointer. The source test is `plain_buttons.rs`; its exceptions are menu rows, the status bar's text, the warnings chip, a link, an icon-like ×, the results table's seed, the version list's last row, Nearest's picker (until P1) and the map column (until N4). Kinds are `style::pill_button`; the "2 of 5 kinds" text was already there. `ACCENT_SOFT` had no other use and went; P3's selected row may bring it back.
- 2026-12-05: written from the canvas's comparison page and the Cmd/Ctrl check. Screenshots were taken with the dist profile at 83b9db5, seed 12345 on 26.3, and a modded save ("Spyglass test") opened in the End.
