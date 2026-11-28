//! Spots: the block position in range of every block of some boxes, with the farthest block as
//! close as it can be (ADR 0080, `docs/specs/search.md#outcomes`).
//!
//! A box's farthest block from a spot is a corner, and along each axis the farthest side alone
//! decides it, so a spot's farthest distance² is `max over boxes of fx² + fy² + fz²`, where `fx`
//! is the spot's distance to the box's farther x side. Each term is strictly convex in each
//! coordinate, so their maximum is too. Along one column the best z is then found by binary
//! search on the sign of the next step, and the columns and heights around it are scanned,
//! skipping those whose x (or y) alone already exceeds the best found. The search is over
//! integers throughout, so it's exact.

use spyglass_structure::BoundingBox;

/// A spot and its farthest block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot<const N: usize> {
    /// `[x, z]`, or `[x, y, z]` with heights, as in [`distance_sqr`](crate::distance_sqr).
    pub position: [i32; N],
    /// The farthest block center's distance², `dx² + dz²` or `dx² + dy² + dz²`.
    pub farthest_sqr: u64,
}

/// The spot in range of every block of `boxes` horizontally, within `radius` of each, with the
/// least farthest distance; ties go to the least z, then x. `column(x)` is the z range, inclusive,
/// that the spot may take at x, or `None` if none. `None` if no spot is in range, or `boxes` is
/// empty.
pub fn smallest_spot_horizontal(
    boxes: &[BoundingBox],
    radius: u32,
    column: impl Fn(i32) -> Option<[i32; 2]>,
) -> Option<Spot<2>> {
    let limit = i64::from(radius).pow(2);
    let heights = vec![0; boxes.len()];
    best_in_layer(boxes, &heights, i64::from(radius), limit, &column).map(|best| Spot {
        position: [best.x, best.z],
        farthest_sqr: best.value.unsigned_abs(),
    })
}

/// [`smallest_spot_horizontal`] in three dimensions: every block of every box within `radius`
/// of the spot, ties going to the least y, then z, then x.
pub fn smallest_spot(
    boxes: &[BoundingBox],
    radius: u32,
    column: impl Fn(i32) -> Option<[i32; 2]>,
) -> Option<Spot<3>> {
    let reach = i64::from(radius);
    let limit = reach.pow(2);
    let (low, high) = axis_range(boxes, 1, reach)?;
    let mut best: Option<(i64, i64, Layer)> = None;
    let mut heights = vec![0; boxes.len()];
    for y in low..=high {
        for (height, b) in heights.iter_mut().zip(boxes) {
            *height = farther_side(y, b, 1).pow(2);
        }
        // Every spot at this height is at least this far from its farthest block.
        let floor = heights.iter().copied().max().unwrap_or(0);
        let bound = best.map_or(limit, |(value, ..)| value);
        if floor > bound {
            continue;
        }
        if let Some(layer) = best_in_layer(boxes, &heights, reach, bound, &column) {
            // Heights rise, so an equal value at a later height loses.
            if best.is_none_or(|(value, ..)| layer.value < value) {
                best = Some((layer.value, y, layer));
            }
        }
    }
    best.map(|(value, y, layer)| Spot {
        position: [layer.x, y as i32, layer.z],
        farthest_sqr: value.unsigned_abs(),
    })
}

