//! The World panel: the Minecraft world shown, summary first (`docs/specs/viewer-design.md`,
//! "World"). Who it is, where the map is, how spyglass answers in each dimension, the save's
//! warnings as short sentences, the serious first, and what was read from it; then, folded,
//! its data packs and where each answer comes from (`SaveReport::details`,
//! `docs/specs/world-saves.md`, "The report").

use spyglass::{PackConcern, PackUse, SaveDetails, SaveHoldings, SaveWarning, Setting};

use super::*;
use crate::icons::Tool;
use crate::style::{self, Section, Summary};

/// The id the Data packs fold is kept under, one for every world.
const PACKS: &str = "world.packs";
/// The id the Where each answer comes from fold is kept under.
const SOURCES: &str = "world.sources";
/// The width of From the world's names, so its values line up.
const KEY_WIDTH: f32 = 72.0;

impl App {
    /// The save the World panel is about, and its details: the last one opened that couldn't be
    /// shown, until it's closed, or else the one shown.
    pub(super) fn world_report(&self) -> Option<(&SaveReport, &SaveDetails)> {
        match (&self.unshown_save, &self.save, &self.save_details) {
            (Some((report, details)), _, _) => Some((report, details)),
            (None, Some(report), Some(details)) => Some((report, details)),
            _ => None,
        }
    }

    /// How many of World's notes warn, not counting notes that only say what spyglass did,
    /// for the rail's badge and the top bar's chip.
    pub(super) fn world_warnings(&self) -> usize {
        self.world_report().map_or(0, |(_, details)| {
            notes(&details.warnings)
                .iter()
                .filter(|(severity, _)| *severity != Severity::Note)
                .count()
        })
    }

    /// Closes the Minecraft world World is about: one that couldn't be shown is dismissed, and
    /// one shown gives way to its seed, with a toast whose Undo opens it again.
    pub(super) fn close_world(&mut self, ctx: &egui::Context) {
        if self.unshown_save.take().is_some() {
            return;
        }
        let closed = self.closing_world();
        self.save = None;
        self.apply_seed();
        if let Some(toast) = closed {
            self.toast(ctx, toast);
        }
    }

