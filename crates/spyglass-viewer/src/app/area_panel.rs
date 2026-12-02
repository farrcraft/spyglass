//! The Area tab: each biome's share of the visible map or a Shift-dragged rectangle, its
//! structures by type, and features, slime chunks and biome patches if asked, for the seed
//! shown, the saved seeds or a search's results (`docs/specs/area-statistics.md`).

use spyglass::{AreaStatistics, StatsArea, Stop};

use super::*;
use crate::stats::{Seeds, StatsJob, area_box};
use crate::style::{self, Section, Summary};

/// A count's answer: each seed's statistics, or why it failed.
type Counted = Result<Vec<AreaStatistics>, String>;

/// The most rows a table of biomes, starts or seeds shows before "and N more".
const ROWS_SHOWN: usize = 40;

/// The Area tab's choices, its run and its last answer.
pub(super) struct AreaState {
    /// The rectangle dragged on the map with Shift held, if any.
    pub rect: Option<StatsArea>,
    /// Where a drag that's drawing the rectangle started.
    pub drag_from: Option<[i32; 2]>,
    /// Whether the step is the library's choice.
    pub auto_step: bool,
    /// The step otherwise.
    pub step: u32,
    /// Count only the structures marked in the Layers tab, not every one.
    pub marked_only: bool,
    /// Count the features marked in the Layers tab.
    pub features: bool,
    /// Count slime chunks.
    pub slime: bool,
    /// Biomes whose patches to find, as typed: ids or `#tags`, separated by commas.
    pub patches: String,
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
            rect: None,
            drag_from: None,
            auto_step: true,
            step: spyglass::DEFAULT_AREA_STEP,
            marked_only: false,
            features: false,
            slime: false,
            patches: String::new(),
            seeds: Seeds::Shown,
            running: None,
            result: None,
        }
    }
}

impl AreaState {
    /// Whether a run is going, for the tab's badge.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }
}

