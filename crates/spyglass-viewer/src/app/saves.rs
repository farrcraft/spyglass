//! World saves and bundles: reading a save, showing it, and the screen shown until there's a
//! bundle.

use super::*;
use spyglass::LevelSummary;

impl App {
    /// Reads a save in the background, and the report of what spyglass read from it, which
    /// opens its packs in every dimension, then shows it.
    pub(super) fn open_save(&mut self, ctx: &egui::Context, dir: PathBuf) {
        let bundles = self.settings.bundles.clone();
        self.unshown_save = None;
        self.inspecting = Some(Pending::spawn(ctx, move || {
            let report =
                spyglass::inspect_save(&dir, &bundles, Scan::Chunks).map_err(|e| e.to_string())?;
            let details = report.details();
            Ok((report, details))
        }));
    }

    /// Shows an inspected save: its world and seed, in its player's dimension if spyglass
    /// answers there (otherwise the Overworld), centred on its player or else its spawn.
    pub(super) fn show_save(
        &mut self,
        ctx: &egui::Context,
        report: SaveReport,
        details: SaveDetails,
    ) {
        let save = &report.save;
        let dimension = save
            .player
            .as_ref()
            .and_then(spyglass::SaveLocation::dimension_kind)
            .filter(|&d| details.answerable_in(d))
            .unwrap_or(Dimension::Overworld);
        let answerable = details.answerable_in(dimension);
        let bundle = match report.bundle.clone().filter(|_| answerable) {
            Some(bundle) => bundle,
            None => {
                let reasons: Vec<String> = details
                    .warnings
                    .iter()
                    .filter(|w| w.blocks(dimension))
                    .map(ToString::to_string)
                    .collect();
                let toast =
                    toast::Toast::failure(format!("spyglass can't show {}", report.save.name))
                        .with_details(format!(
                            "{}

World says what spyglass read from it.",
                            reasons.join(
                                "
"
                            )
                        ));
                self.toast(ctx, toast);
                // The World tab still says what spyglass read, and why it can't answer.
                self.unshown_save = Some((report, details));
                self.open_world_details();
                return;
            }
        };
        if dimension != self.settings.dimension() {
            self.set_dimension(dimension);
            self.world = None;
            self.shown = None;
        }
        let save = &report.save;
        let here = |l: &&spyglass::SaveLocation| l.dimension_kind() == Some(dimension);
        if let Some(place) = save
            .player
            .as_ref()
            .filter(here)
            .or(save.spawn.as_ref().filter(here))
        {
            let [x, _, z] = place.block();
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        }
        self.settings.seed = save.seed.to_string();
        self.save = Some(report);
        self.save_details = Some(details);
        self.unshown_save = None;
        self.found = None;
        self.open(ctx, &bundle);
        // If that world is already loaded, the load finishes at once and applies the seed.
    }

    pub(super) fn choose_bundles(&mut self, ctx: &egui::Context) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.settings.bundles)
            .pick_folder()
        {
            self.set_bundles(ctx, dir);
        }
    }

    /// The screen shown until there's a bundle to read.
    pub(super) fn no_bundle(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width().min(560.0);
        let margin = (ui.available_width() - width) / 2.0;
        ui.add_space(ui.available_height() / 5.0);
        ui.horizontal(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_width(width);
                self.no_bundle_text(ui);
            });
        });
    }

    pub(super) fn no_bundle_text(&mut self, ui: &mut egui::Ui) {
        ui.heading("No game data yet");
        ui.add_space(8.0);
        ui.label(
            "spyglass reads world generation data from your own copy of the game's server, one \
             folder (a bundle) per game version. It can download the server from Mojang and \
             extract a bundle for you. That needs Java.",
        );
        ui.add_space(12.0);
        ui.label(style::strong("Where to keep game data"));
        self.bundles_folder_choice(ui);
        if let Err(e) = &self.bundles {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.add_space(12.0);
        ui.label(style::strong("Game version"));
        self.extract_section(ui);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.weak("Or extract with the spyglass-extract command, then");
            if ui.small_button("Look again").clicked() {
                self.scan(ui.ctx());
            }
        });
    }
}

