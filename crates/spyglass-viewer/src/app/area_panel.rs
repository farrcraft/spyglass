//! The Area panel: what's in the visible map or a Shift-dragged rectangle (each biome's share,
//! its structures by type, and features, slime chunks and biome patches if asked) for the seed
//! shown, the pinned seeds or a search's results (`docs/specs/area-statistics.md`;
//! `docs/specs/viewer-design.md#area`).

use spyglass::{AreaStatistics, StatsArea};

use super::*;
use crate::icons::Tool;
use crate::stats::{Seeds, StatsJob, area_box};
use crate::style;

/// A count's answer: each seed's statistics, or why it failed.
type Counted = Result<Vec<AreaStatistics>, String>;

/// The most rows a table of biomes, starts or seeds shows before "and N more".
const ROWS_SHOWN: usize = 40;

/// The biomes a count shows until **Show all** is clicked.
const BIOMES_SHOWN: usize = 10;

/// The steps **Detail** offers after Automatic, finest first, each with its word.
const DETAILS: [(u32, &str); 7] = [
    (1, "Every block"),
    (4, "Very fine"),
    (8, "Finer"),
    (16, "Fine"),
    (32, "Medium"),
    (64, "Coarse"),
    (256, "Very coarse"),
];

/// Where the Area panel counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CountIn {
    /// The blocks the map shows.
    #[default]
    VisibleMap,
    /// The rectangle Shift-dragged on the map.
    Rectangle,
}

/// The Area panel's choices, its run and its last answer.
pub(super) struct AreaState {
    /// Whether to count the visible map or the rectangle.
    pub count_in: CountIn,
    /// The rectangle dragged on the map with Shift held, if any; kept while the visible map
    /// is counted, for going back to.
    pub rect: Option<StatsArea>,
    /// Where a drag that's drawing the rectangle started.
    pub drag_from: Option<[i32; 2]>,
    /// The grid's step, or `None` for the library's choice.
    pub step: Option<u32>,
    /// Show the biomes' shares. They're always counted, being the samples themselves.
    pub biomes: bool,
    /// Show every biome's share, not only the largest.
    all_biomes: bool,
    /// Count the structures the map shows.
    pub structures: bool,
    /// Count the features the map shows.
    pub features: bool,
    /// Count slime chunks.
    pub slime: bool,
    /// Find the largest patches of [`AreaState::patches`].
    pub patches_on: bool,
    /// Biome ids and `#tags` whose patches to find.
    pub patches: Vec<String>,
    /// What's typed in **+ Biome**'s filter.
    patch_filter: String,
    /// Which seeds.
    pub seeds: Seeds,
    /// The run, and the stop that ends it.
    running: Option<(StatsJob, Stop, Pending<Counted>)>,
    /// The last run's job and answer, or why it failed.
    result: Option<(StatsJob, Counted)>,
}

impl Default for AreaState {
    fn default() -> Self {
        AreaState {
            count_in: CountIn::VisibleMap,
            rect: None,
            drag_from: None,
            step: None,
            biomes: true,
            all_biomes: false,
            structures: true,
            features: false,
            slime: false,
            patches_on: false,
            patches: Vec::new(),
            patch_filter: String::new(),
            seeds: Seeds::Shown,
            running: None,
            result: None,
        }
    }
}

impl AreaState {
    /// Whether a run is going, for the rail's badge.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// The rectangle, when it's what's counted. It's drawn on the map whichever panel is open.
    pub fn counted_rect(&self) -> Option<StatsArea> {
        self.rect.filter(|_| self.count_in == CountIn::Rectangle)
    }

    /// A Shift-drag on the map started at `block`, whichever panel is open.
    pub fn start_drag(&mut self, block: [i32; 2]) {
        self.drag_from = Some(block);
    }

