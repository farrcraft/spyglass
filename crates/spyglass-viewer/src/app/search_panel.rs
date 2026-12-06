//! Find › Seeds and In this seed (`docs/specs/viewer-design.md#find`): seeds that fit a query,
//! or places in the seed shown that fit a `find` query (ADR 0047), with the query, its options
//! as one line, the run and its results.

use std::time::Duration;

use spyglass::{FindMatch, Outcome};

use super::*;
use crate::search::{Area, Mode, PRESETS, SearchSettings};
use crate::style::{self, ButtonKind};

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
    /// The name Pin gives its seed: the query's first comment, or the seed.
    pub pin_name: String,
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
    ) -> Option<Result<SearchQuery, QueryError>> {
        if let Some((done, pending)) = &self.search_parsing
            && let Some(result) = pending.poll()
        {
            let parsed = result.unwrap_or_else(|()| {
                Err(QueryError {
                    line: None,
                    column: None,
                    message: "the query check failed".to_string(),
                })
            });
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
                move || game.search_query(&owned).map_err(QueryError::of)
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
            ui.label(egui::RichText::new("Get a game version to search.").color(style::MUTED));
            return;
        };
        match self.settings.search.mode {
            Mode::Seeds => self.seeds_section(ui, game),
            Mode::ThisSeed => self.find_section(ui, game),
        }
    }

    /// Find › Seeds: the query, its options as one line, **Search seeds**, the search's
    /// progress or how it ended, and the best seeds, each with its score as a bar: click one,
    /// or step with the arrows, to show it.
    fn seeds_section(&mut self, ui: &mut egui::Ui, game: &'static Game) {
        let text = self.settings.search.query.clone();
        let parsed = self.parsed_query(ui.ctx(), game, &text);
        let map_terrain = self.settings.confirm;

        style::heading(ui, "Query");
        query_editor::query_editor(
            ui,
            &mut self.completer,
            game,
            "find.seeds.query",
            &mut self.settings.search.query,
            "require 2 minecraft:swamp_hut within 600 of spawn",
            parsed.as_ref().and_then(|p| p.as_ref().err()),
        );
        // The text being typed is checked on the next frame.
        let parsed = parsed.filter(|_| self.settings.search.query == text);
        query_status(ui, parsed.as_ref(), Mode::Seeds);

        ui.add_space(6.0);
        let options = self.settings.search.options(search::threads(), map_terrain);
        let summary = seeds_summary(&self.settings.search, map_terrain);
        let error = options.as_ref().err().map(String::as_str);
        if options_line(ui, &mut self.settings.folded, SEED_OPTIONS, &summary, error) {
            seed_options(ui, &mut self.settings.search, map_terrain);
        }

        let running = self
            .search_run
            .as_ref()
            .is_some_and(|r| r.running.is_some());
        let again = self
            .search_run
            .as_ref()
            .is_some_and(|r| r.running.is_none() && r.text == text);
        let why = if running {
            Some("A search is running: stop it first.".to_string())
        } else {
            match (parsed.as_ref(), &options) {
                (None, _) => Some("Checking the query…".to_string()),
                (Some(Err(e)), _) => Some(e.to_string()),
                (Some(Ok(q)), _) if q.find_dimension().is_some() => {
                    Some("A find query looks in the seed shown: use In this seed.".to_string())
                }
                (_, Err(e)) => Some(e.clone()),
                _ => None,
            }
        };
        ui.add_space(8.0);
        let label = if again {
            "Search again"
        } else {
            "Search seeds"
        };
        let button = style::button(label, ButtonKind::Primary).full_width();
        let mut start = None;
        if style::add_or(ui, why.as_deref(), button).clicked()
            && let (Some(Ok(query)), Ok(options)) = (parsed.as_ref(), &options)
        {
            start = Some((query.clone(), text.clone(), options.clone()));
        }
        style::reason(ui, why.as_deref());

        let (mut open, mut stop, mut continue_from) = (None, false, None);
        match &self.search_run {
            None => {
                ui.add_space(4.0);
                faint(
                    ui,
                    "Write what a seed needs, then Search seeds. Click a result to show it on \
                     the map.",
                );
            }
            Some(run) => {
                ui.add_space(4.0);
                if let Some(Err(e)) = &run.outcome {
                    ui.colored_label(style::ERROR, e);
                }
                let live = run.running.as_ref().and_then(Running::progress);
                if let Some(running) = &run.running {
                    stop = if running.stopping() {
                        // Stopped, the best seeds found are still checked in full; a second
                        // Stop skips that, keeping those checked so far.
                        style::progress(
                            ui,
                            None,
                            "Checking the best seeds found · Stop again to skip",
                            true,
                        )
                    } else if let Some(p) = &live {
                        let (done, what) = search_progress(
                            p.evaluated,
                            p.reported,
                            p.elapsed,
                            run.time,
                            run.seeds,
                        );
                        style::progress(ui, done, &what, true)
                    } else {
                        style::progress(ui, None, "Starting…", true)
                    };
                }
                let finished = run.outcome.as_ref().and_then(|o| o.as_ref().ok());
                if let Some(outcome) = finished {
                    let p = &outcome.progress;
                    let ending = ending(run.stopped, p.next, p.elapsed, run.time);
                    let what =
                        search_ended(p.evaluated, p.reported, p.elapsed, ending, outcome.partial);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(what).small().color(style::MUTED))
                                .wrap(),
                        );
                        if let Some(next) = p.next
                            && ui
                                .add(style::small_button("Continue", ButtonKind::Secondary))
                                .on_hover_text(format!(
                                    "Look at the seeds after these {}, keeping these options",
                                    style::thousands(next)
                                ))
                                .clicked()
                        {
                            continue_from = Some((run.query.clone(), run.text.clone(), next));
                        }
                    });
                }
                let hits: Vec<(i64, u64)> = match finished {
                    Some(outcome) => outcome.hits.iter().map(|h| (h.seed, h.score)).collect(),
                    None => live
                        .iter()
                        .flat_map(|p| &p.top)
                        .map(|h| (h.seed, h.score))
                        .collect(),
                };
                if hits.is_empty() {
                    if finished.is_some() {
                        ui.add_space(4.0);
                        faint(
                            ui,
                            "No seed fit. Loosen a required line, or look at more seeds.",
                        );
                    }
                } else {
                    ui.add_space(6.0);
                    style::heading(
                        ui,
                        if finished.is_some() {
                            "Best seeds"
                        } else {
                            "Best so far"
                        },
                    );
                    let opened = self
                        .opened
                        .as_ref()
                        .filter(|o| o.of == Of::Hits)
                        .map(|o| o.seed);
                    let at = opened.and_then(|s| hits.iter().position(|&(seed, _)| seed == s));
                    let (clicked, step) = seed_rows(ui, &hits, at);
                    open = clicked
                        .or_else(|| stepped(at, step, hits.len()))
                        .map(|i| hits[i].0);
                }
            }
        }
        if let Some(e) = &self.search_error {
            ui.colored_label(style::ERROR, e);
        }

        if stop && let Some(run) = &mut self.search_run {
            if let Some(running) = &run.running {
                running.stop();
            }
            run.stopped = true;
        }
        if let Some((query, text, next)) = continue_from {
            self.settings.search.from = next;
            if let Ok(options) = self.settings.search.options(search::threads(), map_terrain) {
                start = Some((query, text, options));
            }
        }
        if let Some((query, text, options)) = start {
            let ctx = ui.ctx().clone();
            self.search_error = None;
            self.search_run = Some(SearchRun {
                confirm: options.confirm,
                time: options.time,
                seeds: options.seeds,
                stopped: false,
                running: Some(Running::start(game, query.clone(), options, move || {
                    ctx.request_repaint();
                })),
                query,
                text,
                outcome: None,
            });
        }
        if let Some(seed) = open {
            let evaluation = self.hit_evaluation(seed);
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
        let pin_name = pin_name(&run.text, seed);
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
            pin_name,
        });
    }

    /// Find › In this seed: the `find` query with its examples, its options as one line,
    /// **Find**, the find's progress or how it ended, and the places found: click one, or step
    /// with the arrows or N and P, to open it on the map.
    fn find_section(&mut self, ui: &mut egui::Ui, game: &'static Game) {
        let text = self.settings.search.find.clone();
        let parsed = self.parsed_query(ui.ctx(), game, &text);
        let map_terrain = self.settings.confirm;

        ui.horizontal(|ui| {
            style::heading(ui, "Query");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                style::menu_button(
                    ui,
                    style::small_button("Examples  ▾", ButtonKind::Ghost),
                    |ui| {
                        for (name, example) in PRESETS {
                            if ui.button(*name).clicked() {
                                self.settings.search.find = (*example).to_string();
                                ui.close();
                            }
                        }
                    },
                )
                .response
                .on_hover_text("Ready-made queries to start from");
            });
        });
        query_editor::query_editor(
            ui,
            &mut self.completer,
            game,
            "find.this_seed.query",
            &mut self.settings.search.find,
            "find minecraft:swamp_hut within 4096",
            parsed.as_ref().and_then(|p| p.as_ref().err()),
        );
        let parsed = parsed.filter(|_| self.settings.search.find == text);
        query_status(ui, parsed.as_ref(), Mode::ThisSeed);
        let query = match &parsed {
            Some(Ok(query)) if query.find_dimension().is_some() => Some(query.clone()),
            _ => None,
        };

        ui.add_space(6.0);
        let summary = find_summary(&self.settings.search, map_terrain);
        if options_line(ui, &mut self.settings.folded, FIND_OPTIONS, &summary, None) {
            find_options(ui, &mut self.settings.search, map_terrain);
        }

        let running = self.find_run.as_ref().is_some_and(|r| r.running.is_some());
        let shown = self
            .shown
            .as_ref()
            .map(|s| (s.session.seed(), s.session.world().dimension_kind()));
        let why = if running {
            Some("A find is running: stop it first.")
        } else if parsed.is_none() {
            Some("Checking the query…")
        } else if query.is_none() {
            Some("Write a find query first, or fix the one above.")
        } else if shown.is_none() {
            Some("Open a seed first.")
        } else {
            None
        };
        ui.add_space(8.0);
        let button = style::button("Find", ButtonKind::Primary).full_width();
        if style::add_or(ui, why, button).clicked()
            && let (Some(query), Some((seed, shown_in))) = (query, shown)
        {
            self.start_find(ui.ctx(), game, query, text.clone(), seed, shown_in);
        }
        style::reason(ui, why);

        let (mut open, mut stop) = (None, false);
        match &self.find_run {
            None => {
                ui.add_space(4.0);
                faint(
                    ui,
                    "Finds places in the seed shown that fit the query, nearest the view's \
                     center first. Start from an example.",
                );
            }
            Some(run) => {
                ui.add_space(4.0);
                if let Some(Err(e)) = &run.outcome {
                    ui.colored_label(style::ERROR, e);
                }
                if let Some(running) = &run.running {
                    stop = match running.progress() {
                        Some(p) => {
                            let done = (p.targets > 0).then(|| p.judged as f32 / p.targets as f32);
                            let what = format!(
                                "Checked {} of {} places · {} found",
                                style::thousands(p.judged as u64),
                                style::thousands(p.targets as u64),
                                style::thousands(p.matches as u64),
                            );
                            style::progress(ui, done, &what, true)
                        }
                        None => style::progress(ui, None, "Starting…", true),
                    };
                }
                if let Some(Ok(outcome)) = &run.outcome {
                    let p = &outcome.progress;
                    let mut what = format!(
                        "Checked {} of {} places in {} · {} found",
                        style::thousands(p.judged as u64),
                        style::thousands(p.targets as u64),
                        seconds(p.elapsed),
                        style::thousands(p.matches as u64),
                    );
                    if run.stopped {
                        what.push_str(" · stopped by you");
                    }
                    ui.add(
                        egui::Label::new(egui::RichText::new(what).small().color(style::MUTED))
                            .wrap(),
                    );
                    ui.add_space(4.0);
                    if outcome.matches.is_empty() {
                        faint(
                            ui,
                            "Nothing found here: try a larger area, or another seed.",
                        );
                    } else {
                        open = match_list(ui, &outcome.matches, run.current);
                    }
                }
            }
        }

        if stop && let Some(run) = &mut self.find_run {
            if let Some(running) = &run.running {
                running.stop();
            }
            run.stopped = true;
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
        text: String,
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
                    text,
                    stopped: false,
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
            text,
            stopped: false,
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
        let pin_name = pin_name(&run.text, seed);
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
            pin_name,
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

/// The folds that keep whether Seeds' and In this seed's options are being edited.
const SEED_OPTIONS: &str = "find.seeds.options";
const FIND_OPTIONS: &str = "find.this_seed.options";

/// The line under the query: that it's being checked, what's wrong with it, or how many
/// lines it requires and prefers. `mode` is the Find mode it's for, which wants a `find` line
/// (In this seed) or doesn't (Seeds).
fn query_status(ui: &mut egui::Ui, parsed: Option<&Result<SearchQuery, QueryError>>, mode: Mode) {
    let wrong = |ui: &mut egui::Ui, text: &str| {
        ui.add(egui::Label::new(egui::RichText::new(text).small().color(style::ERROR)).wrap());
    };
    match parsed {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new("Checking the query…")
                        .small()
                        .color(style::FAINT),
                );
            });
        }
        Some(Err(e)) => wrong(ui, &e.to_string()),
        Some(Ok(query)) => match (mode, query.find_dimension().is_some()) {
            (Mode::Seeds, true) => wrong(
                ui,
                "A find query looks in the seed shown: use In this seed, or start with require.",
            ),
            (Mode::ThisSeed, false) => wrong(
                ui,
                "Start with a find line, such as `find minecraft:swamp_hut within 4096`, or \
                 search seeds with Seeds.",
            ),
            _ => {
                let (required, preferred) = search::counts(query.query());
                ui.label(
                    egui::RichText::new(format!("{required} required · {preferred} preferred"))
                        .small()
                        .color(style::FAINT),
                );
            }
        },
    }
}

