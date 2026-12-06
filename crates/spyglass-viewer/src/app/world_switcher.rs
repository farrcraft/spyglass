//! The world switcher (the viewer design's top bar): one button saying what's on the map, a
//! seed or a Minecraft world, and its game version; and the popover that changes it. The
//! popover has the seed with Copy and Random, the game version, the pinned seeds, the recent
//! ones (each can be removed, with Undo), and the user's Minecraft worlds.

use std::hash::{BuildHasher, Hasher};

use super::saves::listed_saves;
use super::*;
use crate::icons::{self, Tool};
use crate::map_icons::Emblem;
use crate::userdata::{WorldData, now};

/// The popover's width.
const WIDTH: f32 = 500.0;
/// A list row's height.
const ROW: f32 = 44.0;
/// The widest the button's seed or world name gets.
const NAME_WIDTH: f32 = 180.0;
/// The lists' tallest, before they scroll.
const LISTS_HEIGHT: f32 = 440.0;

/// What a row in the popover's lists shows, and what clicking it does.
struct Row {
    /// Its picture.
    icon: RowIcon,
    /// Its first line.
    title: egui::RichText,
    /// Its second, smaller line.
    detail: egui::RichText,
    /// What's at its right.
    end: RowEnd,
    /// Its hover text.
    hover: String,
}

/// A row's picture.
enum RowIcon {
    /// A pinned seed's.
    Pin,
    /// A seed's or a Minecraft world's.
    Emblem(Emblem),
}

/// What's at a row's right.
enum RowEnd {
    /// Nothing.
    Nothing,
    /// A check: it's on the map.
    Shown,
    /// A button that removes it, with its hover text.
    Remove(&'static str),
}

/// What was done to a row.
#[derive(Default)]
struct RowClicks {
    /// It was clicked, to open it.
    open: bool,
    /// Its remove button was clicked.
    remove: bool,
}

impl App {
    /// The world switcher: its button, and its popover while open.
    pub(super) fn world_switcher(&mut self, ui: &mut egui::Ui) {
        let button = self.world_button(ui, self.switcher_open);
        if button.clicked() {
            self.switcher_open = !self.switcher_open;
            if self.switcher_open {
                // Listed again each time, so a world made since shows; the last list shows
                // meanwhile.
                self.list_saves(ui.ctx());
                self.save_filter.clear();
            }
        }
        if self.saves.is_none() && self.listing_saves.is_none() {
            // Listed once at start, so the first opening has them.
            self.list_saves(ui.ctx());
        }
        if let Some(listed) = self.listing_saves.as_ref().and_then(Pending::poll) {
            self.listing_saves = None;
            self.saves = Some(listed.unwrap_or_default());
        }
        // Open by a flag of the app's, not egui's popup memory, which holds one popup at a
        // time: the version list is a popup of its own inside this one.
        let mut open = self.switcher_open;
        egui::Popup::from_response(&button)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .gap(6.0)
            .frame(style::popover())
            .show(|ui| {
                ui.set_width(WIDTH - 32.0);
                self.world_popover(ui);
            });
        self.switcher_open = open;
    }

