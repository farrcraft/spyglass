//! Area statistics (`docs/specs/area-statistics.md`, ADR 0083): for an area and a step, each
//! biome's share of the samples, the structures by type, and when asked features, slime chunks
//! and the patches of chosen biomes. The samples are the grid a search's `covers` uses, and a
//! sample counts for the biome the map draws there, so the shares are a count over the map.

use std::collections::VecDeque;

use rayon::prelude::*;

use spyglass_biome::{BiomeId, Lookup};
use spyglass_terrain::Heightmap;

use crate::area::Area;
use crate::{
    BiomeQuery, Dimension, Error, FeatureOptions, FeatureQuery, FoundFeature, Halt, Result,
    Session, Stop, StructureQuery, StructureStart, World,
};

/// The most samples an area's grid may have at a fixed height: 1,024 × 1,024.
pub const MAX_AREA_SAMPLES: u64 = 1 << 20;
/// The most samples an area's grid may have at the surface, where each needs its column's
/// terrain height: the search's limit for terrain grids.
pub const MAX_SURFACE_SAMPLES: u64 = 16_384;
/// The step an area is sampled at when none is given, before it's coarsened to fit.
pub const DEFAULT_AREA_STEP: u32 = 16;
/// The largest step, in blocks.
pub const MAX_AREA_STEP: u32 = 4096;
/// The longest side of a box, in blocks, as a search's places.
pub const MAX_AREA_SIDE: i64 = 65_536;
/// The largest radius of a disc, in blocks, as a search's places.
pub const MAX_AREA_RADIUS: u32 = 32_767;
/// How many samples are looked up between checks of a stop.
const SAMPLES_BETWEEN_CHECKS: usize = 1024;

/// The area statistics are taken over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StatsArea {
    /// The blocks from `min` to `max`, both corners included, whichever way round.
    Box {
        /// One corner, `(x, z)`.
        min: [i32; 2],
        /// The other corner.
        max: [i32; 2],
    },
    /// The blocks at most `radius` from `centre`, horizontally.
    Disc {
        /// The center, `(x, z)`.
        centre: [i32; 2],
        /// The radius in blocks, 0 to [`MAX_AREA_RADIUS`].
        radius: u32,
    },
}

/// The height biomes are sampled at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BiomeHeight {
    /// One block height for every sample, as the map's biome layer.
    At(i32),
    /// Each sample's column's `WORLD_SURFACE_WG` height, kept below the top of the level, as
    /// the map's surface biomes ([`Session::surface_biome_map`]).
    Surface,
}

/// What [`Session::area_statistics`] counts. Made by [`AreaRequest::new`], whose defaults are
/// changed through the fields.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AreaRequest {
    /// The area.
    pub area: StatsArea,
    /// The grid's spacing in blocks, 1 to [`MAX_AREA_STEP`]. `None`: [`DEFAULT_AREA_STEP`],
    /// doubled until the grid fits its limit.
    pub step: Option<u32>,
    /// The height biomes are sampled at: y 64 by default.
    pub biome_height: BiomeHeight,
    /// The structures to count. `None`, the default: every structure the dimension generates.
    pub structures: Option<Vec<StructureQuery>>,
    /// Decide structure starts with the seed's terrain, as confirmed locate does.
    pub confirm: bool,
    /// Features to count; none by default. Each candidate chunk is placed, at about 30 ms.
    pub features: Vec<FeatureQuery>,
    /// Whether to count slime chunks: the Overworld's only.
    pub slime_chunks: bool,
    /// Biomes (ids, tags or lists) whose patches to find; none by default.
    pub patches: Vec<BiomeQuery>,
}

impl AreaRequest {
    /// Every structure in `area` and each biome's share of it, at an automatic step and y 64.
    pub fn new(area: StatsArea) -> AreaRequest {
        AreaRequest {
            area,
            step: None,
            biome_height: BiomeHeight::At(64),
            structures: None,
            confirm: false,
            features: Vec::new(),
            slime_chunks: false,
            patches: Vec::new(),
        }
    }
}

