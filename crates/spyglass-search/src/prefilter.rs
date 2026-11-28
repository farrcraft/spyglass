//! The placement prefilter: necessary conditions for required constraints that the seed's lower
//! 48 bits decide (ADR 0021; `docs/specs/structure-placement.md#the-lower-48-bits`).
//!
//! A filter may reject a seed only if the full evaluation would too. Each one counts placement
//! chunks, a superset of the structure starts, so it bounds a count from above, and it can only
//! refute "at least N". Slime chunks are exact. Spawn anchors are unknown here, so their discs
//! are widened to every place the spawn can be: [`SPAWN_REACH`] in the Overworld, and as far as
//! that reaches when converted into another dimension.

use spyglass_structure::{
    BoundingBox, PlacementKind, SPAWNING_REACH, SeedPlacements, StructureSets, is_slime_chunk,
};

use crate::group::{distance_sqr, largest_group};
use crate::query::{Anchor, Constraint, Count, Importance, Kind, Place, Region};
use crate::spot::{group_candidates, largest_spot_group, smallest_spot_horizontal};
use crate::walk::{Group, SpotWalk};

/// The farthest the spawn can be from (0, 0): its climate search looks within 2,048 blocks of
/// (0, 0), then within 512 of the best so far (`docs/specs/spawn.md`).
pub const SPAWN_REACH: u32 = 2048 + 512;

/// The structures a constraint names, as indices into [`StructureSets::structures`].
#[derive(Debug, Clone, Default)]
pub struct Named<'a> {
    /// What's counted, for structure counts and clusters.
    pub target: Option<&'a [usize]>,
    /// Each structure anchor's structures, outermost first, if every anchor is in the same
    /// dimension; a region anchored in another dimension isn't filtered.
    pub anchors: Option<Vec<&'a [usize]>>,
}

/// The placement prefilter for one query.
#[derive(Debug, Clone)]
pub struct Prefilter {
    /// One per required constraint the lower 48 bits can refute; a seed must pass them all.
    filters: Vec<Filter>,
    /// The first spot filter's walk, if it has one: every value the filters pass is among its
    /// candidates.
    walk: Option<SpotWalk>,
}

/// One necessary condition. Every count is of placement chunks, or of slime chunks, which a seed
/// with these lower 48 bits has, so the constraint's own count can't be higher.
#[derive(Debug, Clone)]
enum Filter {
    /// At least `count` placement chunks of `sets` in the region.
    Starts {
        count: usize,
        sets: Vec<usize>,
        region: Within,
    },
    /// A group of `size` placement chunks of `sets` in `area`, every two at most `apart` apart.
    Cluster {
        size: usize,
        sets: Vec<usize>,
        apart: u32,
        area: Area,
    },
    /// A group of `size` placement chunks of `sets`, with a spot in `area` within `radius` of
    /// every block of each one's spawning space, horizontally. `structures[i]` is the structure
    /// whose box a chunk of `sets[i]` gets: every one a spot names has the same type, so the
    /// same box.
    Spot {
        size: usize,
        sets: Vec<usize>,
        structures: Vec<usize>,
        radius: u32,
        area: Area,
    },
    /// At least `count` slime chunks in `area`.
    Slime { count: usize, area: Area },
    /// Any of them: a required any-of group's members, each of which has a filter.
    Any(Vec<Filter>),
}

/// Where a [`Filter::Starts`] counts.
#[derive(Debug, Clone)]
enum Within {
    /// In `area`.
    Area(Area),
    /// Within the first link's radius of a placement chunk of its sets, other than itself, that
    /// is within the next link's radius of one of the next's, and so on, the last link's chunks
    /// in `area`.
    Near { links: Vec<Link>, area: Area },
}

/// One structure anchor of a [`Within::Near`].
#[derive(Debug, Clone)]
struct Link {
    /// The most what it anchors may be from one of its chunks.
    radius: u32,
    /// Its structure sets.
    sets: Vec<usize>,
}

