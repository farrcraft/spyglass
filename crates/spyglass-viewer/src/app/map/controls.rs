//! The controls over the map, the legend, the open search hit's card and the scale bar.

use super::*;

/// The scale bar's longest length, in points.
const SCALE_BAR: f32 = 120.0;
/// The scale bar's card: its height, and its margin from the map's edges.
const SCALE_BAR_HEIGHT: f32 = 30.0;
const SCALE_BAR_MARGIN: f32 = 12.0;

/// The right edge's column: each control in it is this wide (the viewer design's Map).
const EDGE_WIDTH: f32 = 40.0;

/// Zoom's + and − cells, and the scale's between them.
const ZOOM_CELL: f32 = 36.0;
const ZOOM_SCALE_CELL: f32 = 22.0;

/// The height track's longest and shortest lengths, in points: shorter in a small window,
/// so the column leaves room for the legend.
const HEIGHT_TRACK: std::ops::RangeInclusive<f32> = 40.0..=150.0;

/// The height card's height less its track's: its caption, its y, Surface, and the room
/// between them.
const HEIGHT_CARD_REST: f32 = 92.0;

/// The column's height less the track's: zoom, the height card's rest, spawn, and the gaps
/// between them.
const EDGE_REST: f32 = 2.0 * ZOOM_CELL + ZOOM_SCALE_CELL + HEIGHT_CARD_REST + EDGE_WIDTH + 16.0;

/// The room kept under the column for the legend.
const LEGEND_ROOM: f32 = 130.0;

/// The frame of one of the right edge's controls: the overlay's, with nothing inside it but
/// what's painted.
fn edge_frame() -> egui::Frame {
    style::overlay().inner_margin(egui::Margin::ZERO)
}

impl App {
    /// The controls over the map: the open search hit's card (top left), and the right edge's
    /// column of zoom, height and center on spawn (top right). Returns the column's rect.
    pub(super) fn map_controls(&mut self, ui: &mut egui::Ui, rect: Rect, spawn: [i32; 2]) -> Rect {
        let inner = rect.shrink(12.0);
        let step = self.hit_card_corner(ui, inner);
        if step != 0 {
            self.step_opened(ui.ctx(), step);
        }
        self.edge_controls(ui, inner, Some(spawn))
    }

