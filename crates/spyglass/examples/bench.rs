//! Times the public API's main operations, for comparing changes: `cargo xtask bench`, or
//! `cargo run --profile dist -p spyglass --example bench -- [bundle dir or version] [--only text]`.
//! Needs a bundle: a directory, a version in `bundles/`, or by default the newest release there.
//! Each line is the median of several runs; `--only` runs just the lines whose names contain
//! the text, and `--runs n` runs each timed line n times, so a profile of a short line isn't
//! mostly the world loading.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use spyglass::{Dimension, Game, Layers, MapArea, Session, World};

// As the CLI and viewer allocate (ADR 0064).
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The text a line's name must contain to run, from `--only`.
static ONLY: OnceLock<Option<String>> = OnceLock::new();
/// How many times each timed line runs, from `--runs`, in place of the line's own count.
static RUNS: OnceLock<Option<usize>> = OnceLock::new();

const SEEDS: [i64; 5] = [
    0,
    1,
    -1_556_512_960,
    123_456_789,
    -4_893_098_694_207_956_070,
];

fn main() -> spyglass::Result<()> {
    let mut bundle = None;
    let mut only = None;
    let mut runs = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--only" {
            only = args.next();
        } else if arg == "--runs" {
            runs = args
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|&n| n > 0);
            assert!(runs.is_some(), "--runs needs a positive count");
        } else {
            bundle = Some(arg);
        }
    }
    ONLY.set(only).expect("set once");
    RUNS.set(runs).expect("set once");
    let dir: PathBuf = match bundle {
        Some(arg) if Path::new(&arg).join("bundle.json").is_file() => arg.into(),
        version => spyglass::find_bundle("bundles", version.as_deref())?.dir,
    };
    println!("bundle: {}", dir.display());
    report("World::open", 3, || {
        black_box(World::open(&dir).unwrap());
    });
    let world = World::open(&dir)?;
    let mut seeds = SEEDS.iter().cycle();
    report("World::session", 20, || {
        black_box(world.session(*seeds.next().unwrap()).unwrap());
    });
    let session = world.session(SEEDS[0])?;
    let villages = world.structure_query("#minecraft:village")?;
    report("locate_structure #village (resolved)", 10, || {
        black_box(
            session
                .locate_structure(
                    &villages,
                    [0, 64, 0],
                    &spyglass::LocateOptions {
                        radius: spyglass::LOCATE_RADIUS,
                        confirm: false,
                    },
                )
                .unwrap(),
        );
    });
    report("locate_structure #village (from text)", 10, || {
        let query = world.structure_query("#minecraft:village").unwrap();
        black_box(
            session
                .locate_structure(
                    &query,
                    [0, 64, 0],
                    &spyglass::LocateOptions {
                        radius: spyglass::LOCATE_RADIUS,
                        confirm: false,
                    },
                )
                .unwrap(),
        );
    });
    report(
        "locate_structure #village confirmed, new session",
        10,
        || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(
                session
                    .locate_structure(&villages, [0, 64, 0], &spyglass::LocateOptions::default())
                    .unwrap(),
            );
        },
    );
    // The nearest beside /locate's answer, confirmed, over the same seeds.
    for target in [
        "#minecraft:village",
        "minecraft:ancient_city",
        "minecraft:mansion",
    ] {
        let query = world.structure_query(target)?;
        let options = spyglass::LocateOptions::default();
        let mut seeds = SEEDS.iter().cycle();
        report(&format!("locate_structure {target} confirmed"), 5, || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(
                session
                    .locate_structure(&query, [0, 64, 0], &options)
                    .unwrap(),
            );
        });
        let mut seeds = SEEDS.iter().cycle();
        report(&format!("nearest_structure {target} confirmed"), 5, || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(
                session
                    .nearest_structure(&query, [0, 64, 0], &options)
                    .unwrap(),
            );
        });
    }
    // `find` presets over the 4,096 blocks around the origin, in new sessions (ADR 0047).
    for (name, text) in [
        (
            "double huts",
            "find minecraft:swamp_hut within 4096\nrequire minecraft:swamp_hut within 200 of here",
        ),
        (
            "flat outpost",
            "find minecraft:pillager_outpost within 4096\nrequire flat 4 within 48 of here step 4",
        ),
        (
            "mushroom fields",
            "find biome minecraft:mushroom_fields within 4096 step 32",
        ),
    ] {
        let query = world.search_query(text)?;
        let options = spyglass::FindOptions::default();
        let mut seeds = SEEDS.iter().cycle();
        report(&format!("find {name}, new session"), 5, || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(
                session
                    .find(&query, &options, |_| std::ops::ControlFlow::Continue(()))
                    .unwrap(),
            );
        });
    }
    report("structure_layout village_plains, bound", 5, || {
        black_box(
            session
                .structure_layout("minecraft:village_plains", [58, -48])
                .unwrap(),
        );
    });
    // The legacy and template layouts, at seed 0's starts.
    for (structure, chunk) in [
        ("minecraft:stronghold", [-13, -106]),
        ("minecraft:ocean_ruin_cold", [9, -37]),
        ("minecraft:mansion", [-221, -52]),
    ] {
        report(&format!("structure_layout {structure}"), 5, || {
            black_box(session.structure_layout(structure, chunk).unwrap());
        });
    }
    let stronghold = world.structure_query("minecraft:stronghold")?;
    report("locate_structure stronghold, new session", 5, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(
            session
                .locate_structure(
                    &stronghold,
                    [0, 64, 0],
                    &spyglass::LocateOptions {
                        radius: spyglass::LOCATE_RADIUS,
                        confirm: false,
                    },
                )
                .unwrap(),
        );
    });
    let cherry = world.biome_query("minecraft:cherry_grove")?;
    report("locate_biome cherry_grove", 3, || {
        black_box(
            session
                .locate_biome(&cherry, [0, 64, 0], spyglass::LOCATE_BIOME_RADIUS)
                .unwrap(),
        );
    });
    report("biome_at, 256 x 256 quarts", 3, || {
        for z in 0..256 {
            for x in 0..256 {
                black_box(session.biome_at([x * 4, 64, z * 4]));
            }
        }
    });
    for scale in [1, 4, 64] {
        let tile = MapArea::centred_on([0, 0], [256, 256], scale, 64)?;
        report(
            &format!("biome_map, 256 x 256 tile at scale {scale}"),
            3,
            || {
                black_box(session.biome_map(&tile).unwrap());
            },
        );
    }
    for scale in [1, 4] {
        let tile = MapArea::centred_on([0, 0], [256, 256], scale, 64)?;
        report(
            &format!("height_map, 256 x 256 tile at scale {scale}"),
            1,
            || {
                black_box(session.height_map(&tile).unwrap());
            },
        );
    }
    viewer_tiles(&world, &mut seeds)?;
    underground_tiles(&world, &mut seeds)?;
    feature_tiles(&world, &mut seeds)?;
    flower_tiles(&world, &mut seeds);
    let view = MapArea::centred_on([0, 0], [1024, 1024], 16, 64)?;
    let layers = Layers {
        structures: vec![villages.clone(), stronghold.clone()],
        slime_chunks: true,
        spawn: true,
        ..Layers::default()
    };
    report("render 1024 x 1024 at scale 16, all layers", 3, || {
        black_box(session.render(&view, &layers).unwrap());
    });
    report("slime_chunks, 1000 x 1000 chunks", 3, || {
        black_box(session.slime_chunks([-500, -500], [499, 499]));
    });
    // Area statistics over 2,000 × 2,000 at step 16 (15,876 samples), every structure counted:
    // one seed, then 100 side by side on every core.
    let mut stats = spyglass::AreaRequest::new(spyglass::StatsArea::Box {
        min: [-1000, -1000],
        max: [999, 999],
    });
    stats.step = Some(16);
    report(
        "area_statistics 2000 x 2000 step 16, new session",
        5,
        || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(session.area_statistics(&stats).unwrap());
        },
    );
    let hundred: Vec<i64> = (0..100).collect();
    report(
        "area_statistics_for 100 seeds, 2000 x 2000 step 16",
        3,
        || {
            black_box(world.area_statistics_for(&hundred, &stats));
        },
    );
    report("spawn_origin, new session", 5, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.spawn_origin());
    });
    report("height_at one column, new session", 10, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.height_at([100, -200], spyglass::Heightmap::WorldSurfaceWg));
    });
    let heights = world.session(SEEDS[0])?;
    heights.height_at([0, 0], spyglass::Heightmap::WorldSurfaceWg);
    // A column far from every other, so nothing the session remembers helps.
    let mut far = 0;
    report("height_at one column, bound", 20, || {
        far += 10_000;
        black_box(heights.height_at([far, -200], spyglass::Heightmap::WorldSurfaceWg));
    });
    // Columns next to the last, as structure checks and jigsaw assembly ask for them.
    let mut near = 0;
    report("height_at one nearby column, bound", 20, || {
        near += 3;
        black_box(heights.height_at([near, 5000], spyglass::Heightmap::WorldSurfaceWg));
    });
    report("heights_in 40 x 25 columns", 3, || {
        black_box(heights.heights_in([0, 0], [39, 24], spyglass::Heightmap::OceanFloorWg)).unwrap();
    });
    // A chunk's blocks without and with carvers, in chunks far apart so no column is shared.
    // 26.4's rule isn't ported, so it's skipped there.
    for (name, carvers) in [
        (
            "chunk_blocks without carvers, bound",
            spyglass::Carvers::Off,
        ),
        ("chunk_blocks with carvers, bound", spyglass::Carvers::On),
    ] {
        if wanted(name) && heights.chunk_blocks([0, 0], carvers).is_ok() {
            let mut chunk = 0;
            report(name, 5, || {
                chunk += 1000;
                black_box(heights.chunk_blocks([chunk, -40], carvers)).unwrap();
            });
        }
    }
    // Seed search: one constraint of each kind, judged in a new session (what a search's
    // full check costs per seed), then whole searches.
    let kinds = [
        (
            "swamp hut count",
            "require 2 minecraft:swamp_hut within 1000 of 0,0",
        ),
        (
            "village near an outpost",
            "require #minecraft:village within 300 of minecraft:pillager_outpost within 1500 of 0,0",
        ),
        (
            "swamp hut cluster",
            "require cluster 2 minecraft:swamp_hut within 300 of each other within 2000 of 0,0",
        ),
        ("slime chunks", "require 4 slime within 128 of 0,0"),
        ("spawn", "require spawn within 300 of 0,0"),
        (
            "near spawn",
            "require 2 minecraft:swamp_hut within 1000 of spawn",
        ),
        (
            "biome presence, 500",
            "require biome minecraft:cherry_grove within 500 of 0,0",
        ),
        (
            "biome coverage, 1000 step 32",
            "require biome minecraft:plains covers 30% within 1000 of 0,0 step 32",
        ),
        (
            "stronghold",
            "require minecraft:stronghold within 1500 of 0,0",
        ),
    ];
    for (name, text) in kinds {
        let query = world.search_query(text)?;
        report(&format!("evaluate {name}, new session"), 5, || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(session.evaluate(&query, false).unwrap());
        });
    }
    // Features: the nearest dungeon, and a search for two near the spawn (ADR 0057), whose
    // seeds each place a hundred-odd chunks.
    let dungeons = world.feature_query("minecraft:monster_room")?;
    report("nearest_feature monster_room, new session", 3, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(
            session
                .nearest_feature(
                    &dungeons,
                    [0, 64, 0],
                    32,
                    spyglass::FeatureOptions::default(),
                )
                .unwrap(),
        );
    });
    // Loot: the nearest saddle, from dungeons and structures, and every container of an area.
    let saddle = world.item_query("minecraft:saddle", None)?;
    report("nearest_container saddle, new session", 3, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.nearest_container(&saddle, [0, 64, 0], 32).unwrap());
    });
    report("containers_in 8 x 8 chunks, new session", 3, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.containers_in([-4, -4], [3, 3]).unwrap());
    });
    // A loot search (ADR 0065): dungeons and mineshafts can hold the apple, so each seed places
    // every chunk of the disc, about 600, unless one is found first.
    let apple =
        world.search_query("require loot minecraft:enchanted_golden_apple within 200 of spawn")?;
    report("evaluate golden apple near spawn, new session", 3, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.evaluate(&apple, false).unwrap());
    });
    rate_world(
        &world,
        "search, golden apple near spawn, all threads",
        &apple,
        spyglass::SeedSource::Range {
            first: 0,
            last: i64::MAX,
        },
        16,
        None,
        false,
    );
    let pair = world.search_query(
        "require cluster 2 feature minecraft:monster_room within 16 of each other within 96 of spawn",
    )?;
    report("evaluate two dungeons near spawn, new session", 3, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.evaluate(&pair, false).unwrap());
    });
    rate_world(
        &world,
        "search, two dungeons near spawn, all threads",
        &pair,
        spyglass::SeedSource::Range {
            first: 0,
            last: i64::MAX,
        },
        64,
        None,
        false,
    );
    // A shallow dungeon on a mushroom island (ADR 0079): biome presence rules out most seeds,
    // then only the chunks where the biome is are placed.
    let island = world.search_query(
        "require biome minecraft:mushroom_fields within 2000 of spawn\n\
         require feature minecraft:monster_room within 2000 of spawn in biome minecraft:mushroom_fields at y 50 to 100",
    )?;
    rate_world(
        &world,
        "search, dungeon on a mushroom island, all threads",
        &island,
        spyglass::SeedSource::Range {
            first: 0,
            last: i64::MAX,
        },
        64,
        None,
        false,
    );
    // A cornflower farm near the spawn (`docs/specs/search.md#flower-fields`): the biomes at
    // every sample of nine heights, and the providers only where a biome can grow it.
    let cornflowers = world.search_query(
        "require flower minecraft:cornflower field 300 within 1000 of spawn at y 64 to 96 step 8",
    )?;
    report(
        "evaluate cornflower field near spawn, new session",
        5,
        || {
            let session = world.session(*seeds.next().unwrap()).unwrap();
            black_box(session.evaluate(&cornflowers, false).unwrap());
        },
    );
    rate_world(
        &world,
        "search, cornflower field near spawn, all threads",
        &cornflowers,
        spyglass::SeedSource::Range {
            first: 0,
            last: i64::MAX,
        },
        256,
        None,
        false,
    );
    let huts = world.search_query(kinds[0].1)?;
    report("evaluate swamp hut count confirmed, new session", 5, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.evaluate(&huts, true).unwrap());
    });
    // Six huts can't fit within 300 blocks, so placement rejects every lower 48 bits.
    let impossible = world.search_query("require 6 minecraft:swamp_hut within 300 of 0,0")?;
    rate_world(
        &world,
        "search, placement rejects all, 1 thread",
        &impossible,
        spyglass::SeedSource::All,
        1 << 32,
        Some(1),
        false,
    );
    // Quad witch huts: a spot walk lists the lower 48 bits that can have four huts in range of
    // one spot, and each one that passes checks its 65,536 seeds' swamps.
    let quad = world.search_query(
        "require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0",
    )?;
    rate_world(
        &world,
        "search, quad witch huts within 2000 of 0,0, all threads",
        &quad,
        spyglass::SeedSource::All,
        1 << 38,
        None,
        false,
    );
    // The witch-hut farm query, unconfirmed and confirmed.
    let witch = world.search_query("require 2 minecraft:swamp_hut within 400 of 0,0")?;
    for confirm in [false, true] {
        let mode = if confirm { "confirmed" } else { "unconfirmed" };
        for (threads, label, count) in [
            (Some(1), "1 thread", 1 << 12),
            (None, "all threads", 1 << 16),
        ] {
            rate_world(
                &world,
                &format!("search, witch huts {mode}, {label}"),
                &witch,
                spyglass::SeedSource::Range {
                    first: 0,
                    last: i64::MAX,
                },
                count,
                threads,
                confirm,
            );
        }
    }
    let mixed = world.search_query(
        "require 2 minecraft:swamp_hut within 400 of 0,0\n\
         prefer biome minecraft:cherry_grove within 300 of 0,0\n\
         prefer 3 #minecraft:village within 600 of 0,0",
    )?;
    // A range, so each seed is prefiltered on its own and most are checked.
    let range = spyglass::SeedSource::Range {
        first: 0,
        last: i64::MAX,
    };
    rate_world(
        &world,
        "search, huts and preferences, 1 thread",
        &mixed,
        range.clone(),
        1 << 11,
        Some(1),
        false,
    );
    rate_world(
        &world,
        "search, huts and preferences, all threads",
        &mixed,
        range,
        1 << 15,
        None,
        false,
    );
    // The Nether and the End: opening and binding, a fortress locate, and a search whose
    // constraints are in two dimensions.
    for dimension in [Dimension::Nether, Dimension::End] {
        report(&format!("World::open_dimension {dimension}"), 3, || {
            black_box(World::open_dimension(&dir, dimension).unwrap());
        });
    }
    let game = Game::open(&dir)?;
    let nether = game.world(Dimension::Nether)?;
    let end = game.world(Dimension::End)?;
    report("Nether World::session", 20, || {
        black_box(nether.session(*seeds.next().unwrap()).unwrap());
    });
    report("End World::session", 20, || {
        black_box(end.session(*seeds.next().unwrap()).unwrap());
    });
    let (nether_0, end_0) = (nether.session(0)?, end.session(0)?);
    report("structure_layout minecraft:fortress", 5, || {
        black_box(
            nether_0
                .structure_layout("minecraft:fortress", [15, 2])
                .unwrap(),
        );
    });
    report("structure_layout minecraft:end_city", 5, || {
        black_box(
            end_0
                .structure_layout("minecraft:end_city", [-1_874_997, -1_874_995])
                .unwrap(),
        );
    });
    let fortress = nether.structure_query("minecraft:fortress")?;
    for confirm in [false, true] {
        let mode = if confirm { "confirmed" } else { "unconfirmed" };
        report(
            &format!("locate_structure fortress {mode}, new session"),
            5,
            || {
                let session = nether.session(*seeds.next().unwrap()).unwrap();
                let options = spyglass::LocateOptions {
                    radius: spyglass::LOCATE_RADIUS,
                    confirm,
                };
                black_box(
                    session
                        .locate_structure(&fortress, [0, 64, 0], &options)
                        .unwrap(),
                );
            },
        );
    }
    let portal = game.search_query(
        "require minecraft:fortress within 200 of spawn\n\
         prefer #minecraft:village within 400 of spawn",
    )?;
    report(
        "evaluate fortress near spawn's portal, new session",
        5,
        || {
            let session = game.session(*seeds.next().unwrap());
            black_box(session.evaluate(&portal, false).unwrap());
        },
    );
    for (threads, label, count) in [
        (Some(1), "1 thread", 1 << 11),
        (None, "all threads", 1 << 15),
    ] {
        rate(
            &format!("search, fortress near spawn's portal, {label}"),
            spyglass::SeedSource::Range {
                first: 0,
                last: i64::MAX,
            },
            count,
            threads,
            false,
            |options| {
                game.search(&portal, options, |_| std::ops::ControlFlow::Continue(()))
                    .unwrap()
            },
        );
    }
    portal_lines(&game);
    Ok(())
}