/// A place on the map, in block x and z, widened for the spawn.
#[derive(Debug, Clone, Copy)]
enum Area {
    /// Within `radius` blocks of `centre`.
    Disc { centre: [i32; 2], radius: u32 },
    /// From `min` to `max`, inclusive.
    Box { min: [i32; 2], max: [i32; 2] },
}

impl Area {
    /// The place, with a spawn anchor widened to every place the spawn can be: within
    /// `spawn_reach` of (0, 0). `None` for a place around a `find` query's target or origin,
    /// which a seed's lower 48 bits don't decide.
    fn new(place: &Place, spawn_reach: u32) -> Option<Area> {
        match *place {
            Place::Within { radius, anchor } => match anchor {
                Anchor::Spawn => Some(Area::Disc {
                    centre: [0, 0],
                    radius: radius + spawn_reach,
                }),
                Anchor::Point(centre) => Some(Area::Disc { centre, radius }),
                Anchor::Here | Anchor::Origin => None,
            },
            Place::Box { min, max } => Some(Area::Box { min, max }),
        }
    }

    /// The box around the area: its minimum and maximum corners.
    fn bounds(self) -> ([i32; 2], [i32; 2]) {
        match self {
            Area::Disc { centre, radius } => {
                let radius = radius as i32; // at most 32,767 + a spawn reach
                (centre.map(|c| c - radius), centre.map(|c| c + radius))
            }
            Area::Box { min, max } => (min, max),
        }
    }

    /// The z range, inclusive, of the area's blocks at `x`, or `None` if it has none there.
    fn column(self, x: i32) -> Option<[i32; 2]> {
        match self {
            Area::Disc { centre, radius } => {
                let across = i64::from(x) - i64::from(centre[0]);
                let left = i64::from(radius).pow(2) - across * across;
                // At most a radius and a spawn reach.
                let half = u64::try_from(left).ok()?.isqrt() as i32;
                Some([centre[1] - half, centre[1] + half])
            }
            Area::Box { min, max } => (min[0] <= x && x <= max[0]).then_some([min[1], max[1]]),
        }
    }

    fn contains(self, p: [i32; 2]) -> bool {
        match self {
            Area::Disc { centre, radius } => distance_sqr(centre, p) <= u64::from(radius).pow(2),
            Area::Box { min, max } => (0..2).all(|i| min[i] <= p[i] && p[i] <= max[i]),
        }
    }
}

fn spawn_anchored(place: &Place) -> bool {
    matches!(
        place,
        Place::Within {
            anchor: Anchor::Spawn,
            ..
        }
    )
}

/// The possible sets that can start one of `structures`, or `None` if one of them is on
/// concentric rings or at the dimension origin, whose positions the lower 48 bits don't decide.
fn sets_of(sets: &StructureSets, structures: &[usize]) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for (i, set) in sets.sets().iter().enumerate() {
        if set.possible
            && set
                .entries
                .iter()
                .any(|e| structures.contains(&e.structure))
        {
            if !matches!(set.placement.kind, PlacementKind::RandomSpread(_)) {
                return None;
            }
            out.push(i);
        }
    }
    Some(out)
}