    /// Top left: the open search hit's card. Returns its step through the hit's list: 1, −1
    /// or 0.
    pub(super) fn hit_card_corner(&mut self, ui: &mut egui::Ui, inner: Rect) -> isize {
        let rank = self.opened_rank();
        let pinned = self.here().and_then(|w| w.name.clone());
        let mut asked = HitCardAsks::default();
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                if let Some(opened) = &self.opened
                    && self
                        .shown
                        .as_ref()
                        .is_some_and(|s| s.session.seed() == opened.seed)
                {
                    asked = hit_card(ui, opened, rank, pinned.as_deref());
                }
            },
        );
        if asked.copy
            && let Some(opened) = &self.opened
        {
            self.copy_seed(ui.ctx(), opened.seed);
        }
        if asked.pin
            && let Some(opened) = &self.opened
        {
            let (seed, name) = (opened.seed, opened.pin_name.clone());
            if let Some(here) = self.here_mut() {
                here.set_name(Some(name.clone()));
                // Places' name box shows the new name.
                self.world_name = (self.world_key.clone(), name.clone());
                let text = if name == format!("Seed {seed}") {
                    format!("Pinned seed {seed}")
                } else {
                    format!("Pinned seed {seed} as “{name}”")
                };
                self.toast(ui.ctx(), toast::Toast::done(text));
            }
        }
        if asked.close {
            self.opened = None;
        }
        asked.step
    }

    /// The right edge's column, top down: zoom (+, the scale, −), the height slider with
    /// Surface, then center on the spawn where there is one (the Overworld) and it's known: not
    /// while the world loads. Returns its rect.
    pub(super) fn edge_controls(
        &mut self,
        ui: &mut egui::Ui,
        inner: Rect,
        spawn: Option<[i32; 2]>,
    ) -> Rect {
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Max)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                self.zoom_control(ui);
                let track = (inner.height() - EDGE_REST - LEGEND_ROOM)
                    .clamp(*HEIGHT_TRACK.start(), *HEIGHT_TRACK.end());
                self.height_control(ui, track);
                if let Some(spawn) = spawn
                    && self.spawn_allowed()
                {
                    self.spawn_control(ui, spawn);
                }
            },
        )
        .response
        .rect
    }

    /// Zoom, top down: +, the scale between two rules, −.
    fn zoom_control(&mut self, ui: &mut egui::Ui) {
        let number = style::font(ui.ctx(), egui::TextStyle::Monospace);
        edge_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let view = &mut self.settings.view;
            if zoom_cell(ui, true).on_hover_text("Zoom in (+)").clicked() {
                view.zoom(true, [0.0, 0.0]);
            }
            let (scale, response) =
                ui.allocate_exact_size(egui::vec2(EDGE_WIDTH, ZOOM_SCALE_CELL), Sense::hover());
            let painter = ui.painter();
            for y in [scale.top(), scale.bottom() - 1.0] {
                let rule =
                    Rect::from_min_size(Pos2::new(scale.left(), y), egui::vec2(EDGE_WIDTH, 1.0));
                painter.rect_filled(rule, 0.0, style::LINE);
            }
            painter.text(
                scale.center(),
                egui::Align2::CENTER_CENTER,
                format!("1:{}", view.scale),
                number,
                style::MUTED,
            );
            response.on_hover_text(format!(
                "1 pixel = {} block{}",
                view.scale,
                if view.scale == 1 { "" } else { "s" }
            ));
            if zoom_cell(ui, false).on_hover_text("Zoom out (−)").clicked() {
                view.zoom(false, [0.0, 0.0]);
            }
        });
    }

    /// The height the map is drawn at: a Y caption, a track `track` long over the level,
    /// the y's value, and SURF, which sets it to the terrain's top block at the view's center. Biomes,
    /// the underground layers and flowers use it, so it's here rather than with any one of
    /// them. Not shown while nothing on the map uses it.
    fn height_control(&mut self, ui: &mut egui::Ui, track: f32) {
        if !self.height_used() {
            return;
        }
        let [min_y, height] = self.world.map_or([-64, 384], |w| w.level());
        let top = min_y + height - 1;
        let mut to_surface = false;
        edge_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.set_width(EDGE_WIDTH);
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                const ABOUT: &str = "The height the map is drawn at: biomes, the underground \
                                     layers and flowers are a slice at this y. Drag the track, \
                                     or use the arrow keys.";
                ui.add(egui::Label::new(style::caption("Y")).extend())
                    .on_hover_text(ABOUT);
                // No tooltip on the track itself: it would cover the value below while dragging.
                height_track(ui, &mut self.settings.view.y, min_y..=top, track);
                ui.label(style::mono(self.settings.view.y.to_string()).color(style::TEXT))
                    .on_hover_text(ABOUT);
                to_surface = surface_button(ui)
                    .on_hover_text("Surface: the terrain's top block at the center of the view.")
                    .clicked();
            });
            ui.add_space(10.0 - 6.0);
        });
        if to_surface && let Some(shown) = &self.shown {
            let centre = self.settings.view.centre.map(|c| c.floor() as i32);
            let height = shown.session.height_at(centre, Heightmap::WorldSurfaceWg);
            self.settings.view.y = (height - 1).clamp(min_y, top);
        }
    }

    /// Whether anything on the map is drawn at the height: an underground or flower layer, or
    /// biomes off the surface where they differ with height (not in the End).
    pub(super) fn height_used(&self) -> bool {
        let deep = self.underground().any() || self.settings.flowers;
        let biomes = !(self.settings.surface && self.terrain_allowed())
            && self.world.is_none_or(World::biomes_vary_with_height);
        deep || biomes
    }

    /// Center on the world spawn.
    fn spawn_control(&mut self, ui: &mut egui::Ui, spawn: [i32; 2]) {
        edge_frame().show(ui, |ui| {
            let (button_rect, response) =
                ui.allocate_exact_size(Vec2::splat(EDGE_WIDTH), Sense::click());
            if response.hovered() {
                ui.painter()
                    .rect_filled(button_rect, style::CARD_CORNER, style::RAISED);
            }
            markers::spawn_sized(ui.painter(), button_rect.center(), 7.0);
            if response
                .on_hover_text("Center on the world spawn")
                .clicked()
            {
                self.settings.view.centre = [f64::from(spawn[0]) + 0.5, f64::from(spawn[1]) + 0.5];
            }
        });
    }

    /// What's marked, bottom right: the structure families chosen, each with its count in
    /// view, then highlighted biomes and the spawn. Clicking a family's row hides or shows its
    /// structures; a hidden one stays, dimmed, until the selection changes some other way.
    /// Painted, not laid out, so it takes only the room its rows need. In a window too short
    /// for both, it moves left of the right edge's `column`.
    pub(super) fn map_legend(&mut self, ui: &egui::Ui, rect: Rect, world: &World, column: Rect) {
        self.settle_legend();
        let rows = self.legend_rows(world);
        if rows.is_empty() {
            return;
        }
        let painter = ui.painter_at(rect);
        let font = style::font(ui.ctx(), egui::TextStyle::Small);
        let layout =
            |text: &str| painter.layout_no_wrap(text.to_string(), font.clone(), style::TEXT);
        let galleys: Vec<_> = rows.iter().map(|row| layout(&row.text)).collect();
        let counts: Vec<_> = rows
            .iter()
            .map(|row| row.count.map(|count| layout(&count.to_string())))
            .collect();
        let count_width = counts
            .iter()
            .flatten()
            .map(|g| g.size().x)
            .fold(0.0, f32::max);
        // Icons at ×2, as on the map.
        let (swatch, gap, row_height, pad) = (map_icons::UNIT * 2.0, 8.0, 28.0, 8.0);
        let icons = self.icons.chosen(&self.settings.icon_set);
        let text_width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
        let width = swatch
            + gap
            + text_width
            + if count_width > 0.0 {
                gap * 2.0 + count_width
            } else {
                0.0
            };
        // The certainty key is about structures: only with them.
        let key = rows
            .iter()
            .any(|row| matches!(row.key, LegendKey::Structure(_)))
            .then(|| certainty_key(&painter, &font));
        let (key_width, key_height) = key.as_ref().map_or((0.0, 0.0), |k| (k.width, KEY_HEIGHT));
        let size = Vec2::new(
            width.max(key_width) + 2.0 * pad,
            row_height * rows.len() as f32 + 2.0 * pad - 6.0 + key_height,
        );
        let mut frame = Rect::from_min_size(rect.right_bottom() - Vec2::splat(12.0) - size, size);
        if frame.top() < column.bottom() + 8.0 {
            frame = frame.translate(Vec2::new(column.left() - 8.0 - frame.right(), 0.0));
        }
        // Moved left, it can reach the scale bar in a narrow window: then it goes above it.
        let scale_bar_right = rect.left() + SCALE_BAR_MARGIN + SCALE_BAR + 20.0;
        if frame.left() < scale_bar_right + 8.0 {
            let above = rect.bottom() - SCALE_BAR_MARGIN - SCALE_BAR_HEIGHT - 8.0;
            frame = frame.translate(Vec2::new(0.0, above - frame.bottom()));
        }
        painter.rect(
            frame,
            style::CARD_CORNER,
            style::OVERLAY,
            egui::Stroke::new(1.0, style::BORDER),
            egui::StrokeKind::Inside,
        );
        let mut toggled = None;
        for (i, ((row, galley), count)) in rows.iter().zip(galleys).zip(counts).enumerate() {
            let top = frame.top() + pad + row_height * i as f32;
            let row_rect = Rect::from_min_size(
                Pos2::new(frame.left() + 4.0, top - 3.0),
                Vec2::new(frame.width() - 8.0, row_height - 2.0),
            );
            if !row.ids.is_empty() {
                let hint = if row.hidden {
                    format!("Show {} on the map", row.text)
                } else {
                    format!("Hide {} from the map", row.text)
                };
                let response = ui
                    .interact(row_rect, ui.scope_id().with(("legend", i)), Sense::click())
                    .on_hover_text(hint);
                if response.hovered() {
                    painter.rect_filled(row_rect, style::INNER_CORNER, style::RAISED);
                }
                if response.clicked() {
                    toggled = Some(i);
                }
            }
            let swatch_rect =
                Rect::from_min_size(Pos2::new(frame.left() + pad, top), Vec2::splat(swatch));
            // A hidden row is faded, as done things are on the map.
            let mut swatch_painter = painter.clone();
            if row.hidden {
                swatch_painter.multiply_opacity(DONE_OPACITY);
            }
            paint_swatch(&swatch_painter, &icons, world, &row.key, swatch_rect);
            let colour = if row.hidden || matches!(row.key, LegendKey::More) {
                style::FAINT
            } else {
                style::TEXT
            };
            let middle = swatch_rect.center().y;
            let at = Pos2::new(swatch_rect.right() + gap, middle - galley.size().y / 2.0);
            painter.galley(at, galley, colour);
            if let Some(count) = count
                && !row.hidden
            {
                let at = Pos2::new(
                    frame.right() - pad - count.size().x,
                    middle - count.size().y / 2.0,
                );
                painter.galley(at, count, style::MUTED);
            }
        }
        if let Some(key) = key {
            let key_top = frame.bottom() - pad + 6.0 - KEY_HEIGHT;
            key.paint(
                &painter,
                Pos2::new(frame.left() + pad, key_top),
                frame.width() - 2.0 * pad,
            );
        }
        if let Some(i) = toggled {
            let row = &rows[i];
            let (ids, hidden) = (row.ids.clone(), row.hidden);
            self.toggle_legend_row(&ids, hidden);
        }
    }

    /// Forgets what the legend hid once the selection has changed some other way (in Layers, a
    /// view opened, a search's hit), so a family unchecked there leaves the legend.
    fn settle_legend(&mut self) {
        if self.legend_hidden.left != self.settings.structures {
            self.legend_hidden = LegendHidden::default();
        }
    }

    /// Hides `ids` from the map, keeping them in the legend, or shows them again when
    /// `hidden`.
    pub(super) fn toggle_legend_row(&mut self, ids: &[String], hidden: bool) {
        let structures = &mut self.settings.structures;
        if hidden {
            for id in ids {
                if !structures.contains(id) {
                    structures.push(id.clone());
                }
            }
            structures.sort();
            self.legend_hidden.ids.retain(|id| !ids.contains(id));
        } else {
            structures.retain(|id| !ids.contains(id));
            for id in ids {
                if !self.legend_hidden.ids.contains(id) {
                    self.legend_hidden.ids.push(id.clone());
                }
            }
        }
        self.legend_hidden.left = structures.clone();
        self.select();
    }

    /// The legend's rows: one per family chosen or hidden from the legend, then highlighted
    /// biomes and the spawn.
    pub(super) fn legend_rows(&self, world: &World) -> Vec<LegendRow<'_>> {
        const MAX_ROWS: usize = 8;
        // One row per family, with the first of its structures for the icon.
        let mut families: Vec<(String, Vec<String>, bool)> = Vec::new();
        let chosen = self.settings.structures.iter().map(|id| (id, false));
        let hidden = self.legend_hidden.ids.iter().map(|id| (id, true));
        for (id, hidden) in chosen.chain(hidden) {
            if !world.structure_generates(id) {
                continue;
            }
            let name = icons::family_name(id);
            match families.iter_mut().find(|(n, _, _)| *n == name) {
                // A family with some kinds shown counts as shown.
                Some((_, ids, all_hidden)) => {
                    ids.push(id.clone());
                    *all_hidden &= hidden;
                }
                None => families.push((name, vec![id.clone()], hidden)),
            }
        }
        families.sort();
        let mut rows = Vec::new();
        let more = families.len().saturating_sub(MAX_ROWS);
        for (name, mut ids, hidden) in families.into_iter().take(MAX_ROWS) {
            ids.sort();
            let count = ids.iter().filter_map(|id| self.in_view.get(id)).sum();
            // The icon is the first structure's, chosen or hidden, borrowed from the settings.
            let first = self
                .settings
                .structures
                .iter()
                .chain(&self.legend_hidden.ids)
                .find(|id| ids.contains(id))
                .map_or("", String::as_str);
            rows.push(LegendRow {
                key: LegendKey::Structure(first),
                text: name,
                count: Some(count),
                hidden,
                ids: if hidden {
                    ids
                } else {
                    // Hiding a family hides only its kinds that are shown.
                    ids.into_iter()
                        .filter(|id| self.settings.structures.contains(id))
                        .collect()
                },
            });
        }
        let plain = |key, text| LegendRow {
            key,
            text,
            count: None,
            hidden: false,
            ids: Vec::new(),
        };
        if more > 0 {
            rows.push(plain(LegendKey::More, format!("and {more} more")));
        }
        for id in self.settings.highlight.iter().take(MAX_ROWS) {
            rows.push(plain(LegendKey::Biome(id), spyglass::display_name(id)));
        }
        if self.settings.spawn && self.spawn_allowed() {
            rows.push(plain(LegendKey::Spawn, "World spawn".to_string()));
        }
        // As the layer draws them: only at the scales it's drawn at, and not shaded by time.
        if self.settings.generated
            && !self.settings.inhabited
            && self.generated_allowed()
            && self.settings.view.scale <= spyglass::MAX_SLIME_SCALE
        {
            rows.push(plain(
                LegendKey::Generated { partway: false },
                "Generated".to_string(),
            ));
            rows.push(plain(
                LegendKey::Generated { partway: true },
                "Generated partway".to_string(),
            ));
        }
        rows
    }
}