    /// The Shift-drag reached `block`: the rectangle runs from where it started to here, and
    /// is what's counted. Does nothing when no drag is drawing.
    pub fn drag_to(&mut self, block: [i32; 2]) {
        if let Some(from) = self.drag_from {
            self.rect = Some(crate::stats::dragged_box(from, block));
            self.count_in = CountIn::Rectangle;
        }
    }

    /// The Shift-drag ended. Returns whether it was drawing the rectangle.
    pub fn end_drag(&mut self) -> bool {
        self.drag_from.take().is_some()
    }
}

/// **Detail**'s words for `step`: "Fine · every 16 blocks", or "Automatic".
fn detail_text(step: Option<u32>) -> String {
    let Some(step) = step else {
        return "Automatic".to_string();
    };
    let word = DETAILS
        .iter()
        .find(|(s, _)| *s == step)
        .map_or("Custom", |(_, w)| w);
    match step {
        1 => word.to_string(),
        _ => format!("{word} · every {step} blocks"),
    }
}

/// A biome or tag's name, as patches and results show it: "Mushroom fields", "#Is ocean".
fn biome_name(id: &str) -> String {
    match id.strip_prefix('#') {
        Some(tag) => format!("#{}", spyglass::display_name(tag)),
        None => spyglass::display_name(id),
    }
}

/// A biome's color, as the map draws it; a tag's is neutral.
fn biome_color(id: &str) -> Color32 {
    if id.starts_with('#') {
        return style::MUTED;
    }
    let [r, g, b] = spyglass::biome_colour(id);
    Color32::from_rgb(r, g, b)
}

/// A small rounded square in `color`, as biome swatches are drawn.
fn swatch(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, color);
}

/// A label over a group of results, with a note at its right.
fn results_label(ui: &mut egui::Ui, text: &str, note: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(style::label(text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(note).small().color(style::FAINT));
        });
    });
}

impl App {
    /// The seeds the Area panel's **For** names, or `None` for the seed shown.
    fn area_seeds(&self) -> Option<Vec<i64>> {
        let mut seeds: Vec<i64> = match self.area.seeds {
            Seeds::Shown => return None,
            Seeds::Pinned => self
                .store
                .data
                .worlds
                .iter()
                .filter(|w| w.name.is_some())
                .map(|w| w.key.seed)
                .collect(),
            Seeds::Results => self
                .search_run
                .as_ref()
                .and_then(|r| r.outcome.as_ref()?.as_ref().ok())
                .map(|o| o.hits.iter().map(|h| h.seed).collect())
                .unwrap_or_default(),
        };
        let mut seen = std::collections::HashSet::new();
        seeds.retain(|s| seen.insert(*s));
        Some(seeds)
    }

    /// The structures the map shows, which **Structures on the map** counts.
    fn map_structures(&self) -> &[String] {
        if self.structures_generate() {
            &self.settings.structures
        } else {
            &[]
        }
    }

    /// The job the Area panel's choices make now, or why there's none.
    pub(super) fn area_job(&self) -> Result<StatsJob, String> {
        let (Some(world), Some(shown)) = (self.world, self.shown.as_ref()) else {
            return Err("Open a seed to count what's in an area.".to_string());
        };
        let area = match self.area.count_in {
            CountIn::Rectangle => self
                .area
                .rect
                .ok_or("Shift-drag on the map to draw the rectangle.")?,
            CountIn::VisibleMap => area_box(
                &visible_area(&self.settings.view, self.map_size)
                    .ok_or("The map has no area yet.")?,
            ),
        };
        let seeds = self.area_seeds();
        if seeds.as_ref().is_some_and(Vec::is_empty) {
            return Err(match self.area.seeds {
                Seeds::Pinned => "No pinned seeds: pin one in Places.",
                _ => "No search results yet: search for seeds in Find.",
            }
            .to_string());
        }
        if self.area.patches_on && self.area.patches.is_empty() {
            return Err("Add a biome whose patches to find, or turn patches off.".to_string());
        }
        let source = match (&self.save, &seeds) {
            (Some(report), None) => Source::Save(report.save.dir.clone()),
            _ => Source::Seed {
                seed: shown.session.seed(),
                version: world.version().to_string(),
            },
        };
        let overworld = world.dimension_kind() == Dimension::Overworld;
        Ok(StatsJob {
            area,
            step: self.area.step,
            surface: self.settings.surface && self.terrain_allowed(),
            y: self.settings.view.y,
            structures: Some(if self.area.structures {
                self.map_structures().to_vec()
            } else {
                Vec::new()
            }),
            confirm: self.settings.confirm,
            features: if self.area.features {
                self.settings.features.clone()
            } else {
                Vec::new()
            },
            slime: self.area.slime && overworld,
            patches: if self.area.patches_on {
                self.area.patches.clone()
            } else {
                Vec::new()
            },
            source,
            seeds: seeds.unwrap_or_default(),
            dimension: world.dimension_kind(),
            bundles: (self.settings.bundles != Settings::default().bundles)
                .then(|| self.bundles_dir()),
        })
    }