    /// World with no Minecraft world shown: what it would show, and the way to open one.
    fn no_world(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.add(icons::tool(Tool::World, 28.0, style::FAINT));
            ui.add_space(6.0);
            ui.label(style::strong("No Minecraft world is shown"));
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(
                    "Open one of your worlds to see its seed, where you were, what's generated, \
                     and whether spyglass's answers there are exact.",
                )
                .color(style::MUTED),
            );
            ui.add_space(8.0);
            let open = ui.add(style::button("Open a world…", style::ButtonKind::Primary));
            if open.clicked() {
                // As the switcher's own button opens it: listed again, so a world made since
                // shows.
                self.switcher_open = true;
                self.list_saves(ui.ctx());
                self.save_filter.clear();
            }
        });
    }

    pub(super) fn world_tab(&mut self, ui: &mut egui::Ui) {
        // Moving the map makes sense only for the save it shows.
        let shown = self.unshown_save.is_none() && self.save.is_some();
        // Out of the settings while the report is borrowed, and back at the end.
        let mut folded = std::mem::take(&mut self.settings.folded);
        let Some((report, details)) = self.world_report() else {
            self.settings.folded = folded;
            self.no_world(ui);
            return;
        };
        let mut go: Option<(Dimension, [i32; 2])> = None;
        let mut copy_seed = false;
        let save = &report.save;
        let launcher = self.saves.as_ref().and_then(|saves| {
            saves
                .iter()
                .find(|listed| listed.save.dir == save.dir)
                .map(|listed| listed.save.launcher.clone())
        });

        // Who it is.
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            egui::Frame::new()
                .fill(style::RAISED)
                .corner_radius(style::CARD_CORNER)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.add(icons::tool(Tool::World, 20.0, style::MUTED))
                });
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(&save.name)
                        .family(style::semibold())
                        .strong()
                        .color(style::TEXT),
                );
                let mut about: Vec<String> = Vec::new();
                // A launcher's name often carries the version ("Modrinth (Fabric 26.3)").
                if let Some(version) = &save.version_name
                    && !launcher
                        .as_ref()
                        .is_some_and(|l| l.contains(version.as_str()))
                {
                    about.push(version.clone());
                }
                about.splice(0..0, launcher);
                about.push(format!("seed {}", save.seed));
                let about = about.join(" · ");
                // One line, cut short if it must: the seed has its own row below, with Copy.
                ui.add(
                    egui::Label::new(egui::RichText::new(&about).small().color(style::FAINT))
                        .truncate(),
                )
                .on_hover_text(format!(
                    "{about}
{}",
                    save.dir.display()
                ));
            });
        });
        ui.add_space(8.0);

        // Where the map is.
        if shown {
            let here = self.settings.dimension();
            let [x, z] = self.settings.view.centre.map(|c| c.floor() as i32);
            let player = save
                .player
                .as_ref()
                .and_then(|p| Some((p.dimension_kind()?, p.block())))
                .filter(|&(d, _)| details.answerable_in(d));
            // Where the map is: its dimension, then the center's coordinates.
            let where_map = |ui: &mut egui::Ui| {
                ui.vertical(|ui| {
                    ui.label(format!("Showing {}", here.name()));
                    ui.label(
                        style::mono(status_bar::block_position(x, None, z))
                            .small()
                            .color(style::FAINT),
                    );
                });
            };
            card(ui, |ui| {
                if let Some((dimension, [x, _, z])) = player {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(style::small_button(
                                "Go to player",
                                style::ButtonKind::Secondary,
                            ))
                            .on_hover_text(format!(
                                "Where the player was standing, in {}",
                                dimension.name()
                            ))
                            .clicked()
                        {
                            go = Some((dimension, [x, z]));
                        }
                        // The text in the room the button leaves, from the left.
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), where_map);
                    });
                } else {
                    where_map(ui);
                }
            });
        } else {
            card(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "spyglass can't show this world. The notes below say why.",
                        )
                        .color(style::ERROR),
                    )
                    .wrap(),
                );
            });
        }
        ui.add_space(12.0);

        // How spyglass answers in each dimension.
        ui.label(style::label("How spyglass answers here"));
        ui.add_space(2.0);
        for dimension in &details.dimensions {
            let d = dimension.dimension;
            let answer = dimension_answer(&details.warnings, d);
            let chunks = dimension
                .holdings
                .as_ref()
                .map_or(0, |holdings| holdings.chunks);
            let generated = match chunks {
                0 => "nothing generated".to_string(),
                1 => "1 chunk".to_string(),
                n => format!("{} chunks", style::thousands(n as u64)),
            };
            // The mark first, at the right, so the count gives way to it when it's narrow.
            let row = ui.horizontal(|ui| {
                ui.set_min_height(style::SMALL_HEIGHT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (word, color) = answer.word();
                    let mark = ui.label(style::mark(word).color(color));
                    match answer.why() {
                        Some(why) => mark.on_hover_text(why),
                        None => mark.on_hover_text("spyglass answers here as the game does"),
                    };
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 4.0, topbar::dimension_dot(d));
                        ui.label(egui::RichText::new(dimension_label(d)).color(style::TEXT));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("· {generated}"))
                                    .small()
                                    .color(style::FAINT),
                            )
                            .truncate(),
                        );
                    });
                });
            });
            // A dimension with chunks goes to their middle on a click.
            let middle = dimension
                .holdings
                .as_ref()
                .and_then(|holdings| holdings.bounds)
                .filter(|_| shown && dimension.answerable)
                .map(|[min, max]| {
                    let middle = |a: i32, b: i32| (a / 2 + b / 2) * 16 + 8;
                    [middle(min[0], max[0]), middle(min[1], max[1])]
                });
            if let Some(middle) = middle {
                let click = ui
                    .interact(
                        row.response.rect,
                        ui.scope_id().with(("world.dim", d)),
                        Sense::click(),
                    )
                    .on_hover_text("Show the middle of its generated chunks")
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if click.clicked() {
                    go = Some((d, middle));
                }
            }
        }
        ui.add_space(12.0);

        // The warnings, the serious first.
        let notes = notes(&details.warnings);
        if !notes.is_empty() {
            let count = match notes.len() {
                1 => "1 note".to_string(),
                n => format!("{n} notes"),
            };
            ui.label(style::label(&count));
            ui.add_space(2.0);
            for (severity, text) in &notes {
                note(ui, *severity, text);
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
        }

        // What was read from the world.
        ui.label(style::label("From the world"));
        ui.add_space(2.0);
        key_value(ui, "Seed", |ui| {
            ui.label(style::mono(save.seed.to_string()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                copy_seed = ui
                    .add(style::small_button("Copy", style::ButtonKind::Ghost))
                    .clicked();
            });
        });
        for (name, place, hover) in [
            ("Player", &save.player, "Where the player was standing"),
            ("Spawn", &save.spawn, "The world spawn"),
        ] {
            let Some(place) = place else {
                continue;
            };
            let [x, _, z] = place.block();
            let dimension = place.dimension_kind();
            key_value(ui, name, |ui| {
                let position = status_bar::block_position(x, None, z);
                let text = match dimension {
                    Some(Dimension::Overworld) => position,
                    Some(d) => format!("{} · {position}", dimension_label(d)),
                    None => format!("{} · {position}", place.dimension),
                };
                ui.label(style::mono(text));
                if shown && let Some(d) = dimension.filter(|&d| details.answerable_in(d)) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(style::small_button("Go", style::ButtonKind::Ghost))
                            .on_hover_text(hover)
                            .clicked()
                        {
                            go = Some((d, [x, z]));
                        }
                    });
                }
            });
        }
        key_value(ui, "Structures", |ui| {
            ui.label(if save.generate_structures {
                "Generate"
            } else {
                "Off"
            });
        });

        // Folded: the packs, and where each value came from.
        let packs = Section::new(PACKS, "Data packs")
            .summary(packs_summary(details))
            .folded_by_default();
        if style::section(ui, &mut folded, packs, |_| {}) {
            style::section_body(ui, |ui| packs_list(ui, details));
        }
        let sources = Section::new(SOURCES, "Where each answer comes from").folded_by_default();
        if style::section(ui, &mut folded, sources, |_| {}) {
            style::section_body(ui, |ui| {
                sources_list(ui, details);
                for dimension in &details.dimensions {
                    if let Some(holdings) = &dimension.holdings {
                        ui.add_space(4.0);
                        ui.label(style::strong(dimension_label(dimension.dimension)));
                        holdings_lines(ui, holdings);
                    }
                }
            });
            self.map_usage(ui);
        }
        self.settings.folded = folded;

        if copy_seed {
            let seed = self.world_report().map(|(report, _)| report.save.seed);
            if let Some(seed) = seed {
                self.copy_seed(ui.ctx(), seed);
            }
        }
        if let Some((dimension, [x, z])) = go {
            if dimension != self.settings.dimension() {
                self.switch_dimension(ui.ctx(), dimension);
            }
            if dimension == self.settings.dimension() {
                self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
            }
        }
    }

    /// What the map has taken from the save so far, under Where each answer comes from.
    fn map_usage(&self, ui: &mut egui::Ui) {
        let Some((dimension, usage)) = self
            .shown
            .as_ref()
            .and_then(|s| s.session.save())
            .map(|chunks| (chunks.dimension(), chunks.usage()))
        else {
            return;
        };
        style::section_body(ui, |ui| {
            ui.add_space(4.0);
            ui.label(style::strong("This map so far"));
            style::hint(
                ui,
                &format!(
                    "What the map has taken from the world in {}:",
                    dimension.name()
                ),
            );
            for (count, what) in [
                (usage.chunks_read, "chunks read"),
                (
                    usage.starts_from_save,
                    "structure starts answered from the world",
                ),
                (
                    usage.chunks_without_starts,
                    "chunks the world says have no start",
                ),
                (usage.unopened, "containers unopened"),
                (usage.opened, "containers opened"),
                (usage.gone, "containers gone"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(style::mono(count.to_string()));
                    ui.label(egui::RichText::new(what).color(style::MUTED));
                });
            }
            // The counts grow as the map draws, so keep them current.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        });
    }
}

