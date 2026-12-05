//! The top bar (the viewer design's layout): the app's name, the world switcher, the notes
//! chip, the dimension, the command bar's field, Share and Settings. Nothing adds a row under
//! it: each message has a home of its own (a card on the map, a toast, the status bar, the
//! switcher, World). And the Settings window.

use super::*;
use crate::icons::{self, Tool};
use crate::style;

/// The top bar's height, in points.
pub(super) const HEIGHT: f32 = 52.0;
/// Below this window width, the brand is its mark alone, leaving the room to the controls.
const BRAND_NAMED: f32 = 800.0;
/// The command bar's widest.
const COMMAND_WIDTH: f32 = 380.0;
/// Below this much room, the command bar is an icon that opens it.
const COMMAND_NARROWEST: f32 = 200.0;
/// The dimensions' colors, for their dots in the switch.
const DIMENSION_DOTS: [(Dimension, Color32); 3] = [
    (Dimension::Overworld, Color32::from_rgb(0x6f, 0xbf, 0x5a)),
    (Dimension::Nether, Color32::from_rgb(0xc4, 0x52, 0x3f)),
    (Dimension::End, Color32::from_rgb(0xc9, 0xc4, 0x8a)),
];

/// A dimension's color, for its dot.
pub(super) fn dimension_dot(dimension: Dimension) -> Color32 {
    DIMENSION_DOTS
        .iter()
        .find(|(d, _)| *d == dimension)
        .map_or(style::MUTED, |(_, dot)| *dot)
}

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.set_height(HEIGHT);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            brand(ui, ui.available_width() >= BRAND_NAMED);
            let (rule, _) = ui.allocate_exact_size(egui::vec2(1.0, 24.0), Sense::hover());
            ui.painter().rect_filled(rule, 0.0, style::LINE);
            self.world_switcher(ui);
            self.notes_chip(ui);
            self.dimension_switch(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let settings = style::icon_button(ui, Tool::Settings, 32.0, "Settings");
                if settings.clicked() {
                    self.settings_open = !self.settings_open;
                }
                self.share_menu(ui);
                let room = ui.available_width() - 16.0;
                if room < COMMAND_NARROWEST {
                    self.command_icon(ui);
                } else {
                    let width = room.min(COMMAND_WIDTH);
                    ui.add_space((room - width) / 2.0);
                    self.command_field(ui, width);
                }
            });
        });
    }

    /// When the Minecraft world shown has warnings: how many, as a chip that opens World.
    fn notes_chip(&mut self, ui: &mut egui::Ui) {
        let warnings = self.world_warnings();
        if warnings == 0 {
            return;
        }
        let text = if warnings == 1 {
            "1 warning".to_string()
        } else {
            format!("{warnings} warnings")
        };
        let chip = egui::Button::image_and_text(
            icons::tool(Tool::Warning, 13.0, style::WARN),
            egui::RichText::new(text).small().color(style::WARN),
        )
        .fill(Color32::from_rgba_unmultiplied(0xf0, 0xc0, 0x70, 0x1f))
        .stroke(egui::Stroke::NONE)
        .corner_radius(13)
        .min_size(egui::vec2(0.0, 26.0));
        if ui
            .add(chip)
            .on_hover_text("What spyglass read from this world, in World")
            .clicked()
        {
            self.open_world_details();
        }
    }

    /// Opens the World panel, whose notes say what's wrong.
    pub(super) fn open_world_details(&mut self) {
        self.open_panel(Panel::World);
    }

    fn dimension_switch(&mut self, ui: &mut egui::Ui) {
        let here = self.settings.dimension();
        let choices = DIMENSION_DOTS.map(|(d, dot)| (d, dimension_label(d), Some(dot)));
        if let Some(dimension) = style::segmented_with_dots(ui, here, &choices) {
            self.switch_dimension(ui.ctx(), dimension);
        }
    }

    /// Share: the view link, the image of the view, and the command that draws it. An item
    /// that can't run says why.
    fn share_menu(&mut self, ui: &mut egui::Ui) {
        let button = ui.add(
            egui::Button::image_and_text(icons::tool(Tool::Share, 15.0, style::MUTED), "Share")
                .frame_when_inactive(false)
                .min_size(egui::vec2(0.0, 32.0)),
        );
        let export = self.export();
        let mut copy_link = false;
        let mut save_image = false;
        let mut copy_command = false;
        egui::Popup::menu(&button).gap(6.0).width(280.0).show(|ui| {
            let nothing = self.shown.is_none().then_some("Nothing is on the map yet");
            let item = |ui: &mut egui::Ui, why, icon, text: &str| {
                style::add_or(
                    ui,
                    why,
                    egui::Button::image_and_text(icons::tool(icon, 15.0, style::MUTED), text),
                )
            };
            copy_link = item(ui, nothing, Tool::Link, "Copy view link")
                .on_hover_text("A line that opens this view in another spyglass")
                .clicked();
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Paste a view link on the map to open it.")
                        .small()
                        .color(style::FAINT),
                )
                .wrap(),
            );
            ui.separator();
            let why_image = if export.is_none() {
                Some("Nothing to save until the map draws")
            } else if self.exporting.is_some() {
                Some("An image is being drawn")
            } else {
                None
            };
            save_image = item(ui, why_image, Tool::Image, "Save as image…").clicked();
            style::menu_checkbox(ui, &mut self.settings.export_markers, "Include markers")
                .on_hover_text("Your markers in view, as pins in the image");
            let why_command = export
                .is_none()
                .then_some("Nothing to draw until the map draws");
            copy_command = item(ui, why_command, Tool::Copy, "Copy as a spyglass command")
                .on_hover_text("The spyglass render command that draws this view")
                .clicked();
            if copy_link || save_image || copy_command {
                ui.close();
            }
        });
        if copy_link {
            self.copy_view(ui.ctx());
        }
        if save_image
            && let Some(export) = &export
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG image", &["png"])
                .set_file_name("map.png")
                .save_file()
        {
            self.start_export(ui.ctx(), export.clone(), path);
        }
        if copy_command && let Some(export) = &export {
            self.copy_render_command(ui.ctx(), export);
        }
    }

    /// Where game data is kept, and adding game versions.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        // Not held open while a version is fetched: its progress stays in Settings and the
        // status bar, and Stop is in both.
        let mut open = self.settings_open;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                style::heading(ui, "Game data");
                self.bundles_folder_choice(ui);
                if let Err(e) = &self.bundles {
                    ui.colored_label(style::ERROR, e);
                }
                if ui.button("Look for bundles again").clicked() {
                    self.scan(ui.ctx());
                }
                ui.add_space(8.0);
                style::heading(ui, "Add a game version");
                self.extract_section(ui);
                ui.add_space(8.0);
                style::heading(ui, "Appearance");
                self.appearance_section(ui);
                ui.add_space(8.0);
                style::heading(ui, "Your markers and worlds");
                self.data_section(ui);
                ui.add_space(8.0);
                style::heading(ui, "About");
                ui.label(format!("spyglass {}", spyglass::build::version()));
            });
        self.settings_open = open;
    }
}

/// The app's mark, a spyglass's lens on amber, `side` points square: the top bar's is 22.
pub(super) fn brand_mark(ui: &mut egui::Ui, side: f32) {
    let scale = side / 22.0;
    let (mark, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(mark, 6.0 * scale, style::ACCENT);
    let ink = egui::Stroke::new(2.0 * scale, style::GROUND);
    let lens = mark.center() - egui::vec2(1.5, 1.5) * scale;
    painter.circle_stroke(lens, 4.5 * scale, ink);
    painter.line_segment(
        [
            lens + egui::vec2(3.5, 3.5) * scale,
            lens + egui::vec2(7.0, 7.0) * scale,
        ],
        ink,
    );
}

/// The app's mark, a spyglass's lens on amber, and its name when `named`. Its version on hover.
fn brand(ui: &mut egui::Ui, named: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        brand_mark(ui, 22.0);
        if named {
            ui.label(egui::RichText::new("spyglass").heading().color(style::TEXT));
        }
    })
    .response
    .on_hover_text(spyglass::build::version());
}