/// Structures the legend hid, and the selection it left, so they stay in it, dimmed, until
/// the selection changes some other way.
#[derive(Debug, Default)]
pub(in crate::app) struct LegendHidden {
    /// The structures hidden, by id.
    ids: Vec<String>,
    /// The selection as the legend left it.
    left: Vec<String>,
}

/// One row of the legend.
pub(super) struct LegendRow<'a> {
    /// Its swatch.
    key: LegendKey<'a>,
    /// Its name.
    text: String,
    /// For a family, how many of its starts the map shows.
    count: Option<usize>,
    /// Whether the family was hidden from the legend.
    hidden: bool,
    /// The structures a click hides or shows: none for rows that aren't families.
    ids: Vec<String>,
}

/// A legend row's swatch.
pub(super) enum LegendKey<'a> {
    /// A structure's family, by its first structure id.
    Structure(&'a str),
    /// A highlighted biome, by id.
    Biome(&'a str),
    /// The world spawn.
    Spawn,
    /// The save's generated chunks: finished, or (`partway`) generated partway.
    Generated { partway: bool },
    /// Families past the first few, unlisted.
    More,
}

/// Paints a legend row's swatch for `key` in `swatch_rect`: a structure's icon from `icons`, a
/// biome's colour, or the spawn's marker.
pub(super) fn paint_swatch(
    painter: &egui::Painter,
    icons: &Chosen<'_>,
    world: &World,
    key: &LegendKey<'_>,
    swatch_rect: Rect,
) {
    match key {
        LegendKey::Structure(id) => {
            if let Some(set) = world.structure_set(id) {
                let look = icons.structure(id, set);
                let centre = swatch_rect.center();
                map_icons::paint(painter, look, set, centre, 2, Default::default());
            }
        }
        LegendKey::Biome(id) => {
            let [red, green, blue] = spyglass::biome_colour(id);
            painter.rect_filled(
                Rect::from_center_size(swatch_rect.center(), Vec2::splat(12.0)),
                2.0,
                Color32::from_rgb(red, green, blue),
            );
        }
        LegendKey::Spawn => markers::spawn_sized(painter, swatch_rect.center(), 6.5),
        LegendKey::Generated { partway } => {
            let ([red, green, blue], alpha) = spyglass::generated_colours()[usize::from(*partway)];
            let alpha = u8::try_from(alpha).unwrap_or(u8::MAX);
            painter.rect_filled(
                Rect::from_center_size(swatch_rect.center(), Vec2::splat(14.0)),
                3.0,
                Color32::from_rgba_unmultiplied(red, green, blue, alpha),
            );
        }
        LegendKey::More => {}
    }
}

/// What the hit card was asked this frame.
#[derive(Default)]
pub(super) struct HitCardAsks {
    /// Previous or Next: −1, 1, or 0.
    step: isize,
    /// Close: the card goes, and its rings with it.
    close: bool,
    /// Copy seed.
    copy: bool,
    /// Pin: the seed is kept as a pinned seed, named for the query.
    pin: bool,
}

/// The card for a search's seed or a `find`'s match: its rank in its list (`rank`, as
/// `(index, count)`) and seed, Previous, Next and close; one row per constraint with
/// Certain, Likely or No; Copy seed and Pin, or what it's pinned as (`pinned`).
pub(super) fn hit_card(
    ui: &mut egui::Ui,
    opened: &Opened,
    rank: Option<(usize, usize)>,
    pinned: Option<&str>,
) -> HitCardAsks {
    let mut asked = HitCardAsks::default();
    let (one, first, last) = match opened.of {
        Of::Hits => ("seed", "This is the best seed", "This is the last seed"),
        Of::Matches => ("match", "This is the first match", "This is the last match"),
    };
    style::overlay().show(ui, |ui| {
        ui.set_max_width(460.0);
        ui.horizontal(|ui| {
            let title = match (rank, opened.of) {
                (Some((at, count)), _) => format!("#{} of {count}", at + 1),
                (None, Of::Hits) => "Search hit".to_string(),
                (None, Of::Matches) => "Match".to_string(),
            };
            ui.label(style::strong(title));
            ui.label(style::mono(opened.seed.to_string()).color(style::MUTED));
            ui.add_space(12.0);
            if let Some((at, count)) = rank {
                if style::add_or(
                    ui,
                    (at == 0).then_some(first),
                    style::small_button("Previous", style::ButtonKind::Secondary),
                )
                .on_hover_text(format!("The previous {one} (P)"))
                .clicked()
                {
                    asked.step = -1;
                }
                if style::add_or(
                    ui,
                    (at + 1 >= count).then_some(last),
                    style::small_button("Next", style::ButtonKind::Secondary),
                )
                .on_hover_text(format!("The next {one} (N)"))
                .clicked()
                {
                    asked.step = 1;
                }
            }
            asked.close = ui
                .add(
                    egui::Button::image(icons::tool(icons::Tool::Close, 12.0, style::MUTED))
                        .frame_when_inactive(false),
                )
                .on_hover_text("Close the card and its rings on the map")
                .clicked();
        });
        for constraint in &opened.constraints {
            ui.horizontal(|ui| {
                // A fixed width, so the constraints' lines start in one column.
                ui.allocate_ui(egui::vec2(64.0, 16.0), |ui| {
                    ui.set_min_width(64.0);
                    Certainty::of_outcome(constraint.outcome).show(ui);
                });
                ui.add(
                    egui::Label::new(search_panel::highlight(ui.ctx(), &constraint.line))
                        .truncate(),
                );
            });
        }
        ui.horizontal(|ui| {
            asked.copy = ui
                .add(style::small_button(
                    "Copy seed",
                    style::ButtonKind::Secondary,
                ))
                .clicked();
            match pinned {
                None => {
                    asked.pin = ui
                        .add(style::small_button("Pin", style::ButtonKind::Secondary))
                        .on_hover_text(format!(
                            "Keep this seed in the world switcher as “{}”",
                            opened.pin_name
                        ))
                        .clicked();
                }
                Some(name) => {
                    ui.label(egui::RichText::new("Pinned").small().color(style::MUTED))
                        .on_hover_text(format!(
                            "Pinned as “{name}”. Rename or unpin it in Places."
                        ));
                }
            }
        });
    });
    asked
}

/// A scale bar, bottom left: a round number of blocks.
pub(super) fn scale_bar(painter: &egui::Painter, rect: Rect, scale: u32) {
    let (blocks, length) = bar_length(scale, SCALE_BAR);
    let text = format!("{} blocks", style::thousands(u64::from(blocks)));
    let galley = painter.layout_no_wrap(
        text,
        style::font(painter.ctx(), egui::TextStyle::Monospace),
        style::TEXT,
    );
    let width = length.max(galley.size().x);
    let frame = Rect::from_min_size(
        Pos2::new(
            rect.left() + SCALE_BAR_MARGIN,
            rect.bottom() - SCALE_BAR_MARGIN - SCALE_BAR_HEIGHT,
        ),
        Vec2::new(width + 20.0, SCALE_BAR_HEIGHT),
    );
    painter.rect_filled(frame, style::CARD_CORNER, style::OVERLAY);
    let y = frame.top() + 9.0;
    let (x0, x1) = (frame.left() + 10.0, frame.left() + 10.0 + length);
    let line = egui::Stroke::new(2.0, style::TEXT);
    painter.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], line);
    painter.line_segment([Pos2::new(x0, y - 4.0), Pos2::new(x0, y)], line);
    painter.line_segment([Pos2::new(x1, y - 4.0), Pos2::new(x1, y)], line);
    painter.galley(Pos2::new(x0, y + 4.0), galley, style::TEXT);
}