/// Nether portals (`docs/specs/portals.md`): the link map over a full view and over the
/// viewer's coarser link area, both ways, among portals spaced as a busy world's might be, and
/// linking every portal of a large save.
fn portal_lines(game: &Game) {
    // A portal every 160 blocks in the Overworld and every 20 in the Nether, over ±4,000 and
    // ±500 blocks: 51 × 51 in each, 5,202 in all.
    let mut overworld = Vec::new();
    let mut nether = Vec::new();
    for i in -25i32..=25 {
        for j in -25..=25 {
            let up = (i * 7 + j * 3).rem_euclid(9);
            for (records, spacing, y) in [
                (&mut overworld, 160, 64 + up),
                (&mut nether, 20, 40 + 4 * up),
            ] {
                let [x, z] = [i * spacing + j % 3, j * spacing + i % 5];
                for h in 0..3 {
                    for w in 0..2 {
                        records.push(if (i + j) % 2 == 0 {
                            [x + w, y + h, z]
                        } else {
                            [x, y + h, z + w]
                        });
                    }
                }
            }
        }
    }
    let save = spyglass::SavePortals::from_records(
        [overworld, nether, Vec::new()],
        [spyglass::Border::default(); 3],
    );
    let (pieces, _) = save.pieces();
    let border = spyglass::Border::default();
    for (source, to) in [
        (Dimension::Overworld, "into the Nether"),
        (Dimension::Nether, "out of the Nether"),
    ] {
        for (size, scale, view) in [([1024, 768], 1, "full view"), ([320, 240], 4, "link area")] {
            let area = MapArea::centred_on([30, -20], size, scale, 70).unwrap();
            report(
                &format!(
                    "portal_link_map {} x {} at 1:{scale} {to}, {view}",
                    size[0], size[1]
                ),
                3,
                || {
                    black_box(
                        game.portal_link_map(source, &area, &pieces, &border)
                            .unwrap(),
                    );
                },
            );
        }
    }
    report(
        &format!("save_portal_links, {} portals", save.portals.len()),
        3,
        || {
            black_box(game.save_portal_links(&save).unwrap());
        },
    );
}