/// Options as one line, `summary` (or `error`, when they can't be used), with **Edit** to
/// show them and **Done** to fold them again, kept in `folded` as `id`. Whether they're shown.
fn options_line(
    ui: &mut egui::Ui,
    folded: &mut BTreeSet<String>,
    id: &str,
    summary: &str,
    error: Option<&str>,
) -> bool {
    let editing = !style::is_folded(folded, id, true);
    ui.horizontal_top(|ui| {
        let room = (ui.available_width() - 52.0).max(80.0);
        ui.allocate_ui_with_layout(
            egui::vec2(room, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(room);
                let text = match error {
                    Some(error) => egui::RichText::new(error).color(style::ERROR),
                    None => egui::RichText::new(summary).color(style::MUTED),
                };
                ui.add(egui::Label::new(text.small()).wrap());
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let (label, hint) = if editing {
                ("Done", "Fold the options into one line")
            } else {
                ("Edit", "Change the options")
            };
            if ui
                .add(style::small_button(label, ButtonKind::Ghost))
                .on_hover_text(hint)
                .clicked()
            {
                style::set_folded(folded, id, true, editing);
            }
        });
    });
    editing
}

/// Seeds' options, as one line: "Keep the best 20 · stop after 60 s · all seeds · terrain
/// checked".
fn seeds_summary(settings: &SearchSettings, map_terrain: bool) -> String {
    let seeds = match settings.seeds.trim().parse::<u64>() {
        Ok(n) => style::thousands(n),
        Err(_) => settings.seeds.trim().to_string(),
    };
    let mut parts = vec![
        format!("Keep the best {}", settings.top),
        match (settings.seconds, seeds.as_str()) {
            (0, "") => "no limit".to_string(),
            (limit, "") => format!("stop after {limit} s"),
            (0, seeds) => format!("stop after {seeds} seeds"),
            (limit, seeds) => format!("stop after {limit} s or {seeds} seeds"),
        },
        if settings.range {
            format!(
                "seeds {} to {}",
                settings.first.trim(),
                settings.last.trim()
            )
        } else {
            "all seeds".to_string()
        },
    ];
    if settings.from > 0 {
        parts.push(format!(
            "skip the first {}",
            style::thousands(settings.from)
        ));
    }
    if settings.certain {
        parts.push("Certain only".to_string());
    }
    parts.push(terrain_words(settings.confirm(map_terrain)).to_string());
    parts.join(" · ")
}

