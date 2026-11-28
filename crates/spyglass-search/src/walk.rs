//! The spot walk: the lower-48 values a spot constraint's placement can pass, listed without
//! trying the rest (ADR 0080; `docs/specs/search.md#seed-sources`).
//!
//! A group in range of one spot is in a window of two by two regions, and a value with a group
//! in a window either has one of the window's [patterns](crate::patterns) in its low bits, or has
//! one of the window's draws redrawn. So the candidates are the values whose low bits are some
//! window's pattern, shifted by the salt and the window's place, and the values with a redrawn
//! draw, which are found by running the LCG backwards from each state that redraws. Each
//! candidate is then tested on its window with the game's draws and turns, exactly.

use std::sync::OnceLock;

use rayon::prelude::*;
use spyglass_rng::{LEGACY_INCREMENT, LEGACY_MULTIPLIER, RandomSource, worldgen};
use spyglass_structure::{BoundingBox, RandomSpread, ScatteredPiece};

use crate::patterns::{Patterns, REGION_X, REGION_Z, patterns};
use crate::spot::{largest_spot_group, smallest_spot_horizontal};

/// The lower 48 bits.
const LOWER: u64 = (1 << 48) - 1;

/// The most redrawn states listed for one window: a bound `n` with a large `2³¹ mod n`
/// redraws more often, and above this the walk isn't built.
const MAX_REDRAWN_STATES: u64 = 1 << 24;

/// What a spot constraint's walk tests: a set's spread, and the group.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    /// The set's placement.
    pub spread: RandomSpread,
    /// The set's salt.
    pub salt: i32,
    /// The spawning space's size across, at its chunk's corner, turned either way.
    pub footprint: [i32; 2],
    /// How many starts.
    pub size: usize,
    /// The spot's radius.
    pub radius: u32,
}

/// The candidates of one spot constraint.
#[derive(Debug, Clone)]
pub struct SpotWalk {
    group: Group,
    /// Each window by its least region.
    windows: Vec<[i32; 2]>,
    /// How many low bits a residue has.
    bits: u32,
    /// Each window's patterns as residues of the lower 48 bits, with the window, ascending.
    residues: Vec<(u32, u32)>,
    /// The values with a redrawn draw and a group, ascending, listed when first needed.
    redrawn: OnceLock<Vec<u64>>,
    /// What each window's regions add to the world seed, in the window's order.
    region_offsets: Vec<[u64; 4]>,
    /// The bound's draws, done by hand.
    draws: FastDraws,
    /// For a group of four, the least offset a window's first region along an axis can have,
    /// and the most its second can ([`offset_fits`](Self::offset_fits)).
    quad_bounds: Option<[i32; 2]>,
}

/// `nextInt(n)` on a legacy random's state, without its division: Lemire's multiply-shift
/// remainder, exact for every 32-bit value. A redraw is left to the caller.
#[derive(Debug, Clone, Copy)]
struct FastDraws {
    bound: u32,
    /// `⌊2⁶⁴ / n⌋ + 1`.
    magic: u64,
    /// The first `next(31)` that's redrawn: `2³¹ − 2³¹ mod n`.
    first_redrawn: u32,
}

impl FastDraws {
    fn new(bound: i32) -> FastDraws {
        let bound = bound as u32;
        FastDraws {
            bound,
            magic: (u64::MAX / u64::from(bound)).wrapping_add(1),
            first_redrawn: (1_u32 << 31) - (1_u32 << 31) % bound,
        }
    }

    /// The state `setSeed(seed)` leaves.
    fn seeded(seed: u64) -> u64 {
        (seed ^ LEGACY_MULTIPLIER as u64) & LOWER
    }

    /// One draw from `state`, stepping it: `None` if the game would draw again.
    fn draw(self, state: &mut u64) -> Option<i32> {
        *state = state
            .wrapping_mul(LEGACY_MULTIPLIER as u64)
            .wrapping_add(LEGACY_INCREMENT as u64)
            & LOWER;
        let bits = (*state >> 17) as u32;
        if bits >= self.first_redrawn {
            return None;
        }
        let low = self.magic.wrapping_mul(u64::from(bits));
        Some(((u128::from(low) * u128::from(self.bound)) >> 64) as i32)
    }
}