/// How spyglass answers in a dimension of the world shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DimensionAnswer {
    /// As the game does.
    Exact,
    /// It answers, but the game may differ, for these reasons.
    MayDiffer(Vec<String>),
    /// It doesn't, for these reasons.
    NotAnswered(Vec<String>),
}

impl DimensionAnswer {
    /// Its word and color.
    fn word(&self) -> (&'static str, Color32) {
        match self {
            DimensionAnswer::Exact => ("Exact", style::GOOD),
            DimensionAnswer::MayDiffer(_) => ("May differ", style::WARN),
            DimensionAnswer::NotAnswered(_) => ("Not answered", style::ERROR),
        }
    }

    /// Why it isn't exact, for a hover.
    fn why(&self) -> Option<String> {
        match self {
            DimensionAnswer::Exact => None,
            DimensionAnswer::MayDiffer(why) | DimensionAnswer::NotAnswered(why) => {
                Some(why.join("\n"))
            }
        }
    }
}

/// How spyglass answers in `dimension`, given the save's `warnings`: not at all if one blocks
/// it, inexactly if one that isn't a note is about it or the whole save, else exactly.
pub(super) fn dimension_answer(warnings: &[SaveWarning], dimension: Dimension) -> DimensionAnswer {
    let blocking: Vec<String> = warnings
        .iter()
        .filter(|w| w.blocks(dimension))
        .map(sentence)
        .collect();
    if !blocking.is_empty() {
        return DimensionAnswer::NotAnswered(blocking);
    }
    let inexact: Vec<String> = warnings
        .iter()
        .filter(|w| !w.is_note() && w.dimension().is_none_or(|d| d == dimension))
        .map(sentence)
        .collect();
    if inexact.is_empty() {
        DimensionAnswer::Exact
    } else {
        DimensionAnswer::MayDiffer(inexact)
    }
}