/// In this seed's options, as one line: "At most 50 · nearest the view's center first ·
/// terrain checked".
fn find_summary(settings: &SearchSettings, map_terrain: bool) -> String {
    let mut parts = vec![
        format!("At most {}", settings.find_top),
        "nearest the view's center first".to_string(),
    ];
    if settings.certain {
        parts.push("Certain only".to_string());
    }
    parts.push(terrain_words(map_terrain).to_string());
    parts.join(" · ")
}

/// Whether a search checks with terrain, in an options line.
fn terrain_words(on: bool) -> &'static str {
    if on {
        "terrain checked"
    } else {
        "terrain not checked"
    }
}

/// Seeds' options, to change: how many to keep, when to stop, which seeds, and how sure.
fn seed_options(ui: &mut egui::Ui, settings: &mut SearchSettings, map_terrain: bool) {
    style::section_body(ui, |ui| {
        egui::Grid::new("seed options")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Keep the best");
                ui.add(
                    egui::DragValue::new(&mut settings.top)
                        .range(1..=1000)
                        .suffix(" seeds"),
                );
                ui.end_row();
                ui.label("Stop after");
                ui.add(egui::DragValue::new(&mut settings.seconds).suffix(" s"))
                    .on_hover_text("0 for no time limit");
                ui.end_row();
                ui.label("or after");
                ui.horizontal(|ui| {
                    ui.add(
                        style::small_text_box(&mut settings.seeds)
                            .hint_text("any number of")
                            .desired_width(110.0),
                    )
                    .on_hover_text("Empty for no limit on the seeds looked at");
                    ui.label("seeds");
                });
                ui.end_row();
                ui.label("Skip the first");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut settings.from));
                    ui.label("seeds");
                    style::info(
                        ui,
                        "Seeds already looked at. Continue sets this to where the last search \
                         stopped.",
                    );
                });
                ui.end_row();
            });
        ui.checkbox(&mut settings.range, "Only seeds from")
            .on_hover_text("Otherwise every 64-bit seed, with structure placement checked first");
        if settings.range {
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                ui.add(style::small_text_box(&mut settings.first).desired_width(100.0));
                ui.label("to");
                ui.add(style::small_text_box(&mut settings.last).desired_width(100.0));
            });
        }
        terrain_override(ui, settings, map_terrain);
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.certain, "Certain only");
            style::info(
                ui,
                "Only seeds whose required lines hold whatever is left undecided, ranked by the \
                 worst case. Without checking with terrain, most structures are undecided.",
            );
        });
    });
}

