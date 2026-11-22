//! Low-bit patterns: the values of a random-spread set's region seeds, in their lowest bits,
//! that allow a group of starts in range of one spot (ADR 0080; `docs/specs/search.md#spots`).
//!
//! A linear spread's offset in its region is `nextInt(n)`, `n = spacing − separation`, from a
//! legacy random seeded with `seed + salt + regionX · K1 + regionZ · K2`. For an `n` that isn't
//! a power of two, Java's `nextInt` is `u % n`, `u` the state's top 31 bits, `state >> 17`. If
//! `2^j` divides `n`, the offset's value mod `2^j` is `u mod 2^j`: bits 17 to 16 + j of the
//! state. The LCG never carries downward, so those bits depend only on the region seed's low
//! 17 + j bits, and a region two over differs from this one by a constant. So the low bits of
//! one region's seed fix every offset's residue in the regions around it, and only some
//! residues let N starts fit one spot. Those values are the patterns.
//!
//! A redrawn `nextInt` (its first `u` in the top `2³¹ mod n` values) breaks the argument, so the
//! seeds where that happens are found apart, by inverting the LCG.

use rayon::prelude::*;
use spyglass_rng::{LEGACY_INCREMENT, LEGACY_MULTIPLIER};
use spyglass_structure::{BoundingBox, RandomSpread, SpreadType};

use crate::spot::smallest_spot_horizontal;

/// `setLargeFeatureWithSalt`'s weights: a region's seed is `seed + salt + x · REGION_X + z ·
/// REGION_Z`.
pub const REGION_X: i64 = 341_873_128_712;
/// See [`REGION_X`].
pub const REGION_Z: i64 = 132_897_987_541;

/// The most residue bits used: `2^20` values to try is about a second's work.
const MAX_RESIDUE_BITS: u32 = 3;

/// A set's patterns for one group: the low [`bits`](Self::bits) of
/// `seed + salt + x · REGION_X + z · REGION_Z`, for the window's least region `(x, z)`, that allow the group in regions
/// `(x, z)` to `(x + 1, z + 1)`. A seed whose value isn't one has no such group in that window,
/// unless one of the window's draws is redrawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patterns {
    /// How many low bits a value has: 17 plus the residue bits.
    pub bits: u32,
    /// The values, ascending.
    pub values: Vec<u32>,
}

/// The patterns for a group of `size` starts of a set placed by `spread`, each with a box of
/// `footprint` blocks across (x by z, or z by x when turned, either way) at its chunk's corner,
/// that one spot is within `radius` of every block of, horizontally. `None` when the argument
/// doesn't apply: a triangular spread, a bound `n` that's odd or a power of two, or a set whose
/// starts two regions apart can be in one group, which a window of two by two regions misses.
pub fn patterns(
    spread: RandomSpread,
    footprint: [i32; 2],
    size: usize,
    radius: u32,
) -> Option<Patterns> {
    let bound = spread.spacing - spread.separation;
    if spread.spread_type != SpreadType::Linear || bound <= 0 || bound & (bound - 1) == 0 {
        return None;
    }
    let residue_bits = bound.trailing_zeros().min(MAX_RESIDUE_BITS);
    if residue_bits == 0 {
        return None;
    }
    // Starts two regions apart are at least this far apart along an axis, box included.
    let narrow = footprint[0].min(footprint[1]);
    let apart = i64::from(2 * spread.spacing - bound + 1) * 16 + i64::from(narrow) - 1;
    if apart <= 2 * i64::from(radius) {
        return None;
    }
    let bits = 17 + residue_bits;
    let window = Window {
        spacing: spread.spacing,
        bound,
        residue_bits,
        bits,
        footprint,
        size,
        radius,
    };
    // One region per start, so no window holds more than four.
    let values = if size > 4 {
        Vec::new()
    } else {
        (0..1_u32 << bits)
            .into_par_iter()
            .filter(|&v| window.allows(v))
            .collect()
    };
    Some(Patterns { bits, values })
}

/// The two residues, mod `2^residue_bits`, of the draws of a region whose seed's low `bits` are
/// `low`, if neither draw is redrawn: `setSeed`, then two `next(31)`.
pub fn residues(low: u64, bits: u32, residue_bits: u32) -> [i32; 2] {
    let mask = (1_u64 << bits) - 1;
    let step = |s: u64| {
        s.wrapping_mul(LEGACY_MULTIPLIER as u64)
            .wrapping_add(LEGACY_INCREMENT as u64)
            & mask
    };
    let first = step((low ^ LEGACY_MULTIPLIER as u64) & mask);
    let second = step(first);
    let residue = |state: u64| ((state >> 17) & ((1 << residue_bits) - 1)) as i32;
    [residue(first), residue(second)]
}

/// The low `bits` of the seed of region `(dx, dz)` from the window's least region, whose own
/// low bits are `value`.
pub fn region_value(value: u64, dx: i64, dz: i64, bits: u32) -> u64 {
    (value as i64)
        .wrapping_add(dx.wrapping_mul(REGION_X))
        .wrapping_add(dz.wrapping_mul(REGION_Z)) as u64
        & ((1 << bits) - 1)
}

