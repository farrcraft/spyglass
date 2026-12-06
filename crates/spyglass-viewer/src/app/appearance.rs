//! Settings › Appearance: the map's icon set and icon size (ADR 0084). Each set is a card with
//! a preview strip, who made it, its license and how much of the game it covers; the icon sets
//! folder can be opened and read again from here.

use super::*;
use crate::map_icons::{self, Choice, Chosen, IconSize, Marks};

impl App {
    /// The Appearance section of Settings.
    pub(super) fn appearance_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(style::label("Map icons"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.hyperlink_to(
                    egui::RichText::new("Make your own icon set").small(),
                    ICON_SETS_GUIDE,
                );
            });
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "How structures look on the map, in lists and in the legend. Images you \
                     export keep their own markers.",
                )
                .small()
                .color(style::FAINT),
            )
            .wrap(),
        );
        ui.add_space(4.0);
        let map = self.centre_tile;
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
                map,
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
        let dir = self.icons.dir().map(Path::to_path_buf);
        let (open, reload) = dashed_card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(style::strong("Add an icon set"));
                ui.label(
                    egui::RichText::new(
                        "Put a set's folder in your icon sets folder, then reload. Sets can \
                         cover data-pack and mod structures too.",
                    )
                    .small()
                    .color(style::FAINT),
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // Centered under the text: the two buttons are about this wide.
                ui.add_space(((ui.available_width() - ADD_BUTTONS_WIDTH) / 2.0).max(0.0));
                let why = dir.is_none().then_some("There's no folder for user data");
                let open = style::add_or(
                    ui,
                    why,
                    style::small_button("Open icon sets folder", style::ButtonKind::Secondary),
                )
                .clicked();
                let reload = ui
                    .add(style::small_button("Reload", style::ButtonKind::Ghost))
                    .clicked();
                (open, reload)
            })
            .inner
        });
        if open && let Some(dir) = dir {
            let opened = std::fs::create_dir_all(&dir)
                .map_err(|e| format!("couldn't make {}: {e}", dir.display()))
                .and_then(|()| crate::reveal::open_folder(&dir));
            if let Err(e) = opened {
                self.toast(ui.ctx(), toast::Toast::failure(e));
            }
        }
        if reload {
            self.icons.reload();
            let count = self.icons.folder_sets.len();
            let plural = if count == 1 { "" } else { "s" };
            self.toast(
                ui.ctx(),
                toast::Toast::done(format!("{count} icon set{plural} in the folder")),
            );
        }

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
    map: Option<egui::TextureId>,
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
        .corner_radius(style::CARD_CORNER)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            preview(ui, icons, map);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                radio(ui, chosen);
                ui.label(style::strong(name));
                if name == "Pixel" {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        style::pill(ui, "Default", style::ACCENT);
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(RADIO + ui.spacing().item_spacing.x);
                ui.add(
                    egui::Label::new(egui::RichText::new(about).small().color(style::MUTED)).wrap(),
                );
            });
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
        .corner_radius(style::CARD_CORNER)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::strong(folder));
            ui.label(egui::RichText::new(format!("Can't use it: {why}")).color(style::ERROR));
        });
}

/// The guide's page on making an icon set.
const ICON_SETS_GUIDE: &str = "https://farrcraft.github.io/spyglass/icon-sets.html";

/// A radio's size.
const RADIO: f32 = 16.0;

/// A set card's radio: a ring, amber with an amber dot when `on`.
fn radio(ui: &mut egui::Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(RADIO, RADIO), Sense::hover());
    let painter = ui.painter();
    let ring = if on { style::ACCENT } else { style::BORDER };
    painter.circle_stroke(
        rect.center(),
        RADIO / 2.0 - 0.75,
        egui::Stroke::new(1.5, ring),
    );
    if on {
        painter.circle_filled(rect.center(), 4.0, style::ACCENT);
    }
}

/// About how wide the Add card's two buttons are together, to center them.
const ADD_BUTTONS_WIDTH: f32 = 220.0;

/// A card drawn with a dashed line and no fill: room for something to be added. Returns what
/// `add` does.
fn dashed_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let shown = egui::Frame::new()
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let rect = shown.response.rect;
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    ui.painter().extend(egui::Shape::dashed_line(
        &corners,
        egui::Stroke::new(1.0, style::BORDER),
        5.0,
        4.0,
    ));
    shown.inner
}

/// A strip of a few families' icons from `icons`, at ×2 as on the map, over a slice of `map`,
/// a tile the map has drawn, when there is one: they're seen as they'll be.
fn preview(ui: &mut egui::Ui, icons: Chosen<'_>, map: Option<egui::TextureId>) {
    // The map goes under the icons, once the strip's size is known.
    let under = ui.painter().add(egui::Shape::Noop);
    let mut frame = egui::Frame::new()
        .corner_radius(style::INNER_CORNER)
        .inner_margin(egui::Margin::symmetric(8, 16));
    if map.is_none() {
        frame = frame.fill(style::GROUND);
    }
    let strip = frame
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
        })
        .response
        .rect;
    if let Some(map) = map {
        // A band across the tile's middle, as wide as the tile and as tall as the strip is for
        // its width, so the map isn't stretched.
        let tall = (strip.height() / strip.width()).min(1.0);
        let uv = Rect::from_min_size(egui::pos2(0.0, 0.5 - tall / 2.0), egui::vec2(1.0, tall));
        let mut image = egui::epaint::RectShape::filled(strip, style::INNER_CORNER, Color32::WHITE);
        image.brush = Some(Arc::new(egui::epaint::Brush {
            fill_texture_id: map,
            uv,
        }));
        ui.painter().set(under, image);
    }
}