impl SpotWalk {
    /// The walk for `group` in every window whose regions a group with its spot in `min..=max`
    /// (blocks) can be in, or `None` if the group has no patterns, or so many that more than a
    /// quarter of the values would be candidates.
    ///
    /// `reaches(min, max)` says whether a spot in the place can be within the radius of some
    /// block of `min..=max`: windows the place can't reach that way are left out.
    pub fn new(
        group: Group,
        min: [i32; 2],
        max: [i32; 2],
        reaches: impl Fn([i32; 2], [i32; 2]) -> bool,
    ) -> Option<SpotWalk> {
        let Patterns { bits, values } =
            patterns(group.spread, group.footprint, group.size, group.radius)?;
        let bound = group.spread.spacing - group.spread.separation;
        let redraws = (1_u64 << 31) % bound as u64;
        // A start's box is at its chunk's corner, whose region is the corner's block over the
        // region's size. Every block is within `radius` of the spot, so a corner is from
        // `radius` and the box's long side before the place to `radius` after it. A window
        // covers its region and the next, so the regions `low..=high` take the windows from
        // `low` to the one before `high`, or just `low`.
        let long = group.footprint[0].max(group.footprint[1]);
        let radius = group.radius as i32;
        let region = group.spread.spacing * 16;
        let span = |axis: usize| {
            let low = (min[axis] - radius - long + 1).div_euclid(region);
            let high = (max[axis] + radius).div_euclid(region);
            low..=(high - 1).max(low)
        };
        // A window's blocks: its region and the next, along each axis.
        let blocks = |[x, z]: [i32; 2]| {
            (
                [x * region, z * region],
                [(x + 2) * region - 1, (z + 2) * region - 1],
            )
        };
        let windows: Vec<[i32; 2]> = span(1)
            .flat_map(|z| span(0).map(move |x| [x, z]))
            .filter(|&w| {
                let (low, high) = blocks(w);
                reaches(low, high)
            })
            .collect();
        if redraws << 17 > MAX_REDRAWN_STATES || windows.len() > 1 << 16 {
            return None;
        }
        let mask = (1_u64 << bits) - 1;
        let mut residues: Vec<(u32, u32)> = windows
            .iter()
            .enumerate()
            .flat_map(|(w, &[x, z])| {
                let shift = window_offset(group.salt, x, z);
                values
                    .iter()
                    .map(move |&v| ((u64::from(v).wrapping_sub(shift) & mask) as u32, w as u32))
            })
            .collect();
        // Walking pays only when most values aren't candidates: each costs a test of its own.
        if residues.len() as u64 > (1 << bits) / 4 {
            return None;
        }
        residues.sort_unstable();
        let region_offsets = windows
            .iter()
            .map(|&[x, z]| {
                [[0, 0], [1, 0], [0, 1], [1, 1]]
                    .map(|[dx, dz]| window_offset(group.salt, x + dx, z + dz))
            })
            .collect();
        Some(SpotWalk {
            group,
            windows,
            bits,
            residues,
            redrawn: OnceLock::new(),
            region_offsets,
            draws: FastDraws::new(bound),
            quad_bounds: (group.size == 4).then(|| {
                let narrow = group.footprint[0].min(group.footprint[1]);
                let gap = (2 * group.radius as i32 - narrow + 1).div_euclid(16);
                let apart = group.spread.spacing - gap;
                [apart, bound - 1 - apart]
            }),
        })
    }

    /// Appends the lower-48 values in `start..end` with a group in one of their windows to
    /// `out`, ascending.
    pub fn candidates(&self, start: u64, end: u64, out: &mut Vec<u64>) {
        let end = end.min(LOWER + 1);
        if start >= end {
            return;
        }
        let first = out.len();
        let mask = (1_u64 << self.bits) - 1;
        let mut block = start & !mask;
        while block < end {
            // Within the block, from the first residue at or after `start`.
            let from = self
                .residues
                .partition_point(|&(r, _)| block + u64::from(r) < start);
            let mut last = None;
            for &(residue, window) in &self.residues[from..] {
                let value = block + u64::from(residue);
                if value >= end {
                    break;
                }
                if last != Some(value) && self.window_has_group(value, window as usize) {
                    out.push(value);
                    last = Some(value);
                }
            }
            block += mask + 1;
        }
        let redrawn = self.redrawn();
        let low = redrawn.partition_point(|&v| v < start);
        let high = redrawn.partition_point(|&v| v < end);
        if low < high {
            out.extend_from_slice(&redrawn[low..high]);
            out[first..].sort_unstable();
            let mut kept = first;
            for i in first..out.len() {
                if i == first || out[i] != out[kept - 1] {
                    out[kept] = out[i];
                    kept += 1;
                }
            }
            out.truncate(kept);
        }
    }

