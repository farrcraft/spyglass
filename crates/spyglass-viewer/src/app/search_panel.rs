//! The Search tab: seeds that fit a query, or places in the seed shown that fit a `find` query
//! (ADR 0047), with the query, its options, the run and its results.

use spyglass::Outcome;

use super::*;
use crate::search::{Area, Mode, PRESETS, SearchSettings};
use crate::style::{self, Section, Summary};

/// A search hit or `find` match on the map: its seed, what its constraints matched, and each
/// constraint's line, outcome and area.
pub(super) struct Opened {
    /// The hit's seed.
    pub seed: i64,
    /// The list it's from, which its rank and Previous and Next go by.
    pub of: Of,
    /// What its constraints matched, to ring on the map.
    pub matches: Vec<Match>,
    /// Its constraints, for the card and their areas.
    pub constraints: Vec<OpenedConstraint>,
}

/// The list an opened hit is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    /// The last search's seeds.
    Hits,
    /// The last `find`'s places in the seed shown.
    Matches,
}

/// One of an opened hit's constraints.
pub(super) struct OpenedConstraint {
    /// The constraint's canonical line.
    pub line: String,
    /// Whether it held.
    pub outcome: Outcome,
    /// The dimension it was judged in.
    pub dimension: Dimension,
    /// Where it was judged.
    pub area: Area,
}

impl App {
    /// The query's text parsed against `game`, once it's ready: resolving can load a dimension,
    /// so it's done off this thread, and a result for text that has since changed is dropped.
    fn parsed_query(
        &mut self,
        ctx: &egui::Context,
        game: &'static Game,
        text: &str,
    ) -> Option<Result<SearchQuery, String>> {
        if let Some((done, pending)) = &self.search_parsing
            && let Some(result) = pending.poll()
        {
            let parsed = result.unwrap_or_else(|()| Err("the query check failed".to_string()));
            self.search_parsed = Some((done.clone(), parsed));
            self.search_parsing = None;
        }
        let is_current = |t: Option<&String>| t.is_some_and(|t| t == text);
        if !is_current(self.search_parsed.as_ref().map(|(t, _)| t))
            && !is_current(self.search_parsing.as_ref().map(|(t, _)| t))
        {
            let owned = text.to_string();
            let pending = Pending::spawn(ctx, {
                let owned = owned.clone();
                move || game.search_query(&owned).map_err(|e| e.to_string())
            });
            self.search_parsing = Some((owned, pending));
        }
        self.search_parsed
            .as_ref()
            .filter(|(t, _)| t == text)
            .map(|(_, p)| p.clone())
    }

    /// Find's In this seed or Seeds, whichever the search's mode is.
    pub(super) fn search_section(&mut self, ui: &mut egui::Ui) {
        let Some(game) = self.game else {
            ui.label("Open a bundle to search.");
            return;
        };
        match self.settings.search.mode {
            Mode::Seeds => self.seeds_section(ui, game),
            Mode::ThisSeed => self.find_section(ui, game),
        }
    }