/// The answer to [`Session::area_statistics`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AreaStatistics {
    /// The seed.
    pub seed: i64,
    /// The dimension.
    pub dimension: Dimension,
    /// The area, a box's corners in order.
    pub area: StatsArea,
    /// The step used: the one asked for, or the one chosen.
    pub step: u32,
    /// The height biomes were sampled at.
    pub biome_height: BiomeHeight,
    /// How many samples the grid has.
    pub samples: u64,
    /// Every biome with a sample, or a tied candidate in one: most samples first, then most
    /// possible, then in the world's biome order.
    pub biomes: Vec<BiomeShare>,
    /// Each structure with a start in the area, in the world's structure order.
    pub structures: Vec<StructureCount>,
    /// Each feature asked for, in the order asked.
    pub features: Vec<FeatureCount>,
    /// The slime chunks whose center block is in the area, z then x, if asked for.
    pub slime_chunks: Option<Vec<[i32; 2]>>,
    /// Each patch biome asked for, in the order asked.
    pub patches: Vec<BiomePatches>,
}

/// One biome's samples in an area.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BiomeShare {
    /// The biome, e.g. `minecraft:plains`.
    pub biome: String,
    /// The samples the map draws as this biome: where it's unique, and where it's first of a
    /// tie. Its share is this over [`AreaStatistics::samples`].
    pub samples: u64,
    /// The samples where it's the only candidate.
    pub certain: u64,
    /// The samples where it's a candidate, tied or not.
    pub possible: u64,
}

/// One structure's starts in an area.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StructureCount {
    /// The structure, e.g. `minecraft:village_plains`.
    pub structure: String,
    /// Each start that may be it whose position is in the area, by set, then in each set's
    /// chunk order. A start that may be one of several structures is under each.
    pub starts: Vec<StructureStart>,
    /// How many of them are certainly it ([`StructureStart::starting`]).
    pub certain: usize,
}

/// One feature query's answers in an area.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FeatureCount {
    /// The feature as asked for, e.g. `minecraft:monster_room`.
    pub feature: String,
    /// Each answer of [`Session::features_in`] whose position is in the area.
    pub found: Vec<FoundFeature>,
}

/// The patches of one biome query in an area.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BiomePatches {
    /// The biome, tag or list as asked for.
    pub biome: String,
    /// Each patch, most samples first, then by its first sample in grid order.
    pub patches: Vec<BiomePatch>,
}

/// Samples the map draws as one of a query's biomes, joined to their neighbours a step away
/// along x or z.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BiomePatch {
    /// How many samples it has.
    pub samples: u64,
    /// Its size in blocks: samples times the step squared.
    pub blocks: u64,
    /// How many of its samples aren't tied.
    pub certain: u64,
    /// Its sample nearest the mean of its samples; the first in grid order on a tie.
    pub centre: [i32; 2],
    /// The box around its samples: the least x and z.
    pub min: [i32; 2],
    /// The greatest x and z.
    pub max: [i32; 2],
    /// Whether it reaches the area's edge, so may go on outside.
    pub at_edge: bool,
}

/// The area's grid: its samples in grid order (z, then x), and where each sits on a lattice
/// of the step, for joining neighbours.
struct Grid {
    points: Vec<[i32; 2]>,
    /// The lattice's width and height.
    size: [usize; 2],
    /// Each lattice cell's sample, if it has one.
    cells: Vec<Option<u32>>,
    /// Each sample's lattice cell.
    cell_of: Vec<usize>,
}

impl StatsArea {
    /// The area checked and in the search's form, a box's corners ordered.
    fn checked(self) -> Result<Area> {
        let invalid = |message: String| Err(Error::InvalidArea(message));
        match self {
            StatsArea::Box { min, max } => {
                let (min, max) = (
                    [min[0].min(max[0]), min[1].min(max[1])],
                    [min[0].max(max[0]), min[1].max(max[1])],
                );
                for d in 0..2 {
                    let side = i64::from(max[d]) - i64::from(min[d]) + 1;
                    if side > MAX_AREA_SIDE {
                        return invalid(format!(
                            "a box {side} blocks across is more than {MAX_AREA_SIDE}"
                        ));
                    }
                }
                Ok(Area::Box { min, max })
            }
            StatsArea::Disc { centre, radius } => {
                if radius > MAX_AREA_RADIUS {
                    return invalid(format!(
                        "a radius of {radius} is more than {MAX_AREA_RADIUS}"
                    ));
                }
                let reach = i64::from(radius);
                if centre.iter().any(|&c| {
                    i32::try_from(i64::from(c) - reach).is_err()
                        || i32::try_from(i64::from(c) + reach).is_err()
                }) {
                    return invalid(
                        "the area goes past the edge of the world's coordinates".to_string(),
                    );
                }
                Ok(Area::Disc { centre, radius })
            }
        }
    }
}