/// A scale bar's length at `scale` blocks per point: the largest 1, 2 or 5 times a power of ten
/// blocks at most `max` points long, and its length in points.
pub(super) fn bar_length(scale: u32, max: f32) -> (u32, f32) {
    let mut best = 1;
    let mut step: u32 = 1;
    'search: loop {
        for multiple in [1, 2, 5] {
            let Some(blocks) = step.checked_mul(multiple) else {
                break 'search;
            };
            if blocks as f32 / scale as f32 > max {
                break 'search;
            }
            best = blocks;
        }
        let Some(next) = step.checked_mul(10) else {
            break;
        };
        step = next;
    }
    (best, best as f32 / scale as f32)
}

/// The certainty key's height under the legend's rows: its rule, and the line of marks.
const KEY_HEIGHT: f32 = 26.0;

/// The certainty key under the legend (the viewer design's Map): Certain as a filled dot,
/// Likely as a dashed ring, each in its color, as markers on the map show them.
struct CertaintyKey {
    certain: Arc<egui::Galley>,
    likely: Arc<egui::Galley>,
    /// How wide the line of marks is.
    width: f32,
}

/// A mark's dot or ring, and the room between it and its word and between the marks.
const KEY_MARK: f32 = 9.0;
const KEY_MARK_GAP: f32 = 5.0;
const KEY_GAP: f32 = 12.0;

