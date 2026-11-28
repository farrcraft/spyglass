//! Structure placement, biome validation and terrain-dependent validity, and jigsaw assembly.
//!
//! [`StructureSets::load`] reads a bundle's structure sets for one biome source;
//! [`StructureSets::with_seed`] binds them to a seed as [`Placements`], which answer where each
//! set may start, and [`Starts::locate`] is `/locate structure`. Slime chunks are
//! [`is_slime_chunk`]. [`Starts::assemble`] builds mineshafts' pieces, and with [`JigsawPools`] jigsaw starts'.
//! See `docs/specs/structure-placement.md`.

mod assembly;
mod biomes;
mod check;
mod corner;
mod end_city;
mod fortress;
mod jigsaw;
mod load;
mod locate;
mod mansion;
mod mineshaft;
mod ocean_ruin;
mod placement;
mod portal;
mod scattered;
mod slime;
mod spawning;
mod stronghold;
mod template_piece;

pub use assembly::{Assembly, JigsawPools, LaidPiece, Layout};
pub use biomes::BiomeSet;
pub use check::{Check, Selection, Starts, StoredStarts};
pub use end_city::CityPiece;
pub use fortress::{FortressKind, FortressPiece};
pub use jigsaw::{
    BoundingBox, GenerationHeights, HeightProvider, Jigsaw, JigsawCheck, Marker, NbtBlock,
    PoolElement, Processors, Projection, Rotation, Template,
};
pub use load::{Entry, STEPS, SpawnArea, Structure, StructureSet, StructureSets, StructureType};
pub use locate::{LOCATE_RADIUS, MAX_UNCERTAIN, StructureHit, StructureSearch};
pub use mansion::{MansionPiece, Mirror};
pub use mineshaft::{Mineshaft, ShaftPiece};
pub use ocean_ruin::{OceanRuin, RuinPiece};
pub use placement::{
    ConcentricRings, ExclusionZone, FrequencyReduction, Placement, PlacementKind, Placements,
    RandomSpread, RingPosition, SeedPlacements, SpreadType,
};
pub use portal::{PortalLayout, RuinedPortal, Setup, VerticalPlacement};
pub use scattered::{Facing, ScatteredPiece, world_pos};
pub use slime::is_slime_chunk;
pub use spawning::{SPAWNING_REACH, SWAMP_HUT_SIZE, SpawningSpace};
pub use stronghold::{StrongholdKind, StrongholdPiece};
pub use template_piece::{TemplatePiece, template_pieces};
