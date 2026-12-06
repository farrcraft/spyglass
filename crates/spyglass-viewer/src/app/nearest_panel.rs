//! Find › Nearest (`docs/specs/viewer-design.md#find`): what to find, from where, and the
//! answer, numbered as its pins on the map. The right-click menu's Nearest items run here too.

use super::*;
use crate::icons::Tool;
use crate::style::{self, ButtonKind};
use spyglass::Stop;

/// What Find › Nearest is set to find, and the find running.
#[derive(Default)]
pub(super) struct Nearest {
    /// What to find; `None` until the user picks something.
    pub target: Option<Target>,
    /// The block to find from; `None` for the view's center.
    pub from: Option<[i32; 3]>,
    /// Whether the next click on the map picks the block to find from.
    pub picking: bool,
    /// The target list's filter, as typed.
    pub filter: String,
    /// The answer's row chosen, by its block (x, z): tinted in the list, its pin amber.
    pub selected: Option<[i32; 2]>,
    /// Raised to stop the find running.
    pub stop: Stop,
}

impl App {
    /// Find › Nearest: the target, From, **Find nearest**, then the answer.
    pub(super) fn nearest_section(&mut self, ui: &mut egui::Ui) {
        let Some(world) = self.world else {
            return;
        };
        style::heading(ui, "Nearest");
        self.target_picker(ui, world);
        ui.add_space(6.0);
        style::heading(ui, "From");
        self.start_row(ui);
        ui.add_space(8.0);

        let running = self.locating.is_some();
        let why = self.why_not_find(world);
        let button = style::button("Find nearest", ButtonKind::Primary).full_width();
        if style::add_or(ui, why.as_deref(), button).clicked()
            && let Some(target) = self.nearest.target.clone()
        {
            let from = self.nearest_from();
            self.locate(ui.ctx(), target, from);
        }
        if running {
            let what = match &self.nearest.target {
                Some(target) => format!("Finding the nearest {}…", target.name().to_lowercase()),
                None => "Finding…".to_string(),
            };
            if style::progress(ui, None, &what, true) {
                self.stop_locate();
            }
            return;
        }
        ui.add_space(4.0);
        self.nearest_answer(ui);
    }

    /// Why **Find nearest** can't run now, if it can't.
    pub(super) fn why_not_find(&self, world: &World) -> Option<String> {
        let Some(target) = &self.nearest.target else {
            return Some("Choose what to find above.".to_string());
        };
        if self.shown.is_none() {
            return Some("Wait for the map to load.".to_string());
        }
        if self.locating.is_some() {
            return Some("A find is running: stop it first.".to_string());
        }
        if matches!(target, Target::Structure { .. }) && !self.structures_generate() {
            return Some("Structures don't generate in this world.".to_string());
        }
        if let Target::Structure { ids, .. } = target
            && !ids.iter().any(|id| world.structure_generates(id))
        {
            return Some(format!(
                "{} don't generate in this dimension.",
                target.name()
            ));
        }
        None
    }

    /// The block a find starts from: the picked one, or the view's center at the map's height.
    pub(super) fn nearest_from(&self) -> [i32; 3] {
        self.nearest.from.unwrap_or_else(|| {
            let [x, z] = self.settings.view.centre;
            [x.floor() as i32, self.settings.view.y, z.floor() as i32]
        })
    }