    /// Whether `seed`'s placement has `size` starts in window `window` that one spot reaches
    /// across, with the game's draws (redraws included) and turns.
    pub fn window_has_group(&self, seed: u64, window: usize) -> bool {
        let Group {
            spread,
            salt,
            footprint,
            size,
            radius,
        } = self.group;
        let [x, z] = self.windows[window];
        let seed = seed as i64;
        // Most windows fail before all four regions are drawn: a group of `size` has every
        // pair of its starts close, their corners within twice the radius along each axis, so
        // once too many pairs are far apart, there's none.
        let narrow = footprint[0].min(footprint[1]);
        let reach = 2 * i64::from(radius);
        let close = |a: [i32; 2], b: [i32; 2]| {
            (0..2).all(|axis| {
                i64::from(a[axis].abs_diff(b[axis])) * 16 + i64::from(narrow) - 1 <= reach
            })
        };
        // Of the six pairs, at most this many may be far apart.
        let allowed_far = 6 - size * (size - 1) / 2;
        let bound = spread.spacing - spread.separation;
        let mut chunks = [[0; 2]; 4];
        let mut far = 0;
        for (k, [dx, dz]) in [[0, 0], [1, 0], [0, 1], [1, 1]].into_iter().enumerate() {
            // A linear spread's offsets, x then z (`cell_chunk`), each checked as it's drawn.
            // A redraw, rare, takes the game's own `nextInt` for the region.
            let mut state =
                FastDraws::seeded((seed as u64).wrapping_add(self.region_offsets[window][k]));
            let mut offsets = [0; 2];
            for (axis, side) in [dx, dz].into_iter().enumerate() {
                let Some(offset) = self.draws.draw(&mut state) else {
                    let mut random = worldgen::large_feature_with_salt(seed, x + dx, z + dz, salt);
                    offsets = [0; 2].map(|_| random.next_int_bounded(bound));
                    if !(0..2).all(|a| self.offset_fits([dx, dz][a], offsets[a])) {
                        return false;
                    }
                    break;
                };
                offsets[axis] = offset;
                if !self.offset_fits(side, offset) {
                    return false;
                }
            }
            let cell = [x + dx, z + dz];
            chunks[k] = [0, 1].map(|i| {
                cell[i]
                    .wrapping_mul(spread.spacing)
                    .wrapping_add(offsets[i])
            });
            far += (0..k).filter(|&j| !close(chunks[j], chunks[k])).count();
            if far > allowed_far {
                return false;
            }
        }
        let [wide, deep] = footprint;
        let boxes: Vec<BoundingBox> = chunks
            .iter()
            // The height doesn't change the turn or the box across.
            .map(|&chunk| ScatteredPiece::new(seed, chunk, [wide, 1, deep]).bounds)
            .collect();
        let anywhere = |_: i32| Some([i32::MIN, i32::MAX]);
        let (group, _) = largest_spot_group(&boxes, radius, size, |g| {
            smallest_spot_horizontal(g, radius, anywhere)
        });
        group.len() >= size
    }

    /// Whether an offset along an axis, in a window's first region along it (`side` 0) or its
    /// second (1), can be in a group of four. A whole window's group has every pair across
    /// the border close: `(spacing + d₁ − d₀) · 16 + w − 1 ≤ 2R` for the narrow side `w`, so
    /// `d₀ − d₁ ≥ spacing − G` with `G = ⌊(2R − w + 1) / 16⌋`, which bounds each offset on its
    /// own. Smaller groups needn't use every region, so any offset fits them.
    fn offset_fits(&self, side: i32, offset: i32) -> bool {
        match (self.quad_bounds, side) {
            (None, _) => true,
            (Some([least, _]), 0) => offset >= least,
            (Some([_, most]), _) => offset <= most,
        }
    }