    /// The button: what's on the map, with its picture, and the game version.
    fn world_button(&self, ui: &mut egui::Ui, open: bool) -> egui::Response {
        let (emblem, name, mono) = match &self.save {
            Some(report) => (Emblem::World, report.save.name.clone(), false),
            None => (Emblem::Seed, self.settings.seed.clone(), true),
        };
        let version = self
            .settings
            .version
            .clone()
            .unwrap_or_else(|| "no version".to_string());
        let busy = self.loading.is_some() || self.inspecting.is_some();
        let background = ui.painter().add(egui::Shape::Noop);
        let inner = egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 4,
                right: 10,
                top: 3,
                bottom: 3,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (square, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::hover());
                    ui.painter()
                        .rect_filled(square, style::INNER_CORNER, style::GROUND);
                    self.icons
                        .paint_emblem(ui.painter(), emblem, square.center(), 2);
                    let text = egui::RichText::new(name).color(style::TEXT);
                    let text = if mono { text.monospace() } else { text };
                    // A long seed is cut short; the popover has all of it.
                    ui.scope(|ui| {
                        ui.set_max_width(NAME_WIDTH);
                        ui.add(egui::Label::new(text).truncate().selectable(false));
                    });
                    style::pill(ui, version, style::MUTED);
                    if busy {
                        ui.spinner();
                    }
                    ui.add(icons::tool(Tool::ChevronDown, 14.0, style::FAINT));
                });
            });
        let rect = inner.response.rect;
        let response = ui
            .interact(rect, egui::Id::unique("world button"), Sense::click())
            .on_hover_text("Choose the seed, game version or Minecraft world");
        let fill = if response.hovered() {
            style::RAISED
        } else {
            style::SURFACE
        };
        let stroke = if open { style::ACCENT } else { style::BORDER };
        ui.painter().set(
            background,
            egui::Shape::rect_filled(rect, style::CONTROL_CORNER, fill),
        );
        ui.painter().rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        response
    }

    /// The popover: the seed and version, then the lists.
    fn world_popover(&mut self, ui: &mut egui::Ui) {
        self.seed_row(ui);
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "A number or any text, as Minecraft's Create World screen takes it. Press \
                     Enter to show it.",
                )
                .small()
                .color(style::FAINT),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(LISTS_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                self.pinned_list(ui);
                self.recent_list(ui);
                self.minecraft_worlds(ui);
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let open_folder = style::small_icon_text_button(
                Tool::Folder,
                "Open a world folder…",
                style::ButtonKind::Secondary,
            );
            if ui.add(open_folder).clicked() {
                ui.close();
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.open_save(ui.ctx(), dir);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("Esc to close")
                        .small()
                        .color(style::FAINT),
                );
            });
        });
    }

    /// The seed, Copy and Random, and the game version.
    fn seed_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.label(style::label("Seed"));
                {
                    // Room at the field's right end for Copy, which sits inside it.
                    let edit = ui.add(
                        style::text_box(&mut self.settings.seed)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(244.0 - COPY_ROOM)
                            .margin(egui::Margin {
                                left: 8,
                                right: COPY_ROOM as i8,
                                top: 4,
                                bottom: 4,
                            })
                            .hint_text("a number or text"),
                    );
                    let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if entered {
                        self.show_typed_seed(ui.ctx());
                    }
                    let at = egui::pos2(edit.rect.right() - COPY_ROOM / 2.0, edit.rect.center().y);
                    let copy = ui
                        .put(
                            Rect::from_center_size(at, egui::vec2(26.0, 26.0)),
                            egui::Button::image(icons::tool(Tool::Copy, 14.0, style::MUTED))
                                .frame_when_inactive(false),
                        )
                        .on_hover_text("Copy the seed");
                    if copy.clicked()
                        && let Some(seed) = self.shown.as_ref().map(|s| s.session.seed())
                    {
                        self.copy_seed(ui.ctx(), seed);
                    }
                }
            });
            ui.vertical(|ui| {
                ui.label(" ");
                let random =
                    style::icon_text_button(Tool::Random, "Random", style::ButtonKind::Secondary);
                if ui.add(random).on_hover_text("Show a random seed").clicked() {
                    let seed = std::collections::hash_map::RandomState::new()
                        .build_hasher()
                        .finish() as i64;
                    self.settings.seed = seed.to_string();
                    self.show_typed_seed(ui.ctx());
                }
            });
            ui.vertical(|ui| {
                ui.label(style::label("Game version"));
                self.version_choice(ui);
            });
        });
        if let Some(unchecked) = self.unchecked_version() {
            ui.horizontal(|ui| {
                ui.add(icons::tool(Tool::Warning, 13.0, style::WARN));
                ui.add(egui::Label::new(egui::RichText::new(unchecked).color(style::WARN)).wrap());
            });
        }
    }

    /// Why the version shown's answers are unchecked, if they are (ADR 0039): the switcher
    /// says so under the version, and the status bar marks it.
    pub(super) fn unchecked_version(&self) -> Option<String> {
        self.current_bundle()?
            .unchecked_version()
            .map(|unchecked| unchecked.to_string())
    }

    /// Shows the seed typed, closing a Minecraft world if one is shown.
    fn show_typed_seed(&mut self, ctx: &egui::Context) {
        let closed = self.closing_world();
        self.save = None;
        self.apply_seed();
        if let Some(toast) = closed {
            self.toast(ctx, toast);
        }
    }

    /// If a Minecraft world is shown, the toast that says it's closed, with Undo to open it
    /// again: changing the seed or version closes it.
    pub(super) fn closing_world(&self) -> Option<toast::Toast> {
        let report = self.save.as_ref()?;
        Some(
            toast::Toast::info(format!("Closed {}", report.save.name))
                .with_undo(toast::Undo::Reopen(report.save.dir.clone())),
        )
    }

    /// The game version: the versions here, and getting another.
    fn version_choice(&mut self, ui: &mut egui::Ui) {
        let versions: Vec<BundleInfo> = self.bundles.clone().unwrap_or_default();
        let current = match self.settings.version.clone() {
            Some(v) if versions.iter().any(|b| b.version == v) => v,
            _ => "none".to_string(),
        };
        let mut chosen = None;
        let mut get_another = false;
        // Keyed by how many versions there are: egui keeps a list's last size, which would
        // hide one after getting a version.
        style::combo_box(
            ui,
            egui::ComboBox::from_id_salt(("version", versions.len()))
                .selected_text(current.as_str())
                .width(120.0)
                .height(320.0),
            |ui| {
                for bundle in &versions {
                    let label = ui
                        .selectable_label(bundle.version == current, &bundle.version)
                        .on_hover_text(match bundle.unchecked_version() {
                            Some(unchecked) => unchecked.to_string(),
                            None => format!("Minecraft {}", bundle.version),
                        });
                    if label.clicked() {
                        chosen = Some(bundle.clone());
                    }
                }
                ui.separator();
                get_another = ui.button("Get another version…").clicked();
            },
        );
        if let Some(bundle) = chosen {
            let closed = self.closing_world();
            self.save = None;
            self.open(ui.ctx(), &bundle);
            if let Some(toast) = closed {
                self.toast(ui.ctx(), toast);
            }
        }
        if get_another {
            self.open_settings(Some(settings::Section::GameVersions));
            ui.close();
        }
    }

    /// The pinned seeds: the worlds the user named.
    fn pinned_list(&mut self, ui: &mut egui::Ui) {
        let mut pinned: Vec<WorldData> = self
            .store
            .data
            .worlds
            .iter()
            .filter(|w| w.name.is_some())
            .cloned()
            .collect();
        pinned.sort_by_key(|w| std::cmp::Reverse(w.opened));
        list_heading_with(ui, "Pinned seeds", Some("Name a seed in Places to pin it"));
        let mut chosen = None;
        for world in &pinned {
            let markers = world.live_markers().count();
            let mut detail = vec![match &world.key.save {
                Some(_) => "Minecraft world".to_string(),
                None => world.key.seed.to_string(),
            }];
            detail.extend(world.version.clone());
            if markers > 0 {
                detail.push(plural(markers, "marker"));
            }
            let shown = self.world_key.as_ref() == Some(&world.key);
            let row = Row {
                icon: RowIcon::Pin,
                title: egui::RichText::new(world.name.clone().unwrap_or_default()),
                detail: egui::RichText::new(detail.join(" · ")).monospace(),
                end: if shown {
                    RowEnd::Shown
                } else {
                    RowEnd::Nothing
                },
                hover: format!("Seed {}", world.key.seed),
            };
            if self.row(ui, row).open {
                chosen = Some(world.key.clone());
            }
        }
        if let Some(key) = chosen {
            ui.close();
            self.open_kept_world(ui.ctx(), &key);
        }
    }

    /// The recent seeds, newest first: each can be removed, but not the one shown.
    fn recent_list(&mut self, ui: &mut egui::Ui) {
        let mut recent: Vec<WorldData> = self
            .store
            .data
            .worlds
            .iter()
            .filter(|w| w.name.is_none() && w.key.save.is_none())
            .cloned()
            .collect();
        if recent.is_empty() {
            return;
        }
        recent.sort_by_key(|w| std::cmp::Reverse(w.opened));
        list_heading(ui, "Recent");
        let now = now();
        let (mut chosen, mut removed) = (None, None);
        for world in &recent {
            let shown = self.world_key.as_ref() == Some(&world.key);
            let mut detail = Vec::from_iter(world.version.clone());
            detail.push(if shown {
                "showing now".to_string()
            } else {
                when(now, world.opened)
            });
            let row = Row {
                icon: RowIcon::Emblem(Emblem::Seed),
                title: egui::RichText::new(world.key.seed.to_string()).monospace(),
                detail: egui::RichText::new(detail.join(" · ")),
                end: if shown {
                    RowEnd::Shown
                } else {
                    RowEnd::Remove("Remove from recent")
                },
                hover: format!("Seed {}", world.key.seed),
            };
            let clicks = self.row(ui, row);
            if clicks.remove {
                removed = Some(world.key.clone());
            } else if clicks.open {
                chosen = Some(world.key.clone());
            }
        }
        if let Some(key) = removed {
            self.remove_recent(ui.ctx(), &key);
        }
        if let Some(key) = chosen {
            ui.close();
            self.open_kept_world(ui.ctx(), &key);
        }
    }

    /// Opens a pinned or recent world, closing a Minecraft world if one is shown and this isn't
    /// it.
    fn open_kept_world(&mut self, ctx: &egui::Context, key: &WorldKey) {
        let closed = self.closing_world().filter(|_| key.save.is_none());
        self.open_world_entry(ctx, key);
        if let Some(toast) = closed {
            self.toast(ctx, toast);
        }
    }

    /// Removes a world from the recent list, with everything kept for it, and says so with
    /// Undo.
    pub(super) fn remove_recent(&mut self, ctx: &egui::Context, key: &WorldKey) {
        let Some(world) = self.store.data.forget(key) else {
            return;
        };
        self.store.changed();
        let markers = world.live_markers().count();
        let text = if markers > 0 {
            format!(
                "Removed {} and its {} from recent",
                key.seed,
                plural(markers, "marker")
            )
        } else {
            format!("Removed {} from recent", key.seed)
        };
        let toast = toast::Toast::info(text).with_undo(toast::Undo::Forgotten(Box::new(world)));
        self.toast(ctx, toast);
    }

    /// Lists the launchers' worlds again, in the background, unless that's under way.
    pub(super) fn list_saves(&mut self, ctx: &egui::Context) {
        if self.listing_saves.is_none() {
            self.listing_saves = Some(Pending::spawn(ctx, listed_saves));
        }
    }

    /// The Minecraft worlds in the launchers' folders, most recently played first, with a
    /// filter.
    fn minecraft_worlds(&mut self, ui: &mut egui::Ui) {
        list_heading(ui, "Your Minecraft worlds");
        // Taken out while the rows draw, which borrow the app, and put back after.
        let Some(saves) = self.saves.take() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new("Looking in the launchers' folders…")
                        .small()
                        .color(style::FAINT),
                );
            });
            return;
        };
        if saves.is_empty() {
            ui.label(
                egui::RichText::new("No worlds in the launchers' folders.")
                    .small()
                    .color(style::FAINT),
            );
            self.saves = Some(saves);
            return;
        }
        ui.add(
            style::text_box(&mut self.save_filter)
                .hint_text(format!("Filter {}", plural(saves.len(), "world")))
                .desired_width(ui.available_width()),
        );
        ui.add_space(4.0);
        let needle = self.save_filter.to_lowercase();
        let now = now();
        let here: Vec<String> = self
            .bundles
            .iter()
            .flatten()
            .map(|b| b.version.clone())
            .collect();
        let mut chosen = None;
        for listed in saves
            .iter()
            .filter(|s| s.title().to_lowercase().contains(&needle))
        {
            let mut detail = vec![listed.save.launcher.clone()];
            if let Some(played) = listed.played {
                detail.push(format!("played {}", when(now, played)));
            }
            if let Some(version) = &listed.version {
                detail.push(version.clone());
                if gettable(version, &here) {
                    detail.push("get it".to_string());
                }
            }
            let shown = self
                .save
                .as_ref()
                .is_some_and(|r| r.save.dir == listed.save.dir);
            let row = Row {
                icon: RowIcon::Emblem(Emblem::World),
                title: egui::RichText::new(listed.title()),
                detail: egui::RichText::new(detail.join(" · ")),
                end: if shown {
                    RowEnd::Shown
                } else {
                    RowEnd::Nothing
                },
                hover: listed.save.dir.display().to_string(),
            };
            if self.row(ui, row).open {
                chosen = Some(listed.save.dir.clone());
            }
        }
        self.saves = Some(saves);
        if let Some(dir) = chosen {
            ui.close();
            self.open_save(ui.ctx(), dir);
        }
    }

    /// One row of a list: its picture, two lines, and what's at its right.
    fn row(&self, ui: &mut egui::Ui, row: Row) -> RowClicks {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click());
        let response = response.on_hover_text(&row.hover);
        let shown = matches!(row.end, RowEnd::Shown);
        if response.hovered() || shown {
            ui.painter()
                .rect_filled(rect, style::CONTROL_CORNER, style::SURFACE);
        }
        let square = Rect::from_center_size(
            Pos2::new(rect.left() + 10.0 + 14.0, rect.center().y),
            Vec2::splat(28.0),
        );
        match row.icon {
            RowIcon::Pin => {
                ui.painter()
                    .rect_filled(square, style::INNER_CORNER, style::RAISED);
                icons::tool(Tool::Pin, 14.0, style::ACCENT).paint_at(
                    ui,
                    Rect::from_center_size(square.center(), Vec2::splat(14.0)),
                );
            }
            RowIcon::Emblem(emblem) => {
                ui.painter()
                    .rect_filled(square, style::INNER_CORNER, style::GROUND);
                self.icons
                    .paint_emblem(ui.painter(), emblem, square.center(), 2);
            }
        }
        let mut clicks = RowClicks::default();
        // The right end first, so the text knows how much room it has.
        let mut right = rect.right() - 10.0;
        match row.end {
            RowEnd::Nothing => {}
            RowEnd::Shown => {
                let check = Rect::from_center_size(
                    Pos2::new(right - 8.0, rect.center().y),
                    Vec2::splat(15.0),
                );
                icons::tool(Tool::Check, 15.0, style::GOOD).paint_at(ui, check);
                right = check.left() - 8.0;
            }
            RowEnd::Remove(hint) => {
                let at = Rect::from_center_size(
                    Pos2::new(right - 12.0, rect.center().y),
                    Vec2::splat(26.0),
                );
                let remove = ui
                    .put(
                        at,
                        egui::Button::image(icons::tool(Tool::Close, 12.0, style::MUTED))
                            .frame_when_inactive(false),
                    )
                    .on_hover_text(hint);
                clicks.remove = remove.clicked();
                right = at.left() - 6.0;
            }
        }
        let left = square.right() + 10.0;
        let width = (right - left).max(20.0);
        let title = egui::WidgetText::from(row.title.color(style::TEXT)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width,
            egui::TextStyle::Body,
        );
        let detail = egui::WidgetText::from(row.detail.small().color(style::FAINT)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width,
            egui::TextStyle::Small,
        );
        let top = rect.center().y - (title.size().y + detail.size().y) / 2.0;
        let title_height = title.size().y;
        ui.painter()
            .galley(Pos2::new(left, top), title, style::TEXT);
        ui.painter()
            .galley(Pos2::new(left, top + title_height), detail, style::FAINT);
        clicks.open = response.clicked() && !clicks.remove;
        clicks
    }
}