    /// The target: a full-width field with its icon and name, opening the list of what can be
    /// found, as wide as the field.
    fn target_picker(&mut self, ui: &mut egui::Ui, world: &'static World) {
        let size = egui::vec2(ui.available_width(), style::FIELD_HEIGHT);
        let (rect, field) = ui.allocate_exact_size(size, Sense::click());
        style::paint_field(ui, rect, field.hovered());
        let inside = rect.shrink2(egui::vec2(10.0, 0.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inside)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                match &self.nearest.target {
                    Some(target) => {
                        self.target_icon(ui, world, target);
                        ui.add(egui::Label::new(target.name()).selectable(false).truncate());
                    }
                    None => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Choose a structure, feature or biome")
                                    .color(style::FAINT),
                            )
                            .selectable(false)
                            .truncate(),
                        );
                    }
                }
            },
        );
        let chevron = Rect::from_center_size(
            egui::pos2(inside.right() - 7.0, inside.center().y),
            Vec2::splat(14.0),
        );
        icons::tool(Tool::ChevronDown, 14.0, style::FAINT).paint_at(ui, chevron);
        let mut picked = None;
        egui::Popup::menu(&field)
            .gap(4.0)
            .width(rect.width())
            .show(|ui| {
                picked = self.target_list(ui, world);
            });
        if let Some(target) = picked {
            self.nearest.target = Some(target);
            self.nearest.filter.clear();
        }
    }

    /// What can be found in `world`, in groups: structures by family, features, the Loot item,
    /// and biomes, each with its group's heading. Find › Nearest's list and the command bar's
    /// Find nearest both list these.
    pub(super) fn nearest_targets(&self, world: &World) -> Vec<(&'static str, Target)> {
        let mut targets = Vec::new();
        let mut families: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in world
            .structures()
            .filter(|id| world.structure_generates(id))
        {
            families
                .entry(icons::family_name(id))
                .or_default()
                .push(id.to_string());
        }
        for (name, ids) in families {
            targets.push(("Structures", Target::Structure { name, ids }));
        }
        for (name, placed) in icons::FEATURE_KINDS {
            targets.push((
                "Features",
                Target::Feature {
                    name: name.to_string(),
                    placed: placed.iter().map(|p| p.to_string()).collect(),
                },
            ));
        }
        if let Some(item) = self.selection.loot.as_ref() {
            targets.push(("Loot", Target::Loot(item.argument().to_string())));
        }
        let mut biomes: Vec<&String> = world.biomes().iter().collect();
        biomes.sort_unstable_by_key(|id| spyglass::display_name(id));
        for id in biomes {
            targets.push(("Biomes", Target::Biome(id.clone())));
        }
        targets
    }

    /// The list of what can be found, in groups: structures by family, features, the Loot
    /// item, and biomes, each with its icon. A filter narrows it. The one clicked, if any.
    fn target_list(&mut self, ui: &mut egui::Ui, world: &'static World) -> Option<Target> {
        ui.add(
            style::text_box(&mut self.nearest.filter)
                .hint_text("Filter")
                .desired_width(ui.available_width()),
        )
        .request_focus();
        let needle = self.nearest.filter.to_lowercase();
        let targets: Vec<(&str, Target)> = self
            .nearest_targets(world)
            .into_iter()
            .filter(|(_, target)| {
                needle.is_empty()
                    || target.name().to_lowercase().contains(&needle)
                    || target_ids(target).contains(&needle)
            })
            .collect();

        let mut picked = None;
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                let mut group = "";
                for (heading, target) in targets {
                    if heading != group {
                        style::heading(ui, heading);
                        group = heading;
                    }
                    let chosen = self.nearest.target.as_ref() == Some(&target);
                    let row = ui
                        .horizontal(|ui| {
                            self.target_icon(ui, world, &target);
                            ui.selectable_label(chosen, target.name())
                        })
                        .inner;
                    if row.clicked() {
                        picked = Some(target);
                        ui.close();
                    }
                }
                if group.is_empty() {
                    ui.label(egui::RichText::new("Nothing fits the filter.").color(style::MUTED));
                }
            });
        picked
    }

    /// `target`'s icon, 24 points: a structure's from the icon set, a feature's diamond, a
    /// biome's color, or a container's for the Loot item.
    pub(super) fn target_icon(&self, ui: &mut egui::Ui, world: &World, target: &Target) {
        let side = 24.0;
        match target {
            Target::Structure { ids, .. } => {
                let id = ids.first().map_or("", String::as_str);
                let set = world.structure_set(id).unwrap_or_default();
                let look = self
                    .icons
                    .chosen(&self.settings.icon_set)
                    .structure(id, set);
                map_icons::show(ui, look, set, 2, 1.0);
            }
            Target::Feature { placed, .. } => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
                let [r, g, b] = spyglass::feature_colour(placed.first().map_or("", String::as_str));
                let c = rect.center();
                let half = 7.0;
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        c + egui::vec2(0.0, -half),
                        c + egui::vec2(half, 0.0),
                        c + egui::vec2(0.0, half),
                        c + egui::vec2(-half, 0.0),
                    ],
                    Color32::from_rgb(r, g, b),
                    egui::Stroke::new(1.5, style::GROUND),
                ));
            }
            Target::Biome(id) => swatch(ui, side, spyglass::biome_colour(id)),
            Target::Loot(_) => {
                let [r, g, b] = [
                    style::CONTAINER.r(),
                    style::CONTAINER.g(),
                    style::CONTAINER.b(),
                ];
                swatch(ui, side, [r, g, b]);
            }
        }
    }

    /// From: a field with a crosshair, saying where the find starts (the view's center, or a
    /// block picked on the map) and its coordinates, with **Pick…** beside it at its height
    /// and, once picked, **Center** to go back to the view's.
    fn start_row(&mut self, ui: &mut egui::Ui) {
        let row = egui::vec2(ui.available_width(), style::CONTROL_HEIGHT);
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if self.nearest.picking {
                    if ui.add(style::button("Cancel", ButtonKind::Ghost)).clicked() {
                        self.nearest.picking = false;
                    }
                } else {
                    if ui
                        .add(style::button("Pick…", ButtonKind::Secondary))
                        .on_hover_text("Click a block on the map to find from it")
                        .clicked()
                    {
                        self.nearest.picking = true;
                    }
                    if self.nearest.from.is_some()
                        && ui
                            .add(style::button("Center", ButtonKind::Ghost))
                            .on_hover_text("Find from the view's center")
                            .clicked()
                    {
                        self.nearest.from = None;
                    }
                }
                let size = egui::vec2(ui.available_width(), style::CONTROL_HEIGHT);
                let (rect, field) = ui.allocate_exact_size(size, Sense::hover());
                style::paint_field(ui, rect, false);
                let inside = rect.shrink2(egui::vec2(10.0, 0.0));
                let painter = ui.painter();
                let icon = Rect::from_center_size(
                    egui::pos2(inside.left() + 7.0, inside.center().y),
                    Vec2::splat(14.0),
                );
                icons::tool(Tool::Center, 14.0, style::MUTED).paint_at(ui, icon);
                let left = icon.right() + 8.0;
                let middle = |size: Vec2| inside.center().y - size.y / 2.0;
                let font = style::font(ui.ctx(), egui::TextStyle::Body);
                if self.nearest.picking {
                    let what = painter.layout_no_wrap("Click the map…".into(), font, style::ACCENT);
                    painter.galley(egui::pos2(left, middle(what.size())), what, style::ACCENT);
                    return;
                }
                let what = if self.nearest.from.is_some() {
                    "Picked block"
                } else {
                    "View center"
                };
                let [x, y, z] = self.nearest_from();
                let y = self.nearest.from.map(|_| y);
                let position = status_bar::block_position(x, y, z);
                field.on_hover_text(format!("{what}: {position}"));
                let at = painter.layout_no_wrap(
                    position,
                    style::font(ui.ctx(), egui::TextStyle::Monospace),
                    style::FAINT,
                );
                let words = painter.layout_no_wrap(what.into(), font, style::TEXT);
                // The words and the coordinates at the right where both fit; else the
                // coordinates alone, which say more.
                if left + words.size().x + 8.0 + at.size().x <= inside.right() {
                    painter.galley(egui::pos2(left, middle(words.size())), words, style::TEXT);
                    let right = inside.right() - at.size().x;
                    painter.galley(egui::pos2(right, middle(at.size())), at, style::FAINT);
                } else {
                    painter.galley(egui::pos2(left, middle(at.size())), at, style::MUTED);
                }
            },
        );
    }

    /// The last find's answer: numbered rows to go to, `/locate`'s answer where it differs,
    /// what to know about it, and **Clear**.
    fn nearest_answer(&mut self, ui: &mut egui::Ui) {
        let mut go = None;
        let mut clear = false;
        match &self.found {
            Some(Ok(found)) => {
                ui.horizontal(|ui| {
                    let rows = found.rows().len();
                    let [x, y, z] = found.from;
                    let what = match rows {
                        0 => "None found".to_string(),
                        1 => "1 place".to_string(),
                        n => format!("{n} places"),
                    };
                    ui.label(style::strong(what)).on_hover_text(format!(
                        "{} from {}",
                        found.target.name(),
                        status_bar::block_position(x, Some(y), z)
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        clear = ui
                            .add(style::small_button("Clear", ButtonKind::Ghost))
                            .on_hover_text("Clear the answer and its pins")
                            .clicked();
                    });
                });
                if let Some(row) = hit_rows(ui, found.rows(), self.nearest.selected) {
                    self.nearest.selected = Some(row);
                    go = Some(row);
                }
                if let Some(hit) = found.locate_answer() {
                    ui.add_space(4.0);
                    if locate_card(ui, hit) {
                        go = Some([hit.x, hit.z]);
                    }
                }
                if let Some(note) = &found.note {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(egui::RichText::new(note).small().color(style::FAINT))
                            .wrap(),
                    );
                }
            }
            Some(Err(e)) => {
                ui.colored_label(style::ERROR, e);
            }
            None => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "Choose a structure, feature or biome, then Find nearest. Its pins \
                             are numbered on the map as here.",
                        )
                        .small()
                        .color(style::FAINT),
                    )
                    .wrap(),
                );
            }
        }
        if let Some([x, z]) = go {
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        }
        if clear {
            self.found = None;
        }
    }

    /// Starts finding `target` from `from`, stopping any find running.
    pub(super) fn locate(&mut self, ctx: &egui::Context, target: Target, from: [i32; 3]) {
        let Some(session) = self.shown.as_ref().map(|s| s.session.clone()) else {
            return;
        };
        self.stop_locate();
        let confirm = self.settings.confirm;
        let stop = Stop::new();
        self.nearest.stop = stop.clone();
        self.nearest.target = Some(target.clone());
        self.found = None;
        self.locating = Some(Pending::spawn(ctx, move || {
            locate::run(&session, target, from, confirm, &stop)
        }));
    }

    /// Stops the find running, if one is: it gives up within a fraction of a second, and its
    /// answer is never shown.
    pub(super) fn stop_locate(&mut self) {
        self.nearest.stop.stop();
        self.locating = None;
    }
}

