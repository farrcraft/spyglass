//! The chunks where a feature in a biome could be, found before any is placed (ADR 0079).
//!
//! A feature is in a biome when its block is ([`super::evaluate::block_sample`]), and the
//! game's zoom gives a block the biome of one of the quarts around it. So a chunk can hold such
//! a feature only if some quart the zoom could pick for one of its blocks, at the feature's
//! heights, has the biome among its candidates. Chunks without one aren't placed. Each quart
//! column is scanned once, when the first chunk that reaches it asks, so a search that stops
//! early scans only what it placed around.

use std::cell::RefCell;
use std::ops::RangeInclusive;

use spyglass_biome::ColumnScan;
use spyglass_search::Heights;

use crate::{BiomeQuery, Session};

/// The quarts the zoom can give block coordinate `b`'s biome from, on one axis: of the two
/// quarts around `b − 2`, the one at or below and the one above (`BiomeZoom::quart`).
fn zoom_quarts(b: i32) -> [i32; 2] {
    let below = b.wrapping_sub(2) >> 2;
    [below, below + 1]
}

/// The quarts, on one axis, the zoom can pick for the blocks of chunk coordinate `c`:
/// `4c − 1` for its lowest block to `4c + 4` for its highest.
fn chunk_quarts(c: i32) -> RangeInclusive<i32> {
    zoom_quarts(c * 16)[0]..=zoom_quarts(c * 16 + 15)[1]
}

/// The quart heights the zoom can pick for blocks at `heights`, or at any height, clamped to
/// the level as `Session::block_quart` clamps them.
fn quart_heights(session: &Session<'_>, heights: Option<Heights>) -> RangeInclusive<i32> {
    let terrain = &session.world.terrain;
    let lowest = terrain.level_min_y >> 2;
    let highest = lowest + (terrain.level_height >> 2) - 1;
    match heights {
        Some(Heights { min, max }) => {
            zoom_quarts(min)[0].clamp(lowest, highest)..=zoom_quarts(max)[1].clamp(lowest, highest)
        }
        None => lowest..=highest,
    }
}

/// What's known of a quart column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    /// Not scanned yet.
    Unknown,
    /// Some quart of it, at the heights, may have the biome.
    May,
    /// None does.
    Not,
}

/// The chunks of a rectangle that may hold a feature in a biome, worked out as they're asked
/// about.
pub(super) struct BiomeChunks<'a, 'w> {
    /// The scan, which keeps its hint from column to column.
    scan: RefCell<ColumnScan<'a, 'w>>,
    /// The quart heights scanned.
    heights: RangeInclusive<i32>,
    /// The first column's quart x and z.
    origin: [i32; 2],
    /// Columns per row.
    width: usize,
    /// Each column's answer, rows of z.
    columns: RefCell<Vec<Column>>,
}

impl<'a, 'w> BiomeChunks<'a, 'w> {
    /// For chunks `min..=max` and features at `heights` (any if `None`) in `biome`.
    pub(super) fn new(
        session: &'a Session<'w>,
        biome: &BiomeQuery,
        min: [i32; 2],
        max: [i32; 2],
        heights: Option<Heights>,
    ) -> Self {
        let origin = min.map(|c| *chunk_quarts(c).start());
        let end = max.map(|c| *chunk_quarts(c).end());
        // A feature place is at most a few thousand blocks on a side, so these are small.
        let [width, depth] = [0, 1].map(|i| (end[i] - origin[i] + 1) as usize);
        BiomeChunks {
            scan: RefCell::new(ColumnScan::new(&session.biomes, |b| biome.matches(b))),
            heights: quart_heights(session, heights),
            origin,
            width,
            columns: RefCell::new(vec![Column::Unknown; width * depth]),
        }
    }

    /// Whether chunk `[cx, cz]`, one of those it was made for, may hold a feature in the biome.
    pub(super) fn may_hold(&self, [cx, cz]: [i32; 2]) -> bool {
        let mut columns = self.columns.borrow_mut();
        let mut scan = self.scan.borrow_mut();
        for qz in chunk_quarts(cz) {
            for qx in chunk_quarts(cx) {
                let i =
                    (qz - self.origin[1]) as usize * self.width + (qx - self.origin[0]) as usize;
                if columns[i] == Column::Unknown {
                    columns[i] = if scan.may_have(qx, qz, self.heights.clone()) {
                        Column::May
                    } else {
                        Column::Not
                    };
                }
                if columns[i] == Column::May {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use spyglass_blocks::zoom::BiomeZoom;

    use super::*;

    /// Every block's zoomed quart is in its chunk's quarts and its height's, for blocks on
    /// both sides of chunk edges and of zero, near the build limits and in the middle.
    #[test]
    fn the_zoom_stays_in_reach() {
        for seed in [0, 1, -7, i64::MAX] {
            let zoom = BiomeZoom::new(seed);
            for x in -40..40 {
                for z in [-17, -16, -1, 0, 15, 16] {
                    for y in (-66..=-60).chain(48..=103).chain(316..=321) {
                        let [qx, qy, qz] = zoom.quart([x, y, z]);
                        assert!(chunk_quarts(x >> 4).contains(&qx), "{seed}: x {x} → {qx}");
                        assert!(chunk_quarts(z >> 4).contains(&qz), "{seed}: z {z} → {qz}");
                        let [low, high] = zoom_quarts(y);
                        assert!((low..=high).contains(&qy), "{seed}: y {y} → {qy}");
                    }
                }
            }
        }
    }

    #[test]
    fn chunks_reach_six_quarts() {
        assert_eq!(chunk_quarts(0), -1..=4);
        assert_eq!(chunk_quarts(-1), -5..=0);
        assert_eq!(chunk_quarts(3), 11..=16);
    }
}