/// A Minecraft world in a launcher's folder, as the world switcher lists it.
#[derive(Clone)]
pub(super) struct ListedSave {
    /// Which launcher, and its folder.
    pub save: LauncherSave,
    /// When its `level.dat` was last written, in milliseconds since 1970.
    pub played: Option<i64>,
    /// Its name in the game's world list, or its folder's if `level.dat` has none or can't be
    /// read.
    pub name: String,
    /// Its folder's name, when another world in the same launcher has the same name and the
    /// folder's is different.
    pub folder: Option<String>,
    /// The game version it was last played in, if `level.dat` says.
    pub version: Option<String>,
}

impl ListedSave {
    /// What the list shows as its name: the world's, then its folder's where two match.
    pub fn title(&self) -> String {
        match &self.folder {
            Some(folder) => format!("{} \u{2014} {folder}", self.name),
            None => self.name.clone(),
        }
    }
}

/// The Minecraft worlds in the launchers' folders, most recently played first.
pub(super) fn listed_saves() -> Vec<ListedSave> {
    let played = |s: &LauncherSave| {
        let modified = std::fs::metadata(s.dir.join("level.dat"))
            .and_then(|m| m.modified())
            .ok()?;
        let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
        i64::try_from(since.as_millis()).ok()
    };
    let saves = spyglass::launcher_saves()
        .into_iter()
        .map(|save| {
            let summary = save.summary().unwrap_or_default();
            (played(&save), summary, save)
        })
        .collect();
    named(saves)
}

/// The saves with their names, the folder's where the game's is missing, and the folder's
/// too where two in one launcher match; most recently played first.
fn named(saves: Vec<(Option<i64>, LevelSummary, LauncherSave)>) -> Vec<ListedSave> {
    let folder = |save: &LauncherSave| {
        save.dir
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut listed: Vec<ListedSave> = saves
        .into_iter()
        .map(|(played, summary, save)| ListedSave {
            played,
            name: if summary.name.trim().is_empty() {
                folder(&save)
            } else {
                summary.name
            },
            folder: None,
            version: summary.version_name,
            save,
        })
        .collect();
    // Two worlds in different launchers are told apart by the launcher, on the line below.
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    for save in &listed {
        *counts
            .entry((save.save.launcher.clone(), save.name.clone()))
            .or_default() += 1;
    }
    for save in &mut listed {
        let folder = folder(&save.save);
        if counts[&(save.save.launcher.clone(), save.name.clone())] > 1 && folder != save.name {
            save.folder = Some(folder);
        }
    }
    listed.sort_by_key(|s| std::cmp::Reverse(s.played));
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(
        played: i64,
        launcher: &str,
        name: &str,
        folder: &str,
    ) -> (Option<i64>, LevelSummary, LauncherSave) {
        let summary = LevelSummary {
            name: name.to_string(),
            version_name: Some("26.3".to_string()),
        };
        let save = LauncherSave {
            launcher: launcher.to_string(),
            dir: PathBuf::from("saves").join(folder),
        };
        (Some(played), summary, save)
    }

    #[test]
    fn worlds_are_listed_by_their_own_name_and_folder_where_two_in_a_launcher_match() {
        let listed = named(vec![
            save(1, "Minecraft Launcher", "New World", "New World"),
            save(3, "Minecraft Launcher", "Castle", "castle-2024"),
            save(2, "Minecraft Launcher", "New World", "New World (1)"),
            save(4, "Minecraft Launcher", "", "unnamed"),
            save(0, "Modrinth (Fabric 26.3)", "New World", "New World"),
        ]);
        let titles: Vec<String> = listed.iter().map(ListedSave::title).collect();
        assert_eq!(
            titles,
            [
                "unnamed",
                "Castle",
                "New World \u{2014} New World (1)",
                "New World",
                "New World",
            ]
        );
        assert_eq!(listed[1].version.as_deref(), Some("26.3"));
    }
}
