//! Small hand-written bundles for tests that need no game data (ADR 0008).
//!
//! [`overworld`] is a whole dimension the public API can open: the Default preset, a parameter
//! list of plains and desert, and a noise router whose temperature is a gradient along x, so the
//! biome is plains west of x = 0 and desert east of it, the same for every seed. The gradient is
//! never exactly 0 at a block, so no cell is tied between the two. [`structured_overworld`] adds
//! structure sets.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use spyglass_data::bundle::{Bundle, FORMAT, MANIFEST, Manifest, sha1_hex_of};
use tempfile::TempDir;

/// A bundle in its own temporary bundles folder, deleted when dropped: the bundle is
/// `<folder>/test`, and nothing else is in the folder.
pub struct TestBundle {
    /// The bundles folder, deleted on drop.
    root: TempDir,
}

impl TestBundle {
    /// A bundle of `files`, `(path in the bundle, JSON)`, with a manifest listing them.
    pub fn new(files: &[(String, Value)]) -> Self {
        let root = tempfile::tempdir().expect("a temporary folder");
        let dir = root.path().join("test");
        let mut listed = BTreeMap::new();
        for (path, value) in files {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().expect("a parent")).expect("create folders");
            let text = value.to_string();
            fs::write(&file, &text).expect("write a bundle file");
            listed.insert(path.clone(), sha1_hex_of(text.as_bytes()));
        }
        let manifest = Manifest {
            format: FORMAT,
            version: "test".into(),
            // 26.3's, the version the synthetic files are shaped like, so every behavior switch
            // is off (spyglass_data::versions).
            data_version: 5023,
            kind: None,
            jar_sha1: String::new(),
            java_version: String::new(),
            extractor: String::new(),
            // 26.3's, so packs made for it apply.
            pack_format: Some(spyglass_data::pack::PackFormat {
                major: 121,
                minor: 0,
            }),
            files: listed,
        };
        let text = serde_json::to_string_pretty(&manifest).expect("a manifest serializes");
        fs::write(dir.join(MANIFEST), text).expect("write the manifest");
        TestBundle { root }
    }

    /// The bundle's folder.
    pub fn path(&self) -> PathBuf {
        self.root.path().join("test")
    }

    /// The bundles folder holding it and nothing else.
    pub fn bundles(&self) -> &Path {
        self.root.path()
    }

    /// The bundle, opened.
    pub fn open(&self) -> Bundle {
        Bundle::open(self.path()).expect("a valid test bundle")
    }
}

/// `data/minecraft/<registry>/<path>.json`.
pub fn resource(registry: &str, path: &str, value: Value) -> (String, Value) {
    (format!("data/minecraft/{registry}/{path}.json"), value)
}

/// A biome parameter point: every parameter `0` except `temperature`.
fn point(biome: &str, temperature: f64) -> Value {
    json!({"biome": biome, "parameters": {
        "temperature": temperature, "humidity": 0.0, "continentalness": 0.0,
        "erosion": 0.0, "depth": 0.0, "weirdness": 0.0, "offset": 0.0}})
}

/// The fixture Overworld, plus `extra` files (structure sets, structures, tags). With `tie`, a
/// third biome, `minecraft:forest`, has exactly plains' parameters, so every plains cell is a
/// tie between the two.
pub fn overworld(extra: &[(String, Value)], tie: bool) -> TestBundle {
    TestBundle::new(&overworld_files(extra, tie, false))
}

/// The fixture Overworld and a fixture Nether: one biome, `minecraft:nether_wastes`, solid
/// below y 64 of a 128-block level, with the Nether's coordinate scale (8) and a ceiling. The
/// Default preset has no End.
pub fn overworld_and_nether() -> TestBundle {
    TestBundle::new(&overworld_files(&[], false, true))
}

/// The Default preset's Nether generator, as [`overworld_and_nether`] has it.
pub fn nether_generator() -> Value {
    json!({"type": "minecraft:noise", "settings": "minecraft:nether",
        "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:nether"}})
}

