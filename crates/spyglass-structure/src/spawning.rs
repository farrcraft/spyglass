//! Spawning spaces: the box a structure's monster spawn override covers, where a farm's mobs
//! spawn (ADR 0080). Known for the structures whose box needs no layout: a swamp hut's one
//! piece, and an ocean monument's whole start.

use crate::jigsaw::BoundingBox;
use crate::load::{SpawnArea, Structure, StructureType};
use crate::scattered::ScatteredPiece;

/// A start's spawning space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawningSpace {
    /// The box, at y 64 to its height above when [`height_known`](Self::height_known) is
    /// false.
    pub bounds: BoundingBox,
    /// Whether its y is the game's. A swamp hut's height is settled by the ground under it,
    /// when its chunk is decorated (`updateAverageGroundHeight`).
    pub height_known: bool,
}

impl SpawningSpace {
    /// The space with its box's least y at `y`, which is then known: a swamp hut's, settled.
    pub fn settled_at(self, y: i32) -> SpawningSpace {
        let rise = y.wrapping_sub(self.bounds.min[1]);
        let mut bounds = self.bounds;
        bounds.min[1] = y;
        bounds.max[1] = bounds.max[1].wrapping_add(rise);
        SpawningSpace {
            bounds,
            height_known: true,
        }
    }
}

/// The farthest a spawning space reaches from its start chunk's corner block along x or z: an
/// ocean monument's 29 blocks before it (a swamp hut's piece reaches 8 after it).
pub const SPAWNING_REACH: i32 = 29;

/// `SwampHutPiece`'s size: 7 wide, 7 high and 9 deep, before turning.
pub const SWAMP_HUT_SIZE: [i32; 3] = [7, 7, 9];

impl Structure {
    /// The box its monster spawn override covers, for a start of it in `chunk` of a world with
    /// `seed`, or `None` if it has no override or spyglass doesn't know the box: a swamp hut's
    /// piece (a piece box and the start's are the same box), and an ocean monument's whole
    /// start (`full`; its pieces aren't laid out).
    pub fn spawning_space(&self, seed: i64, chunk: [i32; 2]) -> Option<SpawningSpace> {
        match (self.kind, self.monster_spawns?) {
            (StructureType::SwampHut, _) => Some(SpawningSpace {
                bounds: ScatteredPiece::new(seed, chunk, SWAMP_HUT_SIZE).bounds,
                height_known: false,
            }),
            (StructureType::OceanMonument, SpawnArea::Full) => Some(SpawningSpace {
                bounds: monument_bounds(chunk),
                height_known: true,
            }),
            _ => None,
        }
    }

    /// Its spawning space's size across, x by z before turning, when the space is a box at its
    /// start chunk's corner, turned whichever way the start's random says: a swamp hut's piece.
    /// `None` for other spaces.
    pub fn spawning_footprint(&self) -> Option<[i32; 2]> {
        match (self.kind, self.monster_spawns) {
            (StructureType::SwampHut, Some(_)) => Some([SWAMP_HUT_SIZE[0], SWAMP_HUT_SIZE[2]]),
            _ => None,
        }
    }

    /// Whether [`spawning_space`](Self::spawning_space) knows its box.
    pub fn has_spawning_space(&self) -> bool {
        self.spawning_space(0, [0, 0]).is_some()
    }
}

/// An ocean monument's box (`MonumentBuilding`): 58 × 23 × 58 from 29 blocks before its chunk's
/// corner, at y 39, whichever way it faces.
pub(crate) fn monument_bounds(chunk: [i32; 2]) -> BoundingBox {
    let (x, z) = (chunk[0].wrapping_shl(4), chunk[1].wrapping_shl(4));
    BoundingBox {
        min: [x - 29, 39, z - 29],
        max: [x - 29 + 57, 39 + 22, z - 29 + 57],
    }
}