fn certainty_key(painter: &egui::Painter, font: &egui::FontId) -> CertaintyKey {
    let layout = |text: &str, color| painter.layout_no_wrap(text.to_string(), font.clone(), color);
    let certain = layout("Certain", style::GOOD);
    let likely = layout("Likely", style::LIKELY);
    let width = 2.0 * (KEY_MARK + KEY_MARK_GAP) + certain.size().x + KEY_GAP + likely.size().x;
    CertaintyKey {
        certain,
        likely,
        width,
    }
}

impl CertaintyKey {
    /// Paints the rule at `top_left`, `width` wide, and the marks under it.
    fn paint(self, painter: &egui::Painter, top_left: Pos2, width: f32) {
        let rule = Rect::from_min_size(top_left, Vec2::new(width, 1.0));
        painter.rect_filled(rule, 0.0, style::LINE);
        let middle = top_left.y + KEY_HEIGHT / 2.0 + 2.0;
        let mut x = top_left.x;
        let dot = Pos2::new(x + KEY_MARK / 2.0, middle);
        painter.circle_filled(dot, KEY_MARK / 2.0, style::GOOD);
        x += KEY_MARK + KEY_MARK_GAP;
        let certain_width = self.certain.size().x;
        let at = Pos2::new(x, middle - self.certain.size().y / 2.0);
        painter.galley(at, self.certain, style::GOOD);
        x += certain_width + KEY_GAP;
        dashed_ring(
            painter,
            Pos2::new(x + KEY_MARK / 2.0, middle),
            KEY_MARK / 2.0 - 0.75,
        );
        x += KEY_MARK + KEY_MARK_GAP;
        let at = Pos2::new(x, middle - self.likely.size().y / 2.0);
        painter.galley(at, self.likely, style::LIKELY);
    }
}