/// [`overworld`]'s files, with [`overworld_and_nether`]'s Nether if `nether`.
fn overworld_files(extra: &[(String, Value)], tie: bool, nether: bool) -> Vec<(String, Value)> {
    let mut points = vec![
        point("minecraft:plains", -0.5),
        point("minecraft:desert", 0.5),
    ];
    if tie {
        points.push(point("minecraft:forest", -0.5));
    }
    let constant = |v: f64| json!({"type": "minecraft:constant", "value": v});
    let mut dimensions = json!({"minecraft:overworld": {"type": "minecraft:overworld",
        "generator": {"type": "minecraft:noise", "settings": "minecraft:overworld",
            "biome_source": {"type": "minecraft:multi_noise",
                "preset": "minecraft:overworld"}}}});
    if nether {
        dimensions["minecraft:the_nether"] =
            json!({"type": "minecraft:the_nether", "generator": nether_generator()});
    }
    let mut files = vec![
        resource(
            "worldgen/world_preset",
            "normal",
            json!({ "dimensions": dimensions }),
        ),
        resource(
            "worldgen/multi_noise_biome_source_parameter_list",
            "overworld",
            json!({"preset": "minecraft:overworld"}),
        ),
        (
            "reports/biome_parameters/minecraft/overworld.json".to_string(),
            json!({ "biomes": points }),
        ),
        resource(
            "dimension_type",
            "overworld",
            json!({"min_y": -64, "height": 384}),
        ),
        resource("worldgen/density_function", "zero", json!(0.0)),
        resource(
            "tags/block",
            "blocks_motion_in_heightmap",
            json!({"values": ["minecraft:stone"]}),
        ),
        resource(
            "worldgen/noise_settings",
            "overworld",
            json!({
                "sea_level": 63,
                "noise": {"min_y": -64, "height": 384},
                "default_block": "minecraft:stone",
                "default_fluid": "minecraft:water",
                // Sand on the seabed's top block, stone down to y 0, deepslate below.
                "material_rule": {"type": "minecraft:sequence", "sequence": [
                    {"type": "minecraft:condition",
                        "if_true": {"type": "minecraft:stone_depth", "offset": 0,
                            "add_surface_depth": false, "secondary_depth_range": 0,
                            "surface_type": "floor"},
                        "then_run": {"type": "minecraft:block",
                            "result_state": {"Name": "minecraft:sand"}}},
                    {"type": "minecraft:condition",
                        "if_true": {"type": "minecraft:y_above", "anchor": {"absolute": 0},
                            "surface_depth_multiplier": 0, "add_stone_depth": false},
                        "then_run": {"type": "minecraft:block",
                            "result_state": {"Name": "minecraft:stone"}}},
                    {"type": "minecraft:block", "result_state": {"Name": "minecraft:deepslate"}}
                ]},
                "noise_router": {
                    "chunk_surface_level": 50.0,
                    // A flat seabed: stone below y 50, then water to the sea level.
                    "final_density": {"type": "minecraft:gradient", "axis": "y",
                        "from_coordinate": 0, "from_value": 1.0,
                        "to_coordinate": 100, "to_value": -1.0},
                    "temperature": {"type": "minecraft:gradient", "axis": "x",
                        "from_coordinate": -1000, "from_value": -1.0,
                        "to_coordinate": 1001, "to_value": 1.0},
                    "vegetation": constant(0.0),
                    "continents": constant(0.0),
                    "erosion": "minecraft:zero",
                    "depth": 0.0,
                    "ridges": 0.0
                },
                "spawn_target": [{"minecraft:zero": [-1.0, 1.0]}]
            }),
        ),
    ];
    for biome in ["plains", "desert", "forest", "nether_wastes"] {
        files.push(resource(
            "worldgen/biome",
            biome,
            json!({"temperature": 0.8}),
        ));
    }
    // The noises the material rule's system samples itself.
    for noise in [
        "clay_bands_offset",
        "surface",
        "surface_secondary",
        "badlands_pillar",
        "badlands_pillar_roof",
        "badlands_surface",
        "iceberg_pillar",
        "iceberg_pillar_roof",
        "iceberg_surface",
    ] {
        files.push(resource(
            "worldgen/noise",
            noise,
            json!({"base_amplitude": 1.0, "base_octave": -4, "octave_count": 2}),
        ));
    }
    if nether {
        files.extend([
            resource(
                "worldgen/multi_noise_biome_source_parameter_list",
                "nether",
                json!({"preset": "minecraft:nether"}),
            ),
            (
                "reports/biome_parameters/minecraft/nether.json".to_string(),
                json!({ "biomes": [point("minecraft:nether_wastes", 0.0)] }),
            ),
            resource(
                "dimension_type",
                "the_nether",
                json!({"min_y": 0, "height": 256, "coordinate_scale": 8.0, "has_ceiling": true}),
            ),
            resource(
                "worldgen/noise_settings",
                "nether",
                json!({
                    "sea_level": 32,
                    "noise": {"min_y": 0, "height": 128},
                    "default_block": "minecraft:stone",
                    "default_fluid": "minecraft:lava",
                    "noise_router": {
                        "final_density": {"type": "minecraft:gradient", "axis": "y",
                            "from_coordinate": 0, "from_value": 1.0,
                            "to_coordinate": 128, "to_value": -1.0},
                        "temperature": constant(0.0),
                        "vegetation": constant(0.0),
                        "continents": constant(0.0),
                        "erosion": constant(0.0),
                        "depth": 0.0,
                        "ridges": 0.0
                    },
                    "spawn_target": []
                }),
            ),
        ]);
    }
    files.extend(extra.iter().cloned());
    files
}