    /// The values with a draw of some window redrawn that have a group in that window.
    fn redrawn(&self) -> &[u64] {
        self.redrawn.get_or_init(|| {
            let draws = Draws::new(self.group);
            // Every window's eight draws, and each one's redrawing states, in parallel.
            let mut out: Vec<u64> = (0..self.windows.len() * 8)
                .into_par_iter()
                .flat_map(|k| {
                    let (w, draw) = (k / 8, k % 8);
                    draws
                        .states()
                        .into_par_iter()
                        .map(move |state| draws.seed(self.windows[w], draw, state))
                        .filter(move |&seed| self.window_has_group(seed, w))
                })
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        })
    }
}

/// `salt + x · REGION_X + z · REGION_Z`: what region `(x, z)`'s seed adds to the world's.
fn window_offset(salt: i32, x: i32, z: i32) -> u64 {
    i64::from(salt)
        .wrapping_add(i64::from(x).wrapping_mul(REGION_X))
        .wrapping_add(i64::from(z).wrapping_mul(REGION_Z)) as u64
}

/// The inverse of the LCG's multiplier mod 2⁴⁸, by Newton's iteration: each step doubles the
/// bits that are right, from the three an odd number's own inverse has.
fn inverse_multiplier() -> u64 {
    let a = LEGACY_MULTIPLIER as u64;
    let mut inverse = a;
    for _ in 0..6 {
        inverse = inverse.wrapping_mul(2_u64.wrapping_sub(a.wrapping_mul(inverse)));
    }
    inverse & LOWER
}

/// Running the LCG back from a state that redraws, to the seed that reaches it.
#[derive(Debug, Clone, Copy)]
struct Draws {
    salt: i32,
    /// The first state whose `next(31)` is redrawn: the top `2³¹ mod n` values, shifted up.
    first_redrawn: u64,
    /// The LCG's multiplier's inverse mod 2⁴⁸.
    inverse: u64,
}

impl Draws {
    fn new(group: Group) -> Draws {
        let bound = (group.spread.spacing - group.spread.separation) as u64;
        Draws {
            salt: group.salt,
            first_redrawn: ((1_u64 << 31) - (1_u64 << 31) % bound) << 17,
            inverse: inverse_multiplier(),
        }
    }

    /// Every state a draw is redrawn from.
    fn states(self) -> std::ops::RangeInclusive<u64> {
        self.first_redrawn..=LOWER
    }

    /// The lower-48 value whose draw `draw` of window `[x, z]` reaches `state` on its first try:
    /// draws 0 to 7 are each region's, in the window's order, x then z.
    fn seed(self, [x, z]: [i32; 2], draw: usize, state: u64) -> u64 {
        let [dx, dz] = [[0, 0], [1, 0], [0, 1], [1, 1]][draw / 2];
        let mut s = state;
        // The x draw is the first step after `setSeed`, the z draw the second.
        for _ in 0..=draw % 2 {
            s = s
                .wrapping_sub(LEGACY_INCREMENT as u64)
                .wrapping_mul(self.inverse)
                & LOWER;
        }
        // setSeed's scramble, undone: it XORs the multiplier in.
        let region_seed = s ^ LEGACY_MULTIPLIER as u64;
        region_seed.wrapping_sub(window_offset(self.salt, x + dx, z + dz)) & LOWER
    }
}

/// Every lower-48 value whose placement redraws one of window `window`'s eight draws, on its
/// first try: the region's first draw (x) or second (z) in the top `2³¹ mod n` of `next(31)`.
/// Each is found from the state that redraws, by running the LCG back to the seed.
pub fn redrawn_seeds(group: Group, window: [i32; 2]) -> impl Iterator<Item = u64> {
    let draws = Draws::new(group);
    (0..8).flat_map(move |draw| {
        draws
            .states()
            .map(move |state| draws.seed(window, draw, state))
    })
}

#[cfg(test)]
mod tests {
    use spyglass_structure::SpreadType;

    use super::*;

    fn everywhere(_: [i32; 2], _: [i32; 2]) -> bool {
        true
    }

    fn huts(size: usize, radius: u32) -> Group {
        Group {
            spread: RandomSpread {
                spacing: 32,
                separation: 8,
                spread_type: SpreadType::Linear,
            },
            salt: 12_345,
            footprint: [7, 9],
            size,
            radius,
        }
    }

