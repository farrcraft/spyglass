//! `cargo xtask oracle-test`: the ignored tests that compare spyglass with the game, in a release
//! build, each run only when its local inputs exist (ADR 0008), once per game version with a
//! bundle. See docs/specs/oracle.md.

use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::{command, repo_root};

/// The environment variable that tells the tests which game version to check
/// (`spyglass_oracle::VERSION_VAR`).
const VERSION_VAR: &str = "SPYGLASS_ORACLE_VERSION";

/// What a test reads: a bundle, or one of the oracle's outputs under `oracle-out/<version>/`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// A bundle, extracted or a merged test pack's.
    Bundle,
    /// A bundle extracted into `bundles/`, which the front ends find by version; not a merged
    /// test pack's.
    Extracted,
    /// The probe files.
    Probe,
    /// The biome grids.
    Biomes,
    /// The structure files.
    Structures,
    /// The spawn files.
    Spawn,
    /// The `/locate` answers.
    Locate,
    /// The height files.
    Heights,
    /// The block files with carvers.
    Blocks,
    /// The block files without carvers, under `oracle-out/<version>+no-carvers/`.
    BlocksNoCarvers,
    /// The feature files.
    Features,
    /// The Overworld feature file of `oracle::DUNGEON_SEED`, which a test needs in particular.
    DungeonSeed,
    /// The container files.
    Containers,
    /// The loot files.
    Loot,
    /// The flower files.
    Flowers,
    /// The portal file.
    Portals,
    /// Not a file: marks the bundle-only tests of feature searches, which run in their own CI
    /// unit because they're long (26.2's take most of half an hour). Present with the bundle.
    FeatureSearch,
    /// Not a file: marks the bundle-only tests of loot searches, as [`Input::FeatureSearch`]
    /// does feature searches'.
    LootSearch,
}

impl Input {
    /// Whether `version` has it.
    fn exists(self, root: &Path, version: &str) -> bool {
        let sub = match self {
            Input::Extracted => {
                return root
                    .join("bundles")
                    .join(version)
                    .join("bundle.json")
                    .is_file();
            }
            Input::Bundle | Input::FeatureSearch | Input::LootSearch => {
                return has_bundle(root, version);
            }
            Input::Probe => "probe",
            Input::Biomes => "biomes",
            Input::Structures => "structures",
            Input::Spawn => "spawn",
            Input::Locate => "locate",
            Input::Heights => "heights",
            Input::Blocks => "blocks",
            Input::Features => "features",
            Input::Containers => "containers",
            Input::Loot => "loot",
            Input::Flowers => "flowers",
            Input::Portals => "portals",
            Input::DungeonSeed => {
                return root
                    .join("oracle-out")
                    .join(version)
                    .join("features")
                    .join("overworld")
                    .join(format!("{}.json", crate::oracle::DUNGEON_SEED))
                    .is_file();
            }
            Input::BlocksNoCarvers => {
                return root
                    .join("oracle-out")
                    .join(format!("{version}+no-carvers"))
                    .join("blocks")
                    .is_dir();
            }
        };
        root.join("oracle-out").join(version).join(sub).is_dir()
    }

    /// The command that makes it.
    fn how(self) -> &'static str {
        match self {
            Input::Bundle | Input::Extracted | Input::FeatureSearch | Input::LootSearch => {
                "cargo run -p spyglass-extract"
            }
            Input::Probe => "cargo xtask oracle probe",
            Input::Biomes => "cargo xtask oracle golden",
            Input::Structures => "cargo xtask oracle structures",
            Input::Spawn => "cargo xtask oracle spawn",
            Input::Locate => "cargo xtask oracle locate",
            Input::Heights => "cargo xtask oracle heights",
            Input::Blocks | Input::BlocksNoCarvers => "cargo xtask oracle blocks",
            Input::Features | Input::DungeonSeed => "cargo xtask oracle features",
            Input::Containers => "cargo xtask oracle containers",
            Input::Loot => "cargo xtask oracle loot",
            Input::Flowers => "cargo xtask oracle flowers",
            Input::Portals => "cargo xtask oracle portals",
        }
    }
}

/// Which tests to run, by their inputs.
pub(crate) type Keep<'a> = &'a dyn Fn(&[Input]) -> bool;

