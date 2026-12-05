# m39. First run and Settings

- Status: In progress
- Milestone: [39. Viewer experience](../roadmap/39-viewer-experience.md)
- Started: 2026-12-04
- Completed: —

## Goal

The first-run welcome and Settings as a dialog. Covers findings R1, R2, F5 (cancelling and the forced-open window) and S3 (getting a version from where versions are chosen), and the milestone's first-time walkthrough.

## Approach

[viewer-design.md](../specs/viewer-design.md#first-run-and-settings). The viewer, plus two additions to `spyglass-extract`.

- **Welcome card** (`app/first_run.rs`, replacing `no_bundle` in `saves.rs`): over a quiet background pattern, not a map, since there's no game data to draw one and spyglass ships no image derived from the game. Step 1, **Get a game version**: what happens, the latest release first, **Get 26.3**, whether Java was found, where it's saved (**Change**), and "Already have game data? Choose its folder". The size shown is the server jar's, from the version manifest, not a constant.
- **While it runs**: a progress bar, each step checked as it finishes (download, Java, data generator, saving), **Cancel**, and three things to try when it's ready. When it finishes, the map opens with villages on and a toast saying where structures are chosen (R2).
- **Library: finding Java first.** `spyglass-extract` exposes the Java lookup it does today inside the data generator step, so the card can say "Java 21 found" or how to get it before anything downloads.
- **Library: cancelling.** An extraction takes a stop signal; stopping ends the download or the Java process and removes the partial version folder.
- **Settings dialog** (`app/settings.rs`, from `toolbar.rs`'s window): sections on the left. **Game versions**: get another (checked or not), the versions here with kind, Checked or Not checked, **Remove** (asking first, then deleting its folder), the folder and **Change…**; a version being fetched shows its progress and **Stop**. **Appearance** from [m39-icon-sets](completed/m39-icon-sets.md). **Your markers and seeds**, **Keyboard** from [m39-command-bar](completed/m39-command-bar.md), **About**. The dialog closes whatever is running; progress stays in the version's row and the status bar (F5).
- **The world switcher's** "Get another version…" opens Settings › Game versions (S3).

## Tasks

- [x] `spyglass-extract`: the Java lookup as a public function (`extract::readiness`); a stop signal for an extraction, with cleanup; download progress; Java found before the download.
- [x] The welcome card and its running state; villages on and a toast after.
- [x] The Settings dialog and its sections; removing a version; Stop.
- [x] "Get another version…" from the world switcher.
- [ ] The first-time walkthrough, from no game data to a marked village near spawn, with screenshots, in this plan's notes.
- [ ] The guide: game data and install pages, and troubleshooting for Java, with new screenshots.

## Verification

- Tests: cancelling leaves no partial version folder; removing a version deletes only its folder; the Java lookup on a machine without Java gives the guide's advice.
- `cargo xtask linux-check`: first run on a fresh Ubuntu, with and without Java.
- By eye: the walkthrough, start to finish.

## Durable outputs

- [x] [data-sources.md](../specs/data-sources.md): extraction can be cancelled, and what it cleans up.
- [ ] [viewer-design.md](../specs/viewer-design.md): first run and Settings marked as built, and the spec Stable once every part is.

## Notes

- The extraction now finds Java before it downloads the jar, so the running card's steps go Java, download, data generator, saving.
- Cancel pressed while saving was at first ignored (writing didn't check the signal) and the version was kept; writing now checks it before each file and once more before the rename.
- Settings is no longer held open while a version is fetched (F5): the status bar shows the step with Stop, and Settings shows it with Stop when opened.
- The run-viewer skill's script takes `-Bundles <folder>`, so an empty folder shows the welcome card.
- Settings, checked by eye at 1400 × 900 against the canvas's Settings board: every section; Remove on the version showing (a scratch copy of the bundles), which moved the map to 26.2 with a toast; getting 26.3 back, its row's progress and Stop, Escape leaving the progress in the status bar; the switcher's Get another version… opening Game versions from Keyboard.
- `spyglass::remove_bundle` deletes a folder only if it still holds `bundle.json`, so a stale list can't delete something else.
- egui keeps a popup's last size per id: the switcher's version list came up two rows tall after a version was added, hiding Get another version… below a scrollbar. Its id now includes the version count.