impl Prefilter {
    /// The filters for `constraints`, all in the dimension `sets` are for, each with the
    /// structures it names, where the spawn is at most `spawn_reach` from (0, 0). Only required
    /// "at least" constraints the lower 48 bits can refute get one. `groups` lists each required
    /// any-of group whose members are all here, by index into `constraints`: it gets a filter
    /// only when every member does, since a seed may meet it through any one (ADR 0082).
    pub fn new(
        sets: &StructureSets,
        constraints: &[Constraint],
        named: &[Named<'_>],
        groups: &[Vec<usize>],
        spawn_reach: u32,
    ) -> Prefilter {
        let mut filters: Vec<Filter> = constraints
            .iter()
            .zip(named)
            .filter(|(c, _)| c.importance == Importance::Required)
            .filter_map(|(c, named)| Self::filter(sets, &c.kind, named, spawn_reach))
            .collect();
        // Only a top-level spot drives the walk: a group's spot doesn't rule out the seeds its
        // other members meet.
        let walk = filters.iter().find_map(|f| Self::spot_walk(sets, f));
        filters.extend(groups.iter().filter_map(|members| {
            members
                .iter()
                .map(|&i| Self::filter(sets, &constraints[i].kind, &named[i], spawn_reach))
                .collect::<Option<Vec<Filter>>>()
                .map(Filter::Any)
        }));
        Prefilter { filters, walk }
    }

    /// A spot filter's walk: one random-spread set, whose box spyglass knows across.
    fn spot_walk(sets: &StructureSets, filter: &Filter) -> Option<SpotWalk> {
        let Filter::Spot {
            size,
            sets: targets,
            structures,
            radius,
            area,
        } = filter
        else {
            return None;
        };
        let ([set], [structure]) = (&targets[..], &structures[..]) else {
            return None;
        };
        let placement = &sets.sets()[*set].placement;
        let PlacementKind::RandomSpread(spread) = placement.kind else {
            return None;
        };
        let group = Group {
            spread,
            salt: placement.salt,
            footprint: sets.structures()[*structure].spawning_footprint()?,
            size: *size,
            radius: *radius,
        };
        let (min, max) = area.bounds();
        let reach = i64::from(*radius);
        // Some spot in the area within the radius of a block of `low..=high`.
        let reaches = |low: [i32; 2], high: [i32; 2]| match *area {
            Area::Disc { centre, radius } => {
                let near = [0, 1].map(|i| centre[i].clamp(low[i], high[i]));
                distance_sqr(centre, near) <= (u64::from(radius) + reach.unsigned_abs()).pow(2)
            }
            Area::Box { min, max } => (0..2).all(|i| {
                i64::from(low[i]) <= i64::from(max[i]) + reach
                    && i64::from(min[i]) - reach <= i64::from(high[i])
            }),
        };
        SpotWalk::new(group, min, max, reaches)
    }

    /// The walk of a spot constraint the query requires, if it has one ([`SpotWalk`]).
    pub fn walk(&self) -> Option<&SpotWalk> {
        self.walk.as_ref()
    }

    fn filter(
        sets: &StructureSets,
        kind: &Kind,
        named: &Named<'_>,
        spawn_reach: u32,
    ) -> Option<Filter> {
        let area = |place: &Place| Area::new(place, spawn_reach);
        match kind {
            Kind::Structures {
                count: Count::AtLeast(at_least),
                region,
                ..
            } => {
                let target = sets_of(sets, named.target?)?;
                let region = match region {
                    Region::Place(place) => Within::Area(area(place)?),
                    Region::NearStructure { anchors, place } => {
                        let structures = named.anchors.as_ref()?;
                        let links = anchors
                            .iter()
                            .zip(structures)
                            .map(|(anchor, structures)| {
                                Some(Link {
                                    radius: anchor.radius,
                                    sets: sets_of(sets, structures)?,
                                })
                            })
                            .collect::<Option<Vec<Link>>>()?;
                        Within::Near {
                            links,
                            area: area(place)?,
                        }
                    }
                };
                Some(Filter::Starts {
                    count: *at_least as usize,
                    sets: target,
                    region,
                })
            }
            Kind::Cluster {
                size, apart, place, ..
            } => Some(Filter::Cluster {
                size: *size as usize,
                sets: sets_of(sets, named.target?)?,
                apart: *apart,
                area: area(place)?,
            }),
            Kind::Spot {
                size,
                radius,
                place,
                ..
            } => {
                let targets = named.target?;
                let target_sets = sets_of(sets, targets)?;
                // Each set's first structure the query names: the box is its type's.
                let structures = target_sets
                    .iter()
                    .map(|&set| {
                        sets.sets()[set]
                            .entries
                            .iter()
                            .map(|e| e.structure)
                            .find(|s| targets.contains(s))
                    })
                    .collect::<Option<Vec<usize>>>()?;
                if structures
                    .iter()
                    .any(|&s| !sets.structures()[s].has_spawning_space())
                {
                    return None;
                }
                Some(Filter::Spot {
                    size: *size as usize,
                    sets: target_sets,
                    structures,
                    radius: *radius,
                    area: area(place)?,
                })
            }
            // Widened to the spawn's reach, a slime count would almost never fail and costs
            // tens of thousands of chunks, so only fixed places are checked.
            Kind::Slime {
                count: Count::AtLeast(at_least),
                region: Region::Place(place),
            } if !spawn_anchored(place) => Some(Filter::Slime {
                count: *at_least as usize,
                area: area(place)?,
            }),
            _ => None,
        }
    }

    /// Whether the query has any filter: if not, every seed passes.
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }

