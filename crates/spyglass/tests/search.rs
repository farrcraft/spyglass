//! Seed search on the hand-written world of `spyglass_oracle::fixtures::structured_overworld`
//! (`docs/specs/search.md`). No game data (ADR 0008), so these always run.
//!
//! Each test works out the expected answer from the session's own queries and the spec's
//! formulas, independently of `Session::evaluate`.

use std::ops::ControlFlow;

use spyglass::{
    Error, Feature, Outcome, SearchOptions, SearchOutcome, SeedSource, Session, Stop,
    StructureStart, World,
};
use spyglass_oracle::fixtures;

#[test]
fn queries_resolve_and_errors_name_lines() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query(
            "# huts\nrequire 2 hut within 600 of spawn\nprefer #everything in 0,0 to 9,9\n",
        )
        .unwrap();
    assert_eq!(
        query.to_string(),
        "require 2 minecraft:hut within 600 of spawn\nprefer #minecraft:everything in 0,0 to 9,9\n"
    );
    let e = world
        .search_query("\nrequire minecraft:nothing within 1 of spawn")
        .unwrap_err();
    assert!(
        matches!(
            e,
            Error::InvalidQuery {
                line: 2,
                column: None,
                ..
            }
        ),
        "{e}"
    );
    assert_eq!(
        e.to_string(),
        "line 2: unknown structure \"minecraft:nothing\""
    );
    let e = world
        .search_query("require hut within 1 of #minecraft:nothing in 0,0 to 1,1")
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 1: unknown structure tag \"#minecraft:nothing\""
    );
    let e = world
        .search_query("require biome minecraft:nothing within 1 of spawn")
        .unwrap_err();
    assert_eq!(e.to_string(), "line 1: unknown biome \"minecraft:nothing\"");
    let e = world
        .search_query("require biome plains within 1 of spawn at y 400")
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 1: y 400 is outside the build height of the Overworld, -64 to 319"
    );
    let e = world.search_query("require nothing").unwrap_err();
    assert!(
        matches!(
            e,
            Error::InvalidQuery {
                line: 1,
                column: Some(16),
                ..
            }
        ),
        "{e}"
    );
    assert_eq!(
        e.to_string(),
        "line 1, column 16: expected `within` or `in` at the end of the line"
    );
}

/// `isqrt(dx² + dz²)` if at most `r`.
fn distance(a: [i32; 2], b: [i32; 2], r: u32) -> Option<u32> {
    let d = |i: usize| i64::from(a[i]) - i64::from(b[i]);
    let d2 = (d(0) * d(0) + d(1) * d(1)).unsigned_abs();
    (d2 <= u64::from(r).pow(2)).then(|| d2.isqrt() as u32)
}

/// The spec's points for a feature `d` from the centre of a disc of radius `r`.
fn points(d: u32, r: u32) -> u64 {
    500 + 500 * u64::from(r - d) / u64::from(r)
}

/// "At least `n`" satisfaction from the matches' distances.
fn graded(mut ds: Vec<u32>, n: u32, r: u32) -> u32 {
    ds.sort();
    let sum: u64 = ds.iter().take(n as usize).map(|&d| points(d, r)).sum();
    (sum / u64::from(n)) as u32
}

fn xz(s: &StructureStart) -> [i32; 2] {
    [s.position[0], s.position[2]]
}

/// Every start of `structure` whose position is in the box `min..=max` (blocks), from
/// `structures_in` over a chunk range one chunk wider.
fn starts_in(
    world: &World,
    session: &Session<'_>,
    structure: &str,
    min: [i32; 2],
    max: [i32; 2],
) -> Vec<StructureStart> {
    let q = world.structure_query(structure).unwrap();
    session
        .structures_in(
            &q,
            min.map(|b| (b >> 4) - 1),
            max.map(|b| (b >> 4) + 1),
            false,
        )
        .unwrap()
        .into_iter()
        .filter(|s| (0..2).all(|i| (min[i]..=max[i]).contains(&xz(s)[i])))
        .collect()
}

/// Every start of `structure` within `r` blocks of `centre`, with its distance.
fn starts_near(
    world: &World,
    session: &Session<'_>,
    structure: &str,
    centre: [i32; 2],
    r: u32,
) -> Vec<(StructureStart, u32)> {
    let r_i = r as i32;
    starts_in(
        world,
        session,
        structure,
        centre.map(|c| c - r_i),
        centre.map(|c| c + r_i),
    )
    .into_iter()
    .filter_map(|s| distance(centre, xz(&s), r).map(|d| (s, d)))
    .collect()
}