/// How serious a note is, the most serious first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Severity {
    /// spyglass doesn't answer, somewhere or anywhere.
    Blocks,
    /// Answers may differ from the game's.
    Warning,
    /// Only what spyglass did.
    Note,
}

impl Severity {
    fn of(warning: &SaveWarning) -> Self {
        if warning.blocks_answers() {
            Severity::Blocks
        } else if warning.is_note() {
            Severity::Note
        } else {
            Severity::Warning
        }
    }
}

/// The save's warnings as sentences, the most serious first, in the report's order otherwise.
/// One error that stops several dimensions opening, as packs often do in every dimension,
/// is one sentence naming them all.
pub(super) fn notes(warnings: &[SaveWarning]) -> Vec<(Severity, String)> {
    let mut notes: Vec<(Severity, String)> = Vec::new();
    // Each pack error's message, its dimensions, and where its note is.
    let mut pack_errors: Vec<(&str, Vec<Dimension>, usize)> = Vec::new();
    for warning in warnings {
        if let SaveWarning::PackError {
            dimension, message, ..
        } = warning
        {
            if let Some((_, dimensions, at)) = pack_errors.iter_mut().find(|(m, ..)| m == message) {
                dimensions.push(*dimension);
                notes[*at].1 = pack_error_sentence(dimensions, message);
                continue;
            }
            pack_errors.push((message, vec![*dimension], notes.len()));
        }
        notes.push((Severity::of(warning), sentence(warning)));
    }
    // Stable, so notes as serious as each other keep the report's order.
    notes.sort_by_key(|(severity, _)| *severity);
    notes
}

/// The sentence for a pack error that stops `dimensions` opening.
fn pack_error_sentence(dimensions: &[Dimension], message: &str) -> String {
    let names: Vec<&str> = dimensions.iter().map(|d| d.name()).collect();
    let names = match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    ended(format!(
        "{} can't be opened with the world's data packs: {message}",
        capitalized(&names)
    ))
}