/// In this seed's options, to change: how many places to find, and how sure. Terrain
/// checking is the map's.
fn find_options(ui: &mut egui::Ui, settings: &mut SearchSettings, map_terrain: bool) {
    style::section_body(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Find at most");
            ui.add(
                egui::DragValue::new(&mut settings.find_top)
                    .range(1..=1000)
                    .suffix(" places"),
            );
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.certain, "Certain only");
            style::info(
                ui,
                "Only places whose required lines hold whatever is left undecided. Without \
                 checking with terrain, most structures are undecided.",
            );
        });
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if map_terrain {
                    "Terrain checked, as the map"
                } else {
                    "Terrain not checked, as the map"
                })
                .color(style::MUTED),
            );
            style::info(
                ui,
                "In this seed checks with terrain as the map does: change it in Layers › \
                 Structures.",
            );
        });
    });
}

/// A running seed search's bar and line: how far it is toward its time or seed limit, and
/// "Looked at 12,345 seeds · 3,210 a second · 15 fit".
fn search_progress(
    looked_at: u64,
    fit: u64,
    elapsed: Duration,
    time: Option<Duration>,
    seeds: Option<u64>,
) -> (Option<f32>, String) {
    let secs = elapsed.as_secs_f64();
    let rate = looked_at as f64 / secs.max(0.001);
    let by_time = time.map(|t| secs / t.as_secs_f64().max(0.001));
    let by_seeds = seeds.map(|n| looked_at as f64 / n.max(1) as f64);
    let done = by_time
        .into_iter()
        .chain(by_seeds)
        .reduce(f64::max)
        .map(|d| d.min(1.0) as f32);
    let what = format!(
        "Looked at {} seeds · {} a second · {} fit",
        style::thousands(looked_at),
        style::thousands(rate as u64),
        style::thousands(fit)
    );
    (done, what)
}