/// The largest group of `boxes` (up to `cap` members) that one spot is in range of, as
/// indices, the first such group in index order, with the spot `spot` finds for it: `spot` is
/// [`smallest_spot_horizontal`] or [`smallest_spot`] with the radius and place. Empty, with no
/// spot, if no box has one.
///
/// A branch-and-bound search, as for [`largest_group`](crate::largest_group): a group grows
/// only with later boxes that a spot still fits, and only boxes whose sides are within `2 ·
/// radius` of each other's along x and z are tried together, which every group needs.
pub fn largest_spot_group<const N: usize>(
    boxes: &[BoundingBox],
    radius: u32,
    cap: usize,
    spot: impl Fn(&[BoundingBox]) -> Option<Spot<N>>,
) -> (Vec<usize>, Option<Spot<N>>) {
    let span = 2 * i64::from(radius);
    let close = |a: usize, b: usize| {
        [0, 2].into_iter().all(|axis| {
            let (a, b) = (&boxes[a], &boxes[b]);
            let low = a.min[axis].min(b.min[axis]);
            let high = a.max[axis].max(b.max[axis]);
            i64::from(high) - i64::from(low) <= span
        })
    };
    let fits = |group: &[usize]| {
        let members: Vec<BoundingBox> = group.iter().map(|&i| boxes[i]).collect();
        spot(&members).is_some()
    };
    let mut search = GroupSearch {
        best: Vec::new(),
        group: Vec::new(),
        cap,
        close: &close,
        fits: &fits,
    };
    for i in 0..boxes.len() {
        if search.best.len() >= cap {
            break;
        }
        if !fits(&[i]) {
            continue;
        }
        let rest: Vec<usize> = (i + 1..boxes.len()).filter(|&j| close(i, j)).collect();
        search.group.push(i);
        search.extend(&rest);
        search.group.pop();
    }
    let best = search.best;
    let members: Vec<BoundingBox> = best.iter().map(|&i| boxes[i]).collect();
    let found = if best.is_empty() {
        None
    } else {
        spot(&members)
    };
    (best, found)
}

/// The boxes, by index ascending, that can be in a group of `size` with one spot within
/// `radius` of every block: those with at least `size - 1` others whose sides along x and z
/// are, with their own, within twice the radius. Every member of such a group is one, so a
/// group of `size` found among them is one among all. Sorted along x, so only neighbours are
/// compared.
pub fn group_candidates(boxes: &[BoundingBox], radius: u32, size: usize) -> Vec<usize> {
    let span = 2 * i64::from(radius);
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by_key(|&i| boxes[i].min[0]);
    let close = |a: &BoundingBox, b: &BoundingBox| {
        [0, 2].into_iter().all(|axis| {
            let low = a.min[axis].min(b.min[axis]);
            let high = a.max[axis].max(b.max[axis]);
            i64::from(high) - i64::from(low) <= span
        })
    };
    let mut kept: Vec<usize> = (0..order.len())
        .filter(|&k| {
            let here = &boxes[order[k]];
            // Boxes sorted by their least x: any close one starts within the span of this one's.
            let mut near = 0;
            for &j in order[..k].iter().rev() {
                if i64::from(here.max[0]) - i64::from(boxes[j].min[0]) > span {
                    break;
                }
                near += usize::from(close(here, &boxes[j]));
            }
            for &j in &order[k + 1..] {
                if i64::from(boxes[j].min[0]) - i64::from(here.min[0]) > span {
                    break;
                }
                near += usize::from(close(here, &boxes[j]));
            }
            near + 1 >= size
        })
        .map(|k| order[k])
        .collect();
    kept.sort_unstable();
    kept
}

/// [`largest_spot_group`]'s search state.
struct GroupSearch<'a> {
    best: Vec<usize>,
    group: Vec<usize>,
    cap: usize,
    /// Whether two boxes can be in one group.
    close: &'a dyn Fn(usize, usize) -> bool,
    /// Whether a group has a spot.
    fits: &'a dyn Fn(&[usize]) -> bool,
}

impl GroupSearch<'_> {
    /// Grows the group, which has a spot, with members of `rest`, keeping the largest in
    /// `best`.
    fn extend(&mut self, rest: &[usize]) {
        if self.group.len() > self.best.len() {
            self.best.clone_from(&self.group);
        }
        for (k, &next) in rest.iter().enumerate() {
            if self.best.len() >= self.cap || self.group.len() + rest.len() - k <= self.best.len() {
                return;
            }
            self.group.push(next);
            if (self.fits)(&self.group) {
                let narrowed: Vec<usize> = rest[k + 1..]
                    .iter()
                    .copied()
                    .filter(|&j| (self.close)(next, j))
                    .collect();
                self.extend(&narrowed);
            }
            self.group.pop();
        }
    }
}

