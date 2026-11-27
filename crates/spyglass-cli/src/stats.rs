//! `spyglass stats`: each biome's share of an area, its structures by type, and features,
//! slime chunks and biome patches if asked, for one seed or many (`docs/specs/area-statistics.md`).

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};

use spyglass::{AreaRequest, AreaStatistics, BiomeHeight, StatsArea, World};

use crate::args::{Common, Stats};
use crate::json;

/// How many starts of each structure text output lists.
const POSITIONS_SHOWN: usize = 8;

pub fn run(args: &Stats) -> Result<()> {
    let area = match (args.min, args.max, args.centre, args.radius) {
        (Some(min), Some(max), None, None) => StatsArea::Box { min, max },
        (None, None, Some(centre), Some(radius)) => StatsArea::Disc { centre, radius },
        _ => bail!("give --min and --max, or --centre and --radius"),
    };
    let common = Common {
        seed: args.seed.first().cloned(),
        world: args.world.clone(),
        dimension: args.dimension,
        game_version: args.game_version.clone(),
        bundle: args.bundle.clone(),
        bundles: args.bundles.clone(),
        packs: args.packs.clone(),
        json: args.json,
    };
    let mut seeds: Vec<i64> = Vec::new();
    for seed in &args.seed {
        seeds.push(spyglass::parse_seed(seed).with_context(|| format!("--seed {seed}"))?);
    }
    if let Some(path) = &args.seeds {
        seeds.extend(crate::search::read_seeds(path)?);
    }
    if args.world.is_none() && seeds.is_empty() {
        bail!("no seeds: give --seed, --seeds or --world");
    }

    // A save is one seed, answered from its chunks where it holds them.
    let (world, report) = if args.world.is_some() {
        let (world, seed, report) = crate::load(&common, false)?;
        seeds = vec![seed];
        (world, report)
    } else {
        let world = crate::open(&common)?;
        crate::warn_unchecked(world.unchecked_version(), args.json);
        (world, None)
    };
    let request = request(&world, args, area)?;
    let results: Vec<AreaStatistics> = match &report {
        Some(report) => {
            let session = crate::session(&world, seeds[0], Some(report))?;
            vec![session.area_statistics(&request)?]
        }
        None if seeds.len() == 1 => vec![world.session(seeds[0])?.area_statistics(&request)?],
        None => world
            .area_statistics_for(&seeds, &request)
            .into_iter()
            .zip(&seeds)
            .map(|(r, seed)| r.with_context(|| format!("seed {seed}")))
            .collect::<Result<_>>()?,
    };

    if args.csv {
        if args.csv_positions {
            print_positions(&results);
        } else {
            print_csv(&world, &results);
        }
    } else if args.json {
        print_json(&world, report.as_ref(), &results)?;
    } else {
        print_text(&world, report.as_ref(), &results);
    }
    if let (false, Some(report)) = (args.json, &report) {
        for warning in &report.warnings {
            out!("warning: {warning}");
        }
    }
    Ok(())
}

/// The library's request for `args`.
fn request(world: &World, args: &Stats, area: StatsArea) -> Result<AreaRequest> {
    let mut request = AreaRequest::new(area);
    request.step = args.step;
    request.biome_height = if args.surface {
        BiomeHeight::Surface
    } else {
        BiomeHeight::At(args.y.unwrap_or(64))
    };
    if !args.structures.is_empty() {
        request.structures = Some(
            args.structures
                .iter()
                .map(|s| world.structure_query(s))
                .collect::<spyglass::Result<_>>()?,
        );
    }
    request.confirm = args.confirm;
    request.features = args
        .features
        .iter()
        .map(|f| world.feature_query(f))
        .collect::<spyglass::Result<_>>()?;
    request.slime_chunks = args.slime;
    request.patches = args
        .patches
        .iter()
        .map(|b| world.biome_query(b))
        .collect::<spyglass::Result<_>>()?;
    Ok(request)
}

/// `n` of `total` as a percentage with two decimals, rounded down: integers, so every
/// platform prints the same.
pub(crate) fn percent(n: u64, total: u64) -> String {
    let hundredths = 10_000 * u128::from(n) / u128::from(total.max(1));
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}

fn describe_area(area: StatsArea) -> String {
    match area {
        StatsArea::Box { min, max } => {
            format!("{} {} to {} {}", min[0], min[1], max[0], max[1])
        }
        StatsArea::Disc { centre, radius } => {
            format!("within {radius} of {} {}", centre[0], centre[1])
        }
        _ => "the area".to_string(),
    }
}