fn outcome(best: bool, worst: bool) -> Outcome {
    match (best, worst) {
        (_, true) => Outcome::Met,
        (true, false) => Outcome::PossiblyMet,
        (false, false) => Outcome::Failed,
    }
}

#[test]
fn structure_counts_agree_with_structures_in() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query(
            "require 2 tower within 500 of -200,30\n\
             prefer 3 hut within 400 of -100,0 weight 3\n\
             prefer no tower within 300 of 50,50",
        )
        .unwrap();
    let mut met = 0;
    for seed in 0..30 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();

        let towers = starts_near(&world, &session, "tower", [-200, 30], 500);
        let certain: Vec<u32> = towers.iter().filter(|t| t.0.certain).map(|t| t.1).collect();
        let c = &e.constraints[0];
        assert_eq!(
            c.outcome,
            outcome(towers.len() >= 2, certain.len() >= 2),
            "seed {seed}"
        );
        assert_eq!(c.best, graded(towers.iter().map(|t| t.1).collect(), 2, 500));
        assert_eq!(c.worst, graded(certain, 2, 500));
        assert_eq!(c.features.len(), towers.len());

        let huts = starts_near(&world, &session, "hut", [-100, 0], 400);
        let c = &e.constraints[1];
        // Huts need terrain, so they're never certain.
        assert!(huts.iter().all(|(s, _)| !s.certain));
        assert_eq!(c.outcome, outcome(huts.len() >= 3, false), "seed {seed}");
        assert_eq!(c.best, graded(huts.iter().map(|h| h.1).collect(), 3, 400));
        assert_eq!(c.worst, 0);

        let near = starts_near(&world, &session, "tower", [50, 50], 300);
        let c = &e.constraints[2];
        let certain_near = near.iter().any(|(s, _)| s.certain);
        assert_eq!(c.outcome, outcome(!certain_near, near.is_empty()));
        assert_eq!(c.best, if certain_near { 0 } else { 1000 });
        assert_eq!(c.worst, if near.is_empty() { 1000 } else { 0 });

        assert_eq!(e.verdict, e.constraints[0].outcome);
        assert_eq!(
            e.best_score,
            3 * u64::from(e.constraints[1].best) + u64::from(e.constraints[2].best)
        );
        assert_eq!(
            e.worst_score,
            3 * u64::from(e.constraints[1].worst) + u64::from(e.constraints[2].worst)
        );
        assert_eq!(e.reported(true), e.verdict == Outcome::Met);
        met += usize::from(e.verdict == Outcome::Met);
    }
    assert!(met > 0, "no seed had two certain towers");
}

#[test]
fn structure_anchors_pair_starts() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query(
            "require hut within 200 of tower within 600 of -300,0\n\
             require 2 tower within 200 of tower in -900,-300 to -100,300",
        )
        .unwrap();
    let mut paired_seeds = 0;
    for seed in 0..30 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();

        let anchors = starts_near(&world, &session, "tower", [-300, 0], 600);
        let huts = starts_near(&world, &session, "hut", [-300, 0], 800);
        let paired: Vec<u32> = huts
            .iter()
            .filter_map(|(h, _)| {
                anchors
                    .iter()
                    .filter_map(|(a, _)| distance(xz(a), xz(h), 200))
                    .min()
            })
            .collect();
        let c = &e.constraints[0];
        assert_eq!(c.outcome, outcome(!paired.is_empty(), false), "seed {seed}");
        assert_eq!(c.best, graded(paired.clone(), 1, 200));
        paired_seeds += usize::from(!paired.is_empty());

        // A tower is never its own anchor. Anchors are in the box; the towers counted can be
        // up to 200 blocks outside it.
        let anchors = starts_in(&world, &session, "tower", [-900, -300], [-100, 300]);
        let towers = starts_in(&world, &session, "tower", [-1100, -500], [100, 500]);
        let counted = towers
            .iter()
            .filter(|t| {
                anchors
                    .iter()
                    .any(|a| a.chunk != t.chunk && distance(xz(a), xz(t), 200).is_some())
            })
            .count();
        assert_eq!(e.constraints[1].features.len(), counted, "seed {seed}");
    }
    assert!(paired_seeds > 0, "no hut was near a tower");
}