/// The best spot found at one height.
#[derive(Debug, Clone, Copy)]
struct Layer {
    /// Farthest distance².
    value: i64,
    x: i32,
    z: i32,
}

/// The least farthest distance² at one height, at most `bound`, where `heights[i]` is box i's
/// farther y side's distance², and its spot, least z then x on ties.
fn best_in_layer(
    boxes: &[BoundingBox],
    heights: &[i64],
    reach: i64,
    bound: i64,
    column: &impl Fn(i32) -> Option<[i32; 2]>,
) -> Option<Layer> {
    let (x_low, x_high) = axis_range(boxes, 0, reach)?;
    let (z_low, z_high) = axis_range(boxes, 2, reach)?;
    let mut best: Option<Layer> = None;
    let mut across = vec![0; boxes.len()];
    for x in x_low..=x_high {
        let x = x as i32; // within a box's x ± reach, so an i32 coordinate
        let Some([column_low, column_high]) = column(x) else {
            continue;
        };
        let low = z_low.max(i64::from(column_low));
        let high = z_high.min(i64::from(column_high));
        if low > high {
            continue;
        }
        for ((sum, b), height) in across.iter_mut().zip(boxes).zip(heights) {
            *sum = height + farther_side(i64::from(x), b, 0).pow(2);
        }
        let bound = best.map_or(bound, |b| b.value);
        if across.iter().copied().max().unwrap_or(0) > bound {
            continue;
        }
        let value = |z: i64| -> i64 {
            across
                .iter()
                .zip(boxes)
                .map(|(sum, b)| sum + farther_side(z, b, 2).pow(2))
                .max()
                .unwrap_or(0)
        };
        // The least z whose next step doesn't go down: the least minimum on [low, high], since
        // the steps of a strictly convex function only grow.
        let (mut lo, mut hi) = (low, high);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if value(mid + 1) >= value(mid) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let found = Layer {
            value: value(lo),
            x,
            z: lo as i32,
        };
        // Columns run up x, so only a lower value, or a lower z at the same value, wins.
        if found.value <= bound && best.is_none_or(|b| (found.value, found.z) < (b.value, b.z)) {
            best = Some(found);
        }
    }
    best
}

/// The spot's distance along `axis` to `b`'s farther side.
fn farther_side(t: i64, b: &BoundingBox, axis: usize) -> i64 {
    (t - i64::from(b.min[axis])).max(i64::from(b.max[axis]) - t)
}