/// A warning as a short sentence for people, where the library's text is a clause for logs.
pub(super) fn sentence(warning: &SaveWarning) -> String {
    let dim = |d: Dimension| d.name();
    let text = match warning {
        SaveWarning::NoBundle {
            data_version: Some(_),
            version_name,
        } => format!(
            "spyglass has no game data for {}. Get it in Settings › Game versions.",
            version_name.as_deref().unwrap_or("this world's version")
        ),
        SaveWarning::NoBundle {
            data_version: None, ..
        } => "This world is from before 1.9, which spyglass can't predict.".to_string(),
        SaveWarning::UnsupportedGenerator {
            dimension, preset, ..
        } => match preset {
            Some(preset) => format!(
                "{} uses the {} preset. spyglass answers only for the Default preset.",
                capitalized(dim(*dimension)),
                spyglass::display_name(preset)
            ),
            None => format!(
                "{} uses a custom generator. spyglass answers only for the Default preset.",
                capitalized(dim(*dimension))
            ),
        },
        SaveWarning::StructuresDisabled => "Structures are turned off in this world.".to_string(),
        SaveWarning::DataPack { name, concern } => match concern {
            PackConcern::Missing => format!(
                "Data pack {name} is turned on but missing from the world's datapacks folder, \
                 so spyglass can't apply it."
            ),
            PackConcern::Mod => format!(
                "Data pack {name} comes from a mod, so spyglass can't apply it. It may change \
                 generation."
            ),
            PackConcern::Unreadable { reason } => {
                format!("Data pack {name} couldn't be read, so it isn't applied: {reason}")
            }
            PackConcern::Skipped { reason } => {
                format!(
                    "The game doesn't load data pack {name} either, so it changes nothing: {reason}"
                )
            }
            PackConcern::OtherFormat { .. } => format!(
                "Data pack {name} is made for other game versions. The game loads it anyway, \
                 and so does spyglass."
            ),
            _ => capitalized(&warning.to_string()),
        },
        SaveWarning::Modded => "This world was opened with mods. Mods can change generation, \
                                so where they did, the map may differ."
            .to_string(),
        SaveWarning::OlderChunks {
            dimension,
            older,
            total,
        } => format!(
            "{} of {} chunks in {} were generated by older versions, and follow their rules.",
            style::thousands(*older as u64),
            style::thousands(*total as u64),
            dim(*dimension)
        ),
        SaveWarning::UnreadableRegions { dimension, files } => format!(
            "{files} region {} in {} couldn't be read, so their chunks weren't checked.",
            if *files == 1 { "file" } else { "files" },
            dim(*dimension)
        ),
        SaveWarning::MovingBorder { dimension } => format!(
            "The world border in {} is still moving. spyglass uses the size it ends at.",
            dim(*dimension)
        ),
        SaveWarning::PackError {
            dimension, message, ..
        } => pack_error_sentence(&[*dimension], message),
        _ => capitalized(&warning.to_string()),
    };
    ended(text)
}

/// `text` with its first letter a capital.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `text` ending with a full stop, unless it ends with one already.
fn ended(mut text: String) -> String {
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text
}

/// A card in the panel: the surface color, a line round it, `body` inside.
fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    style::card()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(body);
        });
}

/// One note: a warning on a tint of the warning color, a note plain, each with its icon.
fn note(ui: &mut egui::Ui, severity: Severity, text: &str) {
    let (icon, color, fill) = match severity {
        Severity::Blocks => (
            Tool::Warning,
            style::ERROR,
            style::ERROR.gamma_multiply(0.09),
        ),
        Severity::Warning => (Tool::Warning, style::WARN, style::WARN.gamma_multiply(0.09)),
        Severity::Note => (Tool::Info, style::MUTED, style::SURFACE),
    };
    let stroke = match severity {
        Severity::Note => style::LINE,
        _ => color.gamma_multiply(0.25),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(style::CARD_CORNER)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.add(icons::tool(icon, 15.0, color));
                ui.add(egui::Label::new(egui::RichText::new(text).color(style::TEXT)).wrap());
            });
        });
}

/// A row of From the world: its name, muted, then `value`.
fn key_value(ui: &mut egui::Ui, name: &str, value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(style::SMALL_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(KEY_WIDTH, 18.0), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            name,
            egui::TextStyle::Body.resolve(ui.style()),
            style::FAINT,
        );
        value(ui);
    });
}