fn describe_height(height: BiomeHeight) -> String {
    match height {
        BiomeHeight::At(y) => format!("y {y}"),
        _ => "the surface".to_string(),
    }
}

fn print_text(world: &World, report: Option<&spyglass::SaveReport>, results: &[AreaStatistics]) {
    let first = &results[0];
    let place = match report {
        Some(report) => format!("{}, ", report.save.name),
        None => String::new(),
    };
    out!(
        "{} at step {}, biomes at {}: {} samples ({place}{}, Minecraft {})",
        describe_area(first.area),
        first.step,
        describe_height(first.biome_height),
        first.samples,
        world.dimension_kind().name(),
        world.version(),
    );
    if let [stats] = results {
        print_one(stats);
    } else {
        for stats in results {
            out!();
            print_summary(stats);
        }
    }
}

fn print_one(stats: &AreaStatistics) {
    out!("Seed {}", stats.seed);
    out!("Biomes");
    for b in &stats.biomes {
        if b.samples == 0 {
            continue;
        }
        let uncertain = if b.certain == b.samples && b.possible == b.samples {
            String::new()
        } else {
            format!("  ({} certain, {} possible)", b.certain, b.possible)
        };
        out!(
            "  {:>7}  {:<36} {:>8} samples{uncertain}",
            percent(b.samples, stats.samples),
            b.biome,
            b.samples
        );
    }
    out!("Structures");
    if stats.structures.is_empty() {
        out!("  none");
    }
    for count in &stats.structures {
        out!(
            "  {:<36} {:>4}  ({} certain)",
            count.structure,
            count.starts.len(),
            count.certain
        );
        for start in count.starts.iter().take(POSITIONS_SHOWN) {
            let certain = if start.starting() == Some(count.structure.as_str()) {
                "certain"
            } else {
                "candidate"
            };
            out!(
                "    {:>7} {:>7}  {certain}",
                start.position[0],
                start.position[2]
            );
        }
    }
    if stats
        .structures
        .iter()
        .any(|c| c.starts.len() > POSITIONS_SHOWN)
    {
        out!("  (the first {POSITIONS_SHOWN} of each; --json or --csv --csv-positions for all)");
    }
    for feature in &stats.features {
        let certain = feature.found.iter().filter(|f| f.certain).count();
        out!(
            "Feature {}: {} ({certain} certain)",
            feature.feature,
            feature.found.len()
        );
        for f in &feature.found {
            out!(
                "    {:>7} {:>4} {:>7}  {}  {}",
                f.position[0],
                f.position[1],
                f.position[2],
                f.feature,
                if f.certain { "certain" } else { "candidate" }
            );
        }
    }
    if let Some(slime) = &stats.slime_chunks {
        out!("Slime chunks: {}", slime.len());
    }
    for list in &stats.patches {
        out!("Patches of {}: {}", list.biome, list.patches.len());
        for (n, p) in list.patches.iter().enumerate() {
            out!(
                "  {:>3}. {} samples ({} blocks, {} certain), center {} {}, {} {} to {} {}{}",
                n + 1,
                p.samples,
                p.blocks,
                p.certain,
                p.centre[0],
                p.centre[1],
                p.min[0],
                p.min[1],
                p.max[0],
                p.max[1],
                if p.at_edge { ", reaches the edge" } else { "" }
            );
        }
    }
}

/// One seed's line among many: its three largest biomes, structure counts, slime chunks and
/// largest patches.
fn print_summary(stats: &AreaStatistics) {
    let biomes: Vec<String> = stats
        .biomes
        .iter()
        .take(3)
        .map(|b| format!("{} {}", b.biome, percent(b.samples, stats.samples)))
        .collect();
    out!("Seed {}: {}", stats.seed, biomes.join(", "));
    if !stats.structures.is_empty() {
        let counts: Vec<String> = stats
            .structures
            .iter()
            .map(|c| format!("{} {}", c.structure, c.starts.len()))
            .collect();
        out!("  structures: {}", counts.join(", "));
    }
    for feature in &stats.features {
        out!("  {}: {}", feature.feature, feature.found.len());
    }
    if let Some(slime) = &stats.slime_chunks {
        out!("  slime chunks: {}", slime.len());
    }
    for list in &stats.patches {
        match list.patches.first() {
            Some(p) => out!(
                "  {}: {} patches, largest {} samples at {} {}",
                list.biome,
                list.patches.len(),
                p.samples,
                p.centre[0],
                p.centre[1]
            ),
            None => out!("  {}: no patches", list.biome),
        }
    }
}

