//! `spyglass search`: the seeds that fit a query best (`docs/specs/search.md`).

use std::io::{IsTerminal, Write};
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use spyglass::query::{Importance, TextLine};
use spyglass::{
    ConstraintResult, Evaluation, Feature, Game, Outcome, SearchOptions, SearchOutcome,
    SearchProgress, SearchQuery, SearchThrottle, SeedSource, Stop,
};

use crate::args::Search;
use crate::json::{self, Xyz, Xz};

pub fn run(args: &Search) -> Result<()> {
    let game = crate::open_game(
        args.bundle.as_deref(),
        &args.bundles,
        args.game_version.as_deref(),
        &args.packs,
    )?;
    crate::warn_unchecked(game.unchecked_version(), args.json);
    let text = match (&args.query, &args.query_file) {
        (Some(text), None) => text.clone(),
        (None, Some(path)) => {
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?
        }
        _ => bail!("give the query with -q or --query-file"),
    };
    let query = game.search_query(&text)?;
    let source = match (&args.range, &args.seeds) {
        (Some([first, last]), None) => SeedSource::Range {
            first: *first,
            last: *last,
        },
        (None, Some(path)) => SeedSource::List(read_seeds(path)?),
        (None, None) => SeedSource::All,
        (Some(_), Some(_)) => unreachable!("clap rejects --range with --seeds"),
    };
    let options = SearchOptions {
        source,
        from: args.from,
        seeds: args.count,
        time: args.time,
        top: args.top,
        threads: args.threads,
        certain: args.certain,
        confirm: args.confirm,
        stop: Stop::new(),
        throttle: SearchThrottle::new(),
    };

    {
        // The first Ctrl-C stops searching, and the best seeds so far are evaluated and
        // printed; a second skips evaluating the rest. A second handler can't be installed;
        // then Ctrl-C just ends the process.
        let stop = options.stop.clone();
        let _ = ctrlc::set_handler(move || {
            if stop.is_stopped() {
                stop.stop_now();
            } else {
                stop.stop();
                eprintln!("\nstopping; Ctrl-C again to skip evaluating the best seeds");
            }
        });
    }
    let terminal = std::io::stderr().is_terminal();
    if terminal
        && options.source == SeedSource::All
        && options.seeds.is_none()
        && options.time.is_none()
    {
        eprintln!("searching every seed; Ctrl-C stops and prints the best so far");
    }
    let mut last = Instant::now();
    let outcome = game.search(&query, &options, |progress| {
        if terminal && last.elapsed() >= Duration::from_secs(1) {
            last = Instant::now();
            eprint!("\r{}", status(progress));
            let _ = std::io::stderr().flush();
        }
        ControlFlow::Continue(())
    })?;
    if terminal {
        eprint!("\r{}\r", " ".repeat(status(&outcome.progress).len()));
    }
    if args.json {
        print_json(&game, &query, &options, &outcome)
    } else if args.seeds_only {
        for hit in &outcome.hits {
            out!("{}", hit.seed);
        }
        Ok(())
    } else {
        print_text(&game, &query, &options, &outcome);
        Ok(())
    }
}

/// Seeds from a file: one per line, numbers or text as `--seed` takes them; blank lines are
/// skipped.
pub(crate) fn read_seeds(path: &std::path::Path) -> Result<Vec<i64>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            spyglass::parse_seed(l).with_context(|| format!("{} line {}", path.display(), i + 1))
        })
        .collect()
}

/// The progress line.
fn status(progress: &SearchProgress) -> String {
    let rate = progress.evaluated as f64 / progress.elapsed.as_secs_f64().max(0.001);
    let best = progress.top.first().map_or("none yet".to_string(), |h| {
        format!("score {} (seed {})", h.score, h.seed)
    });
    format!(
        "{} seeds ({:.0}/s), {} skipped by placement, {} reported; best {best}",
        progress.evaluated, rate, progress.prefiltered, progress.reported
    )
}

/// A line of a hit's answer: a constraint's or a group's line of the canonical text, after
/// any `find` line, with the outcome shown beside it and, for a constraint, its result.
pub(crate) struct AnswerLine<'a> {
    pub outcome: Option<Outcome>,
    pub text: String,
    pub result: Option<&'a ConstraintResult>,
}