/// What Data packs says folded: how many, and in the warning color how many spyglass can't
/// apply, so the fold doesn't hide them.
fn packs_summary(details: &SaveDetails) -> Summary {
    let not_applied = details
        .warnings
        .iter()
        .filter(|w| matches!(w, SaveWarning::DataPack { concern, .. } if concern.inexact()))
        .count();
    let packs = details.packs.len();
    match not_applied {
        0 => Summary::new(packs.to_string()),
        n => Summary::warning(format!("{packs} · {n} not applied")),
    }
}

/// Every enabled pack, what spyglass did with it, and what it changes.
fn packs_list(ui: &mut egui::Ui, details: &SaveDetails) {
    for pack in &details.packs {
        let used = match pack.used {
            PackUse::Bundle => "the game's own data".to_string(),
            PackUse::NotApplied => "not applied".to_string(),
            PackUse::Applied | PackUse::Feature => {
                let names: Vec<&str> = pack.answers.iter().map(|a| a.name()).collect();
                if names.is_empty() {
                    "applied; changes nothing spyglass reads".to_string()
                } else {
                    format!("applied; changes {}", names.join(", "))
                }
            }
            other => other.kind().replace('_', " "),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(style::mono(&pack.name));
            ui.label(egui::RichText::new(used).color(style::MUTED));
        });
        for (registry, changes) in pack.changes.iter().flat_map(|c| &c.registries) {
            let mut parts = Vec::new();
            for (list, what) in [
                (&changes.replaced, "replaced"),
                (&changes.added, "added"),
                (&changes.merged, "merged"),
                (&changes.hidden, "hidden below"),
                (&changes.shadowed, "shadowed above"),
                (&changes.unreadable, "unreadable"),
            ] {
                if !list.is_empty() {
                    parts.push(format!("{} {what}", list.len()));
                }
            }
            let read = if spyglass::answers_fed_by(registry).is_empty() {
                " (not read by spyglass)"
            } else {
                ""
            };
            style::hint(ui, &format!("{registry}: {}{read}", parts.join(", ")));
        }
    }
}

/// Every value spyglass read, the file and field it came from, and what it decides.
fn sources_list(ui: &mut egui::Ui, details: &SaveDetails) {
    for setting in &details.settings {
        let label = match setting.setting.dimension() {
            Some(d) => format!("{}, {}", setting.setting.label(), d.name()),
            None => setting.setting.label().to_string(),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(capitalized(&label)).color(style::MUTED));
            ui.label(style::mono(&setting.value));
        });
        let source = &setting.source;
        let from = if source.present { "from" } else { "not in" };
        let decides = match setting.setting {
            // The viewer's words for what the CLI's flags decide.
            Setting::Spawn => "Find nearest from spawn, and the spawn origin",
            Setting::Player => "Go to player",
            _ => setting.decides(),
        };
        style::hint(
            ui,
            &format!("{from} {} {}; decides {decides}", source.file, source.field),
        );
    }
}

