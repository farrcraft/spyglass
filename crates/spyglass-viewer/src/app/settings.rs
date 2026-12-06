//! Settings (the viewer design's First run and Settings): a dialog over the window with its
//! sections down the left: Game versions, Appearance, Your markers and seeds, Keyboard, About.
//! Closing it stops nothing: a version being fetched keeps its progress in the status bar, and
//! its row here when Settings opens again.

use super::*;
use crate::icons::{self, Tool};
use crate::style;

/// The dialog's size, in a window big enough for it.
const SIZE: Vec2 = egui::vec2(820.0, 580.0);
/// The room kept around the dialog in a window too small for [`SIZE`].
const MARGIN: f32 = 24.0;
/// The section list's width.
const NAV_WIDTH: f32 = 210.0;
/// The header's height, over a section.
const HEADER: f32 = 56.0;
/// A row's height in the section list.
const NAV_ROW: f32 = 34.0;

/// A section of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Section {
    /// Getting, listing and removing game versions, and where they're kept.
    #[default]
    GameVersions,
    /// The map's icon set and icon size.
    Appearance,
    /// Where markers and pinned seeds are kept, export and import.
    Data,
    /// The keyboard list.
    Keyboard,
    /// spyglass's version.
    About,
}

impl Section {
    /// Every section, in the order they're listed.
    const ALL: [Section; 5] = [
        Section::GameVersions,
        Section::Appearance,
        Section::Data,
        Section::Keyboard,
        Section::About,
    ];

    /// The section's name, in the list and over it.
    fn name(self) -> &'static str {
        match self {
            Section::GameVersions => "Game versions",
            Section::Appearance => "Appearance",
            Section::Data => "Your markers and seeds",
            Section::Keyboard => "Keyboard",
            Section::About => "About",
        }
    }

    /// The section's icon in the list.
    fn icon(self) -> Tool {
        match self {
            Section::GameVersions => Tool::Download,
            Section::Appearance => Tool::Image,
            Section::Data => Tool::Places,
            Section::Keyboard => Tool::Keys,
            Section::About => Tool::Info,
        }
    }
}

/// What a version's row calls its kind: Release, Pre-release or Snapshot.
fn kind_name(version: &str, kind: spyglass::Kind) -> &'static str {
    match kind_word(version, kind == spyglass::Kind::Release) {
        "release" => "Release",
        "pre-release" => "Pre-release",
        _ => "Snapshot",
    }
}

/// A version's kind in a sentence or a list of versions to get: release, pre-release or
/// snapshot. Bundles and Mojang's list say only release or not (the list calls a pre-release a
/// snapshot); a pre-release or release candidate says so in its id (`26.4-pre-2`,
/// `26.4-rc-1`).
pub(super) fn kind_word(version: &str, release: bool) -> &'static str {
    if release {
        "release"
    } else if version.contains("-pre") || version.contains("-rc") {
        "pre-release"
    } else {
        "snapshot"
    }
}

impl App {
    /// Opens Settings at `section`, or where it was last if `None`.
    pub(super) fn open_settings(&mut self, section: Option<Section>) {
        if let Some(section) = section {
            self.settings_section = section;
        }
        self.settings_open = true;
    }