/// The lines of `evaluation`'s answer to `query`: each constraint with its outcome, a group's
/// `{` line with the group's, its `}` line with none.
pub(crate) fn answer_lines<'a>(
    query: &SearchQuery,
    evaluation: &'a Evaluation,
) -> Vec<AnswerLine<'a>> {
    query
        .query()
        .text_lines()
        .into_iter()
        .filter_map(|(what, text)| {
            let (outcome, result) = match what {
                TextLine::Find => return None,
                TextLine::Constraint(i) => {
                    let result = &evaluation.constraints[i];
                    (Some(result.outcome), Some(result))
                }
                TextLine::GroupStart(g) => (Some(evaluation.groups[g].outcome), None),
                TextLine::GroupEnd(_) => (None, None),
            };
            Some(AnswerLine {
                outcome,
                text,
                result,
            })
        })
        .collect()
}

/// Each constraint's own canonical line, a group's member without its indent.
pub(crate) fn constraint_texts(query: &SearchQuery) -> Vec<String> {
    let mut texts = vec![String::new(); query.query().constraints().len()];
    for (what, text) in query.query().text_lines() {
        if let TextLine::Constraint(i) = what {
            texts[i] = text.trim_start().to_string();
        }
    }
    texts
}

/// `evaluation`'s constraints and groups as `--json` gives them, with each constraint's text
/// from [`constraint_texts`].
pub(crate) fn json_answers<'a>(
    query: &SearchQuery,
    evaluation: &'a Evaluation,
    texts: &'a [String],
) -> (Vec<json::ConstraintAnswer<'a>>, Vec<json::GroupAnswer>) {
    let groups = query.query().groups();
    let constraints = texts
        .iter()
        .zip(query.query().constraints())
        .zip(&evaluation.constraints)
        .map(|((text, c), r)| {
            let (required, group) = match c.importance {
                Importance::Member { group } => (
                    groups[group].importance == Importance::Required,
                    Some(group),
                ),
                importance => (importance == Importance::Required, None),
            };
            json::ConstraintAnswer {
                constraint: text,
                dimension: r.dimension.id(),
                required,
                group,
                outcome: outcome_word(r.outcome),
                best: r.best,
                worst: r.worst,
                features: r.features.iter().map(feature_json).collect(),
            }
        })
        .collect();
    let group_answers = groups
        .iter()
        .zip(&evaluation.groups)
        .map(|(g, r)| json::GroupAnswer {
            required: g.importance == Importance::Required,
            weight: match g.importance {
                Importance::Preferred { weight } => Some(weight),
                _ => None,
            },
            outcome: outcome_word(r.outcome),
            best: r.best,
            worst: r.worst,
            members: g.members.clone().collect(),
        })
        .collect();
    (constraints, group_answers)
}

pub(crate) fn outcome_word(o: Outcome) -> &'static str {
    match o {
        Outcome::Met => "met",
        Outcome::PossiblyMet => "possibly",
        Outcome::Failed => "failed",
    }
}

fn print_text(game: &Game, query: &SearchQuery, options: &SearchOptions, outcome: &SearchOutcome) {
    let progress = &outcome.progress;
    out!(
        "{} of {} seeds reported, best {} shown (Minecraft {}, {:.1} s{}):",
        progress.reported,
        progress.evaluated,
        if outcome.partial {
            format!("{} of {}", outcome.hits.len(), outcome.progress.top.len())
        } else {
            outcome.hits.len().to_string()
        },
        game.version(),
        progress.elapsed.as_secs_f64(),
        match (options.certain, options.confirm) {
            (true, true) => ", confirmed, certain only",
            (true, false) => ", certain only",
            (false, true) => ", confirmed",
            (false, false) => "",
        },
    );
    for line in query.to_string().lines() {
        out!("  {line}");
    }
    for (rank, hit) in outcome.hits.iter().enumerate() {
        out!();
        out!(
            "{:>3}. seed {}  score {}  {}",
            rank + 1,
            hit.seed,
            hit.score,
            outcome_word(hit.evaluation.verdict)
        );
        for AnswerLine {
            outcome,
            text: line,
            result,
        } in answer_lines(query, &hit.evaluation)
        {
            let word = outcome.map_or("", outcome_word);
            let Some(result) = result else {
                out!("       {word:<8} {line}");
                continue;
            };
            let found = match result.features.first() {
                None => String::new(),
                Some(Feature::Spot(spot)) => {
                    let [x, z] = spot.position;
                    let at = match spot.y {
                        Some(y) => format!("{x} {y} {z}"),
                        None => format!("{x} {z}"),
                    };
                    format!(
                        " ({} in range of {at}, farthest {:.1} away)",
                        result.features.len() - 1,
                        (spot.farthest_sqr as f64).sqrt()
                    )
                }
                Some(f) => {
                    let [x, z] = f.map_block();
                    format!(" ({} found, first at {x} {z})", result.features.len())
                }
            };
            out!("       {word:<8} {line}{found}");
        }
    }
    match progress.next {
        Some(next) => out!("\ncontinue with --from {next}"),
        None => out!("\nevery seed in the source was searched"),
    }
}