    /// Whether `seed` may meet every required constraint, as far as its lower 48 bits tell. The
    /// same for every seed with the same lower 48 bits.
    ///
    /// Each filter counts the possible placement chunks whose `/locate` position is in its area,
    /// and stops at the `count`th: fewer, and the constraint can't hold. A "near" count first
    /// gathers its anchors' possible chunks, then counts only targets in the box they reach. A
    /// cluster needs a group of `size` possible chunks, since any real group is made of them.
    pub fn accepts(&self, sets: &StructureSets, seed: i64) -> bool {
        let placements = sets.seed_placements(seed);
        self.filters
            .iter()
            .all(|f| Self::passes(f, sets, &placements, seed))
    }

    /// Whether `seed`, whose placements are `placements`, may meet `filter`'s constraint.
    fn passes(
        filter: &Filter,
        sets: &StructureSets,
        placements: &SeedPlacements<'_>,
        seed: i64,
    ) -> bool {
        match filter {
            Filter::Any(members) => members
                .iter()
                .any(|f| Self::passes(f, sets, placements, seed)),
            Filter::Starts {
                count,
                sets: targets,
                region: Within::Area(area),
            } => {
                let (min, max) = area.bounds();
                possible_starts(sets, placements, targets, min, max)
                    .filter(|s| area.contains(s.position))
                    .nth(count - 1)
                    .is_some()
            }
            Filter::Starts {
                count,
                sets: targets,
                region: Within::Near { links, area },
            } => {
                // The innermost anchor's chunks in the area, then each outer anchor's near
                // one of the next's.
                let (innermost, outer) = links.split_last().expect("one anchor at least");
                let (min, max) = area.bounds();
                let mut anchors: Vec<Start> =
                    possible_starts(sets, placements, &innermost.sets, min, max)
                        .filter(|s| area.contains(s.position))
                        .collect();
                let mut radius = innermost.radius;
                for link in outer.iter().rev() {
                    anchors = near(sets, placements, &link.sets, &anchors, radius).collect();
                    radius = link.radius;
                }
                near(sets, placements, targets, &anchors, radius)
                    .nth(count - 1)
                    .is_some()
            }
            Filter::Cluster {
                size,
                sets: targets,
                apart,
                area,
            } => {
                let (min, max) = area.bounds();
                let points: Vec<[i32; 2]> = possible_starts(sets, placements, targets, min, max)
                    .map(|s| s.position)
                    .filter(|&p| area.contains(p))
                    .collect();
                largest_group(&points, *apart, *size).len() >= *size
            }
            Filter::Spot {
                size,
                sets: targets,
                structures,
                radius,
                area,
            } => {
                // A spawning space is within SPAWNING_REACH of its chunk's corner, and the
                // chunk's position within 16 of that.
                let widen = *radius as i32 + SPAWNING_REACH + 16;
                let (min, max) = area.bounds();
                let boxes: Vec<BoundingBox> = possible_starts(
                    sets,
                    placements,
                    targets,
                    min.map(|c| c - widen),
                    max.map(|c| c + widen),
                )
                .filter_map(|start| {
                    let k = targets.iter().position(|&t| t == start.set)?;
                    let structure = &sets.structures()[structures[k]];
                    structure
                        .spawning_space(seed, start.chunk)
                        .map(|space| space.bounds)
                })
                .collect();
                // Only whether a group of `size` exists matters, so only boxes that can be in
                // one are searched.
                let members: Vec<BoundingBox> = group_candidates(&boxes, *radius, *size)
                    .into_iter()
                    .map(|i| boxes[i])
                    .collect();
                let column = |x: i32| area.column(x);
                let (group, _) = largest_spot_group(&members, *radius, *size, |group| {
                    smallest_spot_horizontal(group, *radius, column)
                });
                group.len() >= *size
            }
            Filter::Slime { count, area } => {
                let (min, max) = area.bounds();
                // The chunks whose centre, `16 · chunk + 8`, is in the bounds.
                let lo = min.map(|b| (b - 8 + 15).div_euclid(16));
                let hi = max.map(|b| (b - 8).div_euclid(16));
                (lo[1]..=hi[1])
                    .flat_map(|z| (lo[0]..=hi[0]).map(move |x| [x, z]))
                    .filter(|&[x, z]| {
                        area.contains([x * 16 + 8, z * 16 + 8]) && is_slime_chunk(seed, x, z)
                    })
                    .nth(count - 1)
                    .is_some()
            }
        }
    }
}