    /// Copies the `spyglass stats` command for the panel's choices: its header's action.
    pub(super) fn copy_area_command(&mut self, ctx: &egui::Context) {
        if let Ok(job) = self.area_job() {
            self.copy_stats_command(ctx, &job);
        }
    }

    /// Starts counting `job`, stopping a count already going.
    fn start_area(&mut self, ctx: &egui::Context, job: StatsJob) {
        self.stop_area();
        let (Some(world), Some(shown)) = (self.world, self.shown.as_ref()) else {
            return;
        };
        let request = match job.request(world) {
            Ok(request) => request,
            Err(e) => {
                self.area.result = Some((job, Err(e)));
                return;
            }
        };
        let stop = Stop::new();
        let stopping = stop.clone();
        let pending = if job.seeds.is_empty() {
            let session = shown.session.clone();
            Pending::spawn(ctx, move || {
                session
                    .stopping(&stopping)
                    .area_statistics(&request)
                    .map(|stats| vec![stats])
                    .map_err(|e| e.to_string())
            })
        } else {
            let seeds = job.seeds.clone();
            Pending::spawn(ctx, move || {
                world
                    .area_statistics_for_stopping(&seeds, &request, &stopping)
                    .into_iter()
                    .zip(&seeds)
                    .map(|(r, seed)| r.map_err(|e| format!("seed {seed}: {e}")))
                    .collect()
            })
        };
        self.area.running = Some((job, stop, pending));
    }

    /// Stops the count going, if one is.
    fn stop_area(&mut self) {
        if let Some((_, stop, _)) = self.area.running.take() {
            stop.stop();
        }
    }

    /// Takes a finished count.
    pub(super) fn poll_area(&mut self) {
        let Some((_, _, pending)) = &self.area.running else {
            return;
        };
        let Some(result) = pending.poll() else {
            return;
        };
        let (job, _, _) = self.area.running.take().expect("checked above");
        let result = result.unwrap_or_else(|()| Err("counting failed".to_string()));
        if !matches!(&result, Err(e) if e.ends_with("stopped")) {
            self.area.result = Some((job, result));
        }
    }