/// What a dimension's region files hold, a line each.
fn holdings_lines(ui: &mut egui::Ui, holdings: &SaveHoldings) {
    style::hint(
        ui,
        &format!(
            "{} chunks: {} full, {} partway, {} unreadable",
            holdings.chunks, holdings.full, holdings.proto, holdings.unreadable
        ),
    );
    if !holdings.versions.is_empty() {
        let versions: Vec<String> = holdings
            .versions
            .iter()
            .map(|v| match (v.data_version, &v.version) {
                (Some(_), Some(name)) => format!("{name}: {}", v.chunks),
                (Some(d), None) => format!("data version {d}: {}", v.chunks),
                (None, _) => format!("before 1.9: {}", v.chunks),
            })
            .collect();
        style::hint(ui, &format!("by version: {}", versions.join(", ")));
    }
    let total = |c: &[(String, usize)]| c.iter().map(|(_, n)| n).sum::<usize>();
    let some = |c: &[(String, usize)]| {
        let mut names: Vec<String> = c
            .iter()
            .take(4)
            .map(|(id, n)| format!("{id} {n}"))
            .collect();
        if c.len() > 4 {
            names.push(format!("and {} more", c.len() - 4));
        }
        names.join(", ")
    };
    for (list, what) in [
        (&holdings.starts, "structure starts from the world"),
        (
            &holdings.dropped_starts,
            "starts dropped, naming no structure the game data has",
        ),
        (
            &holdings.older_starts,
            "starts in chunks before 1.18.2, predicted instead",
        ),
        (
            &holdings.sealed_containers,
            "loot containers not yet opened",
        ),
    ] {
        if !list.is_empty() {
            style::hint(ui, &format!("{} {what}: {}", total(list), some(list)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_without_warnings_is_exact_everywhere() {
        for d in Dimension::ALL {
            assert_eq!(dimension_answer(&[], d), DimensionAnswer::Exact);
        }
        assert!(notes(&[]).is_empty());
    }

    #[test]
    fn a_world_with_warnings_says_where_answers_may_differ() {
        let warnings = [
            SaveWarning::MovingBorder {
                dimension: Dimension::End,
            },
            SaveWarning::OlderChunks {
                dimension: Dimension::Nether,
                older: 1200,
                total: 4000,
            },
            SaveWarning::Modded,
        ];
        // Mods are about the whole save; older chunks only the Nether; a moving border is a
        // note, so the End is inexact only because of the mods.
        let modded = sentence(&SaveWarning::Modded);
        assert_eq!(
            dimension_answer(&warnings, Dimension::End),
            DimensionAnswer::MayDiffer(vec![modded.clone()])
        );
        let DimensionAnswer::MayDiffer(nether) = dimension_answer(&warnings, Dimension::Nether)
        else {
            panic!("the Nether's answers may differ");
        };
        assert_eq!(nether.len(), 2);
        // The note comes last.
        let severities: Vec<Severity> = notes(&warnings).iter().map(|(s, _)| *s).collect();
        assert_eq!(
            severities,
            [Severity::Warning, Severity::Warning, Severity::Note]
        );
        assert_eq!(
            sentence(&warnings[1]),
            "1,200 of 4,000 chunks in the Nether were generated by older versions, and follow \
             their rules."
        );
    }

    #[test]
    fn a_world_spyglass_cant_answer_says_why_first() {
        let warnings = [
            SaveWarning::StructuresDisabled,
            SaveWarning::NoBundle {
                data_version: Some(9999),
                version_name: Some("27.1".to_string()),
            },
        ];
        for d in Dimension::ALL {
            assert!(matches!(
                dimension_answer(&warnings, d),
                DimensionAnswer::NotAnswered(_)
            ));
        }
        let notes = notes(&warnings);
        assert_eq!(notes[0].0, Severity::Blocks);
        assert_eq!(
            notes[0].1,
            "spyglass has no game data for 27.1. Get it in Settings › Game versions."
        );
        // A generator elsewhere blocks only its own dimension.
        let flat = [SaveWarning::UnsupportedGenerator {
            dimension: Dimension::Overworld,
            preset: Some("minecraft:flat".to_string()),
            generator: "minecraft:flat".to_string(),
        }];
        assert!(matches!(
            dimension_answer(&flat, Dimension::Overworld),
            DimensionAnswer::NotAnswered(_)
        ));
        assert_eq!(
            dimension_answer(&flat, Dimension::Nether),
            DimensionAnswer::Exact
        );
    }

    #[test]
    fn one_pack_error_in_every_dimension_is_one_note() {
        let error = |dimension| SaveWarning::PackError {
            dimension,
            pack: None,
            file: None,
            message: "unsupported template".to_string(),
        };
        let warnings = Dimension::ALL.map(error);
        assert_eq!(
            notes(&warnings),
            [(
                Severity::Blocks,
                "The Overworld, the Nether and the End can't be opened with the world's data packs: unsupported template."
                    .to_string()
            )]
        );
    }

    #[test]
    fn sentences_end_once() {
        assert_eq!(ended("Done.".to_string()), "Done.");
        assert_eq!(ended("Done".to_string()), "Done.");
        assert_eq!(capitalized("the Nether"), "The Nether");
    }
}