/// The work the viewer asks for: one 256 × 256 tile, in a new session and then for the tile
/// east of it in the same session, since the viewer's workers share one session per seed.
fn viewer_tiles<'a>(
    world: &World,
    seeds: &mut impl Iterator<Item = &'a i64>,
) -> spyglass::Result<()> {
    let tile = |scale: u32, x: i32| MapArea {
        min: [x * 256 * scale as i32, 0],
        size: [256, 256],
        scale,
        y: 64,
    };
    let mut both = |name: &str, scales: &[u32], runs: usize, f: &dyn Fn(&Session<'_>, &MapArea)| {
        for &scale in scales {
            for (place, warm) in [("new session", false), ("next tile", true)] {
                report_after(
                    &format!("tile {name} at 1:{scale}, {place}"),
                    runs,
                    || {
                        let session = world.session(*seeds.next().unwrap()).unwrap();
                        if warm {
                            f(&session, &tile(scale, 0));
                        }
                        session
                    },
                    |session| f(session, &tile(scale, 1)),
                );
            }
        }
    };
    both("biomes at y 64", &[4, 16], 5, &|session, area| {
        black_box(session.biome_map(area).unwrap());
    });
    both("relief", &[4], 3, &|session, area| {
        black_box(session.height_map(area).unwrap());
    });
    both("biomes at the surface", &[4], 3, &|session, area| {
        let heights = session.height_map(area).unwrap();
        black_box(session.surface_biome_map(&heights).unwrap());
    });
    for id in ["minecraft:swamp_hut", "#minecraft:village"] {
        let query = world.structure_query(id)?;
        for confirm in [false, true] {
            let mode = if confirm { "confirmed" } else { "unconfirmed" };
            let layers = Layers {
                biomes: false,
                structures: vec![query.clone()],
                confirm,
                ..Layers::default()
            };
            both(&format!("{id} {mode}"), &[4, 16], 3, &|session, area| {
                black_box(session.map_features(area, &layers).unwrap());
            });
        }
    }
    Ok(())
}