    /// The seed search's query, its options, and the best seeds so far: click one to open it.
    fn seeds_section(&mut self, ui: &mut egui::Ui, game: &'static Game) {
        let text = self.settings.search.query.clone();
        let parsed = self.parsed_query(ui.ctx(), game, &text);
        let map_terrain = self.settings.confirm;
        let folded = &mut self.settings.folded;
        let search_settings = &mut self.settings.search;
        let query = Section::new("search.query", "Query").summary(query_summary(parsed.as_ref()));
        let open = style::section(ui, folded, query, |_| {});
        if open {
            style::section_body(ui, |ui| {
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                    let mut job = highlight(ui.ctx(), text.as_str());
                    job.wrap.max_width = wrap;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                ui.add(
                    egui::TextEdit::multiline(&mut search_settings.query)
                        .code_editor()
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text("require 2 minecraft:swamp_hut within 600 of spawn")
                        .layouter(&mut layouter),
                );
            });
        }
        // The text being typed is checked on the next frame.
        let parsed = parsed.filter(|_| search_settings.query == text);
        let parsed = parsed.as_ref();
        if open {
            style::section_body(ui, |ui| match parsed {
                Some(Ok(query)) if query.find_dimension().is_some() => {
                    ui.colored_label(
                        style::ERROR,
                        "A find query searches the seed shown: switch to This seed.",
                    );
                }
                Some(Err(e)) => {
                    ui.colored_label(style::ERROR, e);
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.weak("Checking the query…");
                    });
                }
                Some(Ok(query)) => {
                    let (required, preferred) = search::counts(query.query());
                    ui.colored_label(
                        style::GOOD,
                        format!("Valid: {required} required, {preferred} preferred"),
                    );
                }
            });
        }

        let options = Section::new("search.options", "Options").summary(Summary::new(format!(
            "best {}{}",
            search_settings.top,
            if search_settings.confirm(map_terrain) {
                " · terrain checked"
            } else {
                ""
            }
        )));
        if style::section(ui, folded, options, |_| {}) {
            style::section_body(ui, |ui| {
                egui::Grid::new("search options")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Keep the best");
                        ui.add(egui::DragValue::new(&mut search_settings.top).range(1..=1000));
                        ui.end_row();
                        ui.label("Time limit");
                        ui.add(egui::DragValue::new(&mut search_settings.seconds).suffix(" s"))
                            .on_hover_text("0 for no time limit.");
                        ui.end_row();
                        ui.label("Seed limit");
                        ui.add(
                            style::text_box(&mut search_settings.seeds)
                                .hint_text("none")
                                .desired_width(90.0),
                        );
                        ui.end_row();
                    });
                terrain_override(ui, search_settings, map_terrain);
                ui.checkbox(&mut search_settings.certain, "Certain only")
                    .on_hover_text(
                        "Only seeds whose required constraints hold whatever is left undecided, \
                         ranked by the worst case. Without confirming, most structures are \
                         undecided.",
                    );
            });
        }
        let range = Section::new("search.range", "Seed range and start")
            .summary(range_summary(search_settings))
            .folded_by_default();
        if style::section(ui, folded, range, |_| {}) {
            style::section_body(ui, |ui| {
                ui.checkbox(&mut search_settings.range, "Only seeds in a range")
                    .on_hover_text(
                        "Otherwise every 64-bit seed, with structure placement checked first.",
                    );
                if search_settings.range {
                    ui.horizontal(|ui| {
                        ui.add(style::text_box(&mut search_settings.first).desired_width(100.0));
                        ui.label("to");
                        ui.add(style::text_box(&mut search_settings.last).desired_width(100.0));
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("Start at index");
                    ui.add(egui::DragValue::new(&mut search_settings.from));
                });
            });
        }

        let options = search_settings.options(search::threads(), map_terrain);
        let limit = search_settings.seconds;
        let running = self
            .search_run
            .as_ref()
            .is_some_and(|r| r.running.is_some());
        let mut start = None;
        ui.add_space(6.0);
        let wide = egui::vec2(ui.available_width(), 30.0);
        if running {
            let current = self.search_run.as_ref().and_then(|r| r.running.as_ref());
            // Once stopped, the best seeds are still evaluated; a second click skips the rest.
            let label = if current.is_some_and(|r| r.stopping()) {
                "Skip evaluating"
            } else {
                "■ Stop"
            };
            if ui.add_sized(wide, egui::Button::new(label)).clicked()
                && let Some(running) = current
            {
                running.stop();
            }
        } else {
            let why = match (parsed, &options) {
                (None, _) => Some("Checking the query…".to_string()),
                (Some(Err(e)), _) => Some(format!("The query isn't valid: {e}")),
                (Some(Ok(q)), _) if q.find_dimension().is_some() => {
                    Some("A find query searches the seed shown: switch to This seed".to_string())
                }
                (_, Err(e)) => Some(e.clone()),
                _ => None,
            };
            let button = style::button("Search", style::ButtonKind::Primary);
            if style::enabled_or(ui, why.as_deref(), |ui| ui.add_sized(wide, button)).clicked()
                && let (Some(Ok(query)), Ok(options)) = (parsed, &options)
            {
                start = Some((query.clone(), options.clone()));
            }
            if let Err(e) = &options {
                style::hint(ui, e);
            }
        }

        let mut open: Option<(i64, Option<Evaluation>)> = None;
        let mut continue_from = None;
        if let Some(run) = &self.search_run {
            let live = run.running.as_ref().and_then(Running::progress);
            let finished = run.outcome.as_ref().and_then(|o| o.as_ref().ok());
            if let Some(Err(e)) = &run.outcome {
                ui.colored_label(style::ERROR, e);
            }
            let progress = finished.map(|o| &o.progress).or(live.as_ref());
            if let Some(p) = progress {
                let elapsed = p.elapsed.as_secs_f64();
                let rate = p.evaluated as f64 / elapsed.max(0.001);
                let what = format!(
                    "{} seeds · {rate:.0} a second · {} reported · {elapsed:.0} s",
                    p.evaluated, p.reported
                );
                if running {
                    let done = (limit > 0).then(|| (elapsed / limit as f64).min(1.0) as f32);
                    // The run button above is the search's Stop.
                    style::progress(ui, done, &what, false);
                } else {
                    ui.label(egui::RichText::new(what).small().color(style::MUTED));
                }
            } else if running {
                style::progress(ui, None, "Starting…", false);
            }
            let opened = self.opened.as_ref().map(|o| o.seed);
            let hits: Vec<(i64, u64, Option<&Evaluation>)> = match finished {
                Some(outcome) => outcome
                    .hits
                    .iter()
                    .map(|h| (h.seed, h.score, Some(&h.evaluation)))
                    .collect(),
                None => live
                    .iter()
                    .flat_map(|p| &p.top)
                    .map(|h| (h.seed, h.score, None))
                    .collect(),
            };
            if !hits.is_empty() {
                ui.add_space(6.0);
                style::heading(
                    ui,
                    if finished.is_some() {
                        "Best seeds"
                    } else {
                        "Best so far"
                    },
                );
                egui::Grid::new("search hits")
                    .num_columns(3)
                    .spacing([10.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(style::label("#"));
                        ui.label(style::label("Seed"));
                        ui.label(style::label("Score"));
                        ui.end_row();
                        for (rank, (seed, score, evaluation)) in hits.into_iter().enumerate() {
                            ui.label(style::mono((rank + 1).to_string()).color(style::MUTED));
                            if ui
                                .selectable_label(
                                    opened == Some(seed),
                                    style::mono(seed.to_string()),
                                )
                                .on_hover_text("Show this seed")
                                .clicked()
                            {
                                open = Some((seed, evaluation.cloned()));
                            }
                            ui.label(style::mono(score.to_string()).color(style::ACCENT));
                            ui.end_row();
                        }
                    });
            }
            if let Some(outcome) = finished
                && let Some(next) = outcome.progress.next
                && ui
                    .small_button(format!("Continue from index {next}"))
                    .clicked()
            {
                continue_from = Some((run.query.clone(), next));
            }
        }
        if let Some(e) = &self.search_error {
            ui.colored_label(style::ERROR, e);
        }

        if let Some((query, next)) = continue_from {
            self.settings.search.from = next;
            if let Ok(options) = self
                .settings
                .search
                .options(search::threads(), self.settings.confirm)
            {
                start = Some((query, options));
            }
        }
        if let Some((query, options)) = start {
            let ctx = ui.ctx().clone();
            self.search_error = None;
            self.search_run = Some(SearchRun {
                confirm: options.confirm,
                running: Some(Running::start(game, query.clone(), options, move || {
                    ctx.request_repaint();
                })),
                query,
                outcome: None,
            });
        }
        if let Some((seed, evaluation)) = open {
            self.request_hit(ui.ctx(), seed, evaluation);
        }
    }

    /// Opens the search's hit `seed` on the map: now with its `evaluation`, else once it's
    /// evaluated in the background, as it is while the search runs.
    fn request_hit(&mut self, ctx: &egui::Context, seed: i64, evaluation: Option<Evaluation>) {
        self.search_error = None;
        if let Some(evaluation) = evaluation {
            self.open_hit(seed, &evaluation);
            return;
        }
        let (Some(game), Some(run)) = (self.game, &self.search_run) else {
            return;
        };
        let (query, confirm) = (run.query.clone(), run.confirm);
        self.opening = Some(Pending::spawn(ctx, move || {
            game.session(seed)
                .evaluate(&query, confirm)
                .map(|e| (seed, e))
                .map_err(|e| e.to_string())
        }));
    }

    /// The last search's seeds, best first: its hits once it's done, the best so far while it
    /// runs.
    fn hit_seeds(&self) -> Vec<i64> {
        let Some(run) = &self.search_run else {
            return Vec::new();
        };
        match &run.outcome {
            Some(Ok(outcome)) => outcome.hits.iter().map(|h| h.seed).collect(),
            Some(Err(_)) => Vec::new(),
            None => run
                .running
                .as_ref()
                .and_then(Running::progress)
                .map(|p| p.top.iter().map(|h| h.seed).collect())
                .unwrap_or_default(),
        }
    }

    /// The finished search's evaluation of `seed`, if it's one of its hits.
    fn hit_evaluation(&self, seed: i64) -> Option<Evaluation> {
        let Some(Ok(outcome)) = &self.search_run.as_ref()?.outcome else {
            return None;
        };
        let hit = outcome.hits.iter().find(|h| h.seed == seed)?;
        Some(hit.evaluation.clone())
    }

    /// Where the hit on the map is in its list, and the list's length: `(index, count)`.
    pub(super) fn opened_rank(&self) -> Option<(usize, usize)> {
        let opened = self.opened.as_ref()?;
        match opened.of {
            Of::Hits => {
                let seeds = self.hit_seeds();
                let at = seeds.iter().position(|&s| s == opened.seed)?;
                Some((at, seeds.len()))
            }
            Of::Matches => {
                let run = self.find_run.as_ref()?;
                let Some(Ok(outcome)) = &run.outcome else {
                    return None;
                };
                Some((run.current?, outcome.matches.len()))
            }
        }
    }

    /// Opens the next (`delta` 1) or previous (−1) in the list the hit on the map is from: the
    /// search's seeds, or the `find`'s matches, which are also what N and P step through with
    /// nothing open.
    pub(super) fn step_opened(&mut self, ctx: &egui::Context, delta: isize) {
        if self.opened.as_ref().is_none_or(|o| o.of == Of::Matches) {
            self.step_match(ctx, delta);
            return;
        }
        let Some(seed) = self.opened.as_ref().map(|o| o.seed) else {
            return;
        };
        if let Some(to) = step_in(&self.hit_seeds(), seed, delta) {
            let evaluation = self.hit_evaluation(to);
            self.request_hit(ctx, to, evaluation);
        }
    }

    /// Shows a search hit: its seed, in its first constraint's dimension, centred on that
    /// constraint's place, with the structures it matched marked and everything its constraints
    /// matched there ringed.
    pub(super) fn open_hit(&mut self, seed: i64, evaluation: &Evaluation) {
        let (Some(run), Some(game)) = (&self.search_run, self.game) else {
            return;
        };
        let matches = search::matches(&run.query, evaluation);
        let query = run.query.clone();
        let dimension = query.first_dimension();
        // The query was resolved against this game, so its dimensions are loaded.
        let Ok(world) = game.world(dimension) else {
            return;
        };
        self.save = None;
        self.set_dimension(dimension);
        self.world = Some(world);
        self.settings.seed = seed.to_string();
        self.apply_seed();
        if self.shown.is_none() {
            return;
        }
        // The Overworld spawn, converted to each dimension; the End has no spawn anchors.
        let overworld_spawn = game
            .session(seed)
            .dimension(Dimension::Overworld)
            .map(|s| s.spawn_origin().map_block())
            .ok();
        let spawn_in = |target: Dimension| {
            overworld_spawn
                .and_then(|at| game.convert(at, Dimension::Overworld, target).ok())
                .unwrap_or([0, 0])
        };
        let spawn = spawn_in(dimension);
        let [x, z] = search::focus(query.query(), spawn);
        self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        for id in search::structures(evaluation) {
            if !self.settings.structures.contains(&id) {
                self.settings.structures.push(id);
            }
        }
        self.select();
        let constraints = search::constraint_lines(&query)
            .into_iter()
            .zip(&evaluation.constraints)
            .zip(query.query().constraints())
            .map(|((line, result), constraint)| {
                let spawn = spawn_in(result.dimension);
                let area = search::area_of(constraint, spawn, spawn);
                OpenedConstraint {
                    line,
                    outcome: result.outcome,
                    dimension: result.dimension,
                    area,
                }
            })
            .collect();
        self.opened = Some(Opened {
            seed,
            of: Of::Hits,
            matches,
            constraints,
        });
    }

    /// The `find` query, its options, and the places found in the seed shown: click one, or
    /// step with N and P, to open it on the map.
    fn find_section(&mut self, ui: &mut egui::Ui, game: &'static Game) {
        let text = self.settings.search.find.clone();
        let parsed = self.parsed_query(ui.ctx(), game, &text);
        let map_terrain = self.settings.confirm;
        let folded = &mut self.settings.folded;
        let search_settings = &mut self.settings.search;
        let header = Section::new("search.query", "Query").summary(query_summary(parsed.as_ref()));
        let open = style::section(ui, folded, header, |ui| {
            ui.menu_button("Presets", |ui| {
                for (name, preset) in PRESETS {
                    if ui.button(*name).clicked() {
                        search_settings.find = (*preset).to_string();
                        ui.close();
                    }
                }
            });
        });
        if open {
            style::section_body(ui, |ui| {
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                    let mut job = highlight(ui.ctx(), text.as_str());
                    job.wrap.max_width = wrap;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                ui.add(
                    egui::TextEdit::multiline(&mut search_settings.find)
                        .code_editor()
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text("find minecraft:swamp_hut within 4096")
                        .layouter(&mut layouter),
                );
            });
        }
        let parsed = parsed.filter(|_| search_settings.find == text);
        let query = match &parsed {
            Some(Ok(query)) if query.find_dimension().is_some() => Some(query.clone()),
            _ => None,
        };
        if open {
            style::section_body(ui, |ui| match &parsed {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.weak("Checking the query…");
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(style::ERROR, e);
                }
                Some(Ok(query)) if query.find_dimension().is_none() => {
                    ui.colored_label(
                        style::ERROR,
                        "Start with a find line, such as `find minecraft:swamp_hut within \
                         4096`, or search seeds with Seeds.",
                    );
                }
                Some(Ok(query)) => {
                    let (required, preferred) = search::counts(query.query());
                    ui.colored_label(
                        style::GOOD,
                        format!("Valid: {required} required, {preferred} preferred"),
                    );
                }
            });
        }

        let options = Section::new("search.options", "Options").summary(Summary::new(format!(
            "at most {}{}",
            search_settings.find_top,
            if map_terrain {
                " · terrain checked"
            } else {
                ""
            }
        )));
        if style::section(ui, folded, options, |_| {}) {
            style::section_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Find at most");
                    ui.add(egui::DragValue::new(&mut search_settings.find_top).range(1..=1000));
                });
                ui.checkbox(&mut search_settings.certain, "Certain only")
                    .on_hover_text(
                        "Only places whose required constraints hold whatever is left \
                         undecided. Without confirming, most structures are undecided.",
                    );
                ui.label(
                    egui::RichText::new(if map_terrain {
                        "Searches around the view's center, nearest first, checking with \
                         terrain as the map does."
                    } else {
                        "Searches around the view's center, nearest first, without checking \
                         with terrain, as the map does."
                    })
                    .small()
                    .color(style::MUTED),
                );
            });
        }

        let running = self.find_run.as_ref().is_some_and(|r| r.running.is_some());
        let wide = egui::vec2(ui.available_width(), 30.0);
        ui.add_space(6.0);
        if running {
            if ui.add_sized(wide, egui::Button::new("■ Stop")).clicked()
                && let Some(running) = self.find_run.as_ref().and_then(|r| r.running.as_ref())
            {
                running.stop();
            }
        } else {
            let shown = self
                .shown
                .as_ref()
                .map(|s| (s.session.seed(), s.session.world().dimension_kind()));
            let button = style::button("Find", style::ButtonKind::Primary);
            let why = if query.is_none() {
                Some("Write a find query first, or fix the one above")
            } else if shown.is_none() {
                Some("Open a seed first")
            } else {
                None
            };
            if style::enabled_or(ui, why, |ui| ui.add_sized(wide, button)).clicked()
                && let (Some(query), Some((seed, shown_in))) = (query, shown)
            {
                self.start_find(ui.ctx(), game, query, seed, shown_in);
            }
        }

        let mut open = None;
        if let Some(run) = &self.find_run {
            let live = run.running.as_ref().and_then(Running::progress);
            let finished = run.outcome.as_ref().and_then(|o| o.as_ref().ok());
            if let Some(Err(e)) = &run.outcome {
                ui.colored_label(style::ERROR, e);
            }
            if let Some(p) = finished.map(|o| &o.progress).or(live.as_ref()) {
                let what = format!(
                    "{} of {} places checked · {} found · {:.1} s",
                    p.judged,
                    p.targets,
                    p.matches,
                    p.elapsed.as_secs_f64()
                );
                if running {
                    let done = (p.targets > 0).then(|| p.judged as f32 / p.targets as f32);
                    // The run button above is the find's Stop.
                    style::progress(ui, done, &what, false);
                } else {
                    ui.label(egui::RichText::new(what).small().color(style::MUTED));
                }
            } else if running {
                style::progress(ui, None, "Starting…", false);
            }
            if let Some(outcome) = finished {
                ui.add_space(6.0);
                if outcome.matches.is_empty() {
                    ui.label("Nothing found here: try a larger area, or another seed.");
                } else {
                    ui.horizontal(|ui| {
                        style::heading(ui, &format!("Found {}", outcome.matches.len()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let at = run.current.unwrap_or(0);
                            let last = outcome.matches.len() - 1;
                            if style::add_or(
                                ui,
                                (at >= last).then_some("This is the last match"),
                                egui::Button::new("Next").small(),
                            )
                            .on_hover_text("Next (N)")
                            .clicked()
                            {
                                open = Some(at + 1);
                            }
                            if style::add_or(
                                ui,
                                (at == 0).then_some("This is the first match"),
                                egui::Button::new("Previous").small(),
                            )
                            .on_hover_text("Previous (P)")
                            .clicked()
                            {
                                open = Some(at - 1);
                            }
                        });
                    });
                    egui::Grid::new("find matches")
                        .num_columns(4)
                        .spacing([10.0, 2.0])
                        .striped(true)
                        .show(ui, |ui| {
                            for head in ["#", "Where", "Away", "Score"] {
                                ui.label(style::label(head));
                            }
                            ui.end_row();
                            for (i, found) in outcome.matches.iter().enumerate() {
                                ui.label(style::mono((i + 1).to_string()).color(style::MUTED));
                                let [x, z] = found.position;
                                if ui
                                    .selectable_label(
                                        run.current == Some(i),
                                        style::mono(format!("{x} ~ {z}")),
                                    )
                                    .on_hover_text("Show this place")
                                    .clicked()
                                {
                                    open = Some(i);
                                }
                                ui.label(style::mono(found.distance.to_string()));
                                ui.label(style::mono(found.score.to_string()).color(style::ACCENT));
                                ui.end_row();
                            }
                        });
                }
            }
        }
        if let Some(i) = open {
            self.open_match(ui.ctx(), i);
        }
    }

    /// Starts `query` in `seed`, around the view's centre in `shown`'s coordinates converted
    /// into the dimension its targets are in.
    fn start_find(
        &mut self,
        ctx: &egui::Context,
        game: &'static Game,
        query: SearchQuery,
        seed: i64,
        shown: Dimension,
    ) {
        let Some(dimension) = query.find_dimension() else {
            return;
        };
        let [x, z] = self.settings.view.centre.map(|c| c.floor() as i32);
        let origin = match game.convert([x, z], shown, dimension) {
            Ok(origin) => origin,
            Err(e) => {
                self.find_run = Some(FindState {
                    query,
                    seed,
                    dimension,
                    running: None,
                    outcome: Some(Err(e.to_string())),
                    current: None,
                });
                return;
            }
        };
        if self.opened.as_ref().is_some_and(|o| o.of == Of::Matches) {
            self.opened = None;
        }
        let options =
            self.settings
                .search
                .find_options(origin, search::threads(), self.settings.confirm);
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        self.find_run = Some(FindState {
            running: Some(FindRun::find(game, seed, query.clone(), options, repaint)),
            query,
            seed,
            dimension,
            outcome: None,
            current: None,
        });
    }

    /// Opens match `index` of the last `find`: centres the map on it, in its dimension, with
    /// its structures marked and what its constraints matched ringed.
    pub(super) fn open_match(&mut self, ctx: &egui::Context, index: usize) {
        let Some(run) = &mut self.find_run else {
            return;
        };
        let Some(Ok(outcome)) = &run.outcome else {
            return;
        };
        let Some(found) = outcome.matches.get(index).cloned() else {
            return;
        };
        run.current = Some(index);
        let (query, seed, dimension) = (run.query.clone(), run.seed, run.dimension);
        if self.settings.dimension() != dimension {
            self.switch_dimension(ctx, dimension);
        }
        let [x, z] = found.position;
        self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        let mut ids = search::structures(&found.evaluation);
        if let Some(spyglass::Feature::Structure(s)) = &found.target {
            ids.extend(s.structures.iter().cloned());
        }
        for id in ids {
            if !self.settings.structures.contains(&id) {
                self.settings.structures.push(id);
            }
        }
        self.select();
        let spawn = self.game.and_then(|game| {
            let at = game
                .session(seed)
                .dimension(Dimension::Overworld)
                .ok()?
                .spawn_origin()
                .map_block();
            Some((game, at))
        });
        let spawn_in = |target: Dimension| {
            spawn
                .and_then(|(game, at)| game.convert(at, Dimension::Overworld, target).ok())
                .unwrap_or([0, 0])
        };
        let constraints = search::constraint_lines(&query)
            .into_iter()
            .zip(&found.evaluation.constraints)
            .zip(query.query().constraints())
            .map(|((line, result), constraint)| {
                // `here` in another dimension is the match, converted.
                let here = spawn
                    .and_then(|(game, _)| {
                        game.convert(found.position, dimension, result.dimension)
                            .ok()
                    })
                    .unwrap_or(found.position);
                OpenedConstraint {
                    line,
                    outcome: result.outcome,
                    dimension: result.dimension,
                    area: search::area_of(constraint, spawn_in(result.dimension), here),
                }
            })
            .collect();
        self.opened = Some(Opened {
            seed,
            of: Of::Matches,
            matches: search::find_matches(&query, dimension, &found),
            constraints,
        });
    }

    /// Opens the next (`delta` 1) or previous (−1) match of the last `find`, if there is one.
    fn step_match(&mut self, ctx: &egui::Context, delta: isize) {
        let Some(run) = &self.find_run else {
            return;
        };
        let count = match &run.outcome {
            Some(Ok(o)) => o.matches.len(),
            _ => return,
        };
        let at = run.current.map_or(0, |c| c as isize + delta);
        if (0..count as isize).contains(&at) {
            self.open_match(ctx, at as usize);
        }
    }
}