/// A small dashed ring in the Likely color: an octagon, dashed, which at this size reads as a
/// circle.
fn dashed_ring(painter: &egui::Painter, centre: Pos2, radius: f32) {
    // The octagon's corners on the unit circle: cos and sin of each eighth of a turn.
    const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let corners = [
        (1.0, 0.0),
        (DIAGONAL, DIAGONAL),
        (0.0, 1.0),
        (-DIAGONAL, DIAGONAL),
        (-1.0, 0.0),
        (-DIAGONAL, -DIAGONAL),
        (0.0, -1.0),
        (DIAGONAL, -DIAGONAL),
        (1.0, 0.0),
    ];
    let points: Vec<Pos2> = corners
        .iter()
        .map(|&(x, y)| centre + Vec2::new(x, y) * radius)
        .collect();
    painter.extend(egui::Shape::dashed_line(
        &points,
        egui::Stroke::new(1.5, style::LIKELY),
        2.0,
        1.5,
    ));
}

/// One of zoom's cells, + or −: an 18-pixel glyph drawn as lines, raised under the pointer.
fn zoom_cell(ui: &mut egui::Ui, plus: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(EDGE_WIDTH, ZOOM_CELL), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        // Inside the card's corners, so the fill doesn't cover its outline.
        painter.rect_filled(rect.shrink(2.0), style::INNER_CORNER, style::RAISED);
    }
    let (c, half) = (rect.center(), 6.0);
    let stroke = egui::Stroke::new(1.5, style::TEXT);
    painter.line_segment(
        [c - egui::vec2(half, 0.0), c + egui::vec2(half, 0.0)],
        stroke,
    );
    if plus {
        painter.line_segment(
            [c - egui::vec2(0.0, half), c + egui::vec2(0.0, half)],
            stroke,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            if plus { "Zoom in" } else { "Zoom out" },
        )
    });
    response
}

