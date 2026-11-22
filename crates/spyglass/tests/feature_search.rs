//! Features in both searches (`docs/specs/search.md#features`) on the real bundle: a feature
//! count's and a cluster's answers are `features_in`'s, the seed search's fast path reports what
//! `evaluate` does, a `find` query's feature targets are never counted around themselves, and
//! `at y` keeps only the features at those heights, and `in biome` only those whose block is in
//! the biome.
//!
//! Needs a bundle. Run with
//! `cargo test --release -p spyglass --test feature_search -- --ignored --nocapture`.

use std::time::Instant;

use spyglass::{
    Feature, FeatureOptions, FindOptions, FoundFeature, Outcome, SearchOptions, SeedSource, World,
};

/// Seeds with dungeons near the origin (0 and 3) and without (1), so each case comes up.
const SEEDS: [i64; 3] = [0, 1, 3];

/// `features_in` over the chunks of `min..=max` (blocks), kept where `keep` says.
fn by_hand(
    world: &World,
    seed: i64,
    min: [i32; 2],
    max: [i32; 2],
    keep: impl Fn(&FoundFeature) -> bool,
) -> Vec<FoundFeature> {
    let query = world.feature_query("minecraft:monster_room").unwrap();
    world
        .session(seed)
        .unwrap()
        .features_in(
            &query,
            min.map(|v| v >> 4),
            max.map(|v| v >> 4),
            FeatureOptions::default(),
        )
        .unwrap()
        .into_iter()
        .filter(keep)
        .collect()
}

fn d2(a: [i32; 2], f: &FoundFeature) -> i64 {
    let (dx, dz) = (
        i64::from(f.position[0] - a[0]),
        i64::from(f.position[2] - a[1]),
    );
    dx * dx + dz * dz
}