impl From<Area> for StatsArea {
    fn from(area: Area) -> StatsArea {
        match area {
            Area::Box { min, max } => StatsArea::Box { min, max },
            Area::Disc { centre, radius } => StatsArea::Disc { centre, radius },
        }
    }
}

/// How many samples `area`'s grid has at `step`, counted without listing them.
fn grid_len(area: Area, step: u32) -> u64 {
    let step = i64::from(step);
    match area {
        Area::Box { min, max } => {
            let count = |d: usize| (i64::from(max[d]) - i64::from(min[d])) / step + 1;
            (count(0) * count(1)) as u64
        }
        Area::Disc { radius, .. } => {
            let r2 = i64::from(radius).pow(2);
            let steps = i64::from(radius) / step;
            (-steps..=steps)
                .map(|j| {
                    let dz = j * step;
                    // Points i·step with (i·step)² ≤ r² − dz²: |i| ≤ isqrt(r² − dz²) / step.
                    let across = (r2 - dz * dz).unsigned_abs().isqrt() as i64 / step;
                    (2 * across + 1) as u64
                })
                .sum()
        }
    }
}

/// The step to sample `area` at: `asked`, or the default doubled until the grid fits `limit`.
fn choose_step(area: Area, asked: Option<u32>, limit: u64) -> Result<u32> {
    match asked {
        Some(step) => {
            if !(1..=MAX_AREA_STEP).contains(&step) {
                return Err(Error::InvalidArea(format!(
                    "a step of {step} isn't from 1 to {MAX_AREA_STEP}"
                )));
            }
            let samples = grid_len(area, step);
            if samples > limit {
                // The smallest power of two that fits; MAX_AREA_STEP always does, since a
                // side of MAX_AREA_SIDE at it is 17 samples.
                let fits = (0..=MAX_AREA_STEP.ilog2())
                    .map(|k| 1 << k)
                    .find(|&s| grid_len(area, s) <= limit)
                    .unwrap_or(MAX_AREA_STEP);
                return Err(Error::InvalidArea(format!(
                    "step {step} gives {samples} samples, more than {limit}; step {fits} fits"
                )));
            }
            Ok(step)
        }
        None => {
            let mut step = DEFAULT_AREA_STEP;
            while step < MAX_AREA_STEP && grid_len(area, step) > limit {
                step *= 2;
            }
            Ok(step)
        }
    }
}

impl Grid {
    fn new(area: Area, step: u32) -> Grid {
        let points: Vec<[i32; 2]> = area.grid(step).into_iter().map(|(p, _)| p).collect();
        let step64 = i64::from(step);
        // The lattice's corner: the box's minimum, or the corner of the square of steps that
        // holds the disc.
        let (origin, size) = match area {
            Area::Box { min, max } => (
                min,
                [0, 1].map(|d| ((i64::from(max[d]) - i64::from(min[d])) / step64 + 1) as usize),
            ),
            Area::Disc { centre, radius } => {
                let steps = i64::from(radius) / step64;
                (
                    centre.map(|c| (i64::from(c) - steps * step64) as i32),
                    [(2 * steps + 1) as usize; 2],
                )
            }
        };
        let mut cells = vec![None; size[0] * size[1]];
        let mut cell_of = Vec::with_capacity(points.len());
        for (k, p) in points.iter().enumerate() {
            let [i, j] =
                [0, 1].map(|d| ((i64::from(p[d]) - i64::from(origin[d])) / step64) as usize);
            let cell = j * size[0] + i;
            cells[cell] = Some(k as u32);
            cell_of.push(cell);
        }
        Grid {
            points,
            size,
            cells,
            cell_of,
        }
    }

    /// Sample `k`'s four neighbours on the lattice: `Some(sample)` for one in the area, `None`
    /// for a cell outside it.
    fn neighbours(&self, k: usize) -> impl Iterator<Item = Option<usize>> + '_ {
        let cell = self.cell_of[k];
        let [w, h] = self.size;
        let (i, j) = (cell % w, cell / w);
        [
            (i > 0).then(|| cell - 1),
            (i + 1 < w).then(|| cell + 1),
            (j > 0).then(|| cell - w),
            (j + 1 < h).then(|| cell + w),
        ]
        .into_iter()
        .map(|c| c.and_then(|c| self.cells[c]).map(|s| s as usize))
    }
}