/// Why a seed search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The user stopped it.
    Stopped,
    /// Its time ran out.
    Time,
    /// It looked at as many seeds as it was given.
    Seeds,
    /// There were no seeds left: the range's end, or every seed.
    NoneLeft,
}

/// Why a search ended: stopped by the user (`stopped`), no seeds left (`next` is `None`),
/// its time limit `time` spent by `elapsed`, or else its seed limit.
fn ending(stopped: bool, next: Option<u64>, elapsed: Duration, time: Option<Duration>) -> Ending {
    if stopped {
        Ending::Stopped
    } else if next.is_none() {
        Ending::NoneLeft
    } else if time.is_some_and(|t| elapsed >= t) {
        Ending::Time
    } else {
        Ending::Seeds
    }
}

/// What a seed search did: "Looked at 189,431 seeds in 45 s · 1,588 fit · stopped by you".
/// `partial` when Stop cut checking the best seeds short.
fn search_ended(
    looked_at: u64,
    fit: u64,
    elapsed: Duration,
    ending: Ending,
    partial: bool,
) -> String {
    let why = match ending {
        Ending::Stopped => "stopped by you",
        Ending::Time => "time's up",
        Ending::Seeds => "seed limit reached",
        Ending::NoneLeft => "no seeds left",
    };
    let mut text = format!(
        "Looked at {} seeds in {} · {} fit · {why}",
        style::thousands(looked_at),
        seconds(elapsed),
        style::thousands(fit),
    );
    if partial {
        text.push_str(" · the best only partly checked");
    }
    text
}