/// The underground layers on one of the viewer's 128 × 128 tiles at y 0, in a session that
/// has drawn the tile west of it, at each scale they're drawn at, beside relief at 1:4 on the
/// same tile (`docs/specs/render.md#underground`).
fn underground_tiles<'a>(
    world: &World,
    seeds: &mut impl Iterator<Item = &'a i64>,
) -> spyglass::Result<()> {
    let tile = |scale: u32, x: i32, y: i32| MapArea {
        min: [x * 128 * scale as i32, 0],
        size: [128, 128],
        scale,
        y,
    };
    let warm = |seeds: &mut dyn Iterator<Item = &'a i64>,
                name: &str,
                scale: u32,
                f: &dyn Fn(&Session<'_>, &MapArea)| {
        report_after(
            &format!("128 x 128 tile {name} at 1:{scale}"),
            3,
            || {
                let session = world.session(*seeds.next().unwrap()).unwrap();
                f(&session, &tile(scale, 0, 0));
                session
            },
            |session| f(session, &tile(scale, 1, 0)),
        );
    };
    warm(seeds, "relief", 4, &|session, area| {
        black_box(session.height_map(area).unwrap());
    });
    let layer = |veins, noise_caves, carvers| Layers {
        biomes: false,
        veins,
        noise_caves,
        carvers,
        ..Layers::default()
    };
    let mut scale = 1;
    while scale <= spyglass::MAX_UNDERGROUND_SCALE {
        for (name, layers) in [
            ("ore veins", layer(true, false, false)),
            ("noise caves", layer(false, true, false)),
            ("carvers", layer(false, false, true)),
            ("all underground", layer(true, true, true)),
        ] {
            warm(seeds, name, scale, &|session, area| {
                black_box(session.underground_map(area, &layers, None).unwrap());
            });
        }
        // Another height, with the tile's carving map kept, as the viewer does.
        report_after(
            &format!("128 x 128 tile carvers at 1:{scale}, kept carving map"),
            3,
            || {
                let session = world.session(*seeds.next().unwrap()).unwrap();
                let carvings = session.carving_map(&tile(scale, 1, 0)).unwrap();
                (session, carvings)
            },
            |(session, carvings)| {
                let area = tile(scale, 1, -30);
                let layers = layer(false, false, true);
                black_box(
                    session
                        .underground_map(&area, &layers, Some(carvings))
                        .unwrap(),
                );
            },
        );
        scale *= 2;
    }
    Ok(())
}