impl<'w> Session<'w> {
    /// Each biome's share of `request`'s area, its structures by type, and what else it asks
    /// for (`docs/specs/area-statistics.md`). At the surface, or with `confirm` or features,
    /// binds the seed's terrain.
    pub fn area_statistics(&self, request: &AreaRequest) -> Result<AreaStatistics> {
        self.area_statistics_halting(request, Halt::NEVER)
    }

    /// [`area_statistics`](Self::area_statistics), checking `halt` between bands of samples,
    /// candidate chunks and placed chunks.
    pub(crate) fn area_statistics_halting(
        &self,
        request: &AreaRequest,
        halt: Halt<'_>,
    ) -> Result<AreaStatistics> {
        let area = request.area.checked()?;
        let limit = match request.biome_height {
            BiomeHeight::At(y) => {
                let [min_y, height] = self.world.level();
                let top = i64::from(min_y) + i64::from(height) - 1;
                if !(i64::from(min_y)..=top).contains(&i64::from(y)) {
                    return Err(Error::InvalidArea(format!(
                        "y {y} is outside the dimension's build height, {min_y} to {top}"
                    )));
                }
                MAX_AREA_SAMPLES
            }
            BiomeHeight::Surface => MAX_SURFACE_SAMPLES,
        };
        let step = choose_step(area, request.step, limit)?;
        let dimension = self.world.dimension_kind();
        if request.slime_chunks && dimension != Dimension::Overworld {
            return Err(Error::InvalidArea(format!(
                "slime chunks are the Overworld's, not the {dimension}'s"
            )));
        }
        for query in &request.patches {
            self.check_world(query.world, &query.id)?;
        }

        let grid = Grid::new(area, step);
        let lookups = self.area_lookups(&grid.points, request.biome_height, halt)?;
        let biomes = self.biome_shares(&lookups);
        let patches = request
            .patches
            .iter()
            .map(|query| BiomePatches {
                biome: query.id.clone(),
                patches: patches(&grid, &lookups, query, step),
            })
            .collect();
        let structures = self.area_structures(area, request, halt)?;
        let mut features = Vec::with_capacity(request.features.len());
        for query in &request.features {
            let (min, max) = area.bounds();
            let found = self
                .features_in_halting(
                    query,
                    min.map(|b| b >> 4),
                    max.map(|b| b >> 4),
                    FeatureOptions::default(),
                    halt,
                )?
                .into_iter()
                .filter(|f| area.distance([f.position[0], f.position[2]]).is_some())
                .collect();
            features.push(FeatureCount {
                feature: query.argument().to_string(),
                found,
            });
        }
        let slime_chunks = request.slime_chunks.then(|| {
            let (min, max) = area.bounds();
            self.slime_chunks(min.map(|b| b >> 4), max.map(|b| b >> 4))
                .into_iter()
                .filter(|c| area.distance(c.map(|c| c * 16 + 8)).is_some())
                .collect()
        });
        Ok(AreaStatistics {
            seed: self.seed,
            dimension,
            area: area.into(),
            step,
            biome_height: request.biome_height,
            samples: grid.points.len() as u64,
            biomes,
            structures,
            features,
            slime_chunks,
            patches,
        })
    }

    /// The biome lookup at each of `points`, at `height`.
    fn area_lookups(
        &self,
        points: &[[i32; 2]],
        height: BiomeHeight,
        halt: Halt<'_>,
    ) -> Result<Vec<Lookup>> {
        let top = self.level_top();
        let mut out = Vec::with_capacity(points.len());
        for band in points.chunks(SAMPLES_BETWEEN_CHECKS) {
            halt.check()?;
            for &[x, z] in band {
                let y = match height {
                    BiomeHeight::At(y) => y,
                    BiomeHeight::Surface => {
                        self.height_at([x, z], Heightmap::WorldSurfaceWg).min(top)
                    }
                };
                out.push(self.biomes.biome_at(x >> 2, y >> 2, z >> 2));
            }
        }
        Ok(out)
    }