/// A random-spread structure set of one structure, with salt 12345.
pub fn random_spread_set(
    name: &str,
    spacing: i32,
    separation: i32,
    structure: &str,
) -> (String, Value) {
    resource(
        "worldgen/structure_set",
        name,
        json!({"placement": {"type": "minecraft:random_spread", "salt": 12345,
                "spacing": spacing, "separation": separation},
            "structures": [{"structure": structure, "weight": 1}]}),
    )
}

/// A structure of type `kind` (e.g. `minecraft:swamp_hut`) whose biome check is `biomes`.
pub fn structure(name: &str, kind: &str, biomes: &str) -> (String, Value) {
    resource(
        "worldgen/structure",
        name,
        json!({"type": kind, "biomes": biomes, "step": "surface_structures"}),
    )
}

/// `structure` with a monster spawn override over `bounding_box` (`piece` or `full`), as the
/// game's swamp huts and ocean monuments have.
pub fn spawning((path, mut json): (String, Value), bounding_box: &str) -> (String, Value) {
    json["spawn_overrides"] = json!({"monster": {"bounding_box": bounding_box, "spawns": []}});
    (path, json)
}

/// [`overworld`] with structures chosen to exercise each kind of answer: towers check their
/// biome at a point, so they're certain in plains; huts need terrain, so they're only ever
/// candidates; monuments check an area; keeps are on concentric rings. Huts and monuments have
/// their game's monster spawn overrides. Each random-spread set
/// has spacing 8 and separation 2. Tags: `#minecraft:everything` (towers, and
/// `#minecraft:towers_too`) and `#minecraft:towers_too` (towers and huts). With `tie`, plains
/// cells are tied with forest, as in [`overworld`].
pub fn structured_overworld(tie: bool) -> TestBundle {
    overworld(&structured_files(), tie)
}

/// [`structured_overworld`]'s structures, and [`overworld_and_nether`]'s Nether with forts:
/// certain in `minecraft:nether_wastes`, random spread with spacing 4 and separation 1. Tag
/// `#minecraft:mixed` names huts and forts, so the Overworld and the Nether each place some.
pub fn structured_overworld_and_nether() -> TestBundle {
    let mut files = structured_files();
    files.extend([
        resource(
            "worldgen/structure_set",
            "forts",
            json!({"placement": {"type": "minecraft:random_spread", "salt": 54321,
                    "spacing": 4, "separation": 1},
                "structures": [{"structure": "minecraft:fort", "weight": 1}]}),
        ),
        structure("fort", "minecraft:stronghold", "minecraft:nether_wastes"),
        resource(
            "tags/worldgen/structure",
            "mixed",
            json!({"values": ["minecraft:hut", "minecraft:fort"]}),
        ),
    ]);
    TestBundle::new(&overworld_files(&files, false, true))
}

/// [`structured_overworld`]'s structure files.
fn structured_files() -> Vec<(String, Value)> {
    vec![
        random_spread_set("towers", 8, 2, "minecraft:tower"),
        structure("tower", "minecraft:stronghold", "minecraft:plains"),
        random_spread_set("huts", 8, 2, "minecraft:hut"),
        spawning(
            structure("hut", "minecraft:swamp_hut", "minecraft:plains"),
            "piece",
        ),
        random_spread_set("monuments", 8, 2, "minecraft:monument"),
        spawning(
            structure("monument", "minecraft:ocean_monument", "minecraft:plains"),
            "full",
        ),
        resource(
            "worldgen/structure_set",
            "rings",
            json!({"placement": {"type": "minecraft:concentric_rings", "salt": 0,
                        "distance": 4, "spread": 3, "count": 6,
                        "preferred_biomes": "minecraft:plains"},
                    "structures": [{"structure": "minecraft:keep", "weight": 1}]}),
        ),
        structure("keep", "minecraft:stronghold", "minecraft:plains"),
        resource(
            "tags/worldgen/structure",
            "everything",
            json!({"values": ["minecraft:tower", "#minecraft:towers_too"]}),
        ),
        resource(
            "tags/worldgen/structure",
            "towers_too",
            json!({"values": ["minecraft:tower", "minecraft:hut"]}),
        ),
    ]
}