/// A time taken, as a person would say it: "0.4 s", "45 s", "3 min 20 s".
fn seconds(elapsed: Duration) -> String {
    let secs = elapsed.as_secs_f64();
    if secs < 10.0 {
        format!("{secs:.1} s")
    } else if secs < 120.0 {
        format!("{secs:.0} s")
    } else {
        let whole = elapsed.as_secs();
        format!("{} min {} s", whole / 60, whole % 60)
    }
}

/// The best seeds: rank, seed, a bar for the score against the best, and the score, on one
/// baseline in columns that fit the panel: the seed's is as wide as the longest seed, and the
/// bar takes what's left. A score of 0 is a seed that meets every required line and no
/// preferred one: a dash, said on hover. With no score above 0 (a query with no `prefer`
/// lines) there's nothing to rank by, and no bar or score. `at` is the row shown on the map.
/// The row clicked, and the arrows' step through the list.
fn seed_rows(ui: &mut egui::Ui, hits: &[(i64, u64)], at: Option<usize>) -> (Option<usize>, isize) {
    let best = hits.iter().map(|&(_, score)| score).max().unwrap_or(0);
    let font = style::font(ui.ctx(), egui::TextStyle::Monospace);
    let ctx = ui.ctx().clone();
    let layout = |text: String, colour: Color32| {
        ctx.fonts_mut(|f| f.layout_no_wrap(text, font.clone(), colour))
    };
    let rank_width = layout(hits.len().to_string(), style::MUTED).size().x + 10.0;
    let seed_width = layout(i64::MIN.to_string(), style::TEXT).size().x + 12.0;
    let score_width = layout(style::thousands(best), style::TEXT).size().x;
    let mut clicked = None;
    let list = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, &(seed, score)) in hits.iter().enumerate() {
            let shown = at == Some(i);
            let (rect, row) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());
            row.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListItem, true, shown, seed.to_string())
            });
            let row = if score == 0 && best > 0 {
                row.on_hover_text(
                    "Show this seed (↑ ↓ step through them). It meets every required line, \
                     and no preferred one.",
                )
            } else {
                row.on_hover_text("Show this seed (↑ ↓ step through them)")
            };
            if row.clicked() {
                clicked = Some(i);
            }
            let painter = ui.painter();
            if shown || row.hovered() {
                painter.rect_filled(rect, style::INNER_CORNER, style::RAISED);
            }
            // Every column's text in the same font, centered on the row: one baseline.
            let text = |left: f32, galley: Arc<egui::Galley>| {
                let at = egui::pos2(left, rect.center().y - galley.size().y / 2.0);
                painter.galley(at, galley, style::TEXT);
            };
            let left = rect.left() + 6.0;
            text(left, layout((i + 1).to_string(), style::MUTED));
            text(left + rank_width, layout(seed.to_string(), style::TEXT));
            if best == 0 {
                continue;
            }
            let (score_text, colour) = if score == 0 {
                ("–".to_string(), style::FAINT)
            } else {
                (style::thousands(score), style::TEXT)
            };
            let score_galley = layout(score_text, colour);
            let right = rect.right() - 6.0;
            text(right - score_galley.size().x, score_galley);
            let bar = Rect::from_min_max(
                egui::pos2(left + rank_width + seed_width, rect.top()),
                egui::pos2(right - score_width - 10.0, rect.bottom()),
            );
            if bar.width() >= 12.0 {
                score_bar(painter, bar, score as f32 / best as f32, shown);
            }
        }
    });
    let step = list_keys(ui, list.response.rect, "seed rows", clicked.is_some());
    (clicked, step)
}

/// A score's bar across `rect`, `fraction` of it filled: amber on the row shown,
/// muted on the rest.
fn score_bar(painter: &egui::Painter, rect: Rect, fraction: f32, shown: bool) {
    let track = Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - 3.0),
        egui::vec2(rect.width(), 6.0),
    );
    painter.rect_filled(track, style::ROUND, style::LINE);
    let mut fill = track;
    fill.set_width(track.width() * fraction.clamp(0.0, 1.0));
    painter.rect_filled(
        fill,
        style::ROUND,
        if shown { style::ACCENT } else { style::MUTED },
    );
}