#[test]
fn chained_anchors_pair_each_level_with_the_next() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query(
            "require 2 tower within 250 of tower within 300 of hut | tower in -900,-300 to -100,300\n\
             prefer hut within 400 of tower within 250 of tower within 300 of tower within 500 \
             of -300,0",
        )
        .unwrap();
    // Anchors of `level` near one of `next` other than themselves, with whether each counts in
    // the worst case: certain, and near one that does.
    let near = |level: &[StructureStart], next: &[(StructureStart, bool)], r: u32| {
        level
            .iter()
            .filter_map(|s| {
                let close: Vec<bool> = next
                    .iter()
                    .filter(|(a, _)| (a.chunk, &a.set) != (s.chunk, &s.set))
                    .filter(|(a, _)| distance(xz(a), xz(s), r).is_some())
                    .map(|(_, worst)| *worst)
                    .collect();
                (!close.is_empty()).then(|| (s.clone(), s.certain && close.contains(&true)))
            })
            .collect::<Vec<_>>()
    };
    // Each counted start's distance to its nearest anchor in each case.
    let counted = |targets: &[StructureStart], anchors: &[(StructureStart, bool)], r: u32| {
        let mut best = Vec::new();
        let mut worst = Vec::new();
        for t in targets {
            let others = anchors
                .iter()
                .filter(|(a, _)| (a.chunk, &a.set) != (t.chunk, &t.set));
            let d: Vec<(u32, bool)> = others
                .filter_map(|(a, w)| distance(xz(a), xz(t), r).map(|d| (d, *w)))
                .collect();
            if let Some(&(b, _)) = d.iter().min() {
                best.push(b);
            }
            if let Some(w) = d.iter().filter(|(_, w)| *w).map(|(d, _)| *d).min()
                && t.certain
            {
                worst.push(w);
            }
        }
        (best, worst)
    };
    let mut chained = 0;
    for seed in 0..40 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();
        let wide = |s: &str| starts_in(&world, &session, s, [-2500, -2000], [1500, 2000]);
        let (towers, huts) = (wide("tower"), wide("hut"));

        let mut innermost: Vec<(StructureStart, bool)> = [&towers, &huts]
            .into_iter()
            .flatten()
            .filter(|s| (-900..=-100).contains(&xz(s)[0]) && (-300..=300).contains(&xz(s)[1]))
            .map(|s| (s.clone(), s.certain))
            .collect();
        innermost.sort_by_key(|(s, _)| (s.set.clone(), s.chunk));
        let first = near(&towers, &innermost, 300);
        let (best, worst) = counted(&towers, &first, 250);
        let c = &e.constraints[0];
        assert_eq!(
            c.outcome,
            outcome(best.len() >= 2, worst.len() >= 2),
            "seed {seed}"
        );
        assert_eq!(c.best, graded(best.clone(), 2, 250), "seed {seed}");
        assert_eq!(c.worst, graded(worst, 2, 250), "seed {seed}");
        chained += usize::from(best.len() >= 2);

        let innermost: Vec<(StructureStart, bool)> = towers
            .iter()
            .filter(|s| distance([-300, 0], xz(s), 500).is_some())
            .map(|s| (s.clone(), s.certain))
            .collect();
        let second = near(&towers, &innermost, 300);
        let first = near(&towers, &second, 250);
        let (best, _) = counted(&huts, &first, 400);
        assert_eq!(e.constraints[1].best, graded(best, 1, 400), "seed {seed}");
    }
    assert!(chained > 0, "no seed had a chain");
}

#[test]
fn clusters_slime_and_spawn() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    for seed in 0..10 {
        let session = world.session(seed).unwrap();
        let spawn = session.spawn_origin();
        let [sx, sz] = spawn.map_block();
        let text = format!(
            "require 3 slime within 100 of spawn\n\
             prefer cluster 2 hut within 300 of each other in -2000,-2000 to -1,2000\n\
             require spawn within 50 of {},{}\n\
             prefer spawn in {sx},{sz} to {sx},{sz}",
            sx + 30,
            sz - 40
        );
        let query = world.search_query(&text).unwrap();
        let e = session.evaluate(&query, false).unwrap();

        let slime: Vec<u32> = session
            .slime_chunks(
                [(sx - 120) >> 4, (sz - 120) >> 4],
                [(sx + 120) >> 4, (sz + 120) >> 4],
            )
            .into_iter()
            .filter_map(|c| distance([sx, sz], c.map(|v| v * 16 + 8), 100))
            .collect();
        let c = &e.constraints[0];
        assert_eq!(c.outcome, outcome(slime.len() >= 3, slime.len() >= 3));
        let sat = graded(slime, 3, 100);
        assert_eq!((c.best, c.worst), (sat, sat));

        let c = &e.constraints[1];
        let members: Vec<[i32; 2]> = c
            .features
            .iter()
            .map(|f| match f {
                Feature::Structure(s) => xz(s),
                other => panic!("{other:?}"),
            })
            .collect();
        for a in &members {
            for b in &members {
                assert!(distance(*a, *b, 300).is_some());
            }
        }
        assert_eq!(c.best, 1000 * members.len().min(2) as u32 / 2);
        assert_eq!(c.worst, 0, "huts are candidates");

        // (30, -40) away is 50 blocks: the edge of the disc.
        let c = &e.constraints[2];
        assert_eq!((c.outcome, c.best), (Outcome::Met, 500));
        assert_eq!(c.features, [Feature::Spawn(spawn)]);
        assert_eq!(e.constraints[3].best, 1000);
        assert_eq!(e.best_score, u64::from(e.constraints[1].best) + 1000);
    }
}