/// The height's track, `length` long, bottom to top over `range`: a 4-pixel rail, amber up to
/// a white knob in an amber ring. Click or drag to set it; with focus (Tab), the arrow keys
/// move it a block, Page Up and Down sixteen. A click doesn't take focus, so the map's own
/// arrow keys keep working after a drag.
fn height_track(
    ui: &mut egui::Ui,
    y: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    length: f32,
) -> egui::Response {
    let (low, high) = (*range.start(), *range.end());
    let knob = 8.0;
    let (rect, mut response) = ui.allocate_exact_size(
        egui::vec2(EDGE_WIDTH, length + 2.0 * knob),
        Sense::click_and_drag(),
    );
    // The rail runs between the knob's centers at either end.
    let (bottom, top) = (rect.bottom() - knob, rect.top() + knob);
    let span = (high - low).max(1) as f32;
    if let Some(pointer) = response.interact_pointer_pos() {
        let at = ((bottom - pointer.y) / (bottom - top)).clamp(0.0, 1.0);
        let picked = low + (at * span).round() as i32;
        if picked != *y {
            *y = picked;
            response.mark_changed();
        }
    }
    if response.has_focus() {
        let step = ui.input(|i| {
            [
                (Key::ArrowUp, 1),
                (Key::ArrowDown, -1),
                (Key::PageUp, 16),
                (Key::PageDown, -16),
            ]
            .into_iter()
            .filter(|&(key, _)| i.key_pressed(key))
            .map(|(_, step)| step)
            .sum::<i32>()
        });
        if step != 0 {
            *y = (*y + step).clamp(low, high);
            response.mark_changed();
        }
    }
    *y = (*y).clamp(low, high);
    let at = (*y - low) as f32 / span;
    let knob_y = egui::lerp(bottom..=top, at);
    let x = rect.center().x;
    let painter = ui.painter();
    let rail = Rect::from_x_y_ranges(x - 2.0..=x + 2.0, top..=bottom);
    painter.rect_filled(rail, style::ROUND, style::BORDER);
    let filled = Rect::from_x_y_ranges(x - 2.0..=x + 2.0, knob_y..=bottom);
    painter.rect_filled(filled, style::ROUND, style::ACCENT);
    let ring = if response.hovered() || response.dragged() {
        style::LIKELY
    } else {
        style::ACCENT
    };
    painter.circle(
        Pos2::new(x, knob_y),
        knob - 1.5,
        style::TEXT,
        egui::Stroke::new(3.0, ring),
    );
    if response.has_focus() {
        painter.circle_stroke(
            Pos2::new(x, knob_y),
            knob + 2.0,
            egui::Stroke::new(1.0, style::ACCENT),
        );
    }
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(*y), "Height"));
    response
}

