# m39. Shell

- Status: Completed
- Milestone: [39. Viewer experience](../../roadmap/39-viewer-experience.md)
- Started: 2026-12-03
- Completed: 2026-12-03

## Goal

The viewer's new frame: the top bar with the world switcher, the rail with a panel that folds away, the status bar, and the map's edges. The panels' contents move over as they are and are redesigned by the next two plans. Covers findings S1, S3, S5, H3, F2, F6 (with the hit card), D4, and the milestone's criterion that the panel folds away.

## Approach

[viewer-design.md](../../specs/viewer-design.md#layout) is the layout. All in `spyglass-viewer`, except removing a recent seed, which is the viewer's own user data.

- **Top bar** (`app/topbar.rs`, replacing `toolbar.rs`): the app name; the world switcher; the notes chip; the dimension switch (`style::segmented`); the command bar's field, which in this plan only goes to coordinates (the go-to box moves here; [m39-command-bar](../m39-command-bar.md) does the rest); Share; the Settings gear.
- **World switcher** (`app/world_switcher.rs`): one popover for what the Seed box, Copy, Random, Version, the Worlds menu and the Open save menu do today. Pinned seeds and recent seeds come from the user data ([user-data.md](../../specs/user-data.md)'s saved and recent worlds: new words, same file). Removing a recent seed is new, in `userdata.rs`. Minecraft worlds list by their level name, with the folder name where two match (D4), launcher, last played, and version. Closing a shown world by changing seed or version answers with a toast and Undo.
- **Share** merges the Share and Export menus. Each item that can't run says why.
- **The notices row goes.** Each line moves: load and seed errors to a card on the map; the unchecked-version warning to the world switcher's version and the status bar; a shown world's warnings to the notes chip, which opens World; receipts already moved to toasts in [m39-foundations](m39-foundations.md); problems reading the user data to a toast with Details and to Settings.
- **Rail and panel** (`app/rail.rs`): Layers, Find, Places, Area, World, Keys. Today's tabs map onto them: Search and Locate both under Find (as two views until [m39-layers-and-find](../m39-layers-and-find.md)), Markers under Places. World is always there, with an empty state. Clicking the selected item or `[` folds the panel; the fold and width are kept in the settings.
- **Map edges**: zoom, then the height slider with Surface (moved from Layers › Biomes, S5; it tells why it's greyed), then center on spawn, shown only in the Overworld. The legend's rows hide and show their structure. The scale bar as today.
- **Loading and blocking errors** (F2): the map keeps its controls and shows a card while a world loads, and a card with the error when it can't draw.
- **Hit card**: close, and Previous and Next for seed hits as well as matches (F6).
- **Status bar**: the pointer's position in the spec's format, chunk, biome; work in progress; terrain checking; "? Shortcuts".

## Tasks

- [x] Top bar and Share.
- [x] A test that calls each copy and export handler and checks it answers with a toast, with an `App` built without eframe's creation context (moved from m39-foundations).
- [x] World switcher, with pinned, recent (removable) and Minecraft worlds by name.
- [x] The notices row's lines re-homed; the row removed.
- [x] Rail and foldable panel, World always present, fold and width kept.
- [x] Map edges: zoom, height slider, spawn (Overworld only), legend toggles.
- [x] Loading card and blocking-error card.
- [x] Hit card: close, Previous, Next.
- [x] Status bar.
- [x] The guide: the viewer page's tour of the window, and every page that names a toolbar control, with new screenshots.

## Verification

- Tests: the fold and width survive a restart; removing a recent seed; every former notices line has a home (one test per kind); the legend toggle changes the structure selection.
- `cargo xtask viewer-timing`: no scenario slower.
- By eye at 1400 × 900 and at the 640 × 400 minimum: nothing clipped, the command bar shrinks to an icon, the panel starts folded.

## Durable outputs

- [x] [viewer-design.md](../../specs/viewer-design.md): layout, top bar and map sections marked as built.
- [x] [user-data.md](../../specs/user-data.md): removing a recent world.

## Notes

- 2026-12-03: the top bar is `app/topbar.rs` (once `toolbar.rs`, which keeps the notices row and the Settings window until their plans move them), and the world switcher `app/world_switcher.rs`. The switcher's popover is open by a flag of the app's, not egui's popup memory: egui keeps one memory popup per window, so the version list, a popup of its own, closed it.
- 2026-12-03: toasts have **Undo** (`toast::Undo`): removing a recent seed puts the whole world back, markers and done places too, and closing a Minecraft world by changing the seed or version opens it again. `UserData::forget` now returns what it dropped and `restore` merges it back.
- 2026-12-03: Share no longer has a box to paste a view link into; pasting one on the map opens it, as the spec says. "View text" is "view link" wherever the viewer says it.
- 2026-12-03: Minecraft worlds list by `level.dat`'s name and version, through a new `LauncherSave::summary()` that reads nothing else. Listing 194 saves took 1.1 s cold and 120 ms warm, so it runs in the background, at start and on each opening, with the last list shown meanwhile. The folder name is added only where two worlds in one launcher match: across launchers, the launcher line tells them apart (one name in several Modrinth profiles is common). "get it" marks a version in `CHECKED` with no bundle here.
- 2026-12-03: every copy, export and import is a method in `app/copy.rs` that the menus call, and `App::with` builds an `App` from an `egui::Context` alone, so `every_copy_and_export_answers_with_a_toast` calls each one. Copy view link with nothing on the map now answers with a failure instead of nothing.
- 2026-12-03: the notices row is gone. Load and seed errors are a card over the map's center ("The map can't load", "That isn't a seed"), over the last seed's map when one was shown. An unchecked version is a line under the switcher's version and "Unchecked version" in the status bar. Reading a world and saving an image are in the status bar's work in progress. A world that can't be read or shown, and a dimension a world can't show, are failure toasts with the reasons as Details; a world that can't be shown also opens World, which has **Close** where the row had Dismiss. Problems reading the user data are a toast at start and a line in Settings; a failure to save it is a toast once per failure and a line in Settings until a save works.
- 2026-12-03: the pinned list's hint says "Name a seed in Markers to pin it" until Places replaces Markers.
- 2026-12-03: the rail is `app/rail.rs`. Which panel is chosen, the fold, the width and whether Find shows Nearest are `PanelSettings`, in the settings; the width is kept only while it's within 280 to 460, so a window too narrow for the panel doesn't shrink the user's choice. Find's three-way switch is in place now: Nearest is today's Locate, and In this seed and Seeds are the search's two modes, whose own switch is gone. The panel's header is its name for now; each panel's actions come with its redesign. A window narrower than 900 at start opens with the panel folded.
- 2026-12-03: **Keys** opens a keyboard list of the keys that work today; [m39-command-bar](../m39-command-bar.md) adds `?` and its new keys. `[` folds when no text field has focus.
- 2026-12-03: at 640 × 400 the rail's items shrink to 44 high so Keys fits, and the brand drops its word below 800 wide, which Share was running into. The run-viewer skill's `start` takes `-Width` and `-Height` for this check.
- 2026-12-03: the map's right edge is one column, top down: zoom as +, the scale, −; the height slider with its y and **Surface** (the old preset: the ground at the view's center); spawn. Underground and Bottom, the other presets, are gone. **At the surface** stays in Layers › Biomes until [m39-layers-and-find](../m39-layers-and-find.md) moves it to Terrain and caves. The slider is 60 to 140 long, shorter as the window is, and the legend moves left of the column where it would cover it (at 640 × 400). A legend row hidden by a click stays, faded, until the selection changes some other way (`LegendHidden` keeps the selection it left to tell).
- 2026-12-03: the loading card says "Loading 26.3 for seed 12345…" while a world loads and while a new one has no tile drawn yet, after a 250 ms grace so a quick load (a cached bundle, a dimension switch) never flashes it. Meanwhile the map keeps zoom, the height slider and the scale bar; spawn waits for the world. The error card takes the loading card's place, and both share one look (`map_card`).
- 2026-12-03: the hit card works out its rank each frame from the list it's from (`Of::Hits` or `Of::Matches`), so a seed opened while the search still runs is ranked among the best so far, and stepping opens a neighbour the same way a click in the list does. Its title is "#1 of 20" for both. **×** clears the opened hit, rings and all; the search's list keeps its results. **Pin** waits for Places.
- 2026-12-03: the status bar is `app/status_bar.rs`, 30 high. Positions are `x 176  y 64  z −176` with a true minus (`block_position`, for the panels' redesigns to reuse); the map's hover card keeps the old format until then. The dimension and version left it (the top bar has both). Terrain checking reads "Terrain checked" or "Terrain not checked" and opens Layers; **? Shortcuts** opens the keyboard list. The right side is laid out first, and below 800 wide the chunk goes and the labels shorten, so at 640 × 400 nothing overlaps.
- 2026-12-03: the guide's viewer page tours the rail and its panel, and every page that named a tab (Search, Locate, Markers, the Area and World tabs) names the panel and Find's views instead. All eight viewer screenshots were retaken with the `run-viewer` skill from their captions; the presets list gained the village one it was missing. Retaking them showed the container and marker windows opening over the top bar and rail, at egui's default spot, so windows over the map now first open inside its top left (`App::window_spot`). Settings and the keyboard list keep their own places until their redesigns.
- 2026-12-03: verification: the tests the plan names exist and pass (fold and width across a restart, a removed world coming back, a card or toast for each former notices line, the legend toggle). `cargo xtask viewer-timing` ran (window full in 0.25 s) but this plan kept no earlier run to compare with. The 640 × 400 check was by eye, with the rail and status bar notes above.