    /// The Area panel: **Count in**, **For**, **What to count** with **Detail**, **Count**,
    /// then the last count's answer. **Copy command** is in the panel's header.
    pub(super) fn area_tab(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        self.count_in(ui);
        ui.add_space(8.0);
        self.count_for(ui);
        ui.add_space(8.0);
        self.what_to_count(ui);
        ui.add_space(10.0);

        let job = self.area_job();
        let why = if self.area.running.is_some() {
            Some("Counting already: stop it first.")
        } else {
            job.as_ref().err().map(String::as_str)
        };
        let count = style::enabled_or(ui, why, |ui| {
            ui.add(style::button("Count", style::ButtonKind::Primary).full_width())
        });
        if count.clicked()
            && let Ok(job) = &job
        {
            self.start_area(ui.ctx(), job.clone());
        }
        if self.area.running.is_some() {
            if style::progress(ui, None, "Counting…", true) {
                self.stop_area();
            }
        } else {
            style::reason(ui, why);
        }

        let (go, open) = match &self.area.result {
            Some((_, Err(e))) => {
                ui.add_space(6.0);
                ui.colored_label(style::ERROR, e);
                (None, None)
            }
            Some((_, Ok(results))) => {
                ui.add_space(6.0);
                ui.separator();
                match &results[..] {
                    [one] => {
                        let biomes = self.area.biomes.then_some(&mut self.area.all_biomes);
                        (one_seed(ui, biomes, one), None)
                    }
                    many => (None, many_seeds(ui, many)),
                }
            }
            None => (None, None),
        };
        if let Some([x, z]) = go {
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        }
        if let Some(seed) = open {
            self.settings.seed = seed.to_string();
            self.save = None;
            self.area.seeds = Seeds::Shown;
            self.apply_seed();
        }
    }