/// Dungeon markers on one of the viewer's 128 × 128 tiles, at each scale they're drawn at, in
/// a session that has drawn the tile west of it (`docs/specs/render.md#layers`).
fn feature_tiles<'a>(
    world: &World,
    seeds: &mut impl Iterator<Item = &'a i64>,
) -> spyglass::Result<()> {
    let layers = Layers {
        biomes: false,
        features: vec![world.feature_query("minecraft:monster_room")?],
        ..Layers::default()
    };
    for scale in 1..=spyglass::MAX_FEATURE_SCALE {
        let tile = |x: i32| MapArea {
            min: [x * 128 * scale as i32, 0],
            size: [128, 128],
            scale,
            y: 64,
        };
        report_after(
            &format!("128 x 128 tile dungeons at 1:{scale}, next tile"),
            3,
            || {
                let session = world.session(*seeds.next().unwrap()).unwrap();
                black_box(session.map_features(&tile(0), &layers).unwrap());
                session
            },
            |session| {
                black_box(session.map_features(&tile(1), &layers).unwrap());
            },
        );
    }
    Ok(())
}

/// The flower layer on one of the viewer's 128 × 128 tiles at y 72, in a session that has
/// drawn the tile west of it, at 1:1 and 1:16 (it's drawn at every scale); Best height's work,
/// a 128 × 128 area at 1:8 every 2 blocks from y 60 to 120; and one block's answer, in a new
/// session (`docs/specs/render.md#flowers`).
fn flower_tiles<'a>(world: &World, seeds: &mut impl Iterator<Item = &'a i64>) {
    let tile = |scale: u32, x: i32| MapArea {
        min: [x * 128 * scale as i32, 0],
        size: [128, 128],
        scale,
        y: 72,
    };
    for scale in [1, 16] {
        report_after(
            &format!("128 x 128 tile flowers at 1:{scale}, next tile"),
            5,
            || {
                let session = world.session(*seeds.next().unwrap()).unwrap();
                black_box(session.flower_map(&tile(scale, 0)).unwrap());
                session
            },
            |session| {
                black_box(session.flower_map(&tile(scale, 1)).unwrap());
            },
        );
    }
    report_after(
        "flower_heights cornflower, 128 x 128 at 1:8, y 60 to 120 step 2",
        3,
        || world.session(*seeds.next().unwrap()).unwrap(),
        |session| {
            black_box(
                session
                    .flower_heights(&tile(8, 0), "minecraft:cornflower", [60, 120], 2)
                    .unwrap(),
            );
        },
    );
    report("flower_at one block, new session", 10, || {
        let session = world.session(*seeds.next().unwrap()).unwrap();
        black_box(session.flower_at([100, 72, -200]).unwrap());
    });
}