    /// Each biome's drawn, certain and possible samples among `lookups`.
    fn biome_shares(&self, lookups: &[Lookup]) -> Vec<BiomeShare> {
        let count = self.world.source.biome_names().names().len();
        // drawn, certain, possible
        let mut tally = vec![[0_u64; 3]; count];
        for lookup in lookups {
            let drawn = usize::from(lookup.biome().0);
            tally[drawn][0] += 1;
            if !lookup.is_tied() {
                tally[drawn][1] += 1;
            }
            for b in lookup.candidates() {
                tally[usize::from(b.0)][2] += 1;
            }
        }
        let mut shares: Vec<(usize, [u64; 3])> = tally
            .into_iter()
            .enumerate()
            .filter(|(_, t)| t[2] > 0)
            .collect();
        shares.sort_by_key(|&(b, [drawn, _, possible])| {
            (std::cmp::Reverse(drawn), std::cmp::Reverse(possible), b)
        });
        shares
            .into_iter()
            .map(|(b, [samples, certain, possible])| BiomeShare {
                biome: self
                    .world
                    .source
                    .name(BiomeId(u16::try_from(b).expect("biome ids fit a u16")))
                    .to_string(),
                samples,
                certain,
                possible,
            })
            .collect()
    }

    /// The starts of `request`'s structures whose position is in `area`, by structure.
    fn area_structures(
        &self,
        area: Area,
        request: &AreaRequest,
        halt: Halt<'_>,
    ) -> Result<Vec<StructureCount>> {
        let sets = &self.world.sets;
        let targets: Vec<usize> = match &request.structures {
            Some(queries) => {
                let mut targets = Vec::new();
                for query in queries {
                    self.check_world(query.world, &query.argument)?;
                    for &t in &query.targets {
                        if !targets.contains(&t) {
                            targets.push(t);
                        }
                    }
                }
                targets
            }
            None => (0..sets.structures().len())
                .filter(|&s| self.world.structure_generates(&sets.structures()[s].id))
                .collect(),
        };
        let (min, max) = area.bounds();
        // A start's position is its chunk's corner plus its set's locate offset, so the
        // chunks whose positions can be in the area are the area's, shifted back by it.
        let chunks = |offset: [i32; 3]| {
            let back = |b: [i32; 2]| {
                [
                    (i64::from(b[0]) - i64::from(offset[0])) >> 4,
                    (i64::from(b[1]) - i64::from(offset[2])) >> 4,
                ]
                .map(|c| c as i32)
            };
            (back(min), back(max))
        };
        let starts = self.starts_by_set_halting(&targets, chunks, request.confirm, halt)?;
        let mut by_structure: Vec<StructureCount> = Vec::new();
        let mut order: Vec<usize> = targets.clone();
        order.sort_unstable();
        for s in order {
            let id = &sets.structures()[s].id;
            let starts: Vec<StructureStart> = starts
                .iter()
                .filter(|start| {
                    start.structures.iter().any(|name| name == id)
                        && area
                            .distance([start.position[0], start.position[2]])
                            .is_some()
                })
                .cloned()
                .collect();
            if starts.is_empty() {
                continue;
            }
            let certain = starts
                .iter()
                .filter(|start| start.starting() == Some(id.as_str()))
                .count();
            by_structure.push(StructureCount {
                structure: id.clone(),
                starts,
                certain,
            });
        }
        Ok(by_structure)
    }
}

/// The patches of `query`'s biomes among `lookups`, at `step`.
fn patches(grid: &Grid, lookups: &[Lookup], query: &BiomeQuery, step: u32) -> Vec<BiomePatch> {
    let member: Vec<bool> = lookups.iter().map(|l| query.matches(l.biome())).collect();
    let mut seen = vec![false; lookups.len()];
    let mut found: Vec<(usize, BiomePatch)> = Vec::new();
    let mut queue = VecDeque::new();
    for first in 0..lookups.len() {
        if !member[first] || seen[first] {
            continue;
        }
        seen[first] = true;
        queue.push_back(first);
        let mut samples = Vec::new();
        let mut at_edge = false;
        while let Some(k) = queue.pop_front() {
            samples.push(k);
            for neighbour in grid.neighbours(k) {
                match neighbour {
                    None => at_edge = true,
                    Some(n) if member[n] && !seen[n] => {
                        seen[n] = true;
                        queue.push_back(n);
                    }
                    Some(_) => {}
                }
            }
        }
        // A sample at the lattice's border has a missing neighbour too.
        at_edge |= samples.iter().any(|&k| grid.neighbours(k).count() < 4);
        samples.sort_unstable();
        found.push((first, patch(grid, lookups, &samples, step, at_edge)));
    }
    found.sort_by_key(|(first, p)| (std::cmp::Reverse(p.samples), *first));
    found.into_iter().map(|(_, p)| p).collect()
}

