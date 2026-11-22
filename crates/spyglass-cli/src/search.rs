//! `spyglass search`: the seeds that fit a query best (`docs/specs/search.md`).

use std::io::{IsTerminal, Write};
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use spyglass::{
    Feature, Game, Outcome, SearchOptions, SearchOutcome, SearchProgress, SearchQuery,
    SearchThrottle, SeedSource, Stop,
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
    } else {
        print_text(&game, &query, &options, &outcome);
        Ok(())
    }
}

/// Seeds from a file: one per line, numbers or text as `--seed` takes them; blank lines are
/// skipped.
fn read_seeds(path: &std::path::Path) -> Result<Vec<i64>> {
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
    let lines: Vec<String> = query.to_string().lines().map(str::to_string).collect();
    for (rank, hit) in outcome.hits.iter().enumerate() {
        out!();
        out!(
            "{:>3}. seed {}  score {}  {}",
            rank + 1,
            hit.seed,
            hit.score,
            outcome_word(hit.evaluation.verdict)
        );
        for (line, result) in lines.iter().zip(&hit.evaluation.constraints) {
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
            out!("       {:<8} {line}{found}", outcome_word(result.outcome));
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
    let lines: Vec<&str> = canonical.lines().collect();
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
        .map(|h| json::SearchHit {
            index: h.index,
            seed: h.seed,
            score: h.score,
            verdict: outcome_word(h.evaluation.verdict),
            constraints: lines
                .iter()
                .zip(query.query().constraints())
                .zip(&h.evaluation.constraints)
                .map(|((line, c), r)| json::ConstraintAnswer {
                    constraint: line,
                    dimension: r.dimension.id(),
                    required: c.importance == spyglass::query::Importance::Required,
                    outcome: outcome_word(r.outcome),
                    best: r.best,
                    worst: r.worst,
                    features: r.features.iter().map(feature_json).collect(),
                })
                .collect(),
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