/// The seed `delta` places from `seed` in `seeds`, if `seed` is there and the step stays in
/// the list.
fn step_in(seeds: &[i64], seed: i64, delta: isize) -> Option<i64> {
    let at = seeds.iter().position(|&s| s == seed)?;
    let to = at.checked_add_signed(delta)?;
    seeds.get(to).copied()
}

/// A query's text coloured by kind of word, in monospace of `size`: keywords, ids, numbers,
/// the rest. The hit card on the map colours its constraints' lines the same way.
/// The seed search's Check with terrain: the map's setting, which this search can override.
/// Choosing what the map does follows it again.
fn terrain_override(ui: &mut egui::Ui, settings: &mut SearchSettings, map_terrain: bool) {
    let mut on = settings.confirm(map_terrain);
    let follows = settings.terrain.is_none();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut on, "Check with terrain").changed() {
            settings.terrain = (on != map_terrain).then_some(on);
        }
        style::info(
            ui,
            "Decide structure starts with each seed's terrain, as the game does. Slower, but \
             only ties and platform-dependent results stay uncertain. Starts from the map's \
             setting, in Layers.",
        );
        let note = if follows {
            "as the map"
        } else {
            "this search only"
        };
        ui.label(egui::RichText::new(note).small().color(style::FAINT));
    });
}