/// Every ignored test that checks against the game or a bundle: package, test name, inputs.
/// Tests that read this machine's saves or download the server jar aren't here.
pub(crate) const TESTS: &[(&str, &str, &[Input])] = &[
    (
        "spyglass-rng",
        "every_random_source_value_matches_the_game",
        &[Input::Probe],
    ),
    (
        "spyglass-noise",
        "every_noise_sample_matches_the_game",
        &[Input::Probe, Input::Bundle],
    ),
    (
        "spyglass-density",
        "every_density_value_matches_the_game",
        &[Input::Probe, Input::Bundle],
    ),
    (
        "spyglass-density",
        "every_bundled_density_function_loads",
        &[Input::Bundle],
    ),
    (
        "spyglass-density",
        "the_program_matches_the_functions",
        &[Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "every_aquifer_block_matches_the_game",
        &[Input::Probe, Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "surface_levels_over_a_volume_are_their_points",
        &[Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "a_column_in_parts_is_the_column",
        &[Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "every_height_matches_the_game",
        &[Input::Heights, Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "chunks_without_carvers_have_the_columns_air_and_fluids",
        &[Input::BlocksNoCarvers, Input::Bundle],
    ),
    (
        "spyglass-blocks",
        "chunks_without_carvers_match_the_game",
        &[Input::BlocksNoCarvers, Input::Bundle],
    ),
    (
        "spyglass-blocks",
        "chunks_with_carvers_match_the_game",
        &[Input::Blocks, Input::Bundle],
    ),
    (
        "spyglass-blocks",
        "probes_and_veins_are_the_chunks",
        &[Input::Bundle],
    ),
    (
        "spyglass-blocks",
        "carvings_hold_every_carved_block",
        &[Input::Bundle],
    ),
    (
        "spyglass-feature",
        "every_dimension_sorts",
        &[Input::Bundle],
    ),
    (
        "spyglass-feature",
        "tries_match_the_game",
        &[Input::Features, Input::Bundle],
    ),
    (
        "spyglass-feature",
        "placing_matches_the_game",
        &[Input::Features, Input::Bundle],
    ),
    (
        "spyglass-feature",
        "biomes_have_their_bone_meal_features",
        &[Input::Bundle],
    ),
    (
        "spyglass-feature",
        "odds_sum_to_one_everywhere",
        &[Input::Bundle],
    ),
    (
        "spyglass-feature",
        "odds_match_the_states_drawn",
        &[Input::Bundle],
    ),
    (
        "spyglass-feature",
        "flower_providers_match_the_game",
        &[Input::Flowers, Input::Bundle],
    ),
    (
        "spyglass",
        "best_heights_agree_with_the_map",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "flowers_through_the_api_are_the_game_s",
        &[Input::Flowers, Input::Bundle],
    ),
    (
        "spyglass",
        "portal_links_match_the_game",
        &[Input::Portals, Input::Bundle],
    ),
    (
        "spyglass-feature",
        "structure_containers_match_the_game",
        &[Input::Containers, Input::Bundle],
    ),
    (
        "spyglass-feature",
        "container_contents_match_the_game",
        &[Input::Containers, Input::Bundle],
    ),
    (
        "spyglass-structure",
        "map_targets_match_the_game",
        &[Input::Locate, Input::Bundle],
    ),
    (
        "spyglass-loot",
        "every_container_table_loads_and_fills",
        &[Input::Bundle],
    ),
    (
        "spyglass-loot",
        "every_fill_matches_the_game",
        &[Input::Loot, Input::Bundle],
    ),
    (
        "spyglass",
        "blocks_through_the_api_are_the_game_s",
        &[Input::Blocks, Input::BlocksNoCarvers, Input::Bundle],
    ),
    (
        "spyglass-terrain",
        "carvers_only_carve",
        &[Input::Blocks, Input::BlocksNoCarvers],
    ),
    (
        "spyglass-oracle",
        "tests::golden_files_round_trip",
        &[Input::Biomes],
    ),
    (
        "spyglass-biome",
        "every_golden_cell_matches_the_game",
        &[Input::Biomes, Input::Bundle],
    ),
    (
        "spyglass-biome",
        "tree_equals_brute_force_on_probed_climates",
        &[Input::Probe, Input::Bundle],
    ),
    (
        "spyglass-biome",
        "region_fill_equals_point_lookups",
        &[Input::Bundle],
    ),
    (
        "spyglass-biome",
        "grid_equals_point_lookups",
        &[Input::Bundle],
    ),
    (
        "spyglass-biome",
        "spawn_origin_matches_the_game",
        &[Input::Spawn, Input::Bundle],
    ),
    (
        "spyglass-structure",
        "loads_every_overworld_structure_set",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "computes_stronghold_rings",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "rings_settle_the_same_on_any_number_of_threads",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "selects_starts_near_the_origin",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "seed_placements_decide_random_spread_from_48_bits",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "ring_chunks_in_a_box_settle_only_what_they_need",
        &[Input::Bundle],
    ),
    (
        "spyglass-structure",
        "structures_match_the_oracle",
        &[Input::Structures, Input::Bundle],
    ),
    (
        "spyglass-structure",
        "structures_with_terrain_match_the_oracle",
        &[Input::Structures, Input::Bundle],
    ),
    (
        "spyglass",
        "locate_agrees_with_the_game",
        &[Input::Locate, Input::Bundle],
    ),
    (
        "spyglass",
        "layouts_agree_with_the_game",
        &[Input::Structures, Input::Bundle],
    ),
    (
        "spyglass",
        "the_real_world_renders_the_same_in_tiles",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "the_real_world_resolves_and_counts_like_structures_in",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "search::tests::the_fast_path_agrees_with_evaluate_on_the_real_world",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "search::tests::the_fast_path_agrees_across_dimensions_on_the_real_game",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "presets_agree_with_the_library_on_real_data",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "features_in_are_the_game_s",
        &[Input::Features, Input::Bundle],
    ),
    (
        "spyglass",
        "features::tests::features_are_the_same_on_any_number_of_threads",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "containers_in_are_the_game_s",
        &[Input::Containers, Input::Bundle],
    ),
    (
        "spyglass",
        "loot::tests::containers_are_the_same_on_any_number_of_threads",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "loot::tests::swamp_huts_settle_where_the_game_does",
        &[Input::Containers, Input::Bundle],
    ),
    (
        "spyglass",
        "search::tests::a_confirmed_quad_settles_its_huts",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "search::tests::walking_finds_what_trying_every_group_does_on_the_real_world",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "item_queries_resolve_ids_tags_and_enchantments",
        &[Input::Bundle],
    ),
    (
        "spyglass",
        "two_dungeon_seeds_are_the_game_s",
        &[Input::Features, Input::DungeonSeed, Input::Bundle],
    ),
    (
        "spyglass",
        "feature_constraints_count_features_in",
        &[Input::FeatureSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "the_fast_path_agrees_with_evaluate_for_features",
        &[Input::FeatureSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "find_feature_targets_skip_themselves",
        &[Input::FeatureSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "loot_constraints_count_containers_holding",
        &[Input::LootSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "the_fast_path_agrees_with_evaluate_for_loot",
        &[Input::LootSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "find_loot_targets_skip_themselves",
        &[Input::LootSearch, Input::Bundle],
    ),
    (
        "spyglass",
        "loot_search_containers_are_the_game_s",
        &[Input::Containers, Input::Bundle],
    ),
    ("spyglass", "each_dimension_opens", &[Input::Bundle]),
    ("spyglass", "a_game_spans_the_dimensions", &[Input::Bundle]),
    (
        "spyglass",
        "statistics_agree_with_the_map_and_locate_on_the_real_game",
        &[Input::Bundle],
    ),
    (
        "spyglass-viewer",
        "icons::tests::every_bundled_structure_has_a_family",
        &[Input::Bundle],
    ),
    ("spyglass-cli", "structures", &[Input::Extracted]),
    ("spyglass-cli", "jigsaw_bounds", &[Input::Extracted]),
    ("spyglass-cli", "biomes", &[Input::Extracted]),
    ("spyglass-cli", "slime_and_spawn", &[Input::Extracted]),
    (
        "spyglass-cli",
        "loot_answers_are_the_library_s",
        &[Input::Extracted],
    ),
    ("spyglass-cli", "a_default_world", &[Input::Extracted]),
    (
        "spyglass-cli",
        "a_player_in_the_nether",
        &[Input::Extracted],
    ),
    (
        "spyglass-cli",
        "worlds_spyglass_cant_predict",
        &[Input::Extracted],
    ),
    (
        "spyglass-cli",
        "a_preset_world_is_named",
        &[Input::Extracted],
    ),
];

/// Tests that run only for some versions, with those versions: tests whose expected values are
/// one version's, and tests of behavior ported for some versions so far.
const PINNED: &[(&str, &[&str])] = &[
    ("loads_every_overworld_structure_set", &["26.3"]),
    ("a_default_world", &["26.3"]),
    ("a_player_in_the_nether", &["26.3"]),
    ("worlds_spyglass_cant_predict", &["26.3"]),
    ("a_preset_world_is_named", &["26.3"]),
];

/// How one version's run went.
enum Outcome {
    /// This many tests ran, and passed.
    Passed(usize),
    /// A test failed, or cargo did.
    Failed,
    /// None of its tests had their inputs.
    NoInputs,
}

/// Runs the tests for `version` (every version with a bundle, oldest first, if `None`), then
/// reports per version. A failing version doesn't stop the others.
pub fn run(version: Option<&str>) -> Result<()> {
    let root = repo_root();
    let versions = match version {
        Some(v) => vec![v.to_string()],
        None => bundled_versions(root),
    };
    if versions.is_empty() {
        bail!("no bundle in bundles/; see docs/getting-started.md#6-the-oracle");
    }
    let mut outcomes = Vec::new();
    for version in &versions {
        println!("== {version}");
        let outcome = run_version(root, version, &[], &|_| true)?;
        outcomes.push((version, outcome));
    }
    println!("oracle tests by version:");
    for (version, outcome) in &outcomes {
        match outcome {
            Outcome::Passed(n) => println!("  {version}: passed ({n} tests)"),
            Outcome::Failed => println!("  {version}: failed"),
            Outcome::NoInputs => println!("  {version}: skipped (no inputs)"),
        }
    }
    if outcomes.iter().any(|(_, o)| matches!(o, Outcome::Failed)) {
        bail!("oracle tests failed");
    }
    if outcomes.iter().all(|(_, o)| matches!(o, Outcome::NoInputs)) {
        bail!("no oracle test has its inputs; see docs/getting-started.md#6-the-oracle");
    }
    Ok(())
}

/// Whether `version` has a bundle: its game version's in `bundles/`, and for a variant
/// (`<version>+<label>`), the packs file its harness runs wrote (`spyglass_oracle::bundle_dir`,
/// `spyglass_oracle::packs`).
fn has_bundle(root: &Path, version: &str) -> bool {
    let base = crate::oracle::base_version(version);
    let variant = base != version;
    root.join("bundles")
        .join(base)
        .join("bundle.json")
        .is_file()
        && (!variant
            || root
                .join("oracle-out")
                .join(version)
                .join(crate::oracle::PACKS_FILE)
                .is_file())
}

/// The game versions with a bundle, oldest data version first, each followed by its variants
/// with packs (`oracle-out/<version>+<label>/packs.json`), by name.
fn bundled_versions(root: &Path) -> Vec<String> {
    let mut found: Vec<(u32, String)> = std::fs::read_dir(root.join("bundles"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| spyglass_data::bundle::read_manifest(&e.path()).ok())
        .map(|m| (m.data_version, m.version))
        .collect();
    let variants: Vec<String> = std::fs::read_dir(root.join("oracle-out"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.contains('+') && has_bundle(root, name))
        .collect();
    for variant in variants {
        let base = crate::oracle::base_version(&variant);
        if let Some(&(data_version, _)) = found.iter().find(|(_, v)| v == base) {
            found.push((data_version, variant));
        }
    }
    found.sort();
    found.into_iter().map(|(_, v)| v).collect()
}

/// Runs `version`'s tests as `cargo xtask ci` does, after making `made`: a test that needs one of
/// those and finds it missing is an error, not a skip, and so is a run with no test.
pub(crate) fn run_made(version: &str, made: &[Input], keep: Keep<'_>) -> Result<()> {
    match run_version(repo_root(), version, made, keep)? {
        Outcome::Passed(n) => {
            println!("{version}: passed ({n} tests)");
            Ok(())
        }
        Outcome::Failed => bail!("oracle tests failed for {version}"),
        Outcome::NoInputs => bail!("no oracle test ran for {version}"),
    }
}

/// Runs the tests whose inputs `version` has, of those whose inputs `keep` accepts, in one cargo
/// invocation. A test missing any of `made`, which the caller just made, is an error.
fn run_version(root: &Path, version: &str, made: &[Input], keep: Keep<'_>) -> Result<Outcome> {
    let mut packages = Vec::new();
    let mut names = Vec::new();
    for &(package, name, inputs) in TESTS.iter().filter(|(_, _, inputs)| keep(inputs)) {
        if let Some(&(_, pinned)) = PINNED.iter().find(|(n, _)| *n == name)
            && !pinned.contains(&version)
        {
            continue;
        }
        let missing: Vec<Input> = inputs
            .iter()
            .copied()
            .filter(|i| !i.exists(root, version))
            .collect();
        if missing.is_empty() {
            if !packages.contains(&package) {
                packages.push(package);
            }
            names.push(name);
        } else {
            let how: Vec<&str> = missing.iter().map(|i| i.how()).collect();
            if missing.iter().any(|i| made.contains(i)) {
                bail!(
                    "{package} {name} can't run for {version}: missing {}, which should have been made",
                    how.join(", ")
                );
            }
            println!("skipping {package} {name}: needs {}", how.join(", "));
        }
    }
    if names.is_empty() {
        return Ok(Outcome::NoInputs);
    }
    println!(
        "running {} of {} oracle tests for {version}",
        names.len(),
        TESTS.len()
    );
    let mut cmd = command("cargo");
    cmd.env(VERSION_VAR, version)
        .args(["test", "--release", "--no-fail-fast"]);
    for package in &packages {
        cmd.args(["-p", package]);
    }
    cmd.args(["--", "--ignored", "--exact"]).args(&names);
    Ok(if cmd.status().context("failed to run cargo")?.success() {
        Outcome::Passed(names.len())
    } else {
        Outcome::Failed
    })
}
