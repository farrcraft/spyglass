//! Area statistics on hand-written worlds (`spyglass_oracle::fixtures`, ADR 0083): shares
//! against the biome map and `covers`, structures against `structures_in`, and many seeds
//! against one at a time. No game data (ADR 0008), so these always run, except the last,
//! which needs a bundle: `cargo test --release -p spyglass --test stats -- --ignored`.

use std::collections::BTreeMap;

use spyglass::{
    AreaRequest, BiomeHeight, Dimension, Error, LocateOptions, MapArea, Session, StatsArea, Stop,
    StructureStart, World,
};
use spyglass_oracle::fixtures;

/// A box of 65 × 65 samples at step 16, with its corner on the step's grid.
const BOX: StatsArea = StatsArea::Box {
    min: [-512, -256],
    max: [512, 768],
};

fn request(area: StatsArea, step: u32) -> AreaRequest {
    let mut request = AreaRequest::new(area);
    request.step = Some(step);
    request
}

/// Each biome's samples and possible samples on a map whose pixels are the grid.
fn map_counts(session: &Session<'_>, world: &World) -> BTreeMap<String, (u64, u64)> {
    let area = MapArea {
        min: [-512, -256],
        size: [65, 65],
        scale: 16,
        y: 64,
    };
    let map = session.biome_map(&area).unwrap();
    let mut counts = BTreeMap::new();
    for j in 0..65 {
        for i in 0..65 {
            let drawn = &world.biomes()[map.biome([i, j])];
            counts.entry(drawn.clone()).or_insert((0, 0)).0 += 1;
            for b in map.candidates([i, j]) {
                counts.entry(world.biomes()[b].clone()).or_insert((0, 0)).1 += 1;
            }
        }
    }
    counts
}

#[test]
fn shares_are_a_count_over_the_biome_map() {
    for tie in [false, true] {
        let fixture = fixtures::structured_overworld(tie);
        let world = World::open(fixture.path()).unwrap();
        for seed in [5, -77] {
            let session = world.session(seed).unwrap();
            let stats = session.area_statistics(&request(BOX, 16)).unwrap();
            assert_eq!(stats.samples, 65 * 65);
            assert_eq!(stats.step, 16);
            assert_eq!(stats.biome_height, BiomeHeight::At(64));
            let ours: BTreeMap<String, (u64, u64)> = stats
                .biomes
                .iter()
                .map(|b| (b.biome.clone(), (b.samples, b.possible)))
                .collect();
            assert_eq!(ours, map_counts(&session, &world), "tie {tie}, seed {seed}");
            assert_eq!(
                stats.biomes.iter().map(|b| b.samples).sum::<u64>(),
                stats.samples
            );
            // Most samples first.
            assert!(
                stats
                    .biomes
                    .is_sorted_by_key(|b| std::cmp::Reverse(b.samples))
            );
            for b in &stats.biomes {
                assert!(b.certain <= b.samples && b.samples <= b.possible);
                if !tie {
                    assert_eq!((b.certain, b.possible), (b.samples, b.samples));
                }
            }
            if tie {
                // Every plains cell is tied with forest.
                let plains = stats
                    .biomes
                    .iter()
                    .find(|b| b.biome == "minecraft:plains")
                    .unwrap();
                assert_eq!(plains.certain, 0);
            }
        }
    }
}

#[test]
fn shares_agree_with_covers() {
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(9).unwrap();
    for (area, place) in [
        (BOX, "in -512,-256 to 512,768"),
        (
            StatsArea::Disc {
                centre: [40, -30],
                radius: 700,
            },
            "within 700 of 40,-30",
        ),
    ] {
        let stats = session.area_statistics(&request(area, 16)).unwrap();
        for share in &stats.biomes {
            // At 100%, `covers` scores 1,000 times the share of matching samples, rounded
            // down: possible ones in the best case, certain ones in the worst.
            let text = format!("prefer biome {} covers 100% {place} step 16", share.biome);
            let query = world.search_query(&text).unwrap();
            let judged = &session.evaluate(&query, false).unwrap().constraints[0];
            let thousandths = |n: u64| (1000 * n / stats.samples) as u32;
            assert_eq!(judged.best, thousandths(share.possible), "{text}");
            assert_eq!(judged.worst, thousandths(share.certain), "{text}");
        }
    }
}