/// What a folded Query section says: how many constraints it has, or that it isn't valid.
fn query_summary(parsed: Option<&Result<SearchQuery, String>>) -> Summary {
    match parsed {
        Some(Ok(query)) => {
            let (required, preferred) = search::counts(query.query());
            Summary::new(format!("{required} required, {preferred} preferred"))
        }
        Some(Err(_)) => Summary::warning("not valid"),
        None => Summary::default(),
    }
}

/// What the folded Seed range and start section says: the range, and where it starts.
fn range_summary(settings: &SearchSettings) -> Summary {
    let mut text = if settings.range {
        format!("{} to {}", settings.first.trim(), settings.last.trim())
    } else {
        "every seed".to_string()
    };
    if settings.from > 0 {
        text.push_str(&format!(", from {}", settings.from));
    }
    Summary::new(text)
}

pub(super) fn highlight(ctx: &egui::Context, text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = style::font(ctx, egui::TextStyle::Monospace);
    let keywords = [
        "require",
        "prefer",
        "within",
        "of",
        "in",
        "to",
        "weight",
        "cluster",
        "each",
        "other",
        "no",
        "covers",
        "at",
        "step",
        "spawn",
        "biome",
        "slime",
        "nether",
        "end",
        "overworld",
        "find",
        "here",
        "apart",
        "point",
        "height",
        "flat",
        "flower",
        "field",
        "chance",
        "y",
        "feature",
        "loot",
        "with",
    ];
    // Word by word: a word runs to the next space or comma, and each space or comma is a
    // word of its own, so the text is coloured with nothing lost.
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == ',')
            .map_or(rest.len(), |i| if i == 0 { 1 } else { i });
        let (word, tail) = rest.split_at(end);
        let colour = if word.trim().is_empty() || word == "," {
            style::MUTED
        } else if keywords.contains(&word) {
            if matches!(word, "require" | "prefer" | "find") {
                style::ACCENT
            } else {
                style::MUTED
            }
        } else if word.contains(':') {
            style::QUERY_ID
        } else if word.trim_end_matches('%').parse::<f64>().is_ok() {
            style::QUERY_NUMBER
        } else {
            style::TEXT
        };
        job.append(
            word,
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color: colour,
                ..Default::default()
            },
        );
        rest = tail;
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_step_to_their_neighbours_and_stop_at_the_ends() {
        let seeds = [30, 10, 20];
        assert_eq!(step_in(&seeds, 10, 1), Some(20));
        assert_eq!(step_in(&seeds, 10, -1), Some(30));
        assert_eq!(step_in(&seeds, 30, -1), None, "the best seed is first");
        assert_eq!(step_in(&seeds, 20, 1), None, "the last seed");
        assert_eq!(step_in(&seeds, 99, 1), None, "a seed no longer in the list");
    }
}