/// The room at the seed field's right end for Copy.
const COPY_ROOM: f32 = 34.0;

/// A list's heading in the popover.
fn list_heading(ui: &mut egui::Ui, text: &str) {
    list_heading_with(ui, text, None);
}

/// A list's heading with a note at the right, every heading at the same left edge.
fn list_heading_with(ui: &mut egui::Ui, text: &str, note: Option<&str>) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(style::label(text).color(style::FAINT));
        if let Some(note) = note {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(note).small().color(style::FAINT));
            });
        }
    });
    ui.add_space(2.0);
}

/// `count` of `what`, with an s if it isn't one.
fn plural(count: usize, what: &str) -> String {
    if count == 1 {
        format!("1 {what}")
    } else {
        format!("{count} {what}s")
    }
}

/// The month names, for times past a few weeks.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// When `then` was, said from `now` (both in milliseconds since 1970): "just now", "5 minutes
/// ago", "yesterday", "last week", "in March", "in March 2025".
pub(super) fn when(now: i64, then: i64) -> String {
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let ago = now.saturating_sub(then).max(0);
    let count = |n: i64, unit: &str| {
        if n == 1 {
            format!("1 {unit} ago")
        } else {
            format!("{n} {unit}s ago")
        }
    };
    match ago {
        _ if ago < MINUTE => "just now".to_string(),
        _ if ago < HOUR => count(ago / MINUTE, "minute"),
        _ if ago < DAY => count(ago / HOUR, "hour"),
        _ if ago < 2 * DAY => "yesterday".to_string(),
        _ if ago < 7 * DAY => count(ago / DAY, "day"),
        _ if ago < 14 * DAY => "last week".to_string(),
        _ if ago < 35 * DAY => count(ago / (7 * DAY), "week"),
        _ => {
            let (year, month) = year_month(then);
            let month = MONTHS[month as usize - 1];
            if year == year_month(now).0 {
                format!("in {month}")
            } else {
                format!("in {month} {year}")
            }
        }
    }
}