#[test]
fn biomes_on_the_gradient() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(5).unwrap();
    // Plains is the quarts with x < 1: blocks west of x = 4.
    let plains = (-1000..1000)
        .filter(|&x| session.biome_at([x, 64, 0]).biome == "minecraft:plains")
        .count();
    assert_eq!(plains, 1004);
    let query = world
        .search_query(
            "require biome plains within 0 of -100,0\n\
             require biome plains within 0 of 100,0\n\
             require biome plains within 160 of 100,0\n\
             require no biome desert in -1000,-1000 to -10,1000 step 32\n\
             prefer biome plains covers 50% in -1000,0 to 999,0 step 1\n\
             prefer biome plains covers 100% in -1000,0 to 999,0 step 1",
        )
        .unwrap();
    let e = session.evaluate(&query, false).unwrap();
    let outcomes: Vec<Outcome> = e.constraints.iter().map(|c| c.outcome).collect();
    assert_eq!(
        outcomes,
        [
            Outcome::Met,
            Outcome::Failed,
            Outcome::Met,
            Outcome::Met,
            Outcome::Met,
            Outcome::Failed
        ]
    );
    // The nearest plains sample to (100, 0) on the 16-block grid is (-12, 0), 112 away.
    let c = &e.constraints[2];
    assert_eq!(c.best, points(112, 160) as u32);
    assert!(matches!(
        &c.features[..],
        [Feature::Biome {
            position: [-12, 64, 0],
            certain: true,
            ..
        }]
    ));
    // 1004 of 2000 samples: all of 50%, about half of 100%.
    assert_eq!(e.constraints[4].best, 1000);
    assert_eq!(e.constraints[5].best, 502);
    assert_eq!(e.verdict, Outcome::Failed);
    assert_eq!(e.best_score, 1502);
}

#[test]
fn a_group_is_its_best_member() {
    // On seed 5 with ties: forest at -100,0 is only possible (1,000 best, 0 worst), desert at
    // 100,0 certain, plains at 100,0 failed, and the nearest desert sample to -150,0 is 160
    // away and certain.
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(5).unwrap();
    let (forest, desert, plains, far_desert) = (
        "biome forest within 0 of -100,0",
        "biome desert within 0 of 100,0",
        "biome plains within 0 of 100,0",
        "biome desert within 300 of -150,0",
    );
    let text = format!(
        "require any of {{\n{forest}\n{desert}\n}}\n\
         require any of {{\n{forest}\n{plains}\n}}\n\
         prefer any of {{\n{forest}\n{far_desert}\n}} weight 2\n\
         prefer {far_desert}\n\
         prefer any of {{\n{plains}\nbiome plains within 0 of 101,0\n}} weight 5"
    );
    let query = world.search_query(&text).unwrap();
    let e = session.evaluate(&query, false).unwrap();
    let c = &e.constraints;
    let pair = |i: usize| (c[i].outcome, c[i].best, c[i].worst);
    let near = points(160, 300) as u32;
    assert_eq!(pair(0), (Outcome::PossiblyMet, 1000, 0));
    assert_eq!(pair(1), (Outcome::Met, 1000, 1000));
    assert_eq!(pair(3), (Outcome::Failed, 0, 0));
    assert_eq!(pair(5), (Outcome::Met, near, near));
    let groups: Vec<(Outcome, u32, u32)> = e
        .groups
        .iter()
        .map(|g| (g.outcome, g.best, g.worst))
        .collect();
    assert_eq!(
        groups,
        [
            (Outcome::Met, 1000, 1000),
            (Outcome::PossiblyMet, 1000, 0),
            // The best case from the forest, the worst from the desert.
            (Outcome::Met, 1000, near),
            (Outcome::Failed, 0, 0),
        ]
    );
    // Required: met and possibly met. Members add nothing on their own; the lone desert line
    // adds its own.
    assert_eq!(e.verdict, Outcome::PossiblyMet);
    assert_eq!(e.best_score, 2 * 1000 + u64::from(near));
    assert_eq!(e.worst_score, 2 * u64::from(near) + u64::from(near));

    // A required group whose members all fail fails the seed.
    let query = world
        .search_query(&format!(
            "require any of {{\n{plains}\nbiome plains within 0 of 101,0\n}}"
        ))
        .unwrap();
    assert_eq!(
        session.evaluate(&query, false).unwrap().verdict,
        Outcome::Failed
    );
}

