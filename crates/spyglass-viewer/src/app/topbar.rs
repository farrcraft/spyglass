//! The top bar (the viewer design's layout): the app's name, the world switcher, the notes
//! chip, the dimension, the command bar's field, Share and Settings. Under it, until each line
//! has a home of its own, a row for anything that needs saying. And the Settings window.

use super::*;
use crate::icons::{self, Tool};
use crate::style;

/// The top bar's height, in points.
pub(super) const HEIGHT: f32 = 52.0;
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

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let focus = std::mem::take(&mut self.focus_command)
            || ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    Key::K,
                ))
            });
        ui.set_height(HEIGHT);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            brand(ui);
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
                    self.command_icon(ui, focus);
                } else {
                    let width = room.min(COMMAND_WIDTH);
                    ui.add_space((room - width) / 2.0);
                    self.command_field(ui, width, focus);
                }
            });
        });
    }

    /// When the Minecraft world shown has warnings: how many, as a chip that opens World.
    fn notes_chip(&mut self, ui: &mut egui::Ui) {
        let warnings = self.save_details.as_ref().map_or(0, |details| {
            details.warnings.iter().filter(|w| !w.is_note()).count()
        });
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

    /// Opens the World tab, unfolding its parts with warnings: the user asked what's wrong.
    pub(super) fn open_world_details(&mut self) {
        self.tab = Tab::World;
        if let Some((_, details)) = self.world_report() {
            let details = details.clone();
            for part in world_panel::WorldSection::ALL {
                if world_panel::warnings_in(&details.warnings, part) > 0 {
                    style::set_folded(&mut self.settings.folded, part.id(), false, false);
                }
            }
        }
    }

    fn dimension_switch(&mut self, ui: &mut egui::Ui) {
        let here = self.settings.dimension();
        let choices = DIMENSION_DOTS.map(|(d, dot)| (d, dimension_label(d), Some(dot)));
        if let Some(dimension) = style::segmented_with_dots(ui, here, &choices) {
            self.switch_dimension(ui.ctx(), dimension);
        }
    }

    /// The command bar's field, `width` wide. In this version it goes to a position; `focus`
    /// puts the cursor in it (Ctrl K, or G on the map).
    fn command_field(&mut self, ui: &mut egui::Ui, width: f32, focus: bool) {
        let id = egui::Id::unique("command bar");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if self.goto_error {
            style::ERROR
        } else if focused {
            style::ACCENT
        } else {
            style::LINE
        };
        egui::Frame::new()
            .fill(style::GROUND)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(8)
            .inner_margin(egui::Margin {
                left: 10,
                right: 8,
                top: 0,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(width - 18.0);
                ui.set_height(32.0);
                // Left to right inside the bar's right-to-left half.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add(icons::tool(Tool::Find, 15.0, style::FAINT));
                    // Laid out right to left, so the keycap keeps its place and the text takes
                    // the rest.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !focused {
                            style::kbd(ui, "Ctrl K");
                        }
                        self.command_text(ui, id, focus);
                    });
                });
            });
    }

    /// Below the command bar's narrowest: its icon, which opens the field in a popover.
    fn command_icon(&mut self, ui: &mut egui::Ui, focus: bool) {
        let button = style::icon_button(ui, Tool::Find, 32.0, "Go to a position (Ctrl K)");
        let popup_id = egui::Id::unique("command popover");
        if focus {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        egui::Popup::from_toggle_button_response(&button)
            .id(popup_id)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .gap(6.0)
            .frame(style::popover().inner_margin(8))
            .show(|ui| {
                ui.set_width(260.0);
                let id = egui::Id::unique("command bar");
                let opened = !ui.memory(|m| m.has_focus(id));
                self.command_text(ui, id, focus || opened);
            });
    }

    /// The command bar's text: `x z` or `x y z`, which Enter goes to.
    fn command_text(&mut self, ui: &mut egui::Ui, id: egui::Id, focus: bool) {
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.goto)
                .id(id)
                .font(egui::TextStyle::Monospace)
                .hint_text("Go to x z  or  x y z")
                .frame(egui::Frame::NONE)
                .desired_width(ui.available_width()),
        );
        if focus {
            edit.request_focus();
        }
        if edit.changed() {
            self.goto_error = false;
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            match map::parse_goto(&self.goto) {
                Some((x, y, z)) => {
                    self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
                    if let Some(y) = y {
                        self.settings.view.y = y;
                    }
                    self.goto_error = false;
                }
                None => {
                    self.goto_error = true;
                    self.toast(
                        ui.ctx(),
                        toast::Toast::failure("Type x z or x y z, in blocks, to go there"),
                    );
                }
            }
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
            ui.ctx().copy_text(export.command("map.png"));
            self.toast(
                ui.ctx(),
                toast::Toast::done("Copied the command that draws this view"),
            );
        }
    }

    /// The notices row's lines, and whether the World tab has more about them.
    pub(super) fn notice_lines(&self) -> (Vec<(Color32, String)>, bool) {
        let mut lines: Vec<(Color32, String)> = Vec::new();
        if let Some(e) = &self.load_error {
            lines.push((style::ERROR, e.clone()));
        }
        if let Some(e) = &self.seed_error {
            lines.push((style::ERROR, e.clone()));
        }
        if let Some(unchecked) = self.current_bundle().and_then(|b| b.unchecked_version()) {
            lines.push((style::WARN, unchecked.to_string()));
        }
        if self.inspecting.is_some() {
            lines.push((style::MUTED, "Reading the save…".to_string()));
        }
        // A save that couldn't be shown still has its report in the World tab.
        let mut world_details = self.save_error.is_some() && self.unshown_save.is_some();
        if let Some(e) = &self.save_error {
            lines.push((style::ERROR, e.clone()));
        }
        // The save shown, in one line; the World tab has the rest.
        if let (Some(report), Some(details)) = (&self.save, &self.save_details) {
            let warnings = details.warnings.iter().filter(|w| !w.is_note()).count();
            let packs = if report.packs.is_empty() {
                String::new()
            } else {
                let names: Vec<&str> = report.packs.iter().map(Pack::name).collect();
                format!(", with {}", names.join(", "))
            };
            let (colour, said) = match warnings {
                0 => (style::MUTED, String::new()),
                1 => (style::WARN, ": 1 warning".to_string()),
                n => (style::WARN, format!(": {n} warnings")),
            };
            lines.push((
                colour,
                format!(
                    "Showing the save {}, made in Minecraft {}{packs}{said}.",
                    report.save.name,
                    report.save.version_name.as_deref().unwrap_or("?")
                ),
            ));
            world_details = true;
        }
        if self.exporting.is_some() {
            lines.push((style::MUTED, "Drawing the image…".to_string()));
        }
        self.data_notices(&mut lines);
        (lines, world_details)
    }

    /// Errors, warnings and notes from the top bar's work, in one row under it.
    pub(super) fn notices(&mut self, ui: &mut egui::Ui) {
        let (lines, world_details) = self.notice_lines();
        let data_problems = !self.store.problems.is_empty() && !self.data_problems_seen;
        if lines.is_empty() {
            return;
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (colour, text) in lines {
                ui.colored_label(colour, text);
            }
            if world_details
                && ui
                    .small_button("What spyglass read")
                    .on_hover_text("Open the World tab")
                    .clicked()
            {
                self.open_world_details();
            }
            if data_problems {
                ui.small_button("Details").on_hover_ui(|ui| {
                    for problem in self.store.problems.iter().take(30) {
                        ui.label(style::mono(problem.clone()));
                    }
                    if self.store.problems.len() > 30 {
                        ui.label(format!("and {} more", self.store.problems.len() - 30));
                    }
                });
            }
            if (self.save_error.is_some() || data_problems) && ui.small_button("Dismiss").clicked()
            {
                self.save_error = None;
                self.unshown_save = None;
                self.data_problems_seen = true;
            }
        });
        ui.add_space(2.0);
    }

    /// Where game data is kept, and adding game versions.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open || self.extracting.is_some();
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

/// The app's name, with its mark: a spyglass's lens on amber. Its version on hover.
fn brand(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (mark, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(mark, 6.0, style::ACCENT);
        let ink = egui::Stroke::new(2.0, style::GROUND);
        let lens = mark.center() - egui::vec2(1.5, 1.5);
        painter.circle_stroke(lens, 4.5, ink);
        painter.line_segment(
            [lens + egui::vec2(3.5, 3.5), lens + egui::vec2(7.0, 7.0)],
            ink,
        );
        ui.label(egui::RichText::new("spyglass").heading().color(style::TEXT));
    })
    .response
    .on_hover_text(spyglass::build::version());
}
