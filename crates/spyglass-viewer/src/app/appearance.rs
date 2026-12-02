//! Settings › Appearance: the map's icon set and icon size (ADR 0084). Each set is a card with
//! a preview strip, who made it, its license and how much of the game it covers; the icon sets
//! folder can be opened and read again from here.

use super::*;
use crate::map_icons::{self, Choice, Chosen, IconSize, Marks};

impl App {
    /// The Appearance section of Settings.
    pub(super) fn appearance_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(
                "How structures look on the map, in lists and in the legend. Images you export \
                 keep their own markers.",
            )
            .color(style::MUTED),
        );
        ui.add_space(4.0);
        // Every structure of the version shown, each with its set, to say what a set covers: a
        // world lists every dimension's.
        let structures: Vec<(&str, &str)> = self
            .world
            .into_iter()
            .flat_map(|world| {
                world
                    .structures()
                    .filter_map(move |id| Some((id, world.structure_set(id)?)))
            })
            .collect();
        let mut picked = None;
        let icons = &self.icons;
        let current = &self.settings.icon_set;
        let mut card = |ui: &mut egui::Ui, choice: Choice, name: &str, about: &str| {
            if set_card(
                ui,
                icons.chosen(&choice),
                &choice,
                *current == choice,
                (name, about),
            ) {
                picked = Some(choice);
            }
        };
        card(
            ui,
            Choice::Pixel,
            "Pixel",
            "Built in · pixel art in each structure's own material",
        );
        card(
            ui,
            Choice::Classic,
            "Classic",
            "Built in · line pictograms on colored badges, as in 0.6",
        );
        for folder_set in &icons.folder_sets {
            let loaded = match &folder_set.set {
                Ok(loaded) => loaded,
                Err(why) => {
                    unreadable_card(ui, &folder_set.folder, why);
                    continue;
                }
            };
            let set = &loaded.set;
            let mut about = vec!["From your icon sets folder".to_string()];
            if !set.author.is_empty() {
                about.push(format!("by {}", set.author));
            }
            if !set.license.is_empty() {
                about.push(set.license.clone());
            }
            if !structures.is_empty() {
                let (covered, families) = map_icons::coverage(set, structures.iter().copied());
                let mut line = format!("{covered} of {families}");
                if covered < families {
                    line += &format!(" · {} use Pixel's", families - covered);
                }
                about.push(line);
            }
            let choice = Choice::Folder(folder_set.folder.clone());
            card(ui, choice, &set.name, &about.join(" · "));
            if !set.problems.is_empty() {
                let count = set.problems.len();
                let plural = if count == 1 { "" } else { "s" };
                ui.collapsing(format!("{count} problem{plural} in {}", set.name), |ui| {
                    for problem in &set.problems {
                        ui.label(egui::RichText::new(problem).color(style::WARN));
                    }
                });
            }
        }
        if let Some(problem) = &icons.folder_problem {
            ui.colored_label(style::ERROR, problem);
        }
        if let Some(choice) = picked {
            self.settings.icon_set = choice;
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(
                "Add a set by putting its folder in your icon sets folder, then Reload. Sets can \
                 cover data-pack and mod structures too.",
            )
            .color(style::MUTED),
        );
        ui.horizontal(|ui| {
            let dir = self.icons.dir().map(Path::to_path_buf);
            let why = dir.is_none().then_some("There's no folder for user data");
            if style::add_or(ui, why, egui::Button::new("Open icon sets folder")).clicked()
                && let Some(dir) = dir
            {
                let opened = std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("couldn't make {}: {e}", dir.display()))
                    .and_then(|()| open_folder(&dir));
                if let Err(e) = opened {
                    self.toast(ui.ctx(), toast::Toast::failure(e));
                }
            }
            if ui.button("Reload").clicked() {
                self.icons.reload();
                let count = self.icons.folder_sets.len();
                let plural = if count == 1 { "" } else { "s" };
                self.toast(
                    ui.ctx(),
                    toast::Toast::done(format!("{count} icon set{plural} in the folder")),
                );
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Icon size on the map");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let choices = [(IconSize::Large, "Large"), (IconSize::Normal, "Normal")];
                // Right to left, so Normal comes first on screen.
                if let Some(size) = style::segmented(ui, self.settings.icon_size, &choices) {
                    self.settings.icon_size = size;
                }
            });
        });
    }
}

/// A set's card: a preview strip of `icons`, a radio and its name, and a line about it.
/// Whether it was clicked.
fn set_card(
    ui: &mut egui::Ui,
    icons: Chosen<'_>,
    choice: &Choice,
    chosen: bool,
    (name, about): (&str, &str),
) -> bool {
    let stroke = if chosen {
        egui::Stroke::new(1.5, style::ACCENT)
    } else {
        egui::Stroke::new(1.0, style::BORDER)
    };
    let frame = egui::Frame::new()
        .fill(style::SURFACE)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            preview(ui, icons);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let mut on = chosen;
                ui.radio_value(&mut on, true, style::strong(name));
                if name == "Pixel" {
                    ui.label(egui::RichText::new("Default").small().color(style::ACCENT));
                }
            });
            ui.label(egui::RichText::new(about).small().color(style::MUTED));
        });
    let response = ui.interact(
        frame.response.rect,
        ui.scope_id().with(("icon set", choice)),
        Sense::click(),
    );
    response.clicked() || frame.response.clicked()
}

/// A folder that isn't a set it can read: its name and why.
fn unreadable_card(ui: &mut egui::Ui, folder: &str, why: &str) {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, style::BORDER))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::strong(folder));
            ui.label(egui::RichText::new(format!("Can't use it: {why}")).color(style::ERROR));
        });
}

/// A strip of a few families' icons from `icons`, at ×2 as on the map.
fn preview(ui: &mut egui::Ui, icons: Chosen<'_>) {
    egui::Frame::new()
        .fill(style::GROUND)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (id, set) in map_icons::PREVIEW {
                    let side = map_icons::UNIT * 2.0;
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
                    map_icons::paint(
                        ui.painter(),
                        icons.structure(id, set),
                        set,
                        rect.center(),
                        2,
                        Marks::default(),
                    );
                }
            });
        });
}

/// Opens `dir` in the system's file manager.
fn open_folder(dir: &Path) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(drop)
        .map_err(|e| format!("couldn't open {}: {e}", dir.display()))
}