#[test]
fn tied_cells_are_possible_matches() {
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(5).unwrap();
    let query = world
        .search_query(
            "require biome forest within 0 of -100,0\n\
             require no biome plains within 0 of -100,0\n\
             require biome desert within 0 of 100,0\n\
             prefer biome forest covers 10% in -100,0 to 99,0 step 1",
        )
        .unwrap();
    let e = session.evaluate(&query, false).unwrap();
    let outcomes: Vec<Outcome> = e.constraints.iter().map(|c| c.outcome).collect();
    assert_eq!(
        outcomes,
        [
            Outcome::PossiblyMet,
            Outcome::PossiblyMet,
            Outcome::Met,
            Outcome::PossiblyMet
        ]
    );
    assert_eq!((e.constraints[0].best, e.constraints[0].worst), (1000, 0));
    assert!(matches!(
        &e.constraints[0].features[..],
        [Feature::Biome { certain: false, .. }]
    ));
    assert_eq!(e.verdict, Outcome::PossiblyMet);
    assert!(e.reported(false) && !e.reported(true));
    assert_eq!((e.score(false), e.score(true)), (1000, 0));
}

#[test]
fn lists_count_every_name_as_one_target() {
    // A tied cell whose candidates are all in the list certainly matches, as a tag's would.
    let fixture = fixtures::structured_overworld(true);
    let world = World::open(fixture.path()).unwrap();
    let session = world.session(5).unwrap();
    let query = world
        .search_query(
            "require biome forest | plains within 0 of -100,0\n\
             require no biome plains | desert within 0 of -100,0\n\
             require biome desert | forest within 0 of 100,0",
        )
        .unwrap();
    let e = session.evaluate(&query, false).unwrap();
    let outcomes: Vec<Outcome> = e.constraints.iter().map(|c| c.outcome).collect();
    assert_eq!(outcomes, [Outcome::Met, Outcome::PossiblyMet, Outcome::Met]);
    assert!(matches!(
        &e.constraints[0].features[..],
        [Feature::Biome { certain: true, .. }]
    ));
    assert_eq!(
        query.to_string(),
        "require biome minecraft:forest | minecraft:plains within 0 of -100,0\n\
         require no biome minecraft:plains | minecraft:desert within 0 of -100,0\n\
         require biome minecraft:desert | minecraft:forest within 0 of 100,0\n"
    );

    // Starts of either structure count towards one count, nearest first.
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query(
            "require 3 tower | hut within 500 of -200,30\n\
             prefer hut | tower within 200 of tower | hut within 600 of -300,0",
        )
        .unwrap();
    let mut counted = 0;
    for seed in 0..30 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();
        let mut both = starts_near(&world, &session, "tower", [-200, 30], 500);
        both.extend(starts_near(&world, &session, "hut", [-200, 30], 500));
        let certain: Vec<u32> = both.iter().filter(|s| s.0.certain).map(|s| s.1).collect();
        let c = &e.constraints[0];
        assert_eq!(
            c.outcome,
            outcome(both.len() >= 3, certain.len() >= 3),
            "seed {seed}"
        );
        assert_eq!(c.best, graded(both.iter().map(|s| s.1).collect(), 3, 500));
        assert_eq!(c.worst, graded(certain, 3, 500));
        assert_eq!(c.features.len(), both.len());

        // Anchors of either structure; a start is never its own anchor.
        let mut anchors = starts_near(&world, &session, "tower", [-300, 0], 600);
        anchors.extend(starts_near(&world, &session, "hut", [-300, 0], 600));
        let mut near = starts_near(&world, &session, "hut", [-300, 0], 800);
        near.extend(starts_near(&world, &session, "tower", [-300, 0], 800));
        let paired: Vec<u32> = near
            .iter()
            .filter_map(|(s, _)| {
                anchors
                    .iter()
                    .filter(|(a, _)| a.chunk != s.chunk || a.structures != s.structures)
                    .filter_map(|(a, _)| distance(xz(a), xz(s), 200))
                    .min()
            })
            .collect();
        assert_eq!(
            e.constraints[1].best,
            graded(paired.clone(), 1, 200),
            "seed {seed}"
        );
        counted += usize::from(both.len() >= 3);
    }
    assert!(counted > 0, "no seed had three starts of either");
}