    /// **Count in**: the visible map or the rectangle, and the rectangle's corners and size.
    fn count_in(&mut self, ui: &mut egui::Ui) {
        ui.label(style::label("Count in"));
        if let Some(picked) = style::segmented_full(
            ui,
            self.area.count_in,
            &[
                (CountIn::VisibleMap, "Visible map"),
                (CountIn::Rectangle, "Rectangle"),
            ],
        ) {
            self.area.count_in = picked;
        }
        match (self.area.count_in, self.area.rect) {
            (CountIn::Rectangle, Some(StatsArea::Box { min, max })) => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(
                        style::mono(format!("{} {} → {} {}", min[0], min[1], max[0], max[1]))
                            .color(style::MUTED),
                    );
                    let side = |d: usize| {
                        style::thousands((i64::from(max[d]) - i64::from(min[d]) + 1) as u64)
                    };
                    ui.label(
                        egui::RichText::new(format!("· {} × {} blocks", side(0), side(1)))
                            .small()
                            .color(style::FAINT),
                    );
                });
                style::help(ui, "Shift-drag on the map to redraw it.");
            }
            (CountIn::Rectangle, _) => style::help(ui, "Shift-drag on the map to draw it."),
            (CountIn::VisibleMap, _) => {
                style::help(
                    ui,
                    "What the map shows now. Shift-drag to count a rectangle.",
                );
            }
        }
    }

    /// **For**: this seed, the pinned seeds or the search's results, each with how many.
    fn count_for(&mut self, ui: &mut egui::Ui) {
        ui.label(style::label("For"));
        let pinned = self
            .store
            .data
            .worlds
            .iter()
            .filter(|w| w.name.is_some())
            .count();
        let results = self
            .search_run
            .as_ref()
            .and_then(|r| r.outcome.as_ref()?.as_ref().ok())
            .map_or(0, |o| o.hits.len());
        let pinned = format!("Pinned · {pinned}");
        let results = format!("Results · {results}");
        if let Some(picked) = style::segmented_full(
            ui,
            self.area.seeds,
            &[
                (Seeds::Shown, "This seed"),
                (Seeds::Pinned, &pinned),
                (Seeds::Results, &results),
            ],
        ) {
            self.area.seeds = picked;
        }
    }

    /// **What to count**: biomes, the map's structures (and features, when it shows some),
    /// slime chunks, the largest patches of chosen biomes, and **Detail**.
    fn what_to_count(&mut self, ui: &mut egui::Ui) {
        ui.label(style::label("What to count"));
        let height = if self.settings.surface && self.terrain_allowed() {
            "at the surface".to_string()
        } else {
            format!("at y {}", self.settings.view.y)
        };
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.area.biomes, "Biomes");
            ui.label(egui::RichText::new(height).small().color(style::FAINT));
        })
        .response
        .on_hover_text("Each biome's share, as the map draws it at this height");

        let structures = self.map_structures().to_vec();
        let why = structures
            .is_empty()
            .then_some("The map shows no structures: choose some in Layers.");
        let mut on = self.area.structures && why.is_none();
        ui.horizontal(|ui| {
            if style::add_or(
                ui,
                why,
                egui::Checkbox::new(&mut on, "Structures on the map"),
            )
            .changed()
            {
                self.area.structures = on;
            }
            self.structure_icons(ui, &structures);
        });

        if !self.settings.features.is_empty() {
            ui.checkbox(&mut self.area.features, "Features on the map")
                .on_hover_text("Each chunk they could be in is placed, which takes a while.");
        }
        if self.world.map(World::dimension_kind) == Some(Dimension::Overworld) {
            ui.checkbox(&mut self.area.slime, "Slime chunks");
        }
        ui.checkbox(&mut self.area.patches_on, "Largest patches of");
        // The chosen biomes and + Biome show whether or not it's ticked: choosing one ticks it.
        let chosen = self.area.patches.len();
        ui.horizontal(|ui| {
            ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
            ui.vertical(|ui| self.patch_chips(ui));
        });
        if self.area.patches.len() > chosen {
            self.area.patches_on = true;
        }

        ui.add_space(2.0);
        // One row as tall as its select, the label centered on it.
        let row = egui::vec2(ui.available_width(), style::COMPACT_HEIGHT);
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label("Detail");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    style::compact_combo_box(
                        ui,
                        egui::ComboBox::from_id_salt("area.detail")
                            .width(180.0)
                            .selected_text(detail_text(self.area.step)),
                        |ui| {
                            ui.selectable_value(&mut self.area.step, None, "Automatic")
                                .on_hover_text(
                                    "Every 16 blocks, or coarser until the area fits the limit",
                                );
                            for (step, _) in DETAILS {
                                ui.selectable_value(
                                    &mut self.area.step,
                                    Some(step),
                                    detail_text(Some(step)),
                                );
                            }
                        },
                    )
                    .response
                    .on_hover_text("How far apart the samples are: finer is slower");
                });
            },
        );
    }

    /// The icons of the first few structure families in `ids`, as the map draws them.
    fn structure_icons(&self, ui: &mut egui::Ui, ids: &[String]) {
        let Some(world) = self.world else {
            return;
        };
        let mut families = Vec::new();
        for id in ids {
            let family = icons::family_name(id);
            if !families.iter().any(|(f, _)| *f == family) {
                families.push((family, id.as_str()));
            }
        }
        let chosen = self.icons.chosen(&self.settings.icon_set);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if families.len() > 3 {
                ui.label(
                    egui::RichText::new(format!("+{}", families.len() - 3))
                        .small()
                        .color(style::FAINT),
                );
            }
            for (family, id) in families.iter().take(3).rev() {
                let set = world.structure_set(id).unwrap_or_default();
                map_icons::show(ui, chosen.structure(id, set), set, 1, 1.0).on_hover_text(family);
            }
        });
    }

    /// The biomes whose patches to find, as chips that × removes, then **+ Biome**.
    fn patch_chips(&mut self, ui: &mut egui::Ui) {
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for (i, id) in self.area.patches.iter().enumerate() {
                egui::Frame::new()
                    .fill(style::RAISED)
                    .corner_radius(style::INNER_CORNER)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 4,
                        top: 2,
                        bottom: 2,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        swatch(ui, biome_color(id));
                        ui.label(egui::RichText::new(biome_name(id)).small())
                            .on_hover_text(id);
                        if style::icon_button(ui, Tool::Close, 16.0, "Remove").clicked() {
                            remove = Some(i);
                        }
                    });
            }
            self.add_patch_menu(ui);
        });
        if let Some(i) = remove {
            self.area.patches.remove(i);
        }
    }

    /// **+ Biome**: a filter, typed as a name, an id or a `#tag`, over the dimension's biomes
    /// and the game's biome tags. Enter takes the first that fits, or what's typed as it is.
    fn add_patch_menu(&mut self, ui: &mut egui::Ui) {
        let (Some(world), Some(game)) = (self.world, self.game) else {
            return;
        };
        let tags = self.completer.biome_tags(ui.ctx(), game).to_vec();
        let mut picked = None;
        style::menu_button(
            ui,
            style::small_button("+ Biome", style::ButtonKind::Secondary),
            |ui| {
                let filter = ui.add(
                    style::text_box(&mut self.area.patch_filter)
                        .hint_text("Name, id or #tag")
                        .desired_width(240.0),
                );
                filter.request_focus();
                let typed = self.area.patch_filter.trim().to_lowercase();
                let fits = |name: &str, id: &str| {
                    typed.is_empty()
                        || name.to_lowercase().contains(&typed)
                        || id.contains(typed.trim_start_matches('#'))
                };
                let mut biomes: Vec<String> = world.biomes().to_vec();
                biomes.sort_unstable_by_key(|id| spyglass::display_name(id));
                let choices: Vec<(&str, String)> = biomes
                    .into_iter()
                    .filter(|id| !typed.starts_with('#') && fits(&biome_name(id), id))
                    .map(|id| ("Biomes", id))
                    .chain(
                        tags.iter()
                            .map(|tag| format!("#{tag}"))
                            .filter(|tag| fits(&biome_name(tag), tag))
                            .map(|tag| ("Tags", tag)),
                    )
                    .filter(|(_, id)| !self.area.patches.contains(id))
                    .collect();
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    picked = choices
                        .first()
                        .map(|(_, id)| id.clone())
                        .or_else(|| (!typed.is_empty()).then(|| typed.clone()));
                    ui.close();
                }
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        let mut group = "";
                        for (heading, id) in &choices {
                            if *heading != group {
                                style::heading(ui, heading);
                                group = heading;
                            }
                            let row = ui
                                .horizontal(|ui| {
                                    swatch(ui, biome_color(id));
                                    ui.selectable_label(false, biome_name(id))
                                })
                                .inner
                                .on_hover_text(id);
                            if row.clicked() {
                                picked = Some(id.clone());
                                ui.close();
                            }
                        }
                        if choices.is_empty() {
                            ui.label(
                                egui::RichText::new("Nothing fits: Enter adds it as typed.")
                                    .color(style::MUTED),
                            );
                        }
                    });
            },
        );
        if let Some(id) = picked {
            self.area.patches.push(id);
            self.area.patch_filter.clear();
        }
    }
}