    /// Whether `seed`'s placement redraws a draw in the window at `window`: its first or second
    /// state's top 31 bits are in the top `2³¹ mod n`, stepping the LCG forwards.
    fn redraws(group: Group, window: [i32; 2], seed: u64) -> bool {
        let bound = (group.spread.spacing - group.spread.separation) as u64;
        [[0, 0], [1, 0], [0, 1], [1, 1]].iter().any(|&[dx, dz]| {
            let offset = window_offset(group.salt, window[0] + dx, window[1] + dz);
            let mut state = (seed.wrapping_add(offset) ^ LEGACY_MULTIPLIER as u64) & LOWER;
            (0..2).any(|_| {
                state = state
                    .wrapping_mul(LEGACY_MULTIPLIER as u64)
                    .wrapping_add(LEGACY_INCREMENT as u64)
                    & LOWER;
                (state >> 17) >= (1 << 31) - (1 << 31) % bound
            })
        })
    }

    /// The fast test against the plain one, on every value a quad walk's residues list in a
    /// range: the game's draws, the hut's piece and the largest group, with no shortcuts.
    #[test]
    fn the_fast_test_is_the_plain_one() {
        let group = Group {
            salt: 14_357_620,
            ..huts(4, 128)
        };
        let walk = SpotWalk::new(group, [-2000, -2000], [2000, 2000], everywhere).unwrap();
        let mask = (1_u64 << walk.bits) - 1;
        let start = 0x0000_1234_5000_0000_u64 & !mask;
        let listed: Vec<(u64, usize)> = (0..64)
            .flat_map(|block| {
                walk.residues
                    .iter()
                    .map(move |&(r, w)| (start + (block << walk.bits) + u64::from(r), w as usize))
            })
            .collect();
        let plain = |seed: u64, window: usize| {
            let [x, z] = walk.windows[window];
            let boxes: Vec<BoundingBox> = [[0, 0], [1, 0], [0, 1], [1, 1]]
                .iter()
                .map(|&[dx, dz]| {
                    let chunk = group
                        .spread
                        .cell_chunk(seed as i64, group.salt, x + dx, z + dz);
                    ScatteredPiece::new(seed as i64, chunk, [7, 7, 9]).bounds
                })
                .collect();
            let anywhere = |_: i32| Some([i32::MIN, i32::MAX]);
            let (found, _) = largest_spot_group(&boxes, 128, 4, |g| {
                smallest_spot_horizontal(g, 128, anywhere)
            });
            found.len() >= 4
        };
        let quads = listed
            .par_iter()
            .filter(|&&(seed, w)| {
                let fast = walk.window_has_group(seed, w);
                assert_eq!(fast, plain(seed, w), "{seed} in window {w}");
                fast
            })
            .count();
        assert!(quads > 2, "{quads} quads");
    }

