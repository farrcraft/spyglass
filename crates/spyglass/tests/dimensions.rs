//! Opening each of the Default preset's dimensions through the public API (ADR 0023). The
//! answers themselves are checked against the game by the lower crates' golden tests.
//!
//! Needs a bundle: run with `cargo test --release -p spyglass --test dimensions -- --ignored`.

use spyglass::{Dimension, World};

fn bundle() -> std::path::PathBuf {
    spyglass_oracle::bundle_dir()
}

#[test]
fn dimensions_have_ids() {
    for d in Dimension::ALL {
        assert_eq!(Dimension::from_id(d.id()), Some(d));
    }
    assert_eq!(Dimension::from_id("the_nether"), Some(Dimension::Nether));
    assert_eq!(Dimension::from_id("minecraft:nether"), None);
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn each_dimension_opens() {
    let nether =
        World::open_with_packs(bundle(), Dimension::Nether, &spyglass_oracle::packs()).unwrap();
    assert_eq!(nether.dimension(), "minecraft:the_nether");
    assert_eq!(nether.coordinate_scale(), 8.0);
    assert_eq!(nether.biomes().len(), 5);
    assert!(nether.structures().any(|s| s == "minecraft:fortress"));
    // Fortresses and bastions share one set; every structure has a set.
    assert_eq!(
        nether.structure_set("minecraft:fortress"),
        Some("minecraft:nether_complexes")
    );
    assert_eq!(
        nether.structure_set("minecraft:bastion_remnant"),
        Some("minecraft:nether_complexes")
    );
    assert!(
        nether
            .structures()
            .all(|s| nether.structure_set(s).is_some())
    );
    assert_eq!(nether.structure_set("minecraft:no_such_thing"), None);
    // The sets are every dimension's, but only the Nether's can generate there.
    assert!(nether.structure_generates("minecraft:fortress"));
    assert!(!nether.structure_generates("minecraft:village_plains"));
    assert!(!nether.structure_generates("minecraft:no_such_thing"));
    let end = World::open_with_packs(bundle(), Dimension::End, &spyglass_oracle::packs()).unwrap();
    assert_eq!(end.dimension_kind(), Dimension::End);
    assert_eq!(end.coordinate_scale(), 1.0);
    assert_eq!(
        end.biomes(),
        [
            "minecraft:the_end",
            "minecraft:end_highlands",
            "minecraft:end_midlands",
            "minecraft:small_end_islands",
            "minecraft:end_barrens",
        ]
    );
    // The main island is the_end for every seed; the Nether has no spawn targets, so its spawn
    // origin is chunk 0, 0.
    let session = end.session(12_345).unwrap();
    assert_eq!(session.biome_at([100, 64, -200]).biome, "minecraft:the_end");
    let origin = nether.session(1).unwrap().spawn_origin();
    assert_eq!(origin.chunk, [0, 0]);
    assert_eq!(origin.position, None);
    // Terrain binds with legacy randomness: the Nether's surface height is its solid ceiling,
    // one above the noise range's top block (127); the End's void has no blocks.
    let height = |w: &World, at| {
        w.session(0)
            .unwrap()
            .height_at(at, spyglass::Heightmap::WorldSurfaceWg)
    };
    assert_eq!(height(&nether, [0, 0]), 128);
    assert_eq!(height(&end, [5000, 5000]), 0);
    let overworld =
        World::open_with_packs(bundle(), Dimension::Overworld, &spyglass_oracle::packs()).unwrap();
    assert_eq!(overworld.dimension_kind(), Dimension::Overworld);
    assert_eq!(overworld.coordinate_scale(), 1.0);
    // The End's biomes are the same at every height; the others' aren't.
    assert!(!end.biomes_vary_with_height());
    assert!(nether.biomes_vary_with_height() && overworld.biomes_vary_with_height());
    let session = end.session(12_345).unwrap();
    for y in [0, 64, 200] {
        assert_eq!(
            session.biome_at([1500, y, 300]).biome,
            session.biome_at([1500, 64, 300]).biome
        );
    }
}

#[test]
#[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
fn a_game_spans_the_dimensions() {
    let game = spyglass::Game::open_with_packs(bundle(), &spyglass_oracle::packs()).unwrap();
    assert_eq!(
        game.version(),
        spyglass_oracle::base_version(&spyglass_oracle::version())
    );
    let (o, n) = (Dimension::Overworld, Dimension::Nether);
    assert_eq!(game.convert([-1001, 800], o, n).unwrap(), [-126, 100]);
    assert!(game.convert([0, 0], o, Dimension::End).is_err());
    let session = game.session(spyglass::parse_seed("spyglass").unwrap());
    for d in Dimension::ALL {
        assert_eq!(session.dimension(d).unwrap().world().dimension_kind(), d);
    }
    // Every dimension draws biomes and structures; the Nether has no terrain layers, and only
    // the Overworld has slime chunks and the spawn.
    let nether = game.world(n).unwrap();
    let area = spyglass::MapArea::centred_on([0, 0], [64, 64], 16, 64).unwrap();
    let layers = spyglass::Layers {
        structures: vec![nether.structure_query("minecraft:fortress").unwrap()],
        ..spyglass::Layers::default()
    };
    assert!(session.dimension(n).unwrap().render(&area, &layers).is_ok());
    let relief = spyglass::Layers {
        relief: true,
        ..spyglass::Layers::default()
    };
    assert!(relief.check(nether).is_err());
    assert!(relief.check(game.world(Dimension::End).unwrap()).is_ok());
    assert!(relief.check(game.world(o).unwrap()).is_ok());
}