#[test]
fn structures_are_the_starts_in_the_area() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let everything = world.structure_query("#minecraft:everything").unwrap();
    let disc = StatsArea::Disc {
        centre: [100, -200],
        radius: 1500,
    };
    for seed in [3, 12345] {
        let session = world.session(seed).unwrap();
        let mut asked = request(disc, 64);
        asked.structures = Some(vec![everything.clone()]);
        let stats = session.area_statistics(&asked).unwrap();
        // By hand: every start of the chunks around the disc whose position is in it.
        let chunks = |c: i32| (c - 1600).div_euclid(16)..=(c + 1600).div_euclid(16);
        let (x, z) = (chunks(100), chunks(-200));
        let starts: Vec<StructureStart> = session
            .structures_in(
                &everything,
                [*x.start(), *z.start()],
                [*x.end(), *z.end()],
                false,
            )
            .unwrap()
            .into_iter()
            .filter(|s| {
                let d = [s.position[0] - 100, s.position[2] + 200];
                i64::from(d[0]).pow(2) + i64::from(d[1]).pow(2) <= 1500 * 1500
            })
            .collect();
        assert!(!starts.is_empty());
        let mut expected: BTreeMap<String, Vec<StructureStart>> = BTreeMap::new();
        for start in &starts {
            for s in &start.structures {
                expected.entry(s.clone()).or_default().push(start.clone());
            }
        }
        let ours: BTreeMap<String, Vec<StructureStart>> = stats
            .structures
            .iter()
            .map(|c| (c.structure.clone(), c.starts.clone()))
            .collect();
        assert_eq!(ours, expected, "seed {seed}");
        for count in &stats.structures {
            let certain = count
                .starts
                .iter()
                .filter(|s| s.starting() == Some(&count.structure))
                .count();
            assert_eq!(count.certain, certain);
        }
        // Without a list, every structure the dimension generates: the tag's among them,
        // with the same starts, and the rest besides.
        let all = session.area_statistics(&request(disc, 64)).unwrap();
        for count in &stats.structures {
            assert!(all.structures.contains(count), "{}", count.structure);
        }
        assert!(all.structures.len() > stats.structures.len());
    }
}

/// A start counts where its position is, not its chunk: with a locate offset of a whole
/// chunk, a start whose chunk is outside a box but whose position is inside counts, and the
/// box of the start's own chunk doesn't count it.
#[test]
fn a_start_counts_by_its_position_not_its_chunk() {
    let mut towers = fixtures::random_spread_set("towers", 8, 2, "minecraft:tower");
    towers.1["placement"]["locate_offset"] = vec![16, 0, 16].into();
    let files = [
        towers,
        fixtures::structure("tower", "minecraft:stronghold", "minecraft:plains"),
    ];
    let fixture = fixtures::overworld(&files, false);
    let world = World::open(fixture.path()).unwrap();
    let tower = world.structure_query("minecraft:tower").unwrap();
    let session = world.session(3).unwrap();
    let starts = session
        .structures_in(&tower, [-32, -32], [32, 32], false)
        .unwrap();
    let start = starts
        .first()
        .expect("towers place somewhere near the origin");
    let [x, _, z] = start.position;
    assert_eq!([x.rem_euclid(16), z.rem_euclid(16)], [0, 0]);
    let mut asked = request(
        StatsArea::Box {
            min: [x, z],
            max: [x + 15, z + 15],
        },
        4,
    );
    asked.structures = Some(vec![tower.clone()]);
    let stats = session.area_statistics(&asked).unwrap();
    let counted: Vec<&StructureStart> = stats.structures.iter().flat_map(|c| &c.starts).collect();
    assert!(
        counted.contains(&start),
        "the start in its position's chunk"
    );
    asked.area = StatsArea::Box {
        min: [x - 16, z - 16],
        max: [x - 1, z - 1],
    };
    let stats = session.area_statistics(&asked).unwrap();
    assert!(
        stats.structures.iter().all(|c| !c.starts.contains(start)),
        "the start in its own chunk's box"
    );
}