#[test]
fn a_spots_list_needs_one_spawning_space_type() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let message = |text: &str| match world.search_query(text) {
        Err(Error::InvalidQuery { message, .. }) => message,
        other => panic!("{text}: {other:?}"),
    };
    assert_eq!(
        message("require cluster 2 hut | monument within 128 of one spot within 500 of 0,0"),
        "minecraft:hut | minecraft:monument's structures are of more than one type: a spot \
         needs one"
    );
    assert_eq!(
        message("require cluster 2 hut | tower within 128 of one spot within 500 of 0,0"),
        "minecraft:tower has no spawning space spyglass knows: spots are for swamp huts and \
         ocean monuments"
    );
    world
        .search_query("require cluster 2 hut within 128 of one spot within 500 of 0,0")
        .unwrap();
}

#[test]
fn queries_belong_to_their_world() {
    let (a, b) = (
        fixtures::structured_overworld(false),
        fixtures::structured_overworld(false),
    );
    let (wa, wb) = (
        World::open(a.path()).unwrap(),
        World::open(b.path()).unwrap(),
    );
    let query = wa.search_query("require hut within 10 of spawn").unwrap();
    let e = wb.session(0).unwrap().evaluate(&query, false).unwrap_err();
    assert!(matches!(e, Error::OtherWorld(_)), "{e}");
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn the_real_world_resolves_and_counts_like_structures_in() {
    let dir = spyglass_oracle::bundle_dir();
    let world = World::open_with_packs(
        dir,
        spyglass::Dimension::Overworld,
        &spyglass_oracle::packs(),
    )
    .unwrap();
    let spec = include_str!("../../../docs/specs/search.md");
    let example = spec
        .split("### Example\n\n```text\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap();
    let query = world.search_query(example).unwrap();
    let huts = world
        .search_query("require 2 minecraft:swamp_hut within 2000 of 300,-700")
        .unwrap();
    let mut seen = [0; 3];
    for seed in 0..20 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();
        assert_eq!(e.constraints.len(), 10);
        let e = session.evaluate(&huts, false).unwrap();
        let near = starts_near(&world, &session, "minecraft:swamp_hut", [300, -700], 2000);
        let certain = near.iter().filter(|(s, _)| s.certain).count();
        let c = &e.constraints[0];
        assert_eq!(
            c.outcome,
            outcome(near.len() >= 2, certain >= 2),
            "seed {seed}"
        );
        assert_eq!(c.best, graded(near.iter().map(|t| t.1).collect(), 2, 2000));
        seen[c.outcome as usize] += 1;
    }
    assert!(seen[1] > 0, "no seed possibly had two huts: {seen:?}");
}

/// The top `n` of `seeds` by `evaluate`, ranked as the spec says: score, then index.
fn brute_force(
    world: &World,
    query: &spyglass::SearchQuery,
    source: &SeedSource,
    indices: std::ops::Range<u64>,
    n: usize,
    certain: bool,
) -> Vec<(u64, i64, u64)> {
    let mut hits: Vec<(u64, i64, u64)> = indices
        .filter_map(|index| {
            let seed = match source {
                SeedSource::All => index.rotate_right(16) as i64,
                SeedSource::Range { first, .. } => first + index as i64,
                SeedSource::List(seeds) => seeds[index as usize],
            };
            let e = world.session(seed).unwrap().evaluate(query, false).unwrap();
            e.reported(certain).then(|| (index, seed, e.score(certain)))
        })
        .collect();
    hits.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    hits.truncate(n);
    hits
}

fn ranked(outcome: &SearchOutcome) -> Vec<(u64, i64, u64)> {
    outcome
        .hits
        .iter()
        .map(|h| (h.index, h.seed, h.score))
        .collect()
}

fn search(world: &World, query: &spyglass::SearchQuery, options: &SearchOptions) -> SearchOutcome {
    world
        .search(query, options, |_| ControlFlow::Continue(()))
        .unwrap()
}

const RANKED: &str = "require 2 tower within 400 of -200,0\n\
                      prefer 3 hut within 300 of -100,0 weight 2\n\
                      prefer cluster 2 hut within 150 of each other in -600,-300 to 0,300\n\
                      prefer no monument within 200 of 0,0";

#[test]
fn searches_rank_like_brute_force_on_any_thread_count() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world.search_query(RANKED).unwrap();
    let source = SeedSource::Range {
        first: -300,
        last: 300,
    };
    for certain in [false, true] {
        let expected = brute_force(&world, &query, &source, 10..560, 12, certain);
        assert!(expected.len() == 12, "too few hits: {expected:?}");
        for threads in [1, 2, 8] {
            let options = SearchOptions {
                source: source.clone(),
                from: 10,
                seeds: Some(550),
                top: 12,
                threads: Some(threads),
                certain,
                ..SearchOptions::default()
            };
            let outcome = search(&world, &query, &options);
            assert_eq!(
                ranked(&outcome),
                expected,
                "{threads} threads, certain {certain}"
            );
            assert_eq!(outcome.progress.evaluated, 550);
            assert_eq!(outcome.progress.next, Some(560));
            for hit in &outcome.hits {
                assert!(hit.evaluation.reported(certain));
                assert_eq!(hit.evaluation.score(certain), hit.score);
            }
        }
    }
}

