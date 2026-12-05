# m39. First run and Settings

- Status: Done
- Milestone: [39. Viewer experience](../../roadmap/completed/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: 2026-12-04

## Goal

The first-run welcome and Settings as a dialog. Covers findings R1, R2, F5 (cancelling and the forced-open window) and S3 (getting a version from where versions are chosen), and the milestone's first-time walkthrough.

## Approach

[viewer-design.md](../../specs/viewer-design.md#first-run-and-settings). The viewer, plus two additions to `spyglass-extract`.

- **Welcome card** (`app/first_run.rs`, replacing `no_bundle` in `saves.rs`): over a quiet background pattern, not a map, since there's no game data to draw one and spyglass ships no image derived from the game. Step 1, **Get a game version**: what happens, the latest release first, **Get 26.3**, whether Java was found, where it's saved (**Change**), and "Already have game data? Choose its folder". The size shown is the server jar's, from the version manifest, not a constant.
- **While it runs**: a progress bar, each step checked as it finishes (download, Java, data generator, saving), **Cancel**, and three things to try when it's ready. When it finishes, the map opens with villages on and a toast saying where structures are chosen (R2).
- **Library: finding Java first.** `spyglass-extract` exposes the Java lookup it does today inside the data generator step, so the card can say "Java 21 found" or how to get it before anything downloads.
- **Library: cancelling.** An extraction takes a stop signal; stopping ends the download or the Java process and removes the partial version folder.
- **Settings dialog** (`app/settings.rs`, from `toolbar.rs`'s window): sections on the left. **Game versions**: get another (checked or not), the versions here with kind, Checked or Not checked, **Remove** (asking first, then deleting its folder), the folder and **Change…**; a version being fetched shows its progress and **Stop**. **Appearance** from [m39-icon-sets](m39-icon-sets.md). **Your markers and seeds**, **Keyboard** from [m39-command-bar](m39-command-bar.md), **About**. The dialog closes whatever is running; progress stays in the version's row and the status bar (F5).
- **The world switcher's** "Get another version…" opens Settings › Game versions (S3).

## Tasks

- [x] `spyglass-extract`: the Java lookup as a public function (`extract::readiness`); a stop signal for an extraction, with cleanup; download progress; Java found before the download.
- [x] The welcome card and its running state; villages on and a toast after.
- [x] The Settings dialog and its sections; removing a version; Stop.
- [x] "Get another version…" from the world switcher.
- [x] The first-time walkthrough, from no game data to a marked village near spawn, with screenshots, in this plan's notes.
- [x] The guide: game data and install pages, and troubleshooting for Java, with new screenshots.

## Verification

- Tests: cancelling leaves no partial version folder; removing a version deletes only its folder; the Java lookup on a machine without Java gives the guide's advice.
- `cargo xtask linux-check`: first run on a fresh Ubuntu, with and without Java.
- By eye: the walkthrough, start to finish.

## Durable outputs

- [x] [data-sources.md](../../specs/data-sources.md): extraction can be cancelled, and what it cleans up.
- [x] [viewer-design.md](../../specs/viewer-design.md): first run and Settings marked as built. The spec becomes Stable with the milestone's exit criteria, not this plan.

## Notes

- The extraction now finds Java before it downloads the jar, so the running card's steps go Java, download, data generator, saving.
- Cancel pressed while saving was at first ignored (writing didn't check the signal) and the version was kept; writing now checks it before each file and once more before the rename.
- Settings is no longer held open while a version is fetched (F5): the status bar shows the step with Stop, and Settings shows it with Stop when opened.
- The run-viewer skill's script takes `-Bundles <folder>`, so an empty folder shows the welcome card.
- Settings, checked by eye at 1400 × 900 against the canvas's Settings board: every section; Remove on the version showing (a scratch copy of the bundles), which moved the map to 26.2 with a toast; getting 26.3 back, its row's progress and Stop, Escape leaving the progress in the status bar; the switcher's Get another version… opening Game versions from Keyboard.
- `spyglass::remove_bundle` deletes a folder only if it still holds `bundle.json`, so a stale list can't delete something else.
- egui keeps a popup's last size per id: the switcher's version list came up two rows tall after a version was added, hiding Get another version… below a scrollbar. Its id now includes the version count.
- The walkthrough, 2026-12-04, by eye at 1400 × 900 with seed 12345 and an empty bundles folder (`-Bundles`). Shots: the welcome card (26.3 picked, Java 25 found, Saved in bundles); Get 26.3, whose card checked Java, then the 62 MB download (from the jar cache, so quick), then ran the data generator for about a minute; the map opening on spawn with 11 villages and the toast "Villages are marked on the map. Choose what's marked in Layers."; a click on the nearest village to spawn (plains, at -148, -828) naming it; right-click › Add a marker, named Home village, Done; Places listing it. Six actions, none needing text beyond the controls' own labels.
- The toast lasts 4 s, so a shot taken after polling for `bundle.json` every 5 s missed it; polling every half second caught it.
- Found on the walkthrough: after the welcome card got 26.3, Settings' picker still offered 26.3 ("on this computer", Get it off), because the card's choice was kept. A version arriving now clears the choice, and the picker chose 26.2, the newest checked release not here.
- A marker added on a structure starts unnamed; naming it after the structure ("Plains village") would save typing. Left for later: the walkthrough doesn't need it.
- The guide's new shots: [viewer-welcome.png](../../guide/src/images/viewer-welcome.png) and [viewer-getting.png](../../guide/src/images/viewer-getting.png) from the walkthrough, and [viewer-settings-versions.png](../../guide/src/images/viewer-settings-versions.png) from the repository's `bundles` folder, so no user folder shows. The install page needed no change: it sends readers to the game data page, which already described the card and Settings.
- viewer-design.md already marks first run and Settings as built. It stays a draft: Show in toasts, Stop for the other jobs and the controls' heights and corners are still to come, which is the milestone's to finish.
- `cargo xtask linux-check`, 2026-12-04, passed in 4.7 min on a fresh Ubuntu: without Java the extractor failed with "no Java 25 runtime found"; with openjdk-25 installed, doctor was ready, Java was found before the jar was fetched, and 26.3 extracted and verified (6518 files) with a clean tree after.