/// A placement chunk and its `/locate` position.
#[derive(Debug, Clone, Copy)]
struct Start {
    /// The structure set.
    set: usize,
    /// The placement chunk.
    chunk: [i32; 2],
    /// Its `/locate` position's x and z.
    position: [i32; 2],
}

/// The placement chunks of `targets` whose `/locate` position is in `min..=max`.
fn possible_starts<'a>(
    sets: &'a StructureSets,
    placements: &'a SeedPlacements<'a>,
    targets: &'a [usize],
    min: [i32; 2],
    max: [i32; 2],
) -> impl Iterator<Item = Start> + 'a {
    targets.iter().flat_map(move |&set| {
        let offset = sets.sets()[set].placement.locate_offset;
        let offset_xz = [offset[0], offset[2]];
        // position = chunk · 16 + offset, so the chunks run from ceil((min − offset) / 16) to
        // floor((max − offset) / 16).
        let lo = [0, 1].map(|i| (min[i] - offset_xz[i] + 15).div_euclid(16));
        let hi = [0, 1].map(|i| (max[i] - offset_xz[i]).div_euclid(16));
        placements
            .possible_chunks_in(set, lo, hi)
            .unwrap_or_default()
            .into_iter()
            .map(move |chunk| Start {
                set,
                chunk,
                position: [chunk[0] * 16 + offset_xz[0], chunk[1] * 16 + offset_xz[1]],
            })
    })
}

/// The placement chunks of `targets` within `radius` of one of `anchors` other than
/// themselves.
fn near<'a>(
    sets: &'a StructureSets,
    placements: &'a SeedPlacements<'a>,
    targets: &'a [usize],
    anchors: &'a [Start],
    radius: u32,
) -> impl Iterator<Item = Start> + 'a {
    let limit = u64::from(radius).pow(2);
    reach(anchors, radius)
        .into_iter()
        .flat_map(move |(min, max)| possible_starts(sets, placements, targets, min, max))
        .filter(move |t| {
            anchors.iter().any(|a| {
                (a.set, a.chunk) != (t.set, t.chunk)
                    && distance_sqr(a.position, t.position) <= limit
            })
        })
}

/// The box `radius` around every anchor, or `None` if there are none.
fn reach(anchors: &[Start], radius: u32) -> Option<([i32; 2], [i32; 2])> {
    let radius = radius as i32; // at most 32,767
    let (first, rest) = anchors.split_first()?;
    let (mut min, mut max) = (first.position, first.position);
    for anchor in rest {
        for i in 0..2 {
            min[i] = min[i].min(anchor.position[i]);
            max[i] = max[i].max(anchor.position[i]);
        }
    }
    Some((min.map(|c| c - radius), max.map(|c| c + radius)))
}