/// One seed's statistics: biomes as bars in their colors, structures with how sure they are,
/// features, slime chunks and patches. Returns a block to center the map on, when a row is
/// clicked.
/// `biomes`, when they're shown, is whether all of them are.
fn one_seed(
    ui: &mut egui::Ui,
    biomes: Option<&mut bool>,
    stats: &AreaStatistics,
) -> Option<[i32; 2]> {
    let mut go = None;
    style::hint(
        ui,
        &format!(
            "Seed {}, every {} blocks.",
            stats.seed,
            style::thousands(u64::from(stats.step))
        ),
    );
    if let Some(all) = biomes {
        results_label(
            ui,
            "Biomes",
            &format!("{} samples", style::thousands(stats.samples)),
        );
        biome_bars(ui, stats, all);
    }
    if let Some(structures) = (!stats.structures.is_empty()).then_some(&stats.structures) {
        results_label(ui, "Structures", "click to go");
        for count in structures.iter().take(ROWS_SHOWN) {
            let row = ui
                .horizontal(|ui| {
                    ui.set_min_height(style::SMALL_HEIGHT);
                    let name = ui.add(
                        egui::Label::new(spyglass::display_name(&count.structure))
                            .truncate()
                            .sense(Sense::click()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let total = count.starts.len();
                        let (certainty, text) = if count.certain == total {
                            (Certainty::Certain, format!("{total} certain"))
                        } else {
                            (
                                Certainty::Likely,
                                format!("{} likely", total - count.certain),
                            )
                        };
                        ui.label(style::mark(text).color(certainty.color()))
                            .on_hover_text(certainty.explanation());
                        certainty.show_mark(ui);
                        ui.label(style::mono(total.to_string()));
                    });
                    name
                })
                .inner
                .on_hover_text(format!("{}: go to the first", count.structure));
            if row.clicked()
                && let Some(start) = count.starts.first()
            {
                go = Some([start.position[0], start.position[2]]);
            }
        }
    }
    if !stats.features.is_empty() {
        results_label(ui, "Features", "");
        for feature in &stats.features {
            ui.horizontal(|ui| {
                ui.label(icons::feature_name(&feature.feature));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(style::mono(feature.found.len().to_string()));
                });
            });
        }
    }
    if let Some(slime) = &stats.slime_chunks {
        results_label(ui, "Slime chunks", "");
        ui.label(style::mono(style::thousands(slime.len() as u64)));
    }
    for list in &stats.patches {
        results_label(
            ui,
            &format!("Patches of {}", biome_name(&list.biome)),
            "click to go",
        );
        if list.patches.is_empty() {
            ui.label(egui::RichText::new("None in the area.").color(style::MUTED));
        }
        for p in list.patches.iter().take(ROWS_SHOWN) {
            let row = ui
                .horizontal(|ui| {
                    let blocks = ui.add(
                        egui::Label::new(style::mono(format!(
                            "{} blocks",
                            style::thousands(p.blocks)
                        )))
                        .sense(Sense::click()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if p.at_edge {
                            ui.label(
                                egui::RichText::new("at the edge")
                                    .small()
                                    .color(style::FAINT),
                            )
                            .on_hover_text("It may go on past the area");
                        }
                        ui.label(
                            style::mono(format!("{} {}", p.centre[0], p.centre[1]))
                                .color(style::MUTED),
                        );
                    });
                    blocks
                })
                .inner;
            if row.on_hover_text("Go to its center").clicked() {
                go = Some(p.centre);
            }
        }
    }
    go
}

