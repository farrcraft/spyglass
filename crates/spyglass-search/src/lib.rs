//! Seed search: the query language, the placement prefilter over the lower 48 bits, and the
//! parallel runner with ranking.
//!
//! [`Query::parse`] reads a query's text into constraints, and a [`Query`]'s `Display` is its
//! canonical text. The engine's layering is ADR 0021: constraint semantics live in the `spyglass`
//! crate, which resolves a query against a world and evaluates seeds. See
//! `docs/specs/search.md`.

mod complete;
mod group;
mod parse;
mod patterns;
mod prefilter;
mod query;
mod run;
mod spot;
mod walk;

pub use complete::{Expected, IdKind, expected};
pub use group::{distance_sqr, largest_group};
pub use parse::ParseError;
pub use patterns::{Patterns, REGION_X, REGION_Z, patterns, region_value, residues};
pub use prefilter::{Named, Prefilter, SPAWN_REACH};
pub use query::{
    Anchor, AnyOf, Constraint, Count, DEFAULT_APART, DEFAULT_FLOWER_STEP, DEFAULT_STEP, DEFAULT_Y,
    FLOWER_Y_STEP, Find, GROUP_MEMBERS, Heights, Importance, Kind, LootItem, MAX_ANCHORS,
    MAX_COORDINATE, MAX_ENCHANTMENT_LEVEL, MAX_FEATURE_BIOME_SIDE, MAX_FEATURE_SIDE, MAX_FIELD,
    MAX_FLOWER_SAMPLES, MAX_HEIGHT, MAX_HEIGHT_SAMPLES, MAX_LOOT_SIDE, MAX_PLACE_SIDE, MAX_SAMPLES,
    MAX_SPOT_RADIUS, Names, Place, Query, Region, Sampling, StructureAnchor, Target, TextLine,
};
pub use run::{
    Candidates, Checked, Hit, Progress, RunOptions, SeedSource, Stop, Throttle, map_prefix,
    map_prefix_throttled, pool, run, run_walking,
};
pub use spot::{
    Spot, group_candidates, largest_spot_group, smallest_spot, smallest_spot_horizontal,
};
pub use walk::{Group, SpotWalk, redrawn_seeds};