    /// The Settings dialog, when it's open, and the question before removing a version.
    pub(super) fn settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let room = ctx.content_rect().size() - egui::vec2(MARGIN, MARGIN) * 2.0;
        let size = SIZE.min(room).max(egui::vec2(NAV_WIDTH + 200.0, 240.0));
        let frame = egui::Frame::new()
            .fill(style::PANEL)
            .stroke(egui::Stroke::new(1.0, style::BORDER))
            .corner_radius(style::POPOVER_CORNER);
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("settings"))
            .frame(frame)
            .backdrop_color(style::SCRIM)
            .show(ctx, |ui| {
                let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
                let nav = Rect::from_min_size(whole.min, egui::vec2(NAV_WIDTH, size.y));
                let body = Rect::from_min_max(egui::pos2(nav.right(), whole.top()), whole.max);
                let painter = ui.painter();
                painter.rect_filled(
                    nav,
                    egui::CornerRadius {
                        nw: style::POPOVER_CORNER.nw,
                        sw: style::POPOVER_CORNER.sw,
                        ..Default::default()
                    },
                    style::GROUND,
                );
                painter.vline(
                    nav.right(),
                    nav.y_range(),
                    egui::Stroke::new(1.0, style::LINE),
                );
                let mut nav_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(nav.shrink2(egui::vec2(10.0, 16.0)))
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                self.settings_nav(&mut nav_ui);
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                close = self.settings_body(&mut body_ui);
            });
        if self.removing_version.is_none() && (close || modal.should_close()) {
            self.settings_open = false;
        }
        self.confirm_remove(ctx);
    }

    /// The list of sections, with spyglass's version at its foot.
    fn settings_nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(style::strong("Settings").heading());
        });
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for section in Section::ALL {
            if nav_row(ui, section, self.settings_section == section).clicked() {
                self.settings_section = section;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(format!("spyglass {}", spyglass::build::version()))
                        .small()
                        .color(style::FAINT),
                );
            });
        });
    }

    /// The section chosen, under its name and the close button. Returns whether it was closed.
    fn settings_body(&mut self, ui: &mut egui::Ui) -> bool {
        let section = self.settings_section;
        let mut close = false;
        let (header, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), HEADER), Sense::hover());
        ui.painter().hline(
            header.x_range(),
            header.bottom(),
            egui::Stroke::new(1.0, style::LINE),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(header.shrink2(egui::vec2(16.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.add_space(8.0);
                ui.label(style::strong(section.name()).heading());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = style::icon_button(ui, Tool::Close, 28.0, "Close settings").clicked();
                });
            },
        );
        egui::ScrollArea::vertical()
            .id_salt(("settings", section.name()))
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(24, 18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match section {
                            Section::GameVersions => self.versions_section(ui),
                            Section::Appearance => self.appearance_section(ui),
                            Section::Data => self.data_section(ui),
                            Section::Keyboard => {
                                rail::keyboard_grid(ui);
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Map keys work when no text field has focus.",
                                    )
                                    .small()
                                    .color(style::FAINT),
                                );
                            }
                            Section::About => about_section(ui),
                        }
                    });
            });
        close
    }

    /// Game versions: getting another, then the versions on this computer and where they are.
    fn versions_section(&mut self, ui: &mut egui::Ui) {
        card().inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::label("Get another version"));
            ui.add_space(4.0);
            self.extract_section(ui);
        });
        ui.add_space(18.0);
        let versions = self.bundles.as_ref().map(Vec::len).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(style::label(&format!("On this computer · {versions}")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.folder_menu(ui);
                let folder = self.bundles_dir().display().to_string();
                ui.add(egui::Label::new(style::mono(&folder).color(style::FAINT)).truncate())
                    .on_hover_text(format!("Game versions are kept in {folder}"));
            });
        });
        ui.add_space(6.0);
        if let Err(e) = &self.bundles {
            ui.colored_label(style::ERROR, e);
        }
        let bundles = self.bundles.clone().unwrap_or_default();
        if bundles.is_empty() && self.extracting.is_none() {
            ui.label(egui::RichText::new("No game versions here yet.").color(style::MUTED));
            return;
        }
        let shown = self.settings.version.clone();
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut first = true;
            if let Some(running) = &self.extracting {
                version_row(ui, &mut first, |ui| {
                    let progress = running.progress();
                    let stopping = running.stopping();
                    let stop = ui
                        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let why = stopping.then_some("Stopping…");
                            style::add_or(
                                ui,
                                why,
                                style::small_button("Stop", style::ButtonKind::Secondary),
                            )
                            .clicked()
                        })
                        .inner;
                    if stop {
                        running.stop();
                    }
                    let step = if stopping {
                        "Stopping…".to_string()
                    } else {
                        format!("Getting it · {}", progress.step())
                    };
                    let done = progress.fraction(std::time::Instant::now());
                    (running.version.clone(), step, Some(done))
                });
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
            for bundle in &bundles {
                version_row(ui, &mut first, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(style::small_button("Remove", style::ButtonKind::Ghost))
                            .on_hover_text(format!(
                                "Delete {}'s game data from this computer",
                                bundle.version
                            ))
                            .clicked()
                        {
                            self.removing_version = Some(bundle.clone());
                        }
                        match bundle.unchecked_version() {
                            None => style::pill(ui, "Checked", style::GOOD).on_hover_text(
                                "This build of spyglass was compared with the game for it",
                            ),
                            Some(unchecked) => style::pill(ui, "Not checked", style::LIKELY)
                                .on_hover_text(unchecked.to_string()),
                        };
                    });
                    let mut about = kind_name(&bundle.version, bundle.kind).to_string();
                    if shown.as_ref() == Some(&bundle.version) {
                        about.push_str(" · showing now");
                    }
                    (bundle.version.clone(), about, None)
                });
            }
        });
    }

    /// Change…: where game versions are kept, and looking there again.
    fn folder_menu(&mut self, ui: &mut egui::Ui) {
        let button = ui.add(style::small_button("Change…", style::ButtonKind::Ghost));
        egui::Popup::menu(&button)
            .gap(6.0)
            .width(320.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.label(style::label("Keep game versions"));
                self.bundles_folder_choice(ui);
                ui.separator();
                if ui
                    .button("Look for game versions again")
                    .on_hover_text("After adding or removing a version's folder yourself")
                    .clicked()
                {
                    self.scan(ui.ctx());
                    ui.close();
                }
            });
    }

    /// Asks before removing a version: getting it back takes a download.
    pub(super) fn confirm_remove(&mut self, ctx: &egui::Context) {
        let Some(bundle) = self.removing_version.clone() else {
            return;
        };
        let (mut cancel, mut confirm) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("remove version")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(style::strong(format!("Remove {}?", bundle.version)));
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Deletes its game data, {}. Getting it again downloads it again.",
                        bundle.dir.display()
                    ))
                    .color(style::MUTED),
                )
                .wrap(),
            );
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                confirm = ui
                    .add(style::button("Remove", style::ButtonKind::Danger))
                    .clicked();
                cancel = ui
                    .add(style::button("Cancel", style::ButtonKind::Secondary))
                    .clicked();
            });
        });
        if confirm {
            self.removing_version = None;
            self.remove_version(ctx, &bundle);
        } else if cancel || modal.should_close() {
            self.removing_version = None;
        }
    }

    /// Deletes `bundle`'s folder. The version shown goes to another, closing a Minecraft world
    /// shown with it; with none left, the welcome card is back.
    pub(super) fn remove_version(&mut self, ctx: &egui::Context, bundle: &BundleInfo) {
        if let Err(e) = spyglass::remove_bundle(&bundle.dir) {
            self.toast(
                ctx,
                toast::Toast::failure(format!("Couldn't remove {}: {e}", bundle.version)),
            );
            self.scan(ctx);
            return;
        }
        if self.settings.version.as_ref() == Some(&bundle.version) {
            self.settings.version = None;
            if self.save.is_some() {
                self.save = None;
            }
        }
        self.scan(ctx);
        self.toast(
            ctx,
            toast::Toast::done(format!("Removed {}", bundle.version)),
        );
    }
}