/// A `find`'s places: "Found N" with Previous and Next, then a row each: number, position,
/// distance and score. Scores read as the seeds' do (`seed_rows`): 0 is a dash, said on
/// hover, and with no score above 0 there's no score column. `at` is the one open on the
/// map. The one to open, if any.
fn match_list(ui: &mut egui::Ui, matches: &[FindMatch], at: Option<usize>) -> Option<usize> {
    let scored = matches.iter().any(|found| found.score > 0);
    let mut open = None;
    ui.horizontal(|ui| {
        ui.label(style::strong(format!("Found {}", matches.len())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let now = at.unwrap_or(0);
            let last = matches.len() - 1;
            if style::add_or(
                ui,
                (at.is_some() && now >= last).then_some("This is the last place"),
                style::small_button("Next", ButtonKind::Secondary),
            )
            .on_hover_text("The next place (N)")
            .clicked()
            {
                open = Some(at.map_or(0, |a| a + 1));
            }
            if style::add_or(
                ui,
                (now == 0).then_some("This is the first place"),
                style::small_button("Previous", ButtonKind::Secondary),
            )
            .on_hover_text("The previous place (P)")
            .clicked()
            {
                open = Some(now - 1);
            }
        });
    });
    let mut clicked = None;
    let grid = egui::Grid::new("find matches")
        .num_columns(if scored { 4 } else { 3 })
        .spacing([10.0, 4.0])
        .striped(true)
        .show(ui, |ui| {
            let heads: &[&str] = if scored {
                &["#", "Where", "Away", "Score"]
            } else {
                &["#", "Where", "Away"]
            };
            for &head in heads {
                ui.label(style::label(head));
            }
            ui.end_row();
            for (i, found) in matches.iter().enumerate() {
                ui.label(style::mono((i + 1).to_string()).color(style::MUTED));
                let [x, z] = found.position;
                if ui
                    .selectable_label(
                        at == Some(i),
                        style::mono(status_bar::block_position(x, None, z)),
                    )
                    .on_hover_text("Show this place (↑ ↓ step through them)")
                    .clicked()
                {
                    clicked = Some(i);
                }
                ui.label(style::mono(style::thousands(found.distance.into())).color(style::MUTED))
                    .on_hover_text("Blocks from where the find started");
                if found.score > 0 {
                    ui.label(style::mono(style::thousands(found.score)));
                } else if scored {
                    ui.label(style::mono("–").color(style::FAINT))
                        .on_hover_text("It meets every required line, and no preferred one.");
                }
                ui.end_row();
            }
        });
    let step = list_keys(ui, grid.response.rect, "find matches", clicked.is_some());
    clicked
        .or(open)
        .or_else(|| stepped(at, step, matches.len()))
}

/// The arrows (and N and P) in a list of results, once one of its rows was clicked: the list
/// keeps the keyboard, so they step through it instead of panning the map, until Esc or a
/// click elsewhere. The step: 1, −1 or 0.
fn list_keys(ui: &mut egui::Ui, rect: Rect, salt: &str, clicked: bool) -> isize {
    let id = ui.scope_id().with(("result list", salt));
    let response = ui.interact(rect, id, Sense::focusable_noninteractive());
    if clicked {
        response.request_focus();
    }
    if !response.has_focus() {
        return 0;
    }
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    ui.input_mut(|i| {
        let mut pressed = |key| i.consume_key(egui::Modifiers::NONE, key);
        if pressed(Key::ArrowDown) || pressed(Key::N) {
            1
        } else if pressed(Key::ArrowUp) || pressed(Key::P) {
            -1
        } else {
            0
        }
    })
}

/// The row `step` from `at` in a list of `count`, if the step is one and stays in the list;
/// stepping with none open opens the first.
fn stepped(at: Option<usize>, step: isize, count: usize) -> Option<usize> {
    if step == 0 || count == 0 {
        return None;
    }
    match at {
        None => Some(0),
        Some(at) => at.checked_add_signed(step).filter(|&to| to < count),
    }
}

/// A line that teaches the next step, or says there's nothing: faint and small.
fn faint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).small().color(style::FAINT)).wrap());
}