/// The coordinates along `axis` within `reach` of both sides of every box, or `None` if there
/// are none.
fn axis_range(boxes: &[BoundingBox], axis: usize, reach: i64) -> Option<(i64, i64)> {
    let low = boxes.iter().map(|b| i64::from(b.max[axis])).max()? - reach;
    let high = boxes.iter().map(|b| i64::from(b.min[axis])).min()? + reach;
    (low <= high).then_some((low, high))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(min: [i32; 3], max: [i32; 3]) -> BoundingBox {
        BoundingBox { min, max }
    }

    fn anywhere(_: i32) -> Option<[i32; 2]> {
        Some([i32::MIN, i32::MAX])
    }

    /// Every spot in a cube around the boxes, the plain way.
    fn brute<const N: usize>(
        boxes: &[BoundingBox],
        radius: u32,
        column: impl Fn(i32) -> Option<[i32; 2]>,
    ) -> Option<Spot<N>> {
        let limit = u64::from(radius).pow(2);
        let span = |axis: usize| {
            let low = boxes.iter().map(|b| b.min[axis]).min().unwrap() - radius as i32;
            let high = boxes.iter().map(|b| b.max[axis]).max().unwrap() + radius as i32;
            low..=high
        };
        let ys = if N == 3 { span(1) } else { 0..=0 };
        let mut best: Option<(u64, i32, i32, i32)> = None;
        for y in ys {
            for z in span(2) {
                for x in span(0) {
                    if !column(x).is_some_and(|[lo, hi]| lo <= z && z <= hi) {
                        continue;
                    }
                    let farthest = boxes
                        .iter()
                        .map(|b| {
                            let far = |t: i32, axis: usize| {
                                u64::from(
                                    (t - b.min[axis]).abs().max((t - b.max[axis]).abs()) as u32
                                )
                                .pow(2)
                            };
                            far(x, 0) + far(z, 2) + if N == 3 { far(y, 1) } else { 0 }
                        })
                        .max()
                        .unwrap();
                    let key = (farthest, y, z, x);
                    if farthest <= limit && best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
            }
        }
        best.map(|(farthest_sqr, y, z, x)| Spot {
            position: if N == 3 {
                std::array::from_fn(|i| [x, y, z][i])
            } else {
                std::array::from_fn(|i| [x, z][i])
            },
            farthest_sqr,
        })
    }

    #[test]
    fn a_hut_on_its_own() {
        // 7 × 9 across, 7 high: the best spot is the middle block, 3 and 4 from the sides.
        let hut = [bx([0, 64, 0], [6, 70, 8])];
        let spot = smallest_spot_horizontal(&hut, 128, anywhere).unwrap();
        assert_eq!(
            spot,
            Spot {
                position: [3, 4],
                farthest_sqr: 9 + 16
            }
        );
        let spot = smallest_spot(&hut, 128, anywhere).unwrap();
        assert_eq!(
            spot,
            Spot {
                position: [3, 67, 4],
                farthest_sqr: 9 + 9 + 16
            }
        );
        // Even sides tie: 0..=7 has 3 and 4 equally good, and the lower wins.
        let even = [bx([0, 0, 0], [7, 0, 7])];
        assert_eq!(
            smallest_spot_horizontal(&even, 10, anywhere)
                .unwrap()
                .position,
            [3, 3]
        );
        assert_eq!(smallest_spot_horizontal(&hut, 4, anywhere), None);
        assert_eq!(
            smallest_spot_horizontal(&hut, 5, anywhere)
                .unwrap()
                .farthest_sqr,
            25
        );
        assert_eq!(smallest_spot_horizontal(&[], 5, anywhere), None);
    }

    #[test]
    fn the_place_limits_the_spot() {
        let boxes = [bx([0, 0, 0], [0, 0, 0]), bx([20, 0, 0], [20, 0, 0])];
        assert_eq!(
            smallest_spot_horizontal(&boxes, 20, anywhere)
                .unwrap()
                .position,
            [10, 0]
        );
        // Only x 15 and up, z 3 and up.
        let column = |x: i32| (x >= 15).then_some([3, 100]);
        let spot = smallest_spot_horizontal(&boxes, 20, column).unwrap();
        assert_eq!(
            spot,
            Spot {
                position: [15, 3],
                farthest_sqr: 15 * 15 + 9
            }
        );
        assert_eq!(smallest_spot_horizontal(&boxes, 15, column), None);
    }

    #[test]
    fn groups_match_brute_force() {
        let mut state = 0x9e37_79b9_u32;
        let mut next = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % n) as i32
        };
        let mut sizes = [0; 7];
        for round in 0..300 {
            let count = 1 + next(6) as usize;
            let boxes: Vec<BoundingBox> = (0..count)
                .map(|_| {
                    let min = [next(120), next(10), next(120)];
                    bx(min, [min[0] + next(9), min[1] + 6, min[2] + next(9)])
                })
                .collect();
            let radius = 10 + next(50) as u32;
            let spot = |g: &[BoundingBox]| smallest_spot_horizontal(g, radius, anywhere);
            let largest = (1_u32..1 << count)
                .filter(|mask| {
                    let members: Vec<BoundingBox> = (0..count)
                        .filter(|i| mask >> i & 1 == 1)
                        .map(|i| boxes[i])
                        .collect();
                    spot(&members).is_some()
                })
                .map(u32::count_ones)
                .max()
                .unwrap_or(0) as usize;
            let (group, found) = largest_spot_group(&boxes, radius, 64, spot);
            assert_eq!(
                group.len(),
                largest,
                "round {round}: {boxes:?} within {radius}"
            );
            assert_eq!(found.is_some(), largest > 0);
            assert!(group.windows(2).all(|w| w[0] < w[1]));
            let capped = largest_spot_group(&boxes, radius, 2, spot).0;
            assert_eq!(capped.len(), largest.min(2));
            sizes[largest] += 1;
        }
        // Groups of every size from one to four turn up (one box always has a spot here).
        assert!(sizes[1..5].iter().all(|&n| n > 0), "{sizes:?}");
    }

    #[test]
    fn group_candidates_keep_every_group() {
        let mut state = 0x6a09_e667_u32;
        let mut next = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % n) as i32
        };
        for round in 0..200 {
            let boxes: Vec<BoundingBox> = (0..12)
                .map(|_| {
                    let min = [next(300), 0, next(300)];
                    bx(min, [min[0] + 6 + next(3), 6, min[2] + 6 + next(3)])
                })
                .collect();
            let (radius, size) = (30 + next(40) as u32, 2 + next(3) as usize);
            let kept = group_candidates(&boxes, radius, size);
            let spot = |g: &[BoundingBox]| smallest_spot_horizontal(g, radius, anywhere);
            let (all, _) = largest_spot_group(&boxes, radius, size, spot);
            let among: Vec<BoundingBox> = kept.iter().map(|&i| boxes[i]).collect();
            let (some, _) = largest_spot_group(&among, radius, size, spot);
            // A whole group is found among the kept boxes exactly when among all of them.
            assert_eq!(all.len() >= size, some.len() >= size, "round {round}");
            assert!(kept.windows(2).all(|w| w[0] < w[1]));
            if all.len() >= size {
                assert!(all.iter().all(|i| kept.contains(i)), "round {round}");
            }
        }
    }

    #[test]
    fn far_out_coordinates() {
        let at = 29_999_000;
        let boxes = [
            bx([at, -64, -at], [at + 6, -58, -at + 8]),
            bx([at + 200, 600, -at], [at + 208, 606, -at + 6]),
        ];
        let spot = smallest_spot_horizontal(&boxes, 256, anywhere).unwrap();
        assert_eq!(spot, brute::<2>(&boxes, 256, anywhere).unwrap());
        assert_eq!(smallest_spot(&boxes, 256, anywhere), None);
    }

    #[test]
    fn spots_match_brute_force() {
        let mut state = 0x2545_f491_u32;
        let mut next = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % n) as i32
        };
        let mut found = [0, 0];
        for round in 0..200 {
            let count = 1 + next(4) as usize;
            let boxes: Vec<BoundingBox> = (0..count)
                .map(|_| {
                    let min = [next(20) - 10, next(10) - 5, next(20) - 10];
                    bx(min, [min[0] + next(6), min[1] + next(4), min[2] + next(6)])
                })
                .collect();
            let radius = 4 + next(13) as u32;
            let (cx, cz, r) = (next(20) - 10, next(20) - 10, next(16));
            // A disc of radius r, or anywhere on odd rounds.
            let disc = |x: i32| {
                if round % 2 == 1 {
                    return Some([i32::MIN, i32::MAX]);
                }
                let dx = x - cx;
                let left = r * r - dx * dx;
                (left >= 0).then(|| {
                    let h = (0..).take_while(|h| h * h <= left).last().unwrap();
                    [cz - h, cz + h]
                })
            };
            let horizontal = smallest_spot_horizontal(&boxes, radius, disc);
            let spot = smallest_spot(&boxes, radius, disc);
            found[0] += usize::from(horizontal.is_some());
            found[1] += usize::from(spot.is_some());
            assert_eq!(
                horizontal,
                brute::<2>(&boxes, radius, disc),
                "round {round}, horizontal: {boxes:?} within {radius}"
            );
            assert_eq!(
                spot,
                brute::<3>(&boxes, radius, disc),
                "round {round}: {boxes:?} within {radius}"
            );
        }
        // Both outcomes are common, so the comparison means something.
        assert!(found.iter().all(|&n| (40..160).contains(&n)), "{found:?}");
    }
}