#[test]
fn slime_chunks_count_by_their_centre() {
    let fixture = fixtures::overworld(&[], false);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(42).unwrap();
    let mut asked = request(
        StatsArea::Box {
            min: [-8, -8],
            max: [263, 263],
        },
        64,
    );
    asked.slime_chunks = true;
    let stats = session.area_statistics(&asked).unwrap();
    // Centers at 16c + 8 from -8 to 263: chunks -1 to 15.
    let expected = session.slime_chunks([-1, -1], [15, 15]);
    assert_eq!(stats.slime_chunks.as_deref(), Some(&expected[..]));
}

#[test]
fn many_seeds_are_each_seed_in_order() {
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let mut asked = request(BOX, 32);
    asked.patches = vec![world.biome_query("minecraft:plains").unwrap()];
    let seeds = [7, -1, 0, 99, 1 << 40, 7];
    let many = world.area_statistics_for(&seeds, &asked);
    assert_eq!(many.len(), seeds.len());
    for (seed, stats) in seeds.iter().zip(&many) {
        let one = world
            .session(*seed)
            .unwrap()
            .area_statistics(&asked)
            .unwrap();
        assert_eq!(stats.as_ref().unwrap(), &one);
    }
    // One thread gives the same.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let single = pool.install(|| world.area_statistics_for(&seeds, &asked));
    for (a, b) in many.iter().zip(&single) {
        assert_eq!(a.as_ref().unwrap(), b.as_ref().unwrap());
    }
    // A raised stop stops every seed.
    let stop = Stop::new();
    stop.stop();
    let stopped = world.area_statistics_for_stopping(&seeds, &asked, &stop);
    assert!(stopped.iter().all(|r| matches!(r, Err(Error::Stopped))));
}

#[test]
fn bad_requests_are_errors() {
    let fixture = fixtures::overworld_and_nether();
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(1).unwrap();
    let mut asked = request(BOX, 16);
    asked.biome_height = BiomeHeight::At(1000);
    assert!(matches!(
        session.area_statistics(&asked),
        Err(Error::InvalidArea(_))
    ));
    let error = session
        .area_statistics(&request(
            StatsArea::Box {
                min: [0, 0],
                max: [4095, 4095],
            },
            2,
        ))
        .unwrap_err()
        .to_string();
    assert!(error.contains("step 4 fits"), "{error}");
    let nether = World::open_dimension(fixture.path(), Dimension::Nether).unwrap();
    let mut slime = request(BOX, 16);
    slime.slime_chunks = true;
    assert!(matches!(
        nether.session(1).unwrap().area_statistics(&slime),
        Err(Error::InvalidArea(_))
    ));
    // A query from another world.
    let other = World::open(fixtures::structured_overworld(false).path()).unwrap();
    let mut foreign = request(BOX, 16);
    foreign.patches = vec![other.biome_query("minecraft:plains").unwrap()];
    assert!(matches!(
        session.area_statistics(&foreign),
        Err(Error::OtherWorld(_))
    ));
}

#[test]
fn the_step_is_chosen_to_fit() {
    let fixture = fixtures::overworld(&[], false);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(1).unwrap();
    let wide = StatsArea::Box {
        min: [0, 0],
        max: [32_767, 32_767],
    };
    let mut asked = AreaRequest::new(wide);
    asked.structures = Some(Vec::new());
    let stats = session.area_statistics(&asked).unwrap();
    assert_eq!(stats.step, 32);
    assert_eq!(stats.samples, 1024 * 1024);
}