#[test]
fn a_range_searched_in_two_parts_ranks_the_same() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world.search_query(RANKED).unwrap();
    let source = SeedSource::List((0..400).map(|i| i * 1_000_003 - 7).collect());
    let options = |from, seeds| SearchOptions {
        source: source.clone(),
        from,
        seeds,
        top: 8,
        ..SearchOptions::default()
    };
    let whole = search(&world, &query, &options(0, None));
    assert_eq!(whole.progress.next, None);
    let first = search(&world, &query, &options(0, Some(150)));
    let second = search(&world, &query, &options(first.progress.next.unwrap(), None));
    let mut merged: Vec<(u64, i64, u64)> =
        ranked(&first).into_iter().chain(ranked(&second)).collect();
    merged.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    merged.truncate(8);
    assert_eq!(merged, ranked(&whole));
}

#[test]
fn searching_every_seed_uses_the_prefilter() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world
        .search_query("require 3 hut within 150 of 40,-30\nprefer 2 tower within 300 of 0,0")
        .unwrap();
    // Two lower-48 values, 1,500 seeds each, from the middle of their groups.
    for lower in [0_u64, 7] {
        let from = (lower << 16) + 20_000;
        let options = SearchOptions {
            from,
            seeds: Some(1500),
            top: 5,
            ..SearchOptions::default()
        };
        let outcome = search(&world, &query, &options);
        let expected = brute_force(
            &world,
            &query,
            &SeedSource::All,
            from..from + 1500,
            5,
            false,
        );
        assert_eq!(ranked(&outcome), expected, "lower 48 bits {lower}");
        let p = &outcome.progress;
        assert_eq!(p.prefiltered + p.checked, 1500);
        // One prefilter answer covers all of them.
        assert!(p.prefiltered == 0 || p.prefiltered == 1500, "{p:?}");
    }
}