/// A window of two by two regions, and the group asked for.
struct Window {
    spacing: i32,
    bound: i32,
    residue_bits: u32,
    bits: u32,
    footprint: [i32; 2],
    size: usize,
    radius: u32,
}

/// The window's regions, `(dx, dz)` from its least.
const REGIONS: [[i32; 2]; 4] = [[0, 0], [1, 0], [0, 1], [1, 1]];

impl Window {
    /// Whether some `size` of the window's regions, with offsets of the residues `value` gives
    /// and their boxes turned either way, have a spot in range.
    fn allows(&self, value: u32) -> bool {
        let residues = REGIONS.map(|[dx, dz]| {
            let low = region_value(u64::from(value), dx.into(), dz.into(), self.bits);
            residues(low, self.bits, self.residue_bits)
        });
        (0_u32..16)
            .filter(|subset| subset.count_ones() as usize == self.size)
            .any(|subset| {
                let members: Vec<usize> = (0..4).filter(|i| subset >> i & 1 == 1).collect();
                self.fits(&members, &residues)
            })
    }

    /// The offsets along `axis` that a draw with residue `residue` can give.
    fn offsets(&self, residue: i32) -> impl Iterator<Item = i32> {
        (residue..self.bound).step_by(1 << self.residue_bits)
    }

    /// Every choice of offsets along `axis` for `members` whose boxes' corners, narrow side
    /// out, span at most twice the radius: the corners in blocks from the window's least region.
    fn corners(&self, members: &[usize], residues: &[[i32; 2]], axis: usize) -> Vec<[i32; 4]> {
        let mut out = Vec::new();
        let mut chosen = [0; 4];
        let mut search = Corners {
            window: self,
            members,
            residues,
            axis,
            narrow: self.footprint[0].min(self.footprint[1]),
            chosen: &mut chosen,
            out: &mut out,
        };
        search.grow(0, i32::MAX, i32::MIN);
        out
    }