/// A biome or structure id without the game's namespace, for tables.
fn short(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

impl App {
    /// The seeds the Area tab's choice names, or `None` for the seed shown.
    fn area_seeds(&self) -> Option<Vec<i64>> {
        let mut seeds: Vec<i64> = match self.area.seeds {
            Seeds::Shown => return None,
            Seeds::Saved => self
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

    /// The job the Area tab's choices make now, or why there's none.
    fn area_job(&self) -> Result<StatsJob, String> {
        let (Some(world), Some(shown)) = (self.world, self.shown.as_ref()) else {
            return Err("Open a seed to count what's in an area.".to_string());
        };
        let area = match self.area.rect {
            Some(rect) => rect,
            None => area_box(
                &visible_area(&self.settings.view, self.map_size)
                    .ok_or("The map has no area yet.")?,
            ),
        };
        let seeds = self.area_seeds();
        if seeds.as_ref().is_some_and(Vec::is_empty) {
            return Err(match self.area.seeds {
                Seeds::Saved => "No saved seeds: name a seed in the Markers tab to save it.",
                _ => "No search results yet: run a search in the Search tab.",
            }
            .to_string());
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
            step: (!self.area.auto_step).then_some(self.area.step),
            surface: self.settings.surface && self.terrain_allowed(),
            y: self.settings.view.y,
            structures: if self.area.marked_only {
                self.settings.structures.clone()
            } else {
                Vec::new()
            },
            confirm: self.settings.confirm,
            features: if self.area.features {
                self.settings.features.clone()
            } else {
                Vec::new()
            },
            slime: self.area.slime && overworld,
            patches: self
                .area
                .patches
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect(),
            source,
            seeds: seeds.unwrap_or_default(),
            dimension: world.dimension_kind(),
            bundles: (self.settings.bundles != Settings::default().bundles)
                .then(|| self.bundles_dir()),
        })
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

    pub(super) fn area_tab(&mut self, ui: &mut egui::Ui) {
        let folded = &mut self.settings.folded;
        let area_summary = match self.area.rect {
            Some(_) => Summary::new("rectangle"),
            None => Summary::new("visible map"),
        };
        if style::section(
            ui,
            folded,
            Section::new("area.area", "Area").summary(area_summary),
            |_| {},
        ) {
            style::section_body(ui, |ui| {
                match self.area.rect {
                    Some(StatsArea::Box { min, max }) => {
                        ui.label(format!("{} {} to {} {}", min[0], min[1], max[0], max[1]));
                        if ui.button("Use the visible map").clicked() {
                            self.area.rect = None;
                        }
                    }
                    _ => {
                        ui.label("The visible map.");
                    }
                }
                style::hint(ui, "Shift-drag on the map to count a rectangle instead.");
            });
        }
        let folded = &mut self.settings.folded;
        if style::section(
            ui,
            folded,
            Section::new("area.count", "Count").summary(Summary::new(if self.area.auto_step {
                "step automatic".to_string()
            } else {
                format!("step {}", self.area.step)
            })),
            |_| {},
        ) {
            style::section_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.area.auto_step, "Automatic step");
                    let why = self.area.auto_step.then_some("Automatic step is on");
                    style::enabled_or(ui, why, |ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.area.step)
                                .range(1..=spyglass::MAX_AREA_STEP)
                                .suffix(" blocks"),
                        )
                    });
                });
                let height = if self.settings.surface && self.terrain_allowed() {
                    "Biomes at the surface, as the map draws them.".to_string()
                } else {
                    format!(
                        "Biomes at y {}, as the map draws them.",
                        self.settings.view.y
                    )
                };
                style::hint(ui, &height);
                ui.checkbox(
                    &mut self.area.marked_only,
                    "Only the structures marked in Layers",
                );
                ui.checkbox(&mut self.area.features, "The features marked in Layers")
                    .on_hover_text("Each chunk they could be in is placed, which takes a while.");
                if self.world.map(World::dimension_kind) == Some(Dimension::Overworld) {
                    ui.checkbox(&mut self.area.slime, "Slime chunks");
                }
                ui.label("Patches of");
                ui.add(
                    style::text_box(&mut self.area.patches)
                        .hint_text("minecraft:mushroom_fields, #minecraft:is_ocean"),
                );
            });
        }
        let saved = self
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
        let saved = format!("Saved seeds ({saved})");
        let results = format!("Search results ({results})");
        if let Some(picked) = style::segmented(
            ui,
            self.area.seeds,
            &[
                (Seeds::Shown, "This seed"),
                (Seeds::Saved, &saved),
                (Seeds::Results, &results),
            ],
        ) {
            self.area.seeds = picked;
        }
        ui.add_space(4.0);
        let job = self.area_job();
        let why = job.as_ref().err().map(String::as_str);
        ui.horizontal(|ui| {
            let count_why = if self.area.running.is_some() {
                Some("Counting already: stop it first")
            } else {
                why
            };
            if style::enabled_or(ui, count_why, |ui| {
                ui.add(style::button("Count", style::ButtonKind::Primary))
            })
            .clicked()
                && let Ok(job) = &job
            {
                self.start_area(ui.ctx(), job.clone());
            }
            if style::enabled_or(ui, why, |ui| ui.button("Copy command"))
                .on_hover_text("The spyglass stats command that gives the same numbers")
                .clicked()
                && let Ok(job) = &job
            {
                let command = job.command();
                ui.ctx().copy_text(command);
                self.toast(
                    ui.ctx(),
                    toast::Toast::done("Copied the command that gives these numbers"),
                );
            }
        });
        if self.area.running.is_some() && style::progress(ui, None, "Counting…", true) {
            self.stop_area();
        }
        if let Err(why) = &job {
            style::hint(ui, why);
        }
        ui.add_space(6.0);
        let (go, open) = match &self.area.result {
            Some((_, Err(e))) => {
                ui.colored_label(style::ERROR, e);
                (None, None)
            }
            Some((_, Ok(results))) => match &results[..] {
                [one] => (one_seed(ui, &mut self.settings.folded, one), None),
                many => (None, many_seeds(ui, many)),
            },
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
}