/// A find's rows, in four columns: a numbered badge as on its pin, the position, the distance
/// right-aligned and the certainty. The `selected` row is tinted and its badge amber, as its
/// pin is. The block of the row clicked, to choose and go to.
fn hit_rows(
    ui: &mut egui::Ui,
    hits: &[locate::Hit],
    selected: Option<[i32; 2]>,
) -> Option<[i32; 2]> {
    const ROW: f32 = 36.0;
    const BADGE: f32 = 22.0;
    const CERTAINTY: f32 = 74.0;
    const GAP: f32 = 8.0;
    let mut go = None;
    let mono = style::font(ui.ctx(), egui::TextStyle::Monospace);
    let small = style::font(ui.ctx(), egui::TextStyle::Small);
    for (i, hit) in hits.iter().enumerate() {
        let block = [hit.x, hit.z];
        let chosen = selected == Some(block);
        let (rect, row) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click());
        row.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::ListItem,
                true,
                chosen,
                status_bar::block_position(hit.x, None, hit.z),
            )
        });
        let row = row.on_hover_text(format!("{}. Go there.", hit.what));
        if row.clicked() {
            go = Some(block);
        }
        let painter = ui.painter();
        if chosen {
            painter.rect_filled(rect, style::INNER_CORNER, style::ACCENT_SOFT);
        } else if row.hovered() {
            painter.rect_filled(rect, style::INNER_CORNER, style::RAISED);
        }
        let middle = rect.center().y;
        let mut left = rect.left() + 6.0;
        // The badge: the pin's number in a circle, amber when chosen.
        let (fill, ink) = if chosen {
            (style::ACCENT, style::GROUND)
        } else {
            (style::RAISED, style::MUTED)
        };
        let badge = egui::pos2(left + BADGE / 2.0, middle);
        painter.circle_filled(badge, 10.0, fill);
        painter.text(
            badge,
            egui::Align2::CENTER_CENTER,
            (i + 1).to_string(),
            small.clone(),
            ink,
        );
        left += BADGE + GAP;
        let right = rect.right() - 6.0;
        let certainty_left = right - CERTAINTY;
        let distance_right = certainty_left - GAP;
        painter.text(
            egui::pos2(left, middle),
            egui::Align2::LEFT_CENTER,
            status_bar::block_position(hit.x, None, hit.z),
            mono.clone(),
            style::TEXT,
        );
        painter.text(
            egui::pos2(distance_right, middle),
            egui::Align2::RIGHT_CENTER,
            style::thousands(u64::from(hit.blocks_away.unsigned_abs())),
            mono.clone(),
            style::MUTED,
        );
        let certainty = Rect::from_min_max(
            egui::pos2(certainty_left, rect.top()),
            egui::pos2(right, rect.bottom()),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(certainty)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| Certainty::found(hit.saved, hit.certain).show(ui),
        );
    }
    go
}