/// A CSV field, quoted when it holds a comma, a quote or a line break (RFC 4180).
fn field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// A row per seed: its samples, then a column per biome (samples), per structure (starts),
/// per feature (answers), slime chunks, and per patch biome (patches and the largest's
/// samples). Biomes and structures are every one any seed has, in the world's order.
fn print_csv(world: &World, results: &[AreaStatistics]) {
    let biome_order: BTreeMap<&str, usize> = world
        .biomes()
        .iter()
        .enumerate()
        .map(|(i, b)| (b.as_str(), i))
        .collect();
    let structure_order: BTreeMap<&str, usize> = world
        .structures()
        .enumerate()
        .map(|(i, s)| (s, i))
        .collect();
    let mut biomes: Vec<&str> = results
        .iter()
        .flat_map(|r| r.biomes.iter().filter(|b| b.samples > 0))
        .map(|b| b.biome.as_str())
        .collect();
    biomes.sort_by_key(|b| biome_order.get(b).copied().unwrap_or(usize::MAX));
    biomes.dedup();
    let mut structures: Vec<&str> = results
        .iter()
        .flat_map(|r| &r.structures)
        .map(|c| c.structure.as_str())
        .collect();
    structures.sort_by_key(|s| structure_order.get(s).copied().unwrap_or(usize::MAX));
    structures.dedup();
    let first = &results[0];
    let mut header = vec!["seed".to_string(), "samples".to_string()];
    header.extend(biomes.iter().map(|b| format!("biome {b}")));
    header.extend(structures.iter().map(|s| format!("structure {s}")));
    header.extend(
        first
            .features
            .iter()
            .map(|f| format!("feature {}", f.feature)),
    );
    if first.slime_chunks.is_some() {
        header.push("slime chunks".to_string());
    }
    for list in &first.patches {
        header.push(format!("patches {}", list.biome));
        header.push(format!("largest patch {}", list.biome));
    }
    out!(
        "{}",
        header
            .iter()
            .map(|h| field(h))
            .collect::<Vec<_>>()
            .join(",")
    );
    for stats in results {
        let mut row = vec![stats.seed.to_string(), stats.samples.to_string()];
        row.extend(biomes.iter().map(|b| {
            stats
                .biomes
                .iter()
                .find(|s| s.biome == *b)
                .map_or(0, |s| s.samples)
                .to_string()
        }));
        row.extend(structures.iter().map(|s| {
            stats
                .structures
                .iter()
                .find(|c| c.structure == *s)
                .map_or(0, |c| c.starts.len())
                .to_string()
        }));
        row.extend(stats.features.iter().map(|f| f.found.len().to_string()));
        if let Some(slime) = &stats.slime_chunks {
            row.push(slime.len().to_string());
        }
        for list in &stats.patches {
            row.push(list.patches.len().to_string());
            row.push(list.patches.first().map_or(0, |p| p.samples).to_string());
        }
        out!("{}", row.join(","));
    }
}

/// A row per structure start: seed, structure, x, z, and whether it's certainly that structure.
fn print_positions(results: &[AreaStatistics]) {
    out!("seed,structure,x,z,certain");
    for stats in results {
        for count in &stats.structures {
            for start in &count.starts {
                out!(
                    "{},{},{},{},{}",
                    stats.seed,
                    field(&count.structure),
                    start.position[0],
                    start.position[2],
                    start.starting() == Some(count.structure.as_str())
                );
            }
        }
    }
}

fn print_json(
    world: &World,
    report: Option<&spyglass::SaveReport>,
    results: &[AreaStatistics],
) -> Result<()> {
    let first = &results[0];
    let (area, centre, radius, min, max) = match first.area {
        StatsArea::Box { min, max } => ("box", None, None, Some(min), Some(max)),
        StatsArea::Disc { centre, radius } => ("disc", Some(centre), Some(radius), None, None),
        _ => ("other", None, None, None, None),
    };
    json::print(&json::StatsAnswer {
        format: json::FORMAT,
        command: "stats",
        version: world.version(),
        dimension: world.dimension(),
        world: report.map(|r| json::WorldRef {
            name: r.save.name.clone(),
            dir: json::path(&r.save.dir),
        }),
        warnings: json::all_warnings(report, world.unchecked_version()),
        area: json::StatsArea {
            kind: area,
            min,
            max,
            centre,
            radius,
        },
        step: first.step,
        biome_height: match first.biome_height {
            BiomeHeight::At(y) => json::BiomeHeight::At { y },
            _ => json::BiomeHeight::Surface,
        },
        samples: first.samples,
        seeds: results.iter().map(json::SeedStats::from).collect(),
    })
}