/// [`rate`] for a search in one world.
fn rate_world(
    world: &World,
    name: &str,
    query: &spyglass::SearchQuery,
    source: spyglass::SeedSource,
    count: u64,
    threads: Option<usize>,
    confirm: bool,
) {
    rate(name, source, count, threads, confirm, |options| {
        world
            .search(query, options, |_| std::ops::ControlFlow::Continue(()))
            .unwrap()
    });
}

/// Searches the first `count` seeds of `source` with `search` and prints seeds per second.
fn rate(
    name: &str,
    source: spyglass::SeedSource,
    count: u64,
    threads: Option<usize>,
    confirm: bool,
    search: impl Fn(&spyglass::SearchOptions) -> spyglass::SearchOutcome,
) {
    if !wanted(name) {
        return;
    }
    let options = spyglass::SearchOptions {
        source,
        seeds: Some(count),
        threads,
        confirm,
        ..spyglass::SearchOptions::default()
    };
    let start = Instant::now();
    let outcome = search(&options);
    let seconds = start.elapsed().as_secs_f64();
    let p = &outcome.progress;
    println!(
        "{name:<50} {:>10.1} seeds/s ({} checked, {} reported)",
        count as f64 / seconds,
        p.checked,
        p.reported
    );
}

/// Whether `--only` lets the line `name` run.
fn wanted(name: &str) -> bool {
    ONLY.get()
        .and_then(Option::as_deref)
        .is_none_or(|only| name.contains(only))
}

/// Runs `f` `runs` times and prints the median.
fn report(name: &str, runs: usize, mut f: impl FnMut()) {
    report_after(name, runs, || (), |()| f());
}

/// Runs `f` on what `setup` gives, `runs` times, and prints the median time of `f` alone.
fn report_after<T>(name: &str, runs: usize, mut setup: impl FnMut() -> T, mut f: impl FnMut(&T)) {
    if !wanted(name) {
        return;
    }
    let runs = RUNS.get().copied().flatten().unwrap_or(runs);
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let input = setup();
            let start = Instant::now();
            f(&input);
            start.elapsed()
        })
        .collect();
    times.sort();
    let median = times[runs / 2];
    println!("{name:<50} {:>10.3} ms", median.as_secs_f64() * 1000.0);
}
