//! Places in blocks and the grid of samples over them, shared by the search's biome, terrain
//! and flower constraints and by area statistics, so the two never sample a place differently
//! (`docs/specs/search.md#biome-sampling`, ADR 0083).

use spyglass_search::distance_sqr;

/// A place in blocks.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Area {
    /// The blocks at most `radius` from `centre`.
    Disc { centre: [i32; 2], radius: u32 },
    /// The blocks in `min..=max`, corners included.
    Box { min: [i32; 2], max: [i32; 2] },
}

impl Area {
    /// The bounding box, corners included.
    pub(crate) fn bounds(self) -> ([i32; 2], [i32; 2]) {
        match self {
            Area::Disc { centre, radius } => {
                let r = radius as i32; // at most 32,767
                (centre.map(|c| c - r), centre.map(|c| c + r))
            }
            Area::Box { min, max } => (min, max),
        }
    }

    /// The radius scores are graded over; 0 for a box, where every feature earns 1,000.
    pub(crate) fn radius(self) -> u32 {
        match self {
            Area::Disc { radius, .. } => radius,
            Area::Box { .. } => 0,
        }
    }

    /// `p`'s distance from the centre if it's in the place (0 in a box).
    pub(crate) fn distance(self, p: [i32; 2]) -> Option<u32> {
        match self {
            Area::Disc { centre, radius } => within(centre, p, radius),
            Area::Box { min, max } => {
                (min[0] <= p[0] && p[0] <= max[0] && min[1] <= p[1] && p[1] <= max[1]).then_some(0)
            }
        }
    }

    /// The z range, inclusive, of the place's blocks at `x`, or `None` if it has none there.
    pub(crate) fn column(self, x: i32) -> Option<[i32; 2]> {
        match self {
            Area::Disc { centre, radius } => {
                let across = i64::from(x) - i64::from(centre[0]);
                let left = i64::from(radius).pow(2) - across * across;
                // At most a radius, 32,767.
                let half = u64::try_from(left).ok()?.isqrt() as i32;
                Some([centre[1] - half, centre[1] + half])
            }
            Area::Box { min, max } => (min[0] <= x && x <= max[0]).then_some([min[1], max[1]]),
        }
    }

    /// Whether any block of chunk `[cx, cz]` is in the place.
    pub(crate) fn touches_chunk(self, [cx, cz]: [i32; 2]) -> bool {
        let (lo, hi) = ([cx * 16, cz * 16], [cx * 16 + 15, cz * 16 + 15]);
        match self {
            Area::Disc { centre, .. } => {
                let nearest = [0, 1].map(|i| centre[i].clamp(lo[i], hi[i]));
                self.distance(nearest).is_some()
            }
            Area::Box { min, max } => (0..2).all(|i| lo[i] <= max[i] && min[i] <= hi[i]),
        }
    }

    /// Whether chunk `chunk` or one of its eight neighbours touches the place: what a container
    /// in the place may have been placed by.
    pub(crate) fn near_chunk(self, [cx, cz]: [i32; 2]) -> bool {
        (-1..=1).any(|dz| (-1..=1).any(|dx| self.touches_chunk([cx + dx, cz + dz])))
    }

    /// The biome grid's points, z then x, each with its distance from the centre.
    pub(crate) fn grid(self, step: u32) -> Vec<([i32; 2], u32)> {
        let step = i64::from(step);
        let mut out = Vec::new();
        match self {
            Area::Disc { centre, radius } => {
                // The square of steps around the centre that holds the disc, then the points
                // in it.
                let steps = i64::from(radius) / step;
                for j in -steps..=steps {
                    for i in -steps..=steps {
                        let (dx, dz) = (i * step, j * step);
                        let squared = dx * dx + dz * dz;
                        if squared <= i64::from(radius).pow(2) {
                            // Inside the disc, so within the world's coordinates.
                            let p = [centre[0] + dx as i32, centre[1] + dz as i32];
                            out.push((p, squared.unsigned_abs().isqrt() as u32));
                        }
                    }
                }
            }
            Area::Box { min, max } => {
                let count = |a: i32, b: i32| i64::from(b - a) / step;
                for j in 0..=count(min[1], max[1]) {
                    for i in 0..=count(min[0], max[0]) {
                        out.push(([min[0] + (i * step) as i32, min[1] + (j * step) as i32], 0));
                    }
                }
            }
        }
        out
    }
}

/// `b`'s distance from `a`, `isqrt(dx² + dz²)`, if it's at most `radius`.
pub(crate) fn within(a: [i32; 2], b: [i32; 2], radius: u32) -> Option<u32> {
    let squared = distance_sqr(a, b);
    (squared <= u64::from(radius).pow(2)).then(|| squared.isqrt() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_round_down() {
        assert_eq!(within([0, 0], [3, 4], 5), Some(5));
        assert_eq!(within([0, 0], [3, 4], 4), None);
        assert_eq!(within([0, 0], [1, 1], 1), None);
        assert_eq!(within([0, 0], [7, 7], 10), Some(9));
        assert_eq!(
            within([-30_000_000, 0], [-29_967_233, 0], 32_767),
            Some(32_767)
        );
    }

    #[test]
    fn grids_follow_the_place() {
        let disc = Area::Disc {
            centre: [100, -100],
            radius: 16,
        };
        let points: Vec<_> = disc.grid(16).into_iter().map(|(p, _)| p).collect();
        assert_eq!(
            points,
            [
                [100, -116],
                [84, -100],
                [100, -100],
                [116, -100],
                [100, -84]
            ]
        );
        let square = Area::Box {
            min: [0, 0],
            max: [20, 10],
        };
        assert_eq!(square.grid(10).len(), 6);
        assert_eq!(
            Area::Disc {
                centre: [5, 5],
                radius: 0
            }
            .grid(16),
            [([5, 5], 0)]
        );
    }
}