/// SURF: a 32 × 22 button that moves the height to the surface.
fn surface_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(32.0, 22.0), Sense::click());
    let fill = if response.hovered() {
        style::RAISED
    } else {
        style::SURFACE
    };
    ui.painter().rect(
        rect,
        style::SMALL_CORNER,
        fill,
        egui::Stroke::new(1.0, style::BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "SURF",
        style::font(ui.ctx(), style::label_style()),
        style::MUTED,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Surface"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click on a family's row takes its structures out of the selection and a second puts
    /// them back; the hidden row is forgotten once the selection changes elsewhere.
    #[test]
    fn the_legend_toggle_changes_the_structure_selection() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        let ids = |list: &[&str]| list.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        app.settings.structures = ids(&["minecraft:swamp_hut", "minecraft:village_plains"]);
        let village = ids(&["minecraft:village_plains"]);

        app.toggle_legend_row(&village, false);
        app.settle_legend();
        assert_eq!(app.settings.structures, ids(&["minecraft:swamp_hut"]));
        assert_eq!(app.legend_hidden.ids, village);

        app.toggle_legend_row(&village, true);
        app.settle_legend();
        assert_eq!(
            app.settings.structures,
            ids(&["minecraft:swamp_hut", "minecraft:village_plains"])
        );
        assert!(app.legend_hidden.ids.is_empty());

        app.toggle_legend_row(&village, false);
        app.settings.structures.clear();
        app.settle_legend();
        assert!(app.legend_hidden.ids.is_empty());
    }

    #[test]
    fn the_scale_bar_is_a_round_length_at_every_zoom() {
        let mut scale = 1;
        while scale <= spyglass::MAX_SCALE {
            let (blocks, points) = bar_length(scale, SCALE_BAR);
            let mut lead = blocks;
            while lead >= 10 && lead % 10 == 0 {
                lead /= 10;
            }
            assert!(matches!(lead, 1 | 2 | 5), "{blocks} at 1:{scale}");
            // At most the longest, and never less than 40% of it: the next round length up
            // would be at most 2.5 times longer.
            assert!(
                (SCALE_BAR * 0.4..=SCALE_BAR).contains(&points),
                "{points} at 1:{scale}"
            );
            assert_eq!(points, blocks as f32 / scale as f32);
            scale *= 2;
        }
        assert_eq!(bar_length(4, SCALE_BAR), (200, 50.0));
    }
}