#[test]
fn progress_reports_and_can_stop() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world.search_query(RANKED).unwrap();
    let options = SearchOptions {
        source: SeedSource::Range {
            first: 0,
            last: 1_000_000,
        },
        top: 3,
        threads: Some(1),
        ..SearchOptions::default()
    };
    let mut rounds = 0;
    let outcome = world
        .search(&query, &options, |p| {
            rounds += 1;
            assert!(p.top.len() <= 3);
            assert_eq!(p.prefiltered + p.checked, p.evaluated);
            if rounds == 2 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
    assert_eq!(rounds, 2);
    let next = outcome.progress.next.unwrap();
    // The same count again gives the same hits.
    let again = search(
        &world,
        &query,
        &SearchOptions {
            seeds: Some(next),
            ..options
        },
    );
    assert_eq!(ranked(&again), ranked(&outcome));
}

#[test]
fn a_stop_still_evaluates_the_best_unless_asked_again() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    let query = world.search_query(RANKED).unwrap();
    let options = |stop: Stop| SearchOptions {
        source: SeedSource::Range {
            first: 0,
            last: 1_000_000,
        },
        top: 3,
        threads: Some(2),
        stop,
        ..SearchOptions::default()
    };
    // Stopped once, from another thread mid-search: the best seeds so far are evaluated.
    let stop = Stop::new();
    let outcome = world
        .search(&query, &options(stop.clone()), |p| {
            if p.reported >= 3 {
                stop.stop();
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    assert!(outcome.progress.next.is_some());
    assert!(!outcome.partial);
    assert_eq!(outcome.hits.len(), outcome.progress.top.len());
    // Stopped twice: what's left of the evaluation is skipped, and the outcome says so.
    let stop = Stop::new();
    let outcome = world
        .search(&query, &options(stop.clone()), |p| {
            if p.reported >= 3 {
                stop.stop_now();
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    assert!(outcome.partial);
    assert!(outcome.hits.len() < outcome.progress.top.len());
}

/// The largest group of `boxes` that a spot in `column` has every block of within `radius`,
/// from every subset.
fn largest_spot_subset(
    boxes: &[spyglass_structure::BoundingBox],
    radius: u32,
    column: impl Fn(i32) -> Option<[i32; 2]> + Copy,
    heights: bool,
) -> usize {
    assert!(boxes.len() < 16, "{} boxes", boxes.len());
    (1_u32..1 << boxes.len())
        .filter(|mask| {
            let members: Vec<_> = (0..boxes.len())
                .filter(|i| mask >> i & 1 == 1)
                .map(|i| boxes[i])
                .collect();
            if heights {
                spyglass_search::smallest_spot(&members, radius, column).is_some()
            } else {
                spyglass_search::smallest_spot_horizontal(&members, radius, column).is_some()
            }
        })
        .map(u32::count_ones)
        .max()
        .unwrap_or(0) as usize
}

#[test]
fn spots_group_spawning_spaces() {
    let fixture = fixtures::structured_overworld(false);
    let world = World::open(fixture.path()).unwrap();
    // A disc around (100, -50) of radius 150: z from -50 - h to -50 + h at x.
    let column = |x: i32| {
        let left = 150_i64.pow(2) - (i64::from(x) - 100).pow(2);
        let half = u64::try_from(left).ok()?.isqrt() as i32;
        Some([-50 - half, -50 + half])
    };
    let query = world
        .search_query(
            "prefer cluster 3 hut within 80 of one spot within 150 of 100,-50\n\
             prefer cluster 2 monument within 64 of one spot within 150 of 100,-50",
        )
        .unwrap();
    let mut seen = [[0; 4]; 2];
    for seed in 0..40 {
        let session = world.session(seed).unwrap();
        let e = session.evaluate(&query, false).unwrap();
        for (k, (name, radius, cap, size)) in
            [("hut", 80, 3, [7, 9]), ("monument", 64, 2, [58, 58])]
                .into_iter()
                .enumerate()
        {
            // Every start whose box can reach a spot in the disc.
            let reach = 150 + radius as i32 + 64;
            let starts = starts_in(
                &world,
                &session,
                name,
                [100 - reach, -50 - reach],
                [100 + reach, -50 + reach],
            );
            let boxes: Vec<_> = starts
                .iter()
                .map(|s| {
                    let [x, z] = s.chunk.map(|c| c * 16);
                    if name == "hut" {
                        spyglass_structure::ScatteredPiece::new(seed, s.chunk, [7, 7, 9]).bounds
                    } else {
                        spyglass_structure::BoundingBox {
                            min: [x - 29, 39, z - 29],
                            max: [x - 29 + 57, 61, z - 29 + 57],
                        }
                    }
                })
                .collect();
            for b in &boxes {
                let across = [0, 2].map(|i| b.max[i] - b.min[i] + 1);
                assert!(across == size || across == [size[1], size[0]], "{across:?}");
            }
            let best = largest_spot_subset(&boxes, radius, column, false).min(cap);
            // Huts' heights are never known without terrain; monuments' always are.
            let certain: Vec<_> = (0..starts.len())
                .filter(|&i| starts[i].certain && name == "monument")
                .map(|i| boxes[i])
                .collect();
            let worst = largest_spot_subset(&certain, radius, column, true).min(cap);
            let c = &e.constraints[k];
            let share = |n: usize| 1000 * n as u32 / cap as u32;
            assert_eq!(
                (c.best, c.worst),
                (share(best), share(worst)),
                "seed {seed}, {name}"
            );
            assert_eq!(
                c.outcome,
                outcome(best == cap, worst == cap),
                "seed {seed}, {name}"
            );
            seen[k][best.min(3)] += 1;
            // The spot first, then the group's starts.
            match c.features.first() {
                None => assert_eq!(best, 0),
                Some(Feature::Spot(spot)) => {
                    let members = c.features.len() - 1;
                    assert_eq!(members, if worst == cap { worst } else { best });
                    let [x, z] = spot.position;
                    assert!(column(x).is_some_and(|[lo, hi]| lo <= z && z <= hi));
                    assert_eq!(spot.y.is_some(), worst == cap);
                    let limit = u64::from(radius).pow(2);
                    assert!(spot.farthest_sqr <= limit);
                    for f in &c.features[1..] {
                        assert!(matches!(f, Feature::Structure(_)), "{f:?}");
                    }
                }
                Some(other) => panic!("{other:?}"),
            }
        }
    }
    // Hut groups of several sizes, so the comparison means something. The fixture is all
    // plains, so no monument passes its ocean check: the three-dimensional worst case is
    // `spyglass_search`'s to test.
    assert!(seen[0].iter().filter(|&&n| n > 0).count() >= 3, "{seen:?}");
    assert_eq!(seen[1][0], 40, "{seen:?}");
}