/// The patch of `samples` (indices in grid order).
fn patch(
    grid: &Grid,
    lookups: &[Lookup],
    samples: &[usize],
    step: u32,
    at_edge: bool,
) -> BiomePatch {
    let n = samples.len() as i128;
    let point = |k: usize| grid.points[k];
    let sum = samples.iter().fold([0_i128; 2], |s, &k| {
        let p = point(k);
        [s[0] + i128::from(p[0]), s[1] + i128::from(p[1])]
    });
    // The squared distance from the mean, times n²: (n·x − Σx)² + (n·z − Σz)², exact.
    let off_mean = |p: [i32; 2]| {
        let dx = n * i128::from(p[0]) - sum[0];
        let dz = n * i128::from(p[1]) - sum[1];
        dx * dx + dz * dz
    };
    let centre = samples
        .iter()
        .map(|&k| point(k))
        .min_by_key(|&p| off_mean(p))
        .expect("a patch has a sample");
    let mut min = [i32::MAX; 2];
    let mut max = [i32::MIN; 2];
    for &k in samples {
        let p = point(k);
        for d in 0..2 {
            min[d] = min[d].min(p[d]);
            max[d] = max[d].max(p[d]);
        }
    }
    let count = samples.len() as u64;
    BiomePatch {
        samples: count,
        blocks: count * u64::from(step).pow(2),
        certain: samples.iter().filter(|&&k| !lookups[k].is_tied()).count() as u64,
        centre,
        min,
        max,
        at_edge,
    }
}

impl World {
    /// [`Session::area_statistics`] for each of `seeds`, in the order given. Seeds run in
    /// parallel on the calling thread's rayon pool, or rayon's global one, each on one thread
    /// (ADR 0063).
    pub fn area_statistics_for(
        &self,
        seeds: &[i64],
        request: &AreaRequest,
    ) -> Vec<Result<AreaStatistics>> {
        self.area_statistics_for_halting(seeds, request, Halt::NEVER)
    }

    /// [`area_statistics_for`](Self::area_statistics_for), stopped when `stop` is raised: each
    /// seed not finished by then is [`Error::Stopped`].
    pub fn area_statistics_for_stopping(
        &self,
        seeds: &[i64],
        request: &AreaRequest,
        stop: &Stop,
    ) -> Vec<Result<AreaStatistics>> {
        self.area_statistics_for_halting(seeds, request, Halt::from_stop(stop))
    }

