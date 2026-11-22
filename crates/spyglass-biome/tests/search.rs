//! The biome searches on the hand-written fixture world (`spyglass_oracle::fixtures`): plains
//! west of x = 0, desert east of it, and with `tie`, forest tied with plains everywhere plains
//! is. No game data (ADR 0008).

use spyglass_biome::{
    BiomeId, BiomeSource, ColumnScan, HorizontalArea, MAX_REPLAYED_TIES, SearchVolume,
};
use spyglass_oracle::fixtures;
use spyglass_rng::LegacyRandomSource;

fn source(tie: bool) -> BiomeSource {
    let bundle = fixtures::overworld(&[], tie);
    BiomeSource::overworld(&bundle.open()).unwrap()
}

fn id(source: &BiomeSource, name: &str) -> BiomeId {
    source.biome_names().id(name).unwrap()
}

#[test]
fn closest_horizontal_match_is_on_the_right_side() {
    let source = source(false);
    let biomes = source.with_seed(0).unwrap();
    let plains = id(&source, "minecraft:plains");
    let area = HorizontalArea {
        center: [600, 0, 40],
        radius: 1200,
        increment: 8,
        find_closest: true,
    };
    let mut random = LegacyRandomSource::new(1);
    let search = biomes.find_biome_horizontal(area, |b| b == plains, &mut random);
    let found = search.found.unwrap();
    assert!(found.position[0] < 0, "{found:?}");
    // The closest ring's first match: on the ring at the boundary, its z is within that ring.
    let ring = (600 - found.position[0]) >> 2;
    assert!((found.position[2] - 40).abs() >> 2 <= ring);
    assert!(search.alternatives_known && search.alternatives.is_empty());
}

#[test]
fn a_random_match_depends_only_on_the_random_state() {
    let source = source(false);
    let biomes = source.with_seed(0).unwrap();
    let plains = id(&source, "minecraft:plains");
    let area = HorizontalArea {
        center: [-200, 0, 0],
        radius: 64,
        increment: 2,
        find_closest: false,
    };
    let pick = |seed: i64| {
        let mut random = LegacyRandomSource::new(seed);
        biomes
            .find_biome_horizontal(area, |b| b == plains, &mut random)
            .found
            .unwrap()
            .position
    };
    assert_eq!(pick(5), pick(5));
    let picks: std::collections::HashSet<_> = (0..20).map(pick).collect();
    assert!(picks.len() > 1, "reservoir sampling picks different cells");
    // Nothing matches: no answer, and the random state is untouched.
    let desert_only = |b| b == id(&source, "minecraft:desert");
    let mut random = LegacyRandomSource::new(9);
    assert!(
        biomes
            .find_biome_horizontal(area, desert_only, &mut random)
            .found
            .is_none()
    );
}

#[test]
fn tied_cells_are_replayed_up_to_the_limit() {
    let source = source(true);
    let biomes = source.with_seed(0).unwrap();
    let forest = id(&source, "minecraft:forest");
    let search = |radius: i32| {
        let area = HorizontalArea {
            center: [-400, 0, 0],
            radius,
            increment: 1,
            find_closest: false,
        };
        biomes.find_biome_horizontal(area, |b| b == forest, &mut LegacyRandomSource::new(3))
    };
    // 3 × 3 tied cells: every combination is replayed.
    let small = search(4);
    const { assert!(9 <= MAX_REPLAYED_TIES) };
    assert!(small.alternatives_known);
    assert!(!small.alternatives.is_empty());
    // 5 × 5 is too many to replay.
    let large = search(8);
    assert!(!large.alternatives_known);
    assert!(large.alternatives.is_empty());
}

#[test]
fn closest_3d_match_and_uncertain_hits() {
    let volume = |from| SearchVolume {
        from,
        radius: 6400,
        horizontal_step: 32,
        vertical_step: 64,
        min_y: -64,
        max_y: 319,
    };
    let source = source(true);
    let biomes = source.with_seed(0).unwrap();
    let desert = id(&source, "minecraft:desert");
    let search = biomes.find_closest_biome_3d(volume([-300, 64, 0]), |b| b == desert);
    let hit = search.hits.last().unwrap();
    assert!(hit.certain && hit.position[0] >= 0, "{hit:?}");
    // Forest is only ever tied with plains: every hit is uncertain, up to the limit.
    let forest = id(&source, "minecraft:forest");
    let search = biomes.find_closest_biome_3d(volume([-300, 64, 0]), |b| b == forest);
    assert_eq!(search.hits.len(), spyglass_biome::MAX_UNCERTAIN);
    assert!(search.hits.iter().all(|h| !h.certain));
}