fn placed(features: &[Feature]) -> Vec<&FoundFeature> {
    features
        .iter()
        .map(|f| match f {
            Feature::Placed(f) => f,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn feature_constraints_count_features_in() {
    let world = World::open_with_packs(
        spyglass_oracle::bundle_dir(),
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    let query = world
        .search_query(
            "require feature minecraft:monster_room within 60 of 8,8\n\
             prefer 3 feature minecraft:monster_room within 60 of 8,8\n\
             prefer cluster 2 feature minecraft:monster_room within 24 of each other in -64,-64 to 63,63\n\
             prefer no feature minecraft:monster_room_deep within 60 of 8,8 weight 2",
        )
        .unwrap();
    assert_eq!(
        query.to_string().lines().next(),
        Some("require feature minecraft:monster_room within 60 of 8,8")
    );
    let start = Instant::now();
    for seed in SEEDS {
        let evaluation = world
            .session(seed)
            .unwrap()
            .evaluate(&query, false)
            .unwrap();
        let near = by_hand(&world, seed, [-52, -52], [68, 68], |f| {
            d2([8, 8], f) <= 60 * 60
        });
        // Every feature in the disc, nearest first.
        let c = &evaluation.constraints;
        let mut expected: Vec<&FoundFeature> = near.iter().collect();
        expected.sort_by_key(|f| d2([8, 8], f));
        assert_eq!(placed(&c[1].features), expected, "seed {seed}");
        let certain = near.iter().filter(|f| f.certain).count();
        let outcome = match (certain, near.len()) {
            (1.., _) => Outcome::Met,
            (0, 1..) => Outcome::PossiblyMet,
            _ => Outcome::Failed,
        };
        assert_eq!(c[0].outcome, outcome, "seed {seed}");
        // The cluster's group is two features 24 blocks apart at most, in three dimensions.
        let group = placed(&c[2].features);
        if let [a, b] = group[..] {
            let d = (0..3)
                .map(|i| i64::from(a.position[i] - b.position[i]).pow(2))
                .sum::<i64>();
            assert!(d <= 24 * 24, "seed {seed}");
        }
        assert_eq!(c[2].best, 500 * group.len() as u32, "seed {seed}");
        let deep = near
            .iter()
            .filter(|f| f.feature == "minecraft:monster_room_deep")
            .collect::<Vec<_>>();
        assert_eq!(c[3].best == 1000, deep.iter().all(|f| !f.certain));
        assert_eq!(c[3].worst == 1000, deep.is_empty());
        println!(
            "seed {seed}: {} dungeons near 8,8 ({certain} certain), {:?}",
            near.len(),
            evaluation.verdict
        );
    }
    println!("{:.1} s", start.elapsed().as_secs_f64());
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn the_fast_path_agrees_with_evaluate_for_features() {
    let world = World::open_with_packs(
        spyglass_oracle::bundle_dir(),
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    let queries = [
        "require 2 feature minecraft:monster_room within 50 of 0,0",
        "require cluster 2 feature minecraft:monster_room within 20 of each other within 70 of 0,0",
        "require no feature minecraft:monster_room in -32,-32 to 31,31\nprefer slime within 64 of 0,0",
        "require feature minecraft:monster_room within 90 of spawn\nprefer 2 feature minecraft:monster_room within 40 of spawn",
        "require feature minecraft:monster_room within 90 of 0,0 at y 0 to 40",
        "require no feature minecraft:monster_room within 90 of 0,0 at y -64 to -20",
        "require cluster 2 feature minecraft:monster_room within 30 of each other within 90 of 0,0 at y -64 to 20",
        "require feature minecraft:monster_room within 90 of 0,0 in biome #minecraft:is_overworld",
        "require no feature minecraft:monster_room within 90 of 0,0 in biome #minecraft:is_overworld at y -64 to 20",
        "require feature minecraft:monster_room within 90 of 0,0 in biome minecraft:mushroom_fields
prefer slime within 64 of 0,0",
    ];
    for text in queries {
        let query = world.search_query(text).unwrap();
        for certain in [false, true] {
            let start = Instant::now();
            let options = SearchOptions {
                source: SeedSource::List(SEEDS.to_vec()),
                top: SEEDS.len(),
                certain,
                ..SearchOptions::default()
            };
            let outcome = world
                .search(&query, &options, |_| std::ops::ControlFlow::Continue(()))
                .unwrap();
            let mut expected: Vec<(u64, i64)> = SEEDS
                .iter()
                .filter_map(|&seed| {
                    let e = world
                        .session(seed)
                        .unwrap()
                        .evaluate(&query, false)
                        .unwrap();
                    e.reported(certain).then(|| (e.score(certain), seed))
                })
                .collect();
            expected.sort_by_key(|&(score, seed)| {
                (
                    std::cmp::Reverse(score),
                    SEEDS.iter().position(|&s| s == seed),
                )
            });
            let found: Vec<(u64, i64)> = outcome.hits.iter().map(|h| (h.score, h.seed)).collect();
            assert_eq!(found, expected, "certain {certain}: {text}");
            println!(
                "{} of {} seeds, certain {certain}, {:.1} s: {}",
                found.len(),
                SEEDS.len(),
                start.elapsed().as_secs_f64(),
                text.lines().next().unwrap()
            );
        }
    }
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn find_feature_targets_skip_themselves() {
    let world = World::open_with_packs(
        spyglass_oracle::bundle_dir(),
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    let query = world
        .search_query(
            "find feature minecraft:monster_room in -64,-64 to 63,63\n\
             require feature minecraft:monster_room within 24 of here",
        )
        .unwrap();
    for seed in SEEDS {
        let session = world.session(seed).unwrap();
        let outcome = session
            .find(&query, &FindOptions::default(), |_| {
                std::ops::ControlFlow::Continue(())
            })
            .unwrap();
        // Every dungeon with another within 24 blocks; nearby ones outside the box count too.
        let all = by_hand(&world, seed, [-88, -88], [87, 87], |_| true);
        let mut expected: Vec<[i32; 2]> = all
            .iter()
            .filter(|f| (-64..=63).contains(&f.position[0]) && (-64..=63).contains(&f.position[2]))
            .filter(|f| {
                all.iter().any(|g| {
                    g.position != f.position && d2([f.position[0], f.position[2]], g) <= 24 * 24
                })
            })
            .map(|f| [f.position[0], f.position[2]])
            .collect();
        let centre = [-1, -1];
        expected.sort_by_key(|p| {
            let (dx, dz) = (i64::from(p[0] - centre[0]), i64::from(p[1] - centre[1]));
            (dx * dx + dz * dz, p[1], p[0])
        });
        let found: Vec<[i32; 2]> = outcome.matches.iter().map(|m| m.position).collect();
        assert_eq!(found, expected, "seed {seed}");
        println!("seed {seed}: {} of {} dungeons", found.len(), all.len());
    }
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn feature_heights_keep_only_features_at_them() {
    let world = World::open_with_packs(
        spyglass_oracle::bundle_dir(),
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    let (low, high) = (-20, 40);
    let at_height = |f: &FoundFeature| (low..=high).contains(&f.position[1]);
    let query = world
        .search_query(&format!(
            "prefer 100 feature minecraft:monster_room within 60 of 8,8 at y {low} to {high}"
        ))
        .unwrap();
    let find = world
        .search_query(&format!(
            "find feature minecraft:monster_room in -64,-64 to 63,63 at y {low} to {high}"
        ))
        .unwrap();
    let mut kept = 0;
    let mut left_out = 0;
    for seed in SEEDS {
        let session = world.session(seed).unwrap();
        // A count's answers: the disc's features at those heights, nearest first.
        let near = by_hand(&world, seed, [-52, -52], [68, 68], |f| {
            d2([8, 8], f) <= 60 * 60
        });
        let mut expected: Vec<&FoundFeature> = near.iter().filter(|f| at_height(f)).collect();
        expected.sort_by_key(|f| d2([8, 8], f));
        let evaluation = session.evaluate(&query, false).unwrap();
        assert_eq!(
            placed(&evaluation.constraints[0].features),
            expected,
            "seed {seed}"
        );
        kept += expected.len();
        left_out += near.len() - expected.len();
        // A find line's targets: the box's features at those heights.
        let all = by_hand(&world, seed, [-64, -64], [63, 63], |f| {
            at_height(f)
                && (-64..=63).contains(&f.position[0])
                && (-64..=63).contains(&f.position[2])
        });
        let outcome = session
            .find(&find, &FindOptions::default(), |_| {
                std::ops::ControlFlow::Continue(())
            })
            .unwrap();
        let targets: Vec<Feature> = outcome
            .matches
            .iter()
            .map(|m| m.target.clone().unwrap())
            .collect();
        let mut found: Vec<[i32; 3]> = placed(&targets).iter().map(|f| f.position).collect();
        let mut expected: Vec<[i32; 3]> = all.iter().map(|f| f.position).collect();
        found.sort_unstable();
        expected.sort_unstable();
        assert_eq!(found, expected, "seed {seed}");
    }
    // The seeds have dungeons on both sides of the range, so the filter is tested.
    assert!(kept > 0 && left_out > 0, "{kept} kept, {left_out} left out");
    println!("{kept} dungeons kept, {left_out} left out");
    // Heights outside the build height are errors.
    let e = world
        .search_query("require feature minecraft:monster_room within 9 of 0,0 at y -65 to 0")
        .unwrap_err();
    assert!(e.to_string().contains("build height"), "{e}");
}

/// Whether `f`'s block possibly, and certainly, is in `biome` (ADR 0079): some or all of the
/// candidates `biome_at_block` gives there.
fn in_biome(world: &World, seed: i64, f: &FoundFeature, biome: &str) -> (bool, bool) {
    let at = world.session(seed).unwrap().biome_at_block(f.position);
    let candidates = if at.tied.is_empty() {
        vec![at.biome]
    } else {
        at.tied
    };
    (
        candidates.iter().any(|b| b == biome),
        candidates.iter().all(|b| b == biome),
    )
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn features_in_a_biome_are_those_whose_block_is() {
    let world = World::open_with_packs(
        spyglass_oracle::bundle_dir(),
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    // Seed 1's mushroom island, with dungeons on it and around it, near the surface and deep.
    let (seed, centre, radius) = (1, [-680, 1960], 250);
    let mushroom = "minecraft:mushroom_fields";
    let session = world.session(seed).unwrap();
    // Every chunk of the disc placed, then kept by the block's biome: what the pre-scan must
    // never cut short.
    let near = by_hand(
        &world,
        seed,
        centre.map(|c| c - radius),
        centre.map(|c| c + radius),
        |f| d2(centre, f) <= i64::from(radius).pow(2),
    );
    let mut left_out_anywhere = 0;
    for heights in [None, Some((50, 100))] {
        let at = heights.map_or(String::new(), |(a, b)| format!(" at y {a} to {b}"));
        let at_height =
            |f: &FoundFeature| heights.is_none_or(|(a, b)| (a..=b).contains(&f.position[1]));
        let mut expected: Vec<FoundFeature> = near
            .iter()
            .filter(|f| at_height(f))
            .filter_map(|f| {
                let (possible, certain) = in_biome(&world, seed, f, mushroom);
                possible.then(|| {
                    let mut f = f.clone();
                    f.certain &= certain;
                    f
                })
            })
            .collect();
        expected.sort_by_key(|f| d2(centre, f));
        let left_out = near.iter().filter(|f| at_height(f)).count() - expected.len();
        assert!(!expected.is_empty(), "{at}: some are in the biome");
        left_out_anywhere += left_out;
        // A count's answers, nearest first.
        let count = world
            .search_query(&format!(
                "prefer 100 feature minecraft:monster_room within {radius} of {},{} in biome {mushroom}{at}",
                centre[0], centre[1]
            ))
            .unwrap();
        let evaluation = session.evaluate(&count, false).unwrap();
        let counted: Vec<FoundFeature> = placed(&evaluation.constraints[0].features)
            .into_iter()
            .cloned()
            .collect();
        assert_eq!(counted, expected, "{at}");
        // A find line's targets.
        let find = world
            .search_query(&format!(
                "find feature minecraft:monster_room within {radius} in biome {mushroom}{at}"
            ))
            .unwrap();
        let options = FindOptions {
            origin: centre,
            ..FindOptions::default()
        };
        let outcome = session
            .find(&find, &options, |_| std::ops::ControlFlow::Continue(()))
            .unwrap();
        let targets: Vec<Feature> = outcome
            .matches
            .iter()
            .map(|m| m.target.clone().unwrap())
            .collect();
        let mut found: Vec<([i32; 3], bool)> = placed(&targets)
            .iter()
            .map(|f| (f.position, f.certain))
            .collect();
        let mut wanted: Vec<([i32; 3], bool)> =
            expected.iter().map(|f| (f.position, f.certain)).collect();
        found.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(found, wanted, "{at}");
        println!(
            "{at}: {} of {} dungeons in the disc are in {mushroom}",
            expected.len(),
            expected.len() + left_out
        );
    }
    // Some dungeons in the disc aren't in the biome, so the filter is tested.
    assert!(left_out_anywhere > 0);
    // A biome the dimension can't have is an error.
    let e = world
        .search_query(
            "require feature minecraft:monster_room within 9 of 0,0 in biome minecraft:crimson_forest",
        )
        .unwrap_err();
    assert!(e.to_string().contains("has no"), "{e}");
}