/// Each biome's share as a bar in its color, the largest filling the row: the first few, or
/// `all` of them.
fn biome_bars(ui: &mut egui::Ui, stats: &AreaStatistics, all: &mut bool) {
    let present = stats.biomes.iter().filter(|b| b.samples > 0).count();
    let shown: Vec<_> = stats
        .biomes
        .iter()
        .filter(|b| b.samples > 0)
        .take(if *all { ROWS_SHOWN } else { BIOMES_SHOWN })
        .collect();
    let largest = shown.iter().map(|b| b.samples).max().unwrap_or(1).max(1);
    for b in &shown {
        let color = biome_color(&b.biome);
        ui.horizontal(|ui| {
            ui.set_min_height(style::SMALL_HEIGHT);
            swatch(ui, color);
            ui.allocate_ui_with_layout(
                egui::vec2(104.0, 18.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(104.0);
                    ui.add(egui::Label::new(spyglass::display_name(&b.biome)).truncate());
                },
            );
            let tied = b.samples - b.certain;
            let share = percent(b.samples, stats.samples);
            let bar_width = (ui.available_width() - 66.0).max(20.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, 8.0), Sense::hover());
            ui.painter().rect_filled(rect, style::ROUND, style::RAISED);
            let filled = rect.width() * b.samples as f32 / largest as f32;
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, egui::vec2(filled, rect.height())),
                4.0,
                color,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(style::mono(share).color(style::MUTED))
                    .on_hover_text(format!(
                        "{} samples, {tied} of them tied with another biome; {} counting every \
                         tie it's in",
                        style::thousands(b.samples),
                        style::thousands(b.possible)
                    ));
                if tied > 0 {
                    Certainty::Likely.show_mark(ui);
                }
            });
        });
    }
    if present > BIOMES_SHOWN {
        let text = if *all {
            "Show fewer".to_string()
        } else {
            format!("Show all {present}")
        };
        if ui.link(egui::RichText::new(text).small()).clicked() {
            *all = !*all;
        }
    }
    if stats.biomes.iter().any(|b| b.certain < b.samples) {
        style::hint(
            ui,
            "Shares marked Likely have tied samples: the game may give another biome there.",
        );
    }
}

