//! Whether a column of quarts could have a biome, with far fewer lookups than asking each quart
//! (ADR 0079).
//!
//! The idea: a quart's biome is the nearest parameter point to its climate, and every point's
//! fitness is an upper bound on that minimum. So, keeping one point known to be near (the
//! **hint**: a point at the minimum of the last lookup), a quart can't have a wanted biome when
//! even the nearest wanted point is farther than the hint. Neighbouring quarts have nearly the
//! same climate, so the hint stays near and most quarts are settled by a few fitnesses, not a
//! tree search. Ties are kept: a wanted point exactly as far as the hint could be at the
//! minimum, so that quart is looked up.

use std::ops::RangeInclusive;

use crate::parameters::{BiomeId, ParameterPoint, TargetPoint};
use crate::search::{Lookup, TREE_LIMIT};
use crate::source::Biomes;

/// Scans columns of quarts for some biomes: [`may_have`](Self::may_have) answers exactly what
/// looking up every quart of the column would, whether some lookup has a wanted biome among its
/// candidates.
#[derive(Debug)]
pub struct ColumnScan<'a, 's> {
    /// The seed's biomes.
    biomes: &'a Biomes<'s>,
    /// Whether each biome, by id, is wanted.
    wanted: Vec<bool>,
    /// The parameter list's points of wanted biomes; empty for a source without a list.
    wanted_points: Vec<ParameterPoint>,
    /// A point at the minimum of the last lookup, whose fitness bounds the next quarts'.
    hint: Option<ParameterPoint>,
    /// The tree search's scratch, which also warm-starts it.
    scratch: Vec<u32>,
}

impl<'a, 's> ColumnScan<'a, 's> {
    /// A scan of `biomes` for the biomes `wanted` accepts.
    pub fn new(biomes: &'a Biomes<'s>, wanted: impl Fn(BiomeId) -> bool) -> Self {
        let source = biomes.source();
        let wanted: Vec<bool> = (0..source.biome_names().names().len())
            .map(|i| wanted(BiomeId(i as u16)))
            .collect();
        let wanted_points = source.parameters().map_or_else(Vec::new, |list| {
            list.points()
                .iter()
                .zip(list.biomes())
                .filter(|&(_, b)| wanted[usize::from(b.0)])
                .map(|(p, _)| *p)
                .collect()
        });
        ColumnScan {
            biomes,
            wanted,
            wanted_points,
            hint: None,
            scratch: Vec::new(),
        }
    }

    /// Whether some quart `(qx, qy, qz)` with `qy` in `heights` has a wanted biome among its
    /// lookup's candidates: `heights.any(|qy| biome_at(qx, qy, qz)` has one`)`, exactly.
    /// Quarts are taken bottom to top, so the climate sampler computes the column's
    /// y-independent values once.
    pub fn may_have(&mut self, qx: i32, qz: i32, heights: RangeInclusive<i32>) -> bool {
        let Some(tree) = self.biomes.source().tree() else {
            // The End's rule and the checkerboard are cheap: every quart is asked.
            return heights.into_iter().any(|qy| {
                let lookup = self.biomes.biome_at(qx, qy, qz);
                self.has_wanted(&lookup)
            });
        };
        if self.wanted_points.is_empty() {
            return false;
        }
        for qy in heights {
            let target = self.biomes.climate_at(qx, qy, qz);
            if let Some(hint) = &self.hint
                && in_tree_limit(&target)
            {
                let nearest_wanted = self
                    .wanted_points
                    .iter()
                    .map(|p| p.fitness(&target))
                    .min()
                    .expect("not empty, checked above");
                // Strictly farther than a point that's at least the minimum: not a candidate.
                if nearest_wanted > hint.fitness(&target) {
                    continue;
                }
            }
            let lookup = tree.lookup_with(&target, &mut self.scratch);
            if self.has_wanted(&lookup) {
                return true;
            }
            // Every point `hits` holds is at the minimum.
            self.hint = self.scratch.first().map(|&i| *tree.point(i));
        }
        false
    }

    /// Whether a wanted biome is among `lookup`'s candidates.
    fn has_wanted(&self, lookup: &Lookup) -> bool {
        lookup
            .candidates()
            .iter()
            .any(|b| self.wanted.get(usize::from(b.0)).copied().unwrap_or(false))
    }
}

/// Whether every value of `target` is one the search tree measures without overflow, which
/// makes fitnesses exact too: each squared distance is below 2⁶¹, and seven of them fit an
/// `i64`.
fn in_tree_limit(target: &TargetPoint) -> bool {
    target
        .0
        .iter()
        .all(|v| (-TREE_LIMIT..=TREE_LIMIT).contains(v))
}