fn print_json(
    game: &Game,
    query: &SearchQuery,
    options: &SearchOptions,
    outcome: &SearchOutcome,
) -> Result<()> {
    let progress = &outcome.progress;
    let canonical = query.to_string();
    let texts = constraint_texts(query);
    let source = match &options.source {
        SeedSource::All => json::Source::All,
        SeedSource::Range { first, last } => json::Source::Range {
            first: *first,
            last: *last,
        },
        SeedSource::List(seeds) => json::Source::List { count: seeds.len() },
    };
    let hits = outcome
        .hits
        .iter()
        .map(|h| {
            let (constraints, groups) = json_answers(query, &h.evaluation, &texts);
            json::SearchHit {
                index: h.index,
                seed: h.seed,
                score: h.score,
                verdict: outcome_word(h.evaluation.verdict),
                constraints,
                groups,
            }
        })
        .collect();
    json::print(&json::SearchAnswer {
        format: json::FORMAT,
        command: "search",
        version: game.version(),
        dimension: query.first_dimension().id(),
        query: &canonical,
        source,
        from: options.from,
        certain: options.certain,
        confirm: options.confirm,
        top: options.top,
        next: progress.next,
        evaluated: progress.evaluated,
        prefiltered: progress.prefiltered,
        checked: progress.checked,
        reported: progress.reported,
        elapsed_seconds: progress.elapsed.as_secs_f64(),
        hits,
        partial: outcome.partial,
        warnings: json::all_warnings(None, game.unchecked_version()),
    })
}

pub(crate) fn feature_json(f: &Feature) -> json::FeatureAnswer<'_> {
    match f {
        Feature::Structure(s) => json::FeatureAnswer::Structure(json::StructureMark {
            position: Xz {
                x: s.position[0],
                z: s.position[2],
            },
            chunk: s.chunk,
            set: &s.set,
            structures: &s.structures,
            certain: s.certain,
            source: if s.from_save { "save" } else { "seed" },
        }),
        Feature::Placed(f) => json::FeatureAnswer::Feature(json::FeatureHit::new(f, None)),
        Feature::Container(c) => json::FeatureAnswer::Container(json::Container::new(c, None)),
        Feature::SlimeChunk(chunk) => json::FeatureAnswer::SlimeChunk { chunk: *chunk },
        Feature::Biome {
            position: [x, y, z],
            biome,
            certain,
        } => json::FeatureAnswer::Biome {
            position: Xyz {
                x: *x,
                y: *y,
                z: *z,
            },
            biome: &biome.biome,
            tied: &biome.tied,
            certain: *certain,
        },
        Feature::Spawn(s) => json::FeatureAnswer::Spawn(json::SpawnAnswer::new(s)),
        Feature::FlowerField {
            position: [x, y, z],
            flower,
            blocks,
            certain,
        } => json::FeatureAnswer::FlowerField {
            position: Xyz {
                x: *x,
                y: *y,
                z: *z,
            },
            flower,
            blocks: *blocks,
            certain: *certain,
        },
        Feature::Spot(spot) => json::FeatureAnswer::Spot {
            position: Xz {
                x: spot.position[0],
                z: spot.position[1],
            },
            y: spot.y,
            // Exact for any distance² a spot can have, at most 3 · 256².
            farthest: (spot.farthest_sqr as f64).sqrt(),
        },
        _ => json::FeatureAnswer::Other,
    }
}