/// A pinned hit's name: the query's first comment, shortened, else "Seed `seed`".
pub(super) fn pin_name(text: &str, seed: i64) -> String {
    let comment = text.lines().find_map(|line| {
        let line = line.trim_start();
        let rest = line.strip_prefix('#')?;
        let comment = rest.trim();
        (rest.starts_with([' ', '\t']) && !comment.is_empty()).then_some(comment)
    });
    let Some(comment) = comment else {
        return format!("Seed {seed}");
    };
    // Its first sentence, at most a few words long.
    let sentence = comment.split(". ").next().unwrap_or(comment);
    let sentence = sentence.trim_end_matches('.');
    const MOST: usize = 60;
    if sentence.chars().count() <= MOST {
        return sentence.to_string();
    }
    let mut name = String::new();
    for word in sentence.split_whitespace() {
        if name.chars().count() + word.chars().count() + 1 > MOST - 1 {
            break;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
    }
    name.push('…');
    name
}

/// A query's text colored by kind of word, in monospace: keywords, ids, numbers, the rest.
/// The hit card on the map colors its constraints' lines the same way.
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

    #[test]
    fn options_read_as_one_line() {
        let mut settings = SearchSettings::default();
        assert_eq!(
            seeds_summary(&settings, true),
            "Keep the best 20 · stop after 60 s · all seeds · terrain checked"
        );
        settings.seeds = "1000000".to_string();
        settings.seconds = 0;
        settings.range = true;
        settings.from = 2048;
        settings.certain = true;
        settings.terrain = Some(false);
        assert_eq!(
            seeds_summary(&settings, true),
            "Keep the best 20 · stop after 1,000,000 seeds · seeds -2147483648 to 2147483647 · \
             skip the first 2,048 · Certain only · terrain not checked"
        );
        assert_eq!(
            find_summary(&SearchSettings::default(), false),
            "At most 50 · nearest the view's center first · terrain not checked"
        );
    }

    #[test]
    fn a_search_says_how_it_ended() {
        let minute = Some(Duration::from_secs(60));
        let at = |secs| Duration::from_secs(secs);
        assert_eq!(ending(true, Some(5), at(60), minute), Ending::Stopped);
        assert_eq!(ending(false, None, at(3), minute), Ending::NoneLeft);
        assert_eq!(ending(false, Some(5), at(60), minute), Ending::Time);
        assert_eq!(ending(false, Some(5), at(3), minute), Ending::Seeds);
        assert_eq!(
            search_ended(189_431, 1_588, at(45), Ending::Stopped, false),
            "Looked at 189,431 seeds in 45 s · 1,588 fit · stopped by you"
        );
        assert!(search_ended(1, 0, at(1), Ending::Stopped, true).ends_with("partly checked"));
        assert_eq!(seconds(Duration::from_millis(400)), "0.4 s");
        assert_eq!(seconds(at(200)), "3 min 20 s");
    }

    #[test]
    fn progress_goes_by_the_nearer_limit() {
        let (done, what) = search_progress(
            5_000,
            12,
            Duration::from_secs(10),
            Some(Duration::from_secs(60)),
            Some(10_000),
        );
        assert_eq!(done, Some(0.5), "half the seeds, a sixth of the time");
        assert_eq!(what, "Looked at 5,000 seeds · 500 a second · 12 fit");
        let (done, _) = search_progress(5, 0, Duration::from_secs(1), None, None);
        assert_eq!(done, None, "no limit, no fraction");
    }

    #[test]
    fn arrows_step_through_a_list_and_stop_at_its_ends() {
        assert_eq!(stepped(None, 1, 3), Some(0), "the first, with none open");
        assert_eq!(stepped(None, -1, 3), Some(0));
        assert_eq!(stepped(Some(1), 1, 3), Some(2));
        assert_eq!(stepped(Some(2), 1, 3), None);
        assert_eq!(stepped(Some(0), -1, 3), None);
        assert_eq!(stepped(Some(1), 0, 3), None, "no key, no step");
        assert_eq!(stepped(None, 1, 0), None, "an empty list");
    }

    #[test]
    fn a_pinned_hit_is_named_for_its_query() {
        assert_eq!(
            pin_name(PRESETS[0].1, 7),
            "Two witch huts close enough to share an AFK spot"
        );
        assert_eq!(
            pin_name(PRESETS[1].1, 7),
            "Four witch huts that one AFK spot is in range of, for a…"
        );
        assert_eq!(
            pin_name("require minecraft:swamp_hut within 600 of spawn", -3),
            "Seed -3"
        );
        assert_eq!(
            pin_name("find #minecraft:village within 4096", 5),
            "Seed 5",
            "a tag isn't a comment"
        );
        assert_eq!(
            pin_name(
                "#
# Base
find point within 64",
                5
            ),
            "Base"
        );
    }
}