/// Minecraft's `/locate` answer, where it isn't the nearest, in a small card with a terminal
/// icon. Whether it was clicked, to go there.
fn locate_card(ui: &mut egui::Ui, hit: &locate::Hit) -> bool {
    let card = egui::Frame::new()
        .fill(style::SURFACE)
        .stroke(egui::Stroke::new(1.0, style::BORDER))
        .corner_radius(style::CARD_CORNER)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(icons::tool(Tool::Command, 14.0, style::MUTED));
                let mut job = egui::text::LayoutJob::default();
                let small = style::font(ui.ctx(), egui::TextStyle::Small);
                let mono = style::font(ui.ctx(), egui::TextStyle::Monospace);
                let plain = |colour| egui::TextFormat::simple(small.clone(), colour);
                job.append("Minecraft's ", 0.0, plain(style::MUTED));
                job.append(
                    "/locate",
                    0.0,
                    egui::TextFormat::simple(mono.clone(), style::MUTED),
                );
                job.append(" from here answers ", 0.0, plain(style::MUTED));
                job.append(
                    &status_bar::block_position(hit.x, hit.y, hit.z),
                    0.0,
                    egui::TextFormat::simple(mono, style::TEXT),
                );
                job.append(
                    &format!(
                        ", {} blocks away.",
                        style::thousands(u64::from(hit.blocks_away.unsigned_abs()))
                    ),
                    0.0,
                    plain(style::MUTED),
                );
                // Wrapped in what's left beside the "i".
                let room = egui::vec2(ui.available_width() - 24.0, 0.0);
                ui.allocate_ui(room, |ui| {
                    ui.add(egui::Label::new(job).selectable(false).wrap());
                });
                style::info(
                    ui,
                    "/locate takes the first start in its search order, which isn't always the \
                     nearest.",
                );
            });
        });
    let response = ui.interact(
        card.response.rect,
        ui.scope_id().with(("locate card", hit.x, hit.z)),
        Sense::click(),
    );
    response.on_hover_text("Go there").clicked()
}

/// `target`'s ids, space-separated, which a filter also matches: a family's structures, a
/// feature's placed features, a biome or an item.
pub(super) fn target_ids(target: &Target) -> String {
    match target {
        Target::Structure { ids, .. } => ids.join(" "),
        Target::Feature { placed, .. } => placed.join(" "),
        Target::Biome(id) | Target::Loot(id) => id.clone(),
    }
}

/// A square of `[r, g, b]`, `side` points, for a biome or a container in a list.
pub(super) fn swatch(ui: &mut egui::Ui, side: f32, [r, g, b]: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_center_size(rect.center(), egui::vec2(12.0, 12.0)),
        3.0,
        Color32::from_rgb(r, g, b),
    );
}