/// Many seeds' statistics, a row each. Returns a seed to open, when one is clicked.
fn many_seeds(ui: &mut egui::Ui, results: &[AreaStatistics]) -> Option<i64> {
    let mut open = None;
    egui::Grid::new("area seeds")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.label(style::label("Seed"));
            ui.label(style::label("Largest biome"));
            ui.label(style::label("Structures"));
            ui.end_row();
            for stats in results.iter().take(ROWS_SHOWN) {
                if ui
                    .link(style::mono(stats.seed.to_string()))
                    .on_hover_text("Open this seed")
                    .clicked()
                {
                    open = Some(stats.seed);
                }
                match stats.biomes.first() {
                    Some(b) => ui.horizontal(|ui| {
                        swatch(ui, biome_color(&b.biome));
                        ui.label(format!(
                            "{} {}",
                            spyglass::display_name(&b.biome),
                            percent(b.samples, stats.samples)
                        ));
                    }),
                    None => ui.horizontal(|_| {}),
                };
                let total: usize = stats.structures.iter().map(|c| c.starts.len()).sum();
                let mut text = total.to_string();
                for list in &stats.patches {
                    if let Some(p) = list.patches.first() {
                        text += &format!(
                            ", {} {} blocks",
                            biome_name(&list.biome),
                            style::thousands(p.blocks)
                        );
                    }
                }
                ui.label(text);
                ui.end_row();
            }
        });
    if results.len() > ROWS_SHOWN {
        style::hint(
            ui,
            &format!(
                "and {} more: copy the command for all of them as CSV.",
                results.len() - ROWS_SHOWN
            ),
        );
    }
    open
}

/// `n` of `total` as a percentage with one decimal, rounded down.
fn percent(n: u64, total: u64) -> String {
    let tenths = 1000 * u128::from(n) / u128::from(total.max(1));
    format!("{}.{}%", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_says_how_fine() {
        assert_eq!(detail_text(None), "Automatic");
        assert_eq!(detail_text(Some(16)), "Fine · every 16 blocks");
        assert_eq!(detail_text(Some(1)), "Every block");
        assert_eq!(detail_text(Some(48)), "Custom · every 48 blocks");
    }

    #[test]
    fn patches_show_names() {
        assert_eq!(biome_name("minecraft:mushroom_fields"), "Mushroom fields");
        assert_eq!(biome_name("#minecraft:is_ocean"), "#Is ocean");
    }

    #[test]
    fn the_rectangle_counts_only_when_chosen() {
        let mut area = AreaState {
            rect: Some(StatsArea::Box {
                min: [0, 0],
                max: [9, 9],
            }),
            ..AreaState::default()
        };
        assert_eq!(area.counted_rect(), None);
        area.count_in = CountIn::Rectangle;
        assert_eq!(area.counted_rect(), area.rect);
    }

    #[test]
    fn a_drag_draws_the_rectangle_and_counts_it() {
        let mut area = AreaState::default();
        area.drag_to([5, 5]);
        assert_eq!(area.rect, None, "no drag started");
        area.start_drag([10, -4]);
        area.drag_to([2, 6]);
        let drawn = Some(StatsArea::Box {
            min: [2, -4],
            max: [10, 6],
        });
        assert_eq!(area.counted_rect(), drawn);
        assert!(area.end_drag());
        assert!(!area.end_drag());
        // Counting the visible map keeps the rectangle for going back to.
        area.count_in = CountIn::VisibleMap;
        assert_eq!(area.counted_rect(), None);
        area.count_in = CountIn::Rectangle;
        assert_eq!(area.counted_rect(), drawn);
    }
}