    /// Whether `members` have offsets with their residues, and turns, that one spot reaches.
    fn fits(&self, members: &[usize], residues: &[[i32; 2]]) -> bool {
        let xs = self.corners(members, residues, 0);
        if xs.is_empty() {
            return false;
        }
        let zs = self.corners(members, residues, 1);
        let [wide, deep] = self.footprint;
        let anywhere = |_: i32| Some([i32::MIN, i32::MAX]);
        let reach = 2 * i64::from(self.radius);
        // Along one axis, the boxes' sides, turned or not, span at most twice the radius.
        let spans = |corners: &[i32; 4], turns: u32, turned_side: i32, side: i32| {
            let (mut low, mut high) = (i32::MAX, i32::MIN);
            for (i, &corner) in corners.iter().enumerate().take(members.len()) {
                let length = if turns >> i & 1 == 0 {
                    side
                } else {
                    turned_side
                };
                low = low.min(corner);
                high = high.max(corner + length - 1);
            }
            i64::from(high) - i64::from(low) <= reach
        };
        for x in &xs {
            for z in &zs {
                for turns in 0_u32..1 << members.len() {
                    if !spans(x, turns, deep, wide) || !spans(z, turns, wide, deep) {
                        continue;
                    }
                    let boxes: Vec<BoundingBox> = (0..members.len())
                        .map(|i| {
                            let (across, along) = if turns >> i & 1 == 0 {
                                (wide, deep)
                            } else {
                                (deep, wide)
                            };
                            BoundingBox {
                                min: [x[i], 0, z[i]],
                                max: [x[i] + across - 1, 0, z[i] + along - 1],
                            }
                        })
                        .collect();
                    if smallest_spot_horizontal(&boxes, self.radius, anywhere).is_some() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// [`Window::corners`]'s depth-first search, member by member, dropping a branch as soon as its
/// corners span too far.
struct Corners<'a> {
    window: &'a Window,
    members: &'a [usize],
    residues: &'a [[i32; 2]],
    axis: usize,
    /// The box's narrow side, which every turn has at least.
    narrow: i32,
    chosen: &'a mut [i32; 4],
    out: &'a mut Vec<[i32; 4]>,
}

impl Corners<'_> {
    /// Chooses the corner of member `depth` on, the chosen ones spanning `low..=high`.
    fn grow(&mut self, depth: usize, low: i32, high: i32) {
        let Some(&member) = self.members.get(depth) else {
            self.out.push(*self.chosen);
            return;
        };
        let base = REGIONS[member][self.axis] * self.window.spacing;
        let reach = 2 * i64::from(self.window.radius);
        for offset in self.window.offsets(self.residues[member][self.axis]) {
            let corner = (base + offset) * 16;
            let (low, high) = (low.min(corner), high.max(corner + self.narrow - 1));
            if i64::from(high) - i64::from(low) <= reach {
                self.chosen[depth] = corner;
                self.grow(depth + 1, low, high);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use spyglass_rng::{LegacyRandomSource, RandomSource};
    use spyglass_structure::ScatteredPiece;

    use super::*;
    use crate::spot::largest_spot_group;

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn residues_are_the_draws_low_bits() {
        let mut state = 0x1234_5678_9abc_def1;
        for _ in 0..20_000 {
            let seed = xorshift(&mut state) as i64;
            for bound in [24_i32, 6, 40, 12] {
                let residue_bits = bound.trailing_zeros().min(MAX_RESIDUE_BITS);
                let bits = 17 + residue_bits;
                let mut random = LegacyRandomSource::new(seed);
                let draws = [
                    random.next_int_bounded(bound),
                    random.next_int_bounded(bound),
                ];
                let low = seed as u64 & ((1 << bits) - 1);
                let expected = draws.map(|d| d & ((1 << residue_bits) - 1));
                assert_eq!(
                    residues(low, bits, residue_bits),
                    expected,
                    "{seed} mod {bound}"
                );
            }
        }
    }

    #[test]
    fn some_spreads_have_none() {
        let spread = |spacing, separation, spread_type| RandomSpread {
            spacing,
            separation,
            spread_type,
        };
        let linear = SpreadType::Linear;
        assert!(
            patterns(spread(32, 5, linear), [7, 9], 4, 128).is_none(),
            "odd"
        );
        assert!(
            patterns(spread(32, 16, linear), [7, 9], 4, 128).is_none(),
            "16"
        );
        assert!(patterns(spread(32, 8, SpreadType::Triangular), [7, 9], 4, 128).is_none());
        // Starts two regions over can be within 2R: 11 chunks and 7 blocks is 183.
        assert!(patterns(spread(8, 2, linear), [7, 9], 2, 92).is_none());
        let five = patterns(spread(8, 2, linear), [7, 9], 5, 80).unwrap();
        assert_eq!((five.bits, five.values.len()), (18, 0));
    }

    #[test]
    fn huts_have_forty_four_quads_at_128() {
        let huts = RandomSpread {
            spacing: 32,
            separation: 8,
            spread_type: SpreadType::Linear,
        };
        let quads = patterns(huts, [7, 9], 4, 128).unwrap();
        assert_eq!(quads.bits, 20);
        assert_eq!(quads.values.len(), 44);
        assert!(quads.values.windows(2).all(|w| w[0] < w[1]));
        // Fewer allow a closer spot.
        let closer = patterns(huts, [7, 9], 4, 120).unwrap().values;
        assert!(closer.len() < 44 && closer.iter().all(|v| quads.values.contains(v)));
    }

    /// Every real group in a window, from the game's draws and turns, has its value among the
    /// patterns. Pairs of huts within 80 are common enough to find thousands of seeds, and rare
    /// enough that the patterns keep only a twentieth of the values.
    #[test]
    fn every_real_group_is_a_pattern() {
        let spread = RandomSpread {
            spacing: 32,
            separation: 8,
            spread_type: SpreadType::Linear,
        };
        let (salt, size, radius, samples) = (12_345, 2, 80, 20_000_u64);
        let found = patterns(spread, [7, 9], size, radius).unwrap();
        // For sample i: whether its window has a group, and whether its value is a pattern.
        let judged: Vec<(bool, bool)> = (0..samples)
            .into_par_iter()
            .map(|i| {
                let mut state = 0x9e37_79b9_7f4a_7c15 ^ i.wrapping_mul(0xbf58_476d_1ce4_e5b9);
                xorshift(&mut state);
                let seed = xorshift(&mut state) as i64;
                let [rx, rz] = [0, 1].map(|_| (xorshift(&mut state) % 200) as i32 - 100);
                let boxes: Vec<BoundingBox> = REGIONS
                    .iter()
                    .map(|&[dx, dz]| {
                        let chunk = spread.cell_chunk(seed, salt, rx + dx, rz + dz);
                        ScatteredPiece::new(seed, chunk, [7, 7, 9]).bounds
                    })
                    .collect();
                let anywhere = |_: i32| Some([i32::MIN, i32::MAX]);
                let (group, _) = largest_spot_group(&boxes, radius, size, |g| {
                    smallest_spot_horizontal(g, radius, anywhere)
                });
                let value = seed
                    .wrapping_add(salt.into())
                    .wrapping_add(i64::from(rx).wrapping_mul(REGION_X))
                    .wrapping_add(i64::from(rz).wrapping_mul(REGION_Z))
                    as u64
                    & ((1 << found.bits) - 1);
                let listed = found.values.binary_search(&(value as u32)).is_ok();
                assert!(
                    group.len() < size || listed,
                    "seed {seed} at region {rx},{rz}"
                );
                (group.len() >= size, listed)
            })
            .collect();
        let groups = judged.iter().filter(|(group, _)| *group).count();
        let left_out = judged.iter().filter(|(_, listed)| !listed).count();
        let kept = found.values.len() as f64 / f64::from(1_u32 << found.bits);
        assert!(groups > 20, "{groups} groups");
        // The patterns leave out about as many seeds as the values they don't keep.
        assert!(
            left_out as f64 >= 0.9 * samples as f64 * (1.0 - kept),
            "{left_out} left out, {kept:.3} kept"
        );
    }
}