/// The year and month (1 to 12), in UTC, of a time in milliseconds since 1970: Howard
/// Hinnant's `civil_from_days`.
fn year_month(millis: i64) -> (i64, u32) {
    let days = millis.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u32)
}

/// Whether a world's game version is one spyglass checks but this computer doesn't have yet,
/// so the list marks it "get it".
fn gettable(version: &str, here: &[String]) -> bool {
    spyglass::CHECKED.iter().any(|c| c.id == version) && !here.iter().any(|h| h == version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_said_as_a_person_would() {
        const DAY: i64 = 86_400_000;
        // 2026-12-03 12:00 UTC.
        let now = 1_796_299_200_000;
        assert_eq!(when(now, now - 30_000), "just now");
        assert_eq!(when(now, now - 60_000), "1 minute ago");
        assert_eq!(when(now, now - 5 * 3_600_000), "5 hours ago");
        assert_eq!(when(now, now - DAY - 1), "yesterday");
        assert_eq!(when(now, now - 3 * DAY), "3 days ago");
        assert_eq!(when(now, now - 10 * DAY), "last week");
        assert_eq!(when(now, now - 21 * DAY), "3 weeks ago");
        assert_eq!(when(now, now - 250 * DAY), "in March");
        assert_eq!(when(now, now - 400 * DAY), "in October 2025");
        // A clock set back says now, not a time to come.
        assert_eq!(when(now, now + DAY), "just now");
    }

    #[test]
    fn only_checked_versions_not_here_are_marked_get_it() {
        let here = ["26.3".to_string()];
        assert!(gettable("26.2", &here));
        assert!(!gettable("26.3", &here));
        assert!(!gettable("1.12.2", &here));
    }

    #[test]
    fn months_are_the_calendar_s() {
        assert_eq!(year_month(0), (1970, 1));
        // 2000-02-29 and 2000-03-01.
        assert_eq!(year_month(951_782_400_000), (2000, 2));
        assert_eq!(year_month(951_868_800_000), (2000, 3));
        assert_eq!(year_month(-1), (1969, 12));
    }
}