/// One seed's statistics: biomes, structures, features, slime chunks and patches. Returns a
/// block to center the map on, when a row is clicked.
fn one_seed(
    ui: &mut egui::Ui,
    folded: &mut BTreeSet<String>,
    stats: &AreaStatistics,
) -> Option<[i32; 2]> {
    let mut go = None;
    let height = match stats.biome_height {
        spyglass::BiomeHeight::At(y) => format!("y {y}"),
        _ => "the surface".to_string(),
    };
    style::hint(
        ui,
        &format!(
            "Seed {}: {} samples, step {}, at {height}.",
            stats.seed, stats.samples, stats.step
        ),
    );
    let biomes = Section::new("area.biomes", "Biomes")
        .summary(Summary::new(format!("{}", stats.biomes.len())));
    if style::section(ui, folded, biomes, |_| {}) {
        style::section_body(ui, |ui| {
            egui::Grid::new("area biomes")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for b in stats
                        .biomes
                        .iter()
                        .filter(|b| b.samples > 0)
                        .take(ROWS_SHOWN)
                    {
                        ui.horizontal(|ui| {
                            let [r, g, bl] = spyglass::biome_colour(&b.biome);
                            let (swatch, _) =
                                ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                            ui.painter()
                                .rect_filled(swatch, 2.0, Color32::from_rgb(r, g, bl));
                            ui.label(short(&b.biome));
                        });
                        // A share with tied samples is Likely; how many are is in its hover.
                        let tied = b.samples - b.certain;
                        let share = percent(b.samples, stats.samples);
                        ui.horizontal(|ui| {
                            ui.label(style::mono(share)).on_hover_text(format!(
                                "{} samples, {tied} tied; one of the candidates in {}",
                                b.samples, b.possible
                            ));
                            if tied > 0 {
                                Certainty::Likely.show_mark(ui);
                            }
                        });
                        ui.end_row();
                    }
                });
            if stats.biomes.iter().any(|b| b.certain < b.samples) {
                style::hint(
                    ui,
                    "Shares marked Likely have tied samples: the game may give another biome \
                     there.",
                );
            }
        });
    }
    let total: usize = stats.structures.iter().map(|c| c.starts.len()).sum();
    let structures =
        Section::new("area.structures", "Structures").summary(Summary::new(total.to_string()));
    if style::section(ui, folded, structures, |_| {}) {
        style::section_body(ui, |ui| {
            if stats.structures.is_empty() {
                ui.label("None in the area.");
            }
            // A row each, count first, the name cut to the panel's width rather than widening it.
            for count in &stats.structures {
                let text = if count.certain == count.starts.len() {
                    format!("{:>4}  {}", count.starts.len(), short(&count.structure))
                } else {
                    format!(
                        "{:>4}  {} ({} certain)",
                        count.starts.len(),
                        short(&count.structure),
                        count.certain
                    )
                };
                let row = ui
                    .add(
                        egui::Label::new(style::mono(text).color(style::ACCENT))
                            .truncate()
                            .sense(Sense::click()),
                    )
                    .on_hover_text(format!("{}: go to the first", count.structure));
                if row.clicked()
                    && let Some(start) = count.starts.first()
                {
                    go = Some([start.position[0], start.position[2]]);
                }
            }
        });
    }
    for feature in &stats.features {
        ui.label(format!(
            "{}: {}",
            short(&feature.feature),
            feature.found.len()
        ));
    }
    if let Some(slime) = &stats.slime_chunks {
        ui.label(format!("Slime chunks: {}", slime.len()));
    }
    for list in &stats.patches {
        let patches = Section::new("area.patches", "Patches").summary(Summary::new(format!(
            "{} {}",
            list.patches.len(),
            short(&list.biome)
        )));
        if style::section(ui, folded, patches, |_| {}) {
            style::section_body(ui, |ui| {
                if list.patches.is_empty() {
                    ui.label(format!("No {} in the area.", short(&list.biome)));
                }
                for (n, p) in list.patches.iter().take(ROWS_SHOWN).enumerate() {
                    let text = format!(
                        "{}. {} blocks, center {} {}{}",
                        n + 1,
                        p.blocks,
                        p.centre[0],
                        p.centre[1],
                        if p.at_edge { ", at the edge" } else { "" }
                    );
                    let row = ui.add(
                        egui::Label::new(egui::RichText::new(text).color(style::ACCENT))
                            .wrap()
                            .sense(Sense::click()),
                    );
                    if row.on_hover_text("Go to its center").clicked() {
                        go = Some(p.centre);
                    }
                }
            });
        }
    }
    go
}

/// Many seeds' statistics, a row each. Returns a seed to open, when one is clicked.
fn many_seeds(ui: &mut egui::Ui, results: &[AreaStatistics]) -> Option<i64> {
    let mut open = None;
    egui::Grid::new("area seeds")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.label(style::strong("Seed"));
            ui.label(style::strong("Largest biome"));
            ui.label(style::strong("Structures"));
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
                    Some(b) => ui.label(format!(
                        "{} {}",
                        short(&b.biome),
                        percent(b.samples, stats.samples)
                    )),
                    None => ui.label(""),
                };
                let total: usize = stats.structures.iter().map(|c| c.starts.len()).sum();
                let mut text = total.to_string();
                for list in &stats.patches {
                    if let Some(p) = list.patches.first() {
                        text += &format!(", {} {} blocks", short(&list.biome), p.blocks);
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