#[test]
fn surface_shares_are_a_count_over_the_surface_map() {
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(21).unwrap();
    let area = StatsArea::Box {
        min: [-256, -256],
        max: [256, 256],
    };
    let mut asked = request(area, 16);
    asked.biome_height = BiomeHeight::Surface;
    let stats = session.area_statistics(&asked).unwrap();
    let map_area = MapArea {
        min: [-256, -256],
        size: [33, 33],
        scale: 16,
        y: 64,
    };
    let heights = session.height_map(&map_area).unwrap();
    let map = session.surface_biome_map(&heights).unwrap();
    let mut counts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for j in 0..33 {
        for i in 0..33 {
            counts
                .entry(world.biomes()[map.biome([i, j])].clone())
                .or_insert((0, 0))
                .0 += 1;
            for b in map.candidates([i, j]) {
                counts.entry(world.biomes()[b].clone()).or_insert((0, 0)).1 += 1;
            }
        }
    }
    let ours: BTreeMap<String, (u64, u64)> = stats
        .biomes
        .iter()
        .map(|b| (b.biome.clone(), (b.samples, b.possible)))
        .collect();
    assert_eq!(ours, counts);
    assert_eq!(stats.biome_height, BiomeHeight::Surface);
}

/// On the real game, in each dimension: shares are a count over the biome map, and the
/// structures are every start in the area, with `locate`'s nearest certain answer among them
/// when it's inside.
#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn statistics_agree_with_the_map_and_locate_on_the_real_game() {
    let bundle = spyglass_oracle::bundle_dir();
    let packs = spyglass_oracle::packs();
    let seed = spyglass::parse_seed("spyglass").unwrap();
    for dimension in Dimension::ALL {
        let world = World::open_with_packs(&bundle, dimension, &packs).unwrap();
        let session = world.session(seed).unwrap();
        let y = match dimension {
            Dimension::Nether => 32,
            _ => 64,
        };
        // 2,048 blocks across at step 16: a map of 129 × 129 pixels has the same samples.
        let area = StatsArea::Box {
            min: [-1024, -1024],
            max: [1024, 1024],
        };
        let mut asked = request(area, 16);
        asked.biome_height = BiomeHeight::At(y);
        asked.confirm = true;
        let stats = session.area_statistics(&asked).unwrap();
        let map = session
            .biome_map(&MapArea {
                min: [-1024, -1024],
                size: [129, 129],
                scale: 16,
                y,
            })
            .unwrap();
        let mut counts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for j in 0..129 {
            for i in 0..129 {
                counts
                    .entry(world.biomes()[map.biome([i, j])].clone())
                    .or_insert((0, 0))
                    .0 += 1;
                for b in map.candidates([i, j]) {
                    counts.entry(world.biomes()[b].clone()).or_insert((0, 0)).1 += 1;
                }
            }
        }
        let ours: BTreeMap<String, (u64, u64)> = stats
            .biomes
            .iter()
            .map(|b| (b.biome.clone(), (b.samples, b.possible)))
            .collect();
        assert_eq!(ours, counts, "{dimension}");

        let inside = |p: [i32; 3]| (-1024..=1024).contains(&p[0]) && (-1024..=1024).contains(&p[2]);
        let structures: Vec<String> = world
            .structures()
            .filter(|s| world.structure_generates(s))
            .map(str::to_string)
            .collect();
        for structure in &structures {
            let query = world.structure_query(structure).unwrap();
            // Every start by hand: the chunks around the area, by position.
            let by_hand: Vec<StructureStart> = session
                .structures_in(&query, [-66, -66], [66, 66], true)
                .unwrap()
                .into_iter()
                .filter(|s| inside(s.position))
                .collect();
            let counted = stats
                .structures
                .iter()
                .find(|c| &c.structure == structure)
                .map(|c| c.starts.clone())
                .unwrap_or_default();
            assert_eq!(counted, by_hand, "{dimension} {structure}");
            let located = session
                .locate_structure(&query, [0, y, 0], &LocateOptions::default())
                .unwrap();
            if let Some(hit) = located.hits.iter().find(|h| h.start.certain)
                && inside(hit.start.position)
            {
                assert!(
                    counted.contains(&hit.start),
                    "{dimension} {structure}: locate's {:?}",
                    hit.start.position
                );
            }
        }
    }
}