#[test]
fn region_fills_agree_with_point_lookups() {
    let source = source(true);
    let biomes = source.with_seed(7).unwrap();
    let region = biomes.biomes_in([-10, -4, 3], [20, 6, 5]);
    for qy in -4..2 {
        for qz in 3..8 {
            for qx in -10..10 {
                let cell = region.get(qx, qy, qz).unwrap();
                assert_eq!(cell, biomes.biome_at(qx, qy, qz), "({qx}, {qy}, {qz})");
            }
        }
    }
}

#[test]
fn grids_agree_with_point_lookups() {
    let source = source(true);
    let biomes = source.with_seed(7).unwrap();
    // Across the plains–desert boundary at x = 0, with a stride, and wrapping at the edge.
    for (origin, step) in [([-40, 9], 1), ([-300, -5], 16), ([i32::MAX - 3, 0], 2)] {
        let grid = biomes.biome_grid(origin, 16, step, [12, 3]);
        assert_eq!(grid.len(), 36);
        for (i, cell) in grid.iter().enumerate() {
            let (x, z) = ((i % 12) as i32, (i / 12) as i32);
            let qx = origin[0].wrapping_add(step.wrapping_mul(x));
            let qz = origin[1].wrapping_add(step.wrapping_mul(z));
            assert_eq!(*cell, biomes.biome_at(qx, 16, qz), "({qx}, {qz})");
        }
    }
}

/// `ColumnScan::may_have` against every quart's lookup, over columns from `qx` -120 to 120 and
/// three rows around quart `origin` and several height ranges, for `wanted`. Returns how many
/// columns have one.
fn scan_matches_lookups(
    source: &BiomeSource,
    seed: i64,
    origin: [i32; 2],
    wanted: &[BiomeId],
) -> usize {
    let biomes = source.with_seed(seed).unwrap();
    let mut scan = ColumnScan::new(&biomes, |b| wanted.contains(&b));
    let mut found = 0;
    for qz in [-40, 0, 7].map(|dz| origin[1] + dz) {
        for qx in (-120..=120).map(|dx| origin[0] + dx) {
            for heights in [-16..=79, 12..=25, 16..=16] {
                let plain = heights.clone().any(|qy| {
                    biomes
                        .biome_at(qx, qy, qz)
                        .candidates()
                        .iter()
                        .any(|b| wanted.contains(b))
                });
                assert_eq!(
                    scan.may_have(qx, qz, heights.clone()),
                    plain,
                    "{wanted:?} at {qx}, {qz}, {heights:?}"
                );
                found += usize::from(plain);
            }
        }
    }
    found
}

#[test]
fn column_scans_answer_as_every_lookup_would() {
    for tie in [false, true] {
        let source = source(tie);
        let mut sets = vec![
            vec![id(&source, "minecraft:plains")],
            vec![id(&source, "minecraft:desert")],
            vec![],
        ];
        if tie {
            // Tied with plains everywhere plains is: a candidate, never the only one.
            sets.push(vec![id(&source, "minecraft:forest")]);
        }
        for wanted in &sets {
            for seed in [0, 1] {
                let found = scan_matches_lookups(&source, seed, [0, 0], wanted);
                assert_eq!(found > 0, !wanted.is_empty(), "{wanted:?}");
            }
        }
    }
}

/// The same on the real game: across seed 1's mushroom island near block -640,1824, and near
/// the origin for a common biome and a cave biome. Needs a bundle; run with
/// `cargo test --release -p spyglass-biome --test search -- --ignored`.
#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn column_scans_answer_as_every_lookup_would_in_the_game() {
    let bundle = spyglass_oracle::open_bundle().unwrap();
    let source = BiomeSource::overworld(&bundle).unwrap();
    let island = [-160, 456];
    let mushroom = id(&source, "minecraft:mushroom_fields");
    assert!(scan_matches_lookups(&source, 1, island, &[mushroom]) > 0);
    // The biomes at the origin's surface and deep below it, which the scan must find.
    let biomes = source.with_seed(1).unwrap();
    for qy in [16, -12] {
        let here = biomes.biome_at(0, qy, 0).biome();
        assert!(
            scan_matches_lookups(&source, 1, [0, 0], &[here]) > 0,
            "{here:?}"
        );
    }
}