    fn area_statistics_for_halting(
        &self,
        seeds: &[i64],
        request: &AreaRequest,
        halt: Halt<'_>,
    ) -> Vec<Result<AreaStatistics>> {
        seeds
            .par_iter()
            .map(|&seed| {
                halt.check()?;
                self.search_session(seed)?
                    .area_statistics_halting(request, halt)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lengths_are_the_grids() {
        let areas = [
            Area::Box {
                min: [-37, 5],
                max: [100, 61],
            },
            Area::Disc {
                centre: [3, -9],
                radius: 100,
            },
            Area::Disc {
                centre: [0, 0],
                radius: 0,
            },
            Area::Disc {
                centre: [0, 0],
                radius: 64,
            },
        ];
        for area in areas {
            for step in [1, 4, 7, 16, 64, 200] {
                assert_eq!(
                    grid_len(area, step),
                    area.grid(step).len() as u64,
                    "{area:?} at {step}"
                );
            }
        }
    }

    #[test]
    fn steps_coarsen_to_fit() {
        let big = Area::Box {
            min: [0, 0],
            max: [65_535, 65_535],
        };
        // 65,536 / 16 = 4,096 a side, 16.8 million: doubled to 64, 1,024 a side.
        assert_eq!(choose_step(big, None, MAX_AREA_SAMPLES).unwrap(), 64);
        let small = Area::Box {
            min: [0, 0],
            max: [1999, 1999],
        };
        assert_eq!(choose_step(small, None, MAX_AREA_SAMPLES).unwrap(), 16);
        assert_eq!(choose_step(small, None, MAX_SURFACE_SAMPLES).unwrap(), 16);
        assert_eq!(choose_step(small, Some(3), MAX_AREA_SAMPLES).unwrap(), 3);
        let error = choose_step(small, Some(1), MAX_AREA_SAMPLES)
            .unwrap_err()
            .to_string();
        assert!(error.contains("step 2 fits"), "{error}");
        assert!(choose_step(small, Some(0), MAX_AREA_SAMPLES).is_err());
        assert!(choose_step(small, Some(4097), MAX_AREA_SAMPLES).is_err());
        // The largest box always fits at the largest step.
        assert!(choose_step(big, Some(MAX_AREA_STEP), MAX_SURFACE_SAMPLES).is_ok());
    }

    #[test]
    fn areas_are_checked() {
        let flipped = StatsArea::Box {
            min: [10, 10],
            max: [-10, -10],
        };
        assert!(matches!(
            flipped.checked().unwrap(),
            Area::Box {
                min: [-10, -10],
                max: [10, 10]
            }
        ));
        let wide = StatsArea::Box {
            min: [0, 0],
            max: [65_536, 0],
        };
        assert!(wide.checked().is_err());
        let far = StatsArea::Disc {
            centre: [i32::MAX - 5, 0],
            radius: 10,
        };
        assert!(far.checked().is_err());
        let large = StatsArea::Disc {
            centre: [0, 0],
            radius: MAX_AREA_RADIUS + 1,
        };
        assert!(large.checked().is_err());
    }

    /// Patches from a picture: `#` is a member, `?` a tied member, `.` not.
    fn patches_of(rows: &[&str], area: Area) -> Vec<BiomePatch> {
        let grid = Grid::new(area, 1);
        let world = 1;
        let query = BiomeQuery {
            world,
            id: "test".to_string(),
            biomes: vec![BiomeId(1)],
        };
        let lookups: Vec<Lookup> = grid
            .points
            .iter()
            .map(|&[x, z]| {
                let row = rows[(z - grid.points[0][1]) as usize].as_bytes();
                let x0 = match area {
                    Area::Box { min, .. } => min[0],
                    Area::Disc { centre, radius } => centre[0] - radius as i32,
                };
                match row[(x - x0) as usize] {
                    b'#' => Lookup::Unique(BiomeId(1)),
                    b'?' => Lookup::Tied(vec![BiomeId(1), BiomeId(2)].into()),
                    _ => Lookup::Unique(BiomeId(0)),
                }
            })
            .collect();
        patches(&grid, &lookups, &query, 1)
    }

    #[test]
    fn patches_join_side_to_side() {
        let area = Area::Box {
            min: [0, 0],
            max: [5, 4],
        };
        let found = patches_of(
            &[
                "......", //
                ".##...", //
                ".#?..#", //
                "...#..", //
                "......",
            ],
            area,
        );
        let sizes: Vec<u64> = found.iter().map(|p| p.samples).collect();
        // Diagonal neighbours stay apart.
        assert_eq!(sizes, [4, 1, 1]);
        assert_eq!(found[0].certain, 3);
        assert_eq!((found[0].min, found[0].max), ([1, 1], [2, 2]));
        assert!(!found[0].at_edge);
        // The one at x 5 touches the box's east edge; ties go to the first patch in grid order.
        assert_eq!(found[1].centre, [5, 2]);
        assert!(found[1].at_edge);
        assert_eq!(found[2].centre, [3, 3]);
        // The 2 × 2's mean is (1.5, 1.5): four samples tie, and the first in grid order wins.
        assert_eq!(found[0].centre, [1, 1]);
    }

    #[test]
    fn a_ring_s_centre_is_in_the_ring() {
        let area = Area::Box {
            min: [0, 0],
            max: [4, 4],
        };
        let found = patches_of(
            &[
                ".....", //
                ".###.", //
                ".#.#.", //
                ".###.", //
                ".....",
            ],
            area,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].samples, 8);
        assert_eq!(found[0].blocks, 8);
        // The mean (2, 2) isn't in the ring; its nearest samples are the four side middles.
        assert_eq!(found[0].centre, [2, 1]);
    }

    #[test]
    fn a_disc_s_rim_is_its_edge() {
        let area = Area::Disc {
            centre: [2, 2],
            radius: 2,
        };
        // Every sample of the disc is a member: one patch, at the edge, centered.
        let found = patches_of(&["#####"; 5], area);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].samples, 13);
        assert_eq!(found[0].centre, [2, 2]);
        assert!(found[0].at_edge);
    }
}