/// A card's frame: a surface with a line around it.
fn card() -> egui::Frame {
    style::card()
}

/// One row of the versions list: `right` draws the row's controls from the right and returns
/// the version, the line under it, and its progress if it's being fetched. A rule above every
/// row but the first.
fn version_row(
    ui: &mut egui::Ui,
    first: &mut bool,
    right: impl FnOnce(&mut egui::Ui) -> (String, String, Option<f32>),
) {
    if !*first {
        let x = ui.max_rect().x_range();
        let y = ui.cursor().top();
        ui.painter()
            .hline(x, y, egui::Stroke::new(1.0, style::LINE));
    }
    *first = false;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_height(style::CONTROL_HEIGHT);
            ui.horizontal(|ui| {
                // The controls go first, from the right, so the text knows its room.
                let mut left = None;
                let rest = ui.available_rect_before_wrap();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (version, about, progress) = right(ui);
                    let room = Rect::from_min_max(
                        rest.min,
                        egui::pos2(ui.cursor().right(), rest.bottom()),
                    );
                    left = Some((version, about, progress, room));
                });
                let Some((version, about, progress, room)) = left else {
                    return;
                };
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(room)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(style::mono(version).color(style::TEXT));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(about).small().color(style::FAINT),
                            )
                            .truncate(),
                        );
                        if let Some(done) = progress {
                            ui.add_space(4.0);
                            ui.add(
                                egui::ProgressBar::new(done.clamp(0.0, 1.0))
                                    .desired_width(260.0_f32.min(ui.available_width()))
                                    .desired_height(4.0)
                                    .fill(style::ACCENT)
                                    .corner_radius(style::ROUND),
                            );
                        }
                    },
                );
            });
        });
}