    #[test]
    fn fast_draws_are_next_int() {
        use spyglass_rng::LegacyRandomSource;
        let mut state = 0x243f_6a88_85a3_08d3_u64;
        for bound in [24, 6, 27, 40, 1000, 4095] {
            let draws = FastDraws::new(bound);
            for _ in 0..50_000 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let mut random = LegacyRandomSource::new(state as i64);
                let mut fast = FastDraws::seeded(state);
                for _ in 0..2 {
                    match draws.draw(&mut fast) {
                        Some(d) => assert_eq!(d, random.next_int_bounded(bound), "{state}"),
                        None => break,
                    }
                }
            }
            // Redraws are exactly the top of next(31).
            let mut top = (u64::from(draws.first_redrawn) << 17) - 1;
            assert!(draws.draw(&mut back(top)).is_some());
            top += 1;
            assert!(draws.draw(&mut back(top)).is_none());
        }
    }

    /// The state one step before `state`.
    fn back(state: u64) -> u64 {
        state
            .wrapping_sub(LEGACY_INCREMENT as u64)
            .wrapping_mul(inverse_multiplier())
            & LOWER
    }

    #[test]
    fn redrawn_seeds_redraw() {
        let group = huts(2, 80);
        let window = [3, -5];
        let seeds: Vec<u64> = redrawn_seeds(group, window).collect();
        // Eight draws, each with 8 · 2¹⁷ redrawing states.
        assert_eq!(seeds.len(), 8 * (8 << 17));
        assert!(
            seeds
                .iter()
                .step_by(997)
                .all(|&s| redraws(group, window, s))
        );
    }

    /// The candidates of `walk` in `start..end`, against every value in it: a value is listed
    /// exactly when one of the walk's windows has a group, by the game's draws and turns.
    fn agrees_with_brute_force(walk: &SpotWalk, start: u64, end: u64) -> (usize, usize) {
        let mut listed = Vec::new();
        walk.candidates(start, end, &mut listed);
        assert!(listed.windows(2).all(|w| w[0] < w[1]));
        let expected: Vec<u64> = (start..end)
            .into_par_iter()
            .filter(|&v| (0..walk.windows.len()).any(|w| walk.window_has_group(v, w)))
            .collect();
        assert_eq!(listed, expected, "{start}..{end}");
        let redrawn = (start..end)
            .into_par_iter()
            .filter(|&v| walk.windows.iter().any(|&w| redraws(walk.group, w, v)))
            .count();
        (listed.len(), redrawn)
    }

    #[test]
    fn the_walk_lists_every_group_and_nothing_else() {
        // Pairs within 80 across a few windows: common enough to find, rare enough to skip.
        // Regions -1 and 0 along each axis are one window; regions -2 to 1, three.
        let near = SpotWalk::new(huts(2, 80), [-300, -300], [300, 300], everywhere).unwrap();
        assert_eq!(near.windows, [[-1, -1]]);
        // Nine windows of pairs within 80 would make about half the values candidates, which
        // isn't worth walking; quads are.
        assert!(SpotWalk::new(huts(2, 80), [-600, -600], [600, 600], everywhere).is_none());
        let wide = SpotWalk::new(huts(4, 128), [-600, -600], [600, 600], everywhere).unwrap();
        assert_eq!(wide.windows.len(), 9);
        let walk = SpotWalk::new(huts(2, 80), [0, 0], [0, 0], everywhere).unwrap();
        assert_eq!(walk.windows, [[-1, -1]]);
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let (mut found, mut redrawn) = (0, 0);
        // Ranges of whole residue blocks, and ranges around values that redraw.
        let mut ranges: Vec<(u64, u64)> = (0..1)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let start = state & LOWER & !((1 << 20) - 1);
                (start, start + (1 << 20))
            })
            .collect();
        for window in [[-1, -1]] {
            for seed in redrawn_seeds(walk.group, window).step_by(150_001) {
                ranges.push((seed.saturating_sub(64), (seed + 64).min(LOWER + 1)));
            }
        }
        for (start, end) in ranges {
            let (f, r) = agrees_with_brute_force(&walk, start, end);
            found += f;
            redrawn += r;
        }
        assert!(
            found > 100 && redrawn > 5,
            "{found} found, {redrawn} redrawn"
        );
    }
}

#[cfg(test)]
mod timing {
    use super::*;
    use spyglass_structure::SpreadType;

    #[test]
    #[ignore = "a timing"]
    fn time_candidates() {
        let group = Group {
            spread: RandomSpread {
                spacing: 32,
                separation: 8,
                spread_type: SpreadType::Linear,
            },
            salt: 14_357_620,
            footprint: [7, 9],
            size: 4,
            radius: 128,
        };
        let t = std::time::Instant::now();
        let walk = SpotWalk::new(group, [-2000, -2000], [2000, 2000], |low, high| {
            // A disc of 2,000 around 0,0, within 128 of the window.
            let near = [0, 1].map(|i| i64::from(0.clamp(low[i], high[i])));
            near[0] * near[0] + near[1] * near[1] <= (2000_i64 + 128).pow(2)
        })
        .unwrap();
        println!(
            "{} windows, {} residues, new in {:?}",
            walk.windows.len(),
            walk.residues.len(),
            t.elapsed()
        );
        let t = std::time::Instant::now();
        let _ = walk.redrawn();
        println!("redrawn {} in {:?}", walk.redrawn().len(), t.elapsed());
        let t = std::time::Instant::now();
        let mut out = Vec::new();
        walk.candidates(1 << 40, (1 << 40) + (1 << 30), &mut out);
        println!("2^30 values: {} candidates in {:?}", out.len(), t.elapsed());
    }
}