/// One section in the list: its icon and name, raised when it's the one shown.
fn nav_row(ui: &mut egui::Ui, section: Section, on: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), NAV_ROW), Sense::click());
    let color = if on || response.hovered() {
        style::TEXT
    } else {
        style::MUTED
    };
    if on || response.hovered() {
        let fill = if on { style::RAISED } else { style::SURFACE };
        ui.painter().rect_filled(rect, style::CONTROL_CORNER, fill);
    }
    let icon = Rect::from_center_size(
        egui::pos2(rect.left() + 10.0 + 7.5, rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    icons::tool(section.icon(), 15.0, color).paint_at(ui, icon);
    ui.painter().text(
        egui::pos2(icon.right() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        section.name(),
        egui::TextStyle::Body.resolve(ui.style()),
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// About: what spyglass is, its version, and where to read more.
fn about_section(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        topbar::brand_mark(ui, 32.0);
        ui.vertical(|ui| {
            ui.label(style::strong("spyglass").heading());
            ui.label(style::mono(spyglass::build::version()).color(style::MUTED));
        });
    });
    ui.add_space(10.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "A seed explorer for Minecraft: Java Edition. Everything runs on this computer.",
            )
            .color(style::MUTED),
        )
        .wrap(),
    );
    ui.add_space(6.0);
    ui.hyperlink_to("User guide", "https://farrcraft.github.io/spyglass/");
    ui.hyperlink_to(
        "Source and releases",
        "https://github.com/farrcraft/spyglass",
    );
    ui.add_space(10.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Not an official Minecraft product. Not approved by or associated with Mojang or \
                 Microsoft.",
            )
            .small()
            .color(style::FAINT),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_named_from_the_id_where_bundles_dont_say() {
        assert_eq!(kind_name("26.3", spyglass::Kind::Release), "Release");
        assert_eq!(
            kind_name("26.4-pre-2", spyglass::Kind::Snapshot),
            "Pre-release"
        );
        assert_eq!(
            kind_name("26.4-rc-1", spyglass::Kind::Snapshot),
            "Pre-release"
        );
        assert_eq!(
            kind_name("26.4-snapshot-8", spyglass::Kind::Snapshot),
            "Snapshot"
        );
    }

    #[test]
    fn versions_to_get_call_a_release_candidate_a_pre_release() {
        assert_eq!(kind_word("26.4", true), "release");
        assert_eq!(kind_word("26.4-rc-1", false), "pre-release");
        assert_eq!(kind_word("26.4-pre-2", false), "pre-release");
        assert_eq!(kind_word("26.4-snapshot-9", false), "snapshot");
    }
}
