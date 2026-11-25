//! Judging one seed against a query: the plain implementation, every constraint in full
//! (`docs/specs/search.md`).

use std::cell::{OnceCell, RefCell};
use std::ops::ControlFlow;

use spyglass_blocks::zoom::BiomeZoom;

use spyglass_search::{
    Anchor, Checked, Count, Heights, Importance, Kind, Place, Region, Sampling, distance_sqr,
    group_candidates, largest_group, largest_spot_group, smallest_spot, smallest_spot_horizontal,
};
use spyglass_structure::{BoundingBox, SPAWNING_REACH, SpawningSpace};

use super::in_biome::BiomeChunks;
use super::{Resolved, SearchQuery, Statement, Target, convert, spawn_anchored};
use crate::Halt;
use crate::features::Placings;
use crate::loot::LootPlacings;
use crate::{
    BiomeAt, BiomeQuery, Dimension, Error, FeatureOptions, FeatureQuery, FoundContainer,
    FoundFeature, GameSession, Heightmap, ItemQuery, Result, Session, SpawnOrigin, StructureQuery,
    StructureStart,
};

/// Whether a constraint, or a seed, meets a query (`docs/specs/search.md#outcomes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// It holds in the worst case: whatever terrain (unless confirmed) and ties decide.
    Met,
    /// It holds only in the best case: it depends on what spyglass doesn't decide.
    PossiblyMet,
    /// It fails in both cases.
    Failed,
}

/// A seed judged against a query by [`Session::evaluate`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Evaluation {
    /// Over the required constraints: failed if any failed, possibly met if any is only
    /// possibly met, met otherwise.
    pub verdict: Outcome,
    /// The score in the best case: what a search ranks by unless it's in certain mode.
    pub best_score: u64,
    /// The score in the worst case: what a search in certain mode ranks by.
    pub worst_score: u64,
    /// Each constraint's result, in the query's order, groups' members included.
    pub constraints: Vec<ConstraintResult>,
    /// Each any-of group's result, in the query's order (`SearchQuery::query`'s `groups`).
    pub groups: Vec<GroupResult>,
}

/// An any-of group's result: its best member's (ADR 0082).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GroupResult {
    /// Met if any member is met, possibly met if none is but one is possibly met, failed if
    /// every member failed.
    pub outcome: Outcome,
    /// The highest of its members' satisfactions in the best case, 0 to 1,000.
    pub best: u32,
    /// The highest in the worst case, which may be another member's.
    pub worst: u32,
}

impl GroupResult {
    /// The group's result from its members'.
    fn of(members: &[ConstraintResult]) -> GroupResult {
        let rank = |o: Outcome| match o {
            Outcome::Met => 2,
            Outcome::PossiblyMet => 1,
            Outcome::Failed => 0,
        };
        GroupResult {
            outcome: members
                .iter()
                .map(|m| m.outcome)
                .max_by_key(|&o| rank(o))
                .unwrap_or(Outcome::Failed),
            best: members.iter().map(|m| m.best).max().unwrap_or(0),
            worst: members.iter().map(|m| m.worst).max().unwrap_or(0),
        }
    }
}

impl Evaluation {
    /// Whether a search reports this seed: met, or possibly met outside certain mode.
    pub fn reported(&self, certain: bool) -> bool {
        match self.verdict {
            Outcome::Met => true,
            Outcome::PossiblyMet => !certain,
            Outcome::Failed => false,
        }
    }

    /// The score a search ranks by.
    pub fn score(&self, certain: bool) -> u64 {
        if certain {
            self.worst_score
        } else {
            self.best_score
        }
    }
}

/// One constraint's result.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConstraintResult {
    /// The dimension it counts in: its features' positions are in its coordinates.
    pub dimension: Dimension,
    /// Its outcome.
    pub outcome: Outcome,
    /// Its satisfaction in the best case, 0 to 1,000. Required constraints have one too, though
    /// it doesn't count towards the score.
    pub best: u32,
    /// Its satisfaction in the worst case.
    pub worst: u32,
    /// What it matched, for showing: structure starts, features and slime chunks nearest
    /// first, a cluster's largest group, the nearest matching biome sample, the spawn. Empty for
    /// coverage.
    pub features: Vec<Feature>,
}

/// A spot in range of a group of spawning spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct FoundSpot {
    /// Its block x and z.
    pub position: [i32; 2],
    /// Its y, when every space's height is known; otherwise the spot is horizontal.
    pub y: Option<i32>,
    /// The farthest block center's distance² from it, horizontal when there's no y.
    pub farthest_sqr: u64,
}

/// Something a constraint matched. More kinds may be added.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Feature {
    /// A structure start, or a chunk where one may be.
    Structure(StructureStart),
    /// A feature that placed, or likely placed: a candidate isn't certain.
    Placed(FoundFeature),
    /// A loot container that holds the item, or might: it certainly does only if its contents
    /// are certain ([`FoundContainer::contents_certain`]).
    Container(FoundContainer),
    /// A slime chunk.
    SlimeChunk([i32; 2]),
    /// A biome sample.
    Biome {
        /// The block sampled.
        position: [i32; 3],
        /// The biome there.
        biome: BiomeAt,
        /// Whether the sample certainly matches; otherwise it's tied.
        certain: bool,
    },
    /// The spawn.
    Spawn(SpawnOrigin),
    /// The spot a group of structures' spawning spaces are in range of (ADR 0080).
    Spot(FoundSpot),
    /// A flower field: its largest field's first block, and how big it is.
    FlowerField {
        /// A block of the field, the flower's: one above the grass, at the field's height.
        position: [i32; 3],
        /// The flower, a block id.
        flower: String,
        /// The field's size in blocks: its grid points times the step squared.
        blocks: u64,
        /// Whether the flower is certain at every point of the field, whatever ties give;
        /// otherwise only possibly.
        certain: bool,
    },
}

impl Feature {
    /// Where the feature is on a map, as block `[x, z]`: a structure's, a placed feature's, a
    /// container's or a biome sample's position, a slime chunk's centre, or the spawn's map
    /// block (`docs/specs/search.md#positions-and-regions`).
    pub fn map_block(&self) -> [i32; 2] {
        match self {
            Feature::Structure(s) => [s.position[0], s.position[2]],
            Feature::Placed(f) => [f.position[0], f.position[2]],
            Feature::Container(c) => [c.position[0], c.position[2]],
            Feature::SlimeChunk(chunk) => chunk.map(|c| c.wrapping_mul(16).wrapping_add(8)),
            Feature::Biome { position, .. } => [position[0], position[2]],
            Feature::Spawn(spawn) => spawn.map_block(),
            Feature::FlowerField { position, .. } => [position[0], position[2]],
            Feature::Spot(spot) => spot.position,
        }
    }
}

/// A constraint's answer in both cases, before the spawn's uncertainty is applied.
///
/// What spyglass doesn't decide (a candidate start or feature, a tied biome sample) could go
/// either way, so each constraint is judged twice. The best case takes every undecided thing
/// the way that helps: a candidate counts towards "at least", but not against "no". The worst
/// case takes it the way that hurts: only certain ones count towards "at least", and every one
/// counts against "no". Met in the worst case is met; met only in the best is possibly met.
struct Judged {
    /// Whether it holds in the best case.
    best: bool,
    /// Whether it holds in the worst case.
    worst: bool,
    /// Its satisfaction in the best case, 0 to 1,000.
    best_sat: u32,
    /// Its satisfaction in the worst case, 0 to 1,000.
    worst_sat: u32,
    /// What it matched, for showing.
    features: Vec<Feature>,
}

impl Judged {
    /// The constraint's result in `dimension`. A spawn that may differ by platform makes a
    /// constraint that uses it possibly met, and worth nothing in the worst case.
    fn result(self, dimension: Dimension, spawn_uncertain: bool) -> ConstraintResult {
        let outcome = if spawn_uncertain {
            Outcome::PossiblyMet
        } else if self.worst {
            Outcome::Met
        } else if self.best {
            Outcome::PossiblyMet
        } else {
            Outcome::Failed
        };
        ConstraintResult {
            dimension,
            outcome,
            best: self.best_sat,
            worst: if spawn_uncertain { 0 } else { self.worst_sat },
            features: self.features,
        }
    }
}

/// Each dimension's session for one seed: one world's, or a game's.
pub(crate) trait Sessions<'w> {
    /// `dimension`'s session, bound if it isn't yet.
    fn session(&self, dimension: Dimension) -> Result<&Session<'w>>;

    /// Fails unless every dimension `query` reads is here, with the world it was resolved
    /// against.
    fn check_worlds(&self, query: &SearchQuery) -> Result<()>;
}

impl<'w> Sessions<'w> for Session<'w> {
    fn session(&self, dimension: Dimension) -> Result<&Session<'w>> {
        if dimension == self.world.dimension {
            Ok(self)
        } else {
            Err(Error::Unsupported(format!(
                "this needs {}, and the session is in {}",
                dimension.name(),
                self.world.dimension.name()
            )))
        }
    }

    fn check_worlds(&self, query: &SearchQuery) -> Result<()> {
        let mine = self.world.dimension;
        let here = Dimension::ALL.into_iter().all(|d| {
            let id = query.worlds[d.index()];
            if d == mine {
                id == Some(self.world.id)
            } else {
                id.is_none()
            }
        });
        if here {
            Ok(())
        } else {
            Err(Error::OtherWorld(query.to_string().trim_end().to_string()))
        }
    }
}

impl<'g> Sessions<'g> for GameSession<'g> {
    fn session(&self, dimension: Dimension) -> Result<&Session<'g>> {
        self.dimension(dimension)
    }

    fn check_worlds(&self, query: &SearchQuery) -> Result<()> {
        for d in Dimension::ALL {
            if let Some(id) = query.worlds[d.index()]
                && self.game().world(d)?.id != id
            {
                return Err(Error::OtherWorld(query.to_string().trim_end().to_string()));
            }
        }
        Ok(())
    }
}

/// A `find` query's target, which `here` is in its constraints (ADR 0047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Here {
    /// The dimension its position is in.
    pub dimension: Dimension,
    /// Its position: a structure start's, or a grid point's.
    pub position: [i32; 2],
    /// A structure target's dimension, set and chunk: a start isn't counted around itself.
    pub start: Option<(Dimension, String, [i32; 2])>,
    /// A feature target's dimension, placed feature and position: it isn't counted around
    /// itself either.
    pub feature: Option<(Dimension, String, [i32; 3])>,
    /// A loot target's dimension and container position, likewise.
    pub container: Option<(Dimension, [i32; 3])>,
}

/// One evaluation's view of a seed's sessions: the spawn origin is found once, when first
/// needed.
struct Judge<'a, 'w> {
    /// The seed's sessions, each dimension's bound when a constraint first reads it.
    sessions: &'a dyn Sessions<'w>,
    /// The Overworld spawn's origin.
    spawn: OnceCell<SpawnOrigin>,
    /// Whether structure starts are confirmed with the seed's terrain.
    confirm: bool,
    /// The target `here` is, in a `find` query.
    here: Option<&'a Here>,
    /// The chunks placed so far, which the constraints share.
    placings: RefCell<Placings>,
    /// The chunks placed for loot so far, by item, which the constraints share.
    containers: RefCell<LootPlacings>,
}

impl<'a, 'w> Judge<'a, 'w> {
    fn new(sessions: &'a dyn Sessions<'w>, confirm: bool, here: Option<&'a Here>) -> Self {
        Judge {
            sessions,
            spawn: OnceCell::new(),
            confirm,
            here,
            placings: RefCell::default(),
            containers: RefCell::default(),
        }
    }

    fn session(&self, dimension: Dimension) -> Result<&'a Session<'w>> {
        self.sessions.session(dimension)
    }
}

impl Session<'_> {
    /// Judges this seed against `query`: every constraint, in full, with what it matched. The
    /// plain implementation of `docs/specs/search.md`; searches check their answers against
    /// it. With `confirm`, structure starts are decided with the seed's terrain. The query
    /// must be in this session's dimension only: [`GameSession::evaluate`] judges any.
    pub fn evaluate(&self, query: &SearchQuery, confirm: bool) -> Result<Evaluation> {
        evaluate(self, query, confirm)
    }

    /// The fast path a search calls; see [`check`].
    pub(crate) fn check(
        &self,
        query: &SearchQuery,
        certain: bool,
        threshold: u64,
        confirm: bool,
    ) -> Result<Checked> {
        check(self, query, certain, threshold, confirm)
    }
}

impl GameSession<'_> {
    /// Judges this seed against `query`, in every dimension it reads, binding each
    /// dimension's session as a constraint needs it: [`Session::evaluate`] across dimensions.
    pub fn evaluate(&self, query: &SearchQuery, confirm: bool) -> Result<Evaluation> {
        evaluate(self, query, confirm)
    }

    /// The fast path a search calls; see [`check`].
    pub(crate) fn check(
        &self,
        query: &SearchQuery,
        certain: bool,
        threshold: u64,
        confirm: bool,
    ) -> Result<Checked> {
        check(self, query, certain, threshold, confirm)
    }
}

/// [`Session::evaluate`] or [`GameSession::evaluate`].
fn evaluate<'w>(
    sessions: &dyn Sessions<'w>,
    query: &SearchQuery,
    confirm: bool,
) -> Result<Evaluation> {
    super::reject_find(query)?;
    evaluate_at(sessions, query, confirm, None)
}

/// [`evaluate`], with `here` set to a `find` query's target.
pub(crate) fn evaluate_at<'w>(
    sessions: &dyn Sessions<'w>,
    query: &SearchQuery,
    confirm: bool,
    here: Option<&Here>,
) -> Result<Evaluation> {
    sessions.check_worlds(query)?;
    let judge = Judge::new(sessions, confirm, here);
    let constraints: Vec<ConstraintResult> = query
        .query
        .constraints()
        .iter()
        .zip(&query.resolved)
        .map(|(c, resolved)| judge.constraint(&c.kind, resolved))
        .collect::<Result<_>>()?;
    let groups: Vec<GroupResult> = query
        .query
        .groups()
        .iter()
        .map(|g| GroupResult::of(&constraints[g.members.clone()]))
        .collect();
    // Each statement: a constraint on its own, or a group, which counts as one.
    let statements = query.order.iter().map(|&s| match s {
        Statement::One(i) => {
            let r = &constraints[i];
            (
                query.query.constraints()[i].importance,
                r.outcome,
                r.best,
                r.worst,
            )
        }
        Statement::AnyOf(g) => {
            let r = &groups[g];
            (
                query.query.groups()[g].importance,
                r.outcome,
                r.best,
                r.worst,
            )
        }
    });
    let mut verdict = Outcome::Met;
    let (mut best_score, mut worst_score) = (0, 0);
    for (importance, outcome, best, worst) in statements {
        match importance {
            Importance::Required => {
                verdict = match (verdict, outcome) {
                    (_, Outcome::Failed) | (Outcome::Failed, _) => Outcome::Failed,
                    (_, Outcome::PossiblyMet) | (Outcome::PossiblyMet, _) => Outcome::PossiblyMet,
                    (Outcome::Met, Outcome::Met) => Outcome::Met,
                }
            }
            Importance::Preferred { weight } => {
                best_score += u64::from(weight) * u64::from(best);
                worst_score += u64::from(weight) * u64::from(worst);
            }
            Importance::Member { .. } => unreachable!("a statement is never a member"),
        }
    }
    Ok(Evaluation {
        verdict,
        best_score,
        worst_score,
        constraints,
        groups,
    })
}

/// The fast path a search calls: whether this seed is reported and, if its score is at least
/// `threshold`, what it is. The same answer as [`evaluate`], with required constraints checked
/// cheapest first and stopping at the first that fails, and preferred constraints skipped once
/// the score can no longer reach `threshold`. A dimension's session is bound only when a
/// constraint in it is checked.
///
/// With `confirm`, terrain comes last: the required constraints are first judged without it,
/// in their best case. Terrain only narrows each constraint's best and worst cases
/// (`docs/specs/search.md#confirmed-mode`), so a seed that fails there fails confirmed too, and
/// its terrain is never bound.
fn check<'w>(
    sessions: &dyn Sessions<'w>,
    query: &SearchQuery,
    certain: bool,
    threshold: u64,
    confirm: bool,
) -> Result<Checked> {
    check_at(sessions, query, certain, threshold, confirm, None)
}

/// [`check`], with `here` set to a `find` query's target.
pub(crate) fn check_at<'w>(
    sessions: &dyn Sessions<'w>,
    query: &SearchQuery,
    certain: bool,
    threshold: u64,
    confirm: bool,
    here: Option<&Here>,
) -> Result<Checked> {
    sessions.check_worlds(query)?;
    // An unreachable threshold stops before any preferred constraint.
    if confirm && check_with(sessions, query, false, u64::MAX, false, here)? == Checked::Failed {
        return Ok(Checked::Failed);
    }
    check_with(sessions, query, certain, threshold, confirm, here)
}

/// [`check_at`] in one pass.
fn check_with<'w, 'q>(
    sessions: &dyn Sessions<'w>,
    query: &'q SearchQuery,
    certain: bool,
    threshold: u64,
    confirm: bool,
    here: Option<&Here>,
) -> Result<Checked> {
    let judge = Judge::new(sessions, confirm, here);
    let constraints = query.query.constraints();
    let groups = query.query.groups();
    // A statement's members: the constraint itself, or a group's, cheapest first.
    let members = |s: &'q Statement| -> &'q [usize] {
        match s {
            Statement::One(i) => std::slice::from_ref(i),
            Statement::AnyOf(g) => &query.members[*g],
        }
    };
    let importance = |s: Statement| match s {
        Statement::One(i) => constraints[i].importance,
        Statement::AnyOf(g) => groups[g].importance,
    };
    // A required group is kept as soon as one member is, and fails only when all do.
    for s in &query.order {
        if importance(*s) != Importance::Required {
            continue;
        }
        let mut kept = false;
        for &i in members(s) {
            if judge.kept(&constraints[i].kind, &query.resolved[i], certain)? {
                kept = true;
                break;
            }
        }
        if !kept {
            return Ok(Checked::Failed);
        }
    }
    let weight = |s: Statement| match importance(s) {
        Importance::Preferred { weight } => Some(u64::from(weight)),
        Importance::Required | Importance::Member { .. } => None,
    };
    // `remaining` is the most the preferred statements not yet judged could add (each at
    // most 1,000 times its weight): once the score can't reach the threshold even with all of
    // it, the rest needn't be judged.
    let mut remaining: u64 = query
        .order
        .iter()
        .filter_map(|&s| weight(s))
        .map(|w| w * 1000)
        .sum();
    let mut score = 0;
    for s in &query.order {
        let Some(statement_weight) = weight(*s) else {
            continue;
        };
        if score + remaining < threshold {
            return Ok(Checked::Below);
        }
        // A group scores as its best member, so it stops at one worth 1,000.
        let mut satisfaction = 0;
        for &i in members(s) {
            let result = judge.constraint(&constraints[i].kind, &query.resolved[i])?;
            satisfaction = satisfaction.max(if certain { result.worst } else { result.best });
            if satisfaction == 1000 {
                break;
            }
        }
        remaining -= statement_weight * 1000;
        score += statement_weight * u64::from(satisfaction);
    }
    Ok(if score >= threshold {
        Checked::Scored(score)
    } else {
        Checked::Below
    })
}

/// A place in blocks.
#[derive(Debug, Clone, Copy)]
pub(super) enum Area {
    /// The blocks at most `radius` from `centre`.
    Disc { centre: [i32; 2], radius: u32 },
    /// The blocks in `min..=max`, corners included.
    Box { min: [i32; 2], max: [i32; 2] },
}

impl Area {
    /// The bounding box, corners included.
    pub(super) fn bounds(self) -> ([i32; 2], [i32; 2]) {
        match self {
            Area::Disc { centre, radius } => {
                let r = radius as i32; // at most 32,767
                (centre.map(|c| c - r), centre.map(|c| c + r))
            }
            Area::Box { min, max } => (min, max),
        }
    }

    /// The radius scores are graded over; 0 for a box, where every feature earns 1,000.
    fn radius(self) -> u32 {
        match self {
            Area::Disc { radius, .. } => radius,
            Area::Box { .. } => 0,
        }
    }

    /// `p`'s distance from the centre if it's in the place (0 in a box).
    pub(super) fn distance(self, p: [i32; 2]) -> Option<u32> {
        match self {
            Area::Disc { centre, radius } => within(centre, p, radius),
            Area::Box { min, max } => {
                (min[0] <= p[0] && p[0] <= max[0] && min[1] <= p[1] && p[1] <= max[1]).then_some(0)
            }
        }
    }

    /// The z range, inclusive, of the place's blocks at `x`, or `None` if it has none there.
    pub(super) fn column(self, x: i32) -> Option<[i32; 2]> {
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
    pub(super) fn touches_chunk(self, [cx, cz]: [i32; 2]) -> bool {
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
    pub(super) fn near_chunk(self, [cx, cz]: [i32; 2]) -> bool {
        (-1..=1).any(|dz| (-1..=1).any(|dx| self.touches_chunk([cx + dx, cz + dz])))
    }

    /// The biome grid's points, z then x, each with its distance from the centre.
    pub(super) fn grid(self, step: u32) -> Vec<([i32; 2], u32)> {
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
fn within(a: [i32; 2], b: [i32; 2], radius: u32) -> Option<u32> {
    let squared = distance_sqr(a, b);
    (squared <= u64::from(radius).pow(2)).then(|| squared.isqrt() as u32)
}

/// The points one feature earns at distance `distance` in a place of radius `radius`: 1,000 at
/// the centre, falling evenly to 500 at the edge.
fn points(distance: u32, radius: u32) -> u64 {
    if radius == 0 {
        1000
    } else {
        500 + 500 * u64::from(radius - distance) / u64::from(radius)
    }
}

/// The satisfaction of "at least `n`" given the matches' distances: the first `min(count, n)`,
/// nearest first, each earning [`points`], summed and divided by `n`.
fn graded(mut distances: Vec<u32>, n: u32, radius: u32) -> u32 {
    distances.sort_unstable();
    let sum: u64 = distances
        .iter()
        .take(n as usize)
        .map(|&d| points(d, radius))
        .sum();
    (sum / u64::from(n)) as u32 // at most 1,000
}

/// A feature that may be counted.
#[derive(Clone)]
struct Candidate {
    /// In the constraint's dimension's coordinates.
    position: [i32; 2],
    /// Whether it certainly is there: only certain ones count in the worst case.
    certain: bool,
    /// For structure starts, the dimension, set and chunk: a start is never its own anchor.
    start: Option<(Dimension, String, [i32; 2])>,
}

/// A feature in a region: its distance in each case, `None` where it isn't counted.
struct Matched {
    /// Its index in the candidates.
    index: usize,
    /// Its distance in the best case.
    best: u32,
    /// Its distance in the worst case, if it counts then.
    worst: Option<u32>,
}

/// A region with its anchors found.
enum Within {
    /// A place on its own.
    Area(Area),
    /// Within `radius` of any anchor (a structure start), each in this dimension's coordinates.
    Anchors {
        radius: u32,
        anchors: Vec<Candidate>,
    },
}

impl Within {
    /// The bounding box of everything that can match, or `None` if nothing can.
    fn bounds(&self) -> Option<([i32; 2], [i32; 2])> {
        match self {
            Within::Area(area) => Some(area.bounds()),
            Within::Anchors { radius, anchors } => {
                let r = *radius as i32; // at most 32,767
                let (first, rest) = anchors.split_first()?;
                let (mut min, mut max) = (first.position, first.position);
                for a in rest {
                    for i in 0..2 {
                        min[i] = min[i].min(a.position[i]);
                        max[i] = max[i].max(a.position[i]);
                    }
                }
                Some((min.map(|c| c - r), max.map(|c| c + r)))
            }
        }
    }

    fn radius(&self) -> u32 {
        match self {
            Within::Area(area) => area.radius(),
            Within::Anchors { radius, .. } => *radius,
        }
    }

    /// Whether `candidate` is in the region in each case, and how far it is from the centre or
    /// its nearest anchor. In the worst case it counts only if it's certain, and near a certain
    /// anchor.
    fn matches(&self, candidate: &Candidate) -> Option<(u32, Option<u32>)> {
        match self {
            Within::Area(area) => {
                let distance = area.distance(candidate.position)?;
                Some((distance, candidate.certain.then_some(distance)))
            }
            Within::Anchors { radius, anchors } => {
                let nearest = |certain_only: bool| {
                    anchors
                        .iter()
                        .filter(|anchor| !certain_only || anchor.certain)
                        .filter(|anchor| {
                            candidate.start.is_none() || anchor.start != candidate.start
                        })
                        .filter_map(|anchor| within(anchor.position, candidate.position, *radius))
                        .min()
                };
                let best = nearest(false)?;
                Some((best, candidate.certain.then(|| nearest(true)).flatten()))
            }
        }
    }
}

impl<'a, 'w> Judge<'a, 'w> {
    /// The Overworld spawn's origin.
    fn spawn(&self) -> Result<&SpawnOrigin> {
        if let Some(spawn) = self.spawn.get() {
            return Ok(spawn);
        }
        let spawn = self.session(Dimension::Overworld)?.spawn_origin();
        Ok(self.spawn.get_or_init(|| spawn))
    }

    /// `p` in `from`'s coordinates, converted into `to`'s.
    fn convert(&self, p: [i32; 2], from: Dimension, to: Dimension) -> Result<[i32; 2]> {
        if from == to {
            return Ok(p);
        }
        let scale = |d| Ok::<_, Error>(self.session(d)?.world.coordinate_scale());
        Ok(convert(p, scale(from)?, scale(to)?))
    }

    /// `place` in `dimension`, whose spawn is the Overworld's, converted.
    fn area(&self, place: &Place, dimension: Dimension) -> Result<Area> {
        Ok(match *place {
            Place::Within { radius, anchor } => Area::Disc {
                centre: match anchor {
                    Anchor::Spawn => {
                        self.convert(self.spawn()?.map_block(), Dimension::Overworld, dimension)?
                    }
                    Anchor::Point(p) => p,
                    Anchor::Here => {
                        let here = self.here.ok_or_else(|| {
                            Error::Unsupported(
                                "`here` is a find query's target: judge it with find".to_string(),
                            )
                        })?;
                        self.convert(here.position, here.dimension, dimension)?
                    }
                    Anchor::Origin => {
                        unreachable!("the parser allows the origin only in a find line")
                    }
                },
                radius,
            },
            Place::Box { min, max } => Area::Box { min, max },
        })
    }

    /// Judges one constraint in full, in both cases (see [`Judged`]).
    fn constraint(&self, kind: &Kind, resolved: &Resolved) -> Result<ConstraintResult> {
        let dimension = resolved.dimension;
        let session = self.session(dimension)?;
        let judged = match (kind, &resolved.target) {
            (Kind::Structures { count, region, .. }, Some(Target::Structure(target))) => {
                let within = self.within(region, &resolved.anchors, dimension)?;
                let mut starts = within.bounds().map_or_else(Vec::new, |(min, max)| {
                    self.starts(session, target, min, max)
                });
                // A structure target isn't counted around itself.
                if let (Region::Place(p), Some(own)) =
                    (region, self.here.and_then(|h| h.start.as_ref()))
                    && around_here(p)
                {
                    starts.retain(|s| candidate(s, dimension, xz(s)).start.as_ref() != Some(own));
                }
                let candidates: Vec<Candidate> = starts
                    .iter()
                    .map(|s| candidate(s, dimension, xz(s)))
                    .collect();
                let (matched, judged) = count_matches(*count, &within, &candidates);
                let mut features = Vec::new();
                for m in matched {
                    features.push(Feature::Structure(starts[m.index].clone()));
                }
                Judged { features, ..judged }
            }
            (
                Kind::Features {
                    count,
                    place,
                    heights,
                    ..
                },
                Some(Target::Feature { feature, biome }),
            ) => {
                let area = self.area(place, dimension)?;
                let mut found = Vec::new();
                let filters = (*heights, biome.as_ref());
                self.features(session, feature, place, filters, area, dimension, |f| {
                    found.push(f);
                    ControlFlow::Continue(())
                })?;
                let candidates: Vec<Candidate> = found
                    .iter()
                    .map(|f| Candidate {
                        position: [f.position[0], f.position[2]],
                        certain: f.certain,
                        start: None,
                    })
                    .collect();
                let (matched, judged) = count_matches(*count, &Within::Area(area), &candidates);
                let features = matched
                    .iter()
                    .map(|m| Feature::Placed(found[m.index].clone()))
                    .collect();
                Judged { features, ..judged }
            }
            (Kind::Loot { count, place, .. }, Some(Target::Loot(item))) => {
                let area = self.area(place, dimension)?;
                let mut found = Vec::new();
                self.containers(session, item, place, area, dimension, |c| {
                    found.push(c);
                    ControlFlow::Continue(())
                })?;
                // Every container answered holds the item or might; only one whose contents
                // are certain certainly does.
                let candidates: Vec<Candidate> = found
                    .iter()
                    .map(|c| Candidate {
                        position: [c.position[0], c.position[2]],
                        certain: c.contents_certain(),
                        start: None,
                    })
                    .collect();
                let (matched, judged) = count_matches(*count, &Within::Area(area), &candidates);
                let features = matched
                    .iter()
                    .map(|m| Feature::Container(found[m.index].clone()))
                    .collect();
                Judged { features, ..judged }
            }
            (
                Kind::FeatureCluster {
                    size,
                    apart,
                    place,
                    heights,
                    ..
                },
                Some(Target::Feature { feature, biome }),
            ) => {
                let area = self.area(place, dimension)?;
                let mut found = Vec::new();
                let filters = (*heights, biome.as_ref());
                self.features(session, feature, place, filters, area, dimension, |f| {
                    found.push(f);
                    ControlFlow::Continue(())
                })?;
                // Features are apart in three dimensions: a farm needs its spawners close.
                let all: Vec<[i32; 3]> = found.iter().map(|f| f.position).collect();
                let certain: Vec<[i32; 3]> = found
                    .iter()
                    .filter(|f| f.certain)
                    .map(|f| f.position)
                    .collect();
                // The best case groups every feature, the worst only the certain ones.
                let cap = *size as usize;
                let group = largest_group(&all, *apart, cap);
                let worst_group = largest_group(&certain, *apart, cap).len();
                let share = |grouped: usize| (1000 * grouped / cap) as u32; // at most cap
                Judged {
                    best: group.len() >= cap,
                    worst: worst_group >= cap,
                    best_sat: share(group.len()),
                    worst_sat: share(worst_group),
                    features: group
                        .iter()
                        .map(|&i| Feature::Placed(found[i].clone()))
                        .collect(),
                }
            }
            (Kind::Slime { count, region }, None) => {
                let within = self.within(region, &resolved.anchors, dimension)?;
                let chunks = within
                    .bounds()
                    .map_or_else(Vec::new, |(min, max)| slime_chunks(session, min, max));
                let candidates: Vec<Candidate> = chunks
                    .iter()
                    .map(|&c| Candidate {
                        position: c.map(|v| v * 16 + 8),
                        certain: true,
                        start: None,
                    })
                    .collect();
                let (matched, judged) = count_matches(*count, &within, &candidates);
                let features = matched
                    .iter()
                    .map(|m| Feature::SlimeChunk(chunks[m.index]))
                    .collect();
                Judged { features, ..judged }
            }
            (
                Kind::Cluster {
                    size, apart, place, ..
                },
                Some(Target::Structure(target)),
            ) => {
                let area = self.area(place, dimension)?;
                let (min, max) = area.bounds();
                let starts: Vec<StructureStart> = self
                    .starts(session, target, min, max)
                    .into_iter()
                    .filter(|s| area.distance(xz(s)).is_some())
                    .collect();
                let all: Vec<[i32; 2]> = starts.iter().map(xz).collect();
                let certain: Vec<[i32; 2]> = starts.iter().filter(|s| s.certain).map(xz).collect();
                let cap = *size as usize;
                let group = largest_group(&all, *apart, cap);
                let worst_group = largest_group(&certain, *apart, cap).len();
                let share = |grouped: usize| (1000 * grouped / cap) as u32; // at most cap
                Judged {
                    best: group.len() >= cap,
                    worst: worst_group >= cap,
                    best_sat: share(group.len()),
                    worst_sat: share(worst_group),
                    features: group
                        .iter()
                        .map(|&i| Feature::Structure(starts[i].clone()))
                        .collect(),
                }
            }
            (
                Kind::Spot {
                    size,
                    radius,
                    place,
                    ..
                },
                Some(Target::Structure(target)),
            ) => self.spot(target, *size as usize, *radius, place, dimension, false)?,
            (
                Kind::Biome {
                    present,
                    place,
                    sampling,
                    ..
                },
                Some(Target::Biome(biome)),
            ) => biome_presence(
                session,
                *present,
                &self.area(place, dimension)?,
                *sampling,
                biome,
            ),
            (
                Kind::Coverage {
                    percent,
                    place,
                    sampling,
                    ..
                },
                Some(Target::Biome(biome)),
            ) => coverage(
                session,
                *percent,
                &self.area(place, dimension)?,
                *sampling,
                biome,
            ),
            (Kind::Spawn { place }, None) => {
                let area = self.area(place, dimension)?;
                let spawn = *self.spawn()?;
                let distance = area.distance(spawn.map_block());
                let sat = distance.map_or(0, |d| points(d, area.radius()) as u32);
                Judged {
                    best: distance.is_some(),
                    worst: distance.is_some(),
                    best_sat: sat,
                    worst_sat: sat,
                    features: vec![Feature::Spawn(spawn)],
                }
            }
            (
                Kind::Height {
                    min,
                    max,
                    place,
                    step,
                },
                None,
            ) => {
                let heights = heights(session, &self.area(place, dimension)?, *step);
                let inside = heights.iter().filter(|h| (*min..=*max).contains(h)).count();
                // A grid always has a point: a disc's centre, a box's corner.
                let sat = (1000 * inside / heights.len()) as u32;
                let holds = inside == heights.len();
                Judged {
                    best: holds,
                    worst: holds,
                    best_sat: sat,
                    worst_sat: sat,
                    features: Vec::new(),
                }
            }
            (Kind::Flat { range, place, step }, None) => {
                let heights = heights(session, &self.area(place, dimension)?, *step);
                let low = heights.iter().min().copied().unwrap_or(0);
                let high = heights.iter().max().copied().unwrap_or(0);
                let spread = high.abs_diff(low);
                let holds = spread <= *range;
                let sat = if holds {
                    1000
                } else {
                    (1000 * u64::from(*range) / u64::from(spread)) as u32
                };
                Judged {
                    best: holds,
                    worst: holds,
                    best_sat: sat,
                    worst_sat: sat,
                    features: Vec::new(),
                }
            }
            (
                Kind::FlowerField {
                    flower,
                    size,
                    chance,
                    heights,
                    place,
                    step,
                },
                None,
            ) => flower_field(
                session,
                flower,
                *size,
                *chance,
                *heights,
                &self.area(place, dimension)?,
                *step,
            )?,
            _ => unreachable!("resolution gives each kind its target"),
        };
        let spawn_uncertain = uses_spawn(kind) && self.spawn()?.platform_dependent;
        Ok(judged.result(dimension, spawn_uncertain))
    }

    /// Whether a search keeps a seed past required constraint `kind`: met, or possibly met
    /// unless `certain`. [`constraint`](Self::constraint)'s answer, but a feature count or
    /// cluster stops placing chunks once it's decided.
    fn kept(&self, kind: &Kind, resolved: &Resolved, certain: bool) -> Result<bool> {
        let dimension = resolved.dimension;
        if let (
            Kind::Spot {
                size,
                radius,
                place,
                ..
            },
            Some(Target::Structure(target)),
        ) = (kind, &resolved.target)
        {
            let judged = self.spot(target, *size as usize, *radius, place, dimension, true)?;
            let spawn_uncertain = uses_spawn(kind) && self.spawn()?.platform_dependent;
            return Ok(match judged.result(dimension, spawn_uncertain).outcome {
                Outcome::Met => true,
                Outcome::PossiblyMet => !certain,
                Outcome::Failed => false,
            });
        }
        if let (Kind::Loot { count, place, .. }, Some(Target::Loot(item))) =
            (kind, &resolved.target)
        {
            return self.loot_kept(*count, place, item, dimension, certain);
        }
        let feature = match (kind, &resolved.target) {
            (
                Kind::Features { place, heights, .. } | Kind::FeatureCluster { place, heights, .. },
                Some(Target::Feature { feature, biome }),
            ) => Some((place, (*heights, biome.as_ref()), feature)),
            _ => None,
        };
        let Some((place, filters, target)) = feature else {
            return Ok(match self.constraint(kind, resolved)?.outcome {
                Outcome::Met => true,
                Outcome::PossiblyMet => !certain,
                Outcome::Failed => false,
            });
        };
        // A spawn that may differ by platform makes it possibly met, whatever's placed.
        if uses_spawn(kind) && self.spawn()?.platform_dependent {
            return Ok(!certain);
        }
        let session = self.session(dimension)?;
        let area = self.area(place, dimension)?;
        // Certain mode keeps the worst case, which counts only certain features towards "at
        // least" and every feature against "no"; otherwise the best case.
        // Features come chunk by chunk, so each is counted as it comes, and placing stops as
        // soon as the answer can't change: enough found for "at least" or a cluster, or one
        // that breaks "no".
        let mut counted: Vec<[i32; 3]> = Vec::new();
        let mut decided = None;
        self.features(session, target, place, filters, area, dimension, |f| {
            let position = f.position;
            match kind {
                Kind::Features {
                    count: Count::AtLeast(n),
                    ..
                } => {
                    if !certain || f.certain {
                        counted.push(position);
                    }
                    if counted.len() >= *n as usize {
                        decided = Some(true);
                    }
                }
                Kind::Features {
                    count: Count::No, ..
                } => {
                    if certain || f.certain {
                        decided = Some(false);
                    }
                }
                Kind::FeatureCluster { size, apart, .. } => {
                    if !certain || f.certain {
                        // A new group has the new feature in it, and only features near it.
                        let limit = u64::from(*apart).pow(2);
                        let mut near: Vec<[i32; 3]> = counted
                            .iter()
                            .copied()
                            .filter(|&other| distance_sqr(position, other) <= limit)
                            .collect();
                        near.push(position);
                        counted.push(position);
                        let cap = *size as usize;
                        if largest_group(&near, *apart, cap).len() >= cap {
                            decided = Some(true);
                        }
                    }
                }
                _ => unreachable!("matched above"),
            }
            if decided.is_some() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })?;
        // Every feature placed and nothing decided: "no" holds, "at least" and clusters don't.
        Ok(decided.unwrap_or(matches!(
            kind,
            Kind::Features {
                count: Count::No,
                ..
            }
        )))
    }

    /// [`kept`](Self::kept) for a loot count: containers are counted as their chunks are
    /// placed, which stops once the count is decided in the case kept.
    fn loot_kept(
        &self,
        count: Count,
        place: &Place,
        item: &ItemQuery,
        dimension: Dimension,
        certain: bool,
    ) -> Result<bool> {
        // A spawn that may differ by platform makes it possibly met, whatever's placed.
        if spawn_anchored(place) && self.spawn()?.platform_dependent {
            return Ok(!certain);
        }
        let session = self.session(dimension)?;
        let area = self.area(place, dimension)?;
        // Certain mode keeps the worst case, which counts only containers that certainly hold
        // the item towards "at least" and every one against "no"; otherwise the best case.
        let mut counted = 0;
        let mut decided = None;
        self.containers(session, item, place, area, dimension, |c| {
            let counts = !certain || c.contents_certain();
            match count {
                Count::AtLeast(n) => {
                    counted += usize::from(counts);
                    if counted >= n as usize {
                        decided = Some(true);
                    }
                }
                Count::No => {
                    if certain || c.contents_certain() {
                        decided = Some(false);
                    }
                }
            }
            if decided.is_some() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })?;
        // Every container placed and nothing decided: "no" holds, "at least" doesn't.
        Ok(decided.unwrap_or(count == Count::No))
    }

    /// The containers holding `item`, or that might, in `area` (`place` in `dimension`), chunk
    /// by chunk, each handed to `visit` until it breaks. A chunk is placed if it or a neighbour
    /// touches the area, since a dungeon's or a ruined portal's chest can be beside the chunk
    /// that placed it. A `find` query's loot target isn't one of them when the place is around
    /// it.
    fn containers(
        &self,
        session: &Session<'_>,
        item: &ItemQuery,
        place: &Place,
        area: Area,
        dimension: Dimension,
        mut visit: impl FnMut(FoundContainer) -> ControlFlow<()>,
    ) -> Result<()> {
        let (min, max) = area.bounds();
        let own = self
            .here
            .and_then(|h| h.container.as_ref())
            .filter(|_| around_here(place));
        session.each_container(
            item,
            min.map(|v| (v >> 4) - 1),
            max.map(|v| (v >> 4) + 1),
            |chunk| area.near_chunk(chunk),
            &mut self.containers.borrow_mut(),
            |c| {
                if area.distance([c.position[0], c.position[2]]).is_none()
                    || own.is_some_and(|(d, pos)| *d == dimension && *pos == c.position)
                {
                    return ControlFlow::Continue(());
                }
                visit(c)
            },
        )
    }

    /// The features of `query` in `area` (`place` in `dimension`) and at `heights`, if given,
    /// chunk by chunk, each handed to `visit` until it breaks. A `find` query's feature target
    /// isn't one of them when the place is around it. Unlikely candidates are left out
    /// (`docs/specs/search.md#features`). `filters` are the heights and biome written, if
    /// any: a feature whose block is in the biome only in the best case is uncertain.
    #[expect(
        clippy::too_many_arguments,
        reason = "each is a different part of the constraint or of where it's judged"
    )]
    fn features(
        &self,
        session: &Session<'_>,
        query: &FeatureQuery,
        place: &Place,
        (heights, biome): (Option<Heights>, Option<&BiomeQuery>),
        area: Area,
        dimension: Dimension,
        mut visit: impl FnMut(FoundFeature) -> ControlFlow<()>,
    ) -> Result<()> {
        let (min, max) = area.bounds();
        let (min, max) = (min.map(|v| v >> 4), max.map(|v| v >> 4));
        let own = self
            .here
            .and_then(|h| h.feature.as_ref())
            .filter(|_| around_here(place));
        // In a biome, only the chunks that may hold a feature in it are placed.
        let in_biome = biome.map(|b| BiomeChunks::new(session, b, min, max, heights));
        session.each_feature(
            query,
            min,
            max,
            |chunk| {
                area.touches_chunk(chunk) && in_biome.as_ref().is_none_or(|b| b.may_hold(chunk))
            },
            FeatureOptions::default(),
            &mut self.placings.borrow_mut(),
            Halt::NEVER,
            |mut f| {
                if area.distance([f.position[0], f.position[2]]).is_none()
                    || heights.is_some_and(|h| !h.contains(f.position[1]))
                    || own.is_some_and(|(d, id, pos)| {
                        *d == dimension && *id == f.feature && *pos == f.position
                    })
                {
                    return ControlFlow::Continue(());
                }
                if let Some(biome) = biome {
                    let (possible, certain) = block_sample(session, f.position, biome);
                    if !possible {
                        return ControlFlow::Continue(());
                    }
                    f.certain &= certain;
                }
                visit(f)
            },
        )
    }

    /// A region in `dimension` with its anchors found: the innermost structure anchor's starts
    /// in its place, then each outer anchor's starts within the radius of one of the next's,
    /// each level in its own dimension and converted into the dimension of what it anchors
    /// (ADR 0082). An anchor is certain, for the worst case, only if it is and is near a
    /// certain anchor of the next level.
    fn within(
        &self,
        region: &Region,
        anchors: &[(Dimension, StructureQuery)],
        dimension: Dimension,
    ) -> Result<Within> {
        let written = match region {
            Region::Place(place) => return Ok(Within::Area(self.area(place, dimension)?)),
            Region::NearStructure { anchors, .. } => anchors,
        };
        let ((innermost_in, innermost), outer) = anchors
            .split_last()
            .expect("resolution gives each structure anchor its query");
        let area = self.area(region.place(), *innermost_in)?;
        let (min, max) = area.bounds();
        let mut level: Vec<Candidate> = self
            .starts(self.session(*innermost_in)?, innermost, min, max)
            .iter()
            .filter(|s| area.distance(xz(s)).is_some())
            .map(|s| candidate(s, *innermost_in, xz(s)))
            .collect();
        let mut level_in = *innermost_in;
        for (k, (anchor_in, anchor)) in outer.iter().enumerate().rev() {
            let next = Within::Anchors {
                radius: written[k + 1].radius,
                anchors: self.converted(&level, level_in, *anchor_in)?,
            };
            level = match next.bounds() {
                None => Vec::new(),
                Some((min, max)) => self
                    .starts(self.session(*anchor_in)?, anchor, min, max)
                    .iter()
                    .filter_map(|s| {
                        let (_, worst) = next.matches(&candidate(s, *anchor_in, xz(s)))?;
                        Some(Candidate {
                            certain: worst.is_some(),
                            ..candidate(s, *anchor_in, xz(s))
                        })
                    })
                    .collect(),
            };
            level_in = *anchor_in;
        }
        Ok(Within::Anchors {
            radius: written[0].radius,
            anchors: self.converted(&level, level_in, dimension)?,
        })
    }

    /// `candidates`, in `from`'s coordinates, converted into `to`'s.
    fn converted(
        &self,
        candidates: &[Candidate],
        from: Dimension,
        to: Dimension,
    ) -> Result<Vec<Candidate>> {
        candidates
            .iter()
            .map(|c| {
                Ok(Candidate {
                    position: self.convert(c.position, from, to)?,
                    ..c.clone()
                })
            })
            .collect()
    }

    /// The starts of `query` in `session` whose position is in `min..=max`, by set, then in
    /// chunk order.
    fn starts(
        &self,
        session: &Session<'_>,
        query: &StructureQuery,
        min: [i32; 2],
        max: [i32; 2],
    ) -> Vec<StructureStart> {
        starts_in(session, query, min, max, self.confirm)
    }

    /// A spot constraint's judgement (`docs/specs/search.md#spots`). With `whole_only`, only
    /// whether a group of `size` holds is right, as a required constraint needs: then only the
    /// placement chunks that could be in such a group are judged, which is what makes a seed
    /// with many starts in its place cheap. A member of a group of `size` has a spot in the
    /// place on its own, and `size - 1` others whose boxes are within twice the radius of its
    /// own along each axis.
    fn spot(
        &self,
        target: &StructureQuery,
        size: usize,
        radius: u32,
        place: &Place,
        dimension: Dimension,
        whole_only: bool,
    ) -> Result<Judged> {
        let session = self.session(dimension)?;
        let area = self.area(place, dimension)?;
        let (min, max) = area.bounds();
        // A start's spawning space is within SPAWNING_REACH of its chunk's corner, and its
        // position within 16 of that, so every start a spot in the place can reach has its
        // position in the place's bounds widened by this much.
        let widen = radius as i32 + SPAWNING_REACH + 16;
        let (min, max) = (min.map(|c| c - widen), max.map(|c| c + widen));
        let sets = &session.world().sets;
        let structures = sets.structures();
        // Resolution checked that every target has a box, all of one type.
        let space = |structure: usize, chunk: [i32; 2]| {
            structures[structure]
                .spawning_space(session.seed(), chunk)
                .expect("resolution checked the box")
        };
        let starts = if whole_only {
            let bounds = |offset: [i32; 3]| chunk_range(min, max, offset);
            let chunks = session.placement_chunks(&target.targets, bounds);
            let set_structure = |set: usize| {
                sets.sets()[set]
                    .entries
                    .iter()
                    .map(|e| e.structure)
                    .find(|s| target.targets.contains(s))
                    .expect("a set of the query's structures")
            };
            let boxes: Vec<BoundingBox> = chunks
                .iter()
                .map(|&(set, chunk)| space(set_structure(set), chunk).bounds)
                .collect();
            let column = |x: i32| area.column(x);
            let kept: Vec<(usize, [i32; 2])> = group_candidates(&boxes, radius, size)
                .into_iter()
                .filter(|&i| smallest_spot_horizontal(&boxes[i..=i], radius, column).is_some())
                .map(|i| chunks[i])
                .collect();
            session.starts_by_set_where(
                &target.targets,
                bounds,
                |set, chunk| kept.contains(&(set, chunk)),
                self.confirm,
            )
        } else {
            self.starts(session, target, min, max)
        };
        let structure_of = |start: &StructureStart| {
            target
                .targets
                .iter()
                .copied()
                .find(|&i| start.structures.contains(&structures[i].id))
                .expect("a start of the query's structures")
        };
        let mut spaces: Vec<SpawningSpace> = starts
            .iter()
            .map(|start| space(structure_of(start), start.chunk))
            .collect();
        // With terrain, a certain swamp hut's height is settled as its chunk's decoration
        // settles it; one in doubt stays unknown.
        if self.confirm {
            let settling: Vec<usize> = (0..starts.len())
                .filter(|&i| starts[i].certain && !spaces[i].height_known)
                .collect();
            let huts: Vec<(usize, [i32; 2])> = settling
                .iter()
                .map(|&i| (structure_of(&starts[i]), starts[i].chunk))
                .collect();
            let heights = session.swamp_hut_heights(&huts)?;
            for (&i, y) in settling.iter().zip(heights) {
                if let Some(y) = y {
                    spaces[i] = spaces[i].settled_at(y);
                }
            }
        }
        Ok(spot_group(&starts, &spaces, size, radius, area))
    }
}

/// The chunks whose position, with a set's locate offset `offset`, is in `min..=max`.
fn chunk_range(min: [i32; 2], max: [i32; 2], offset: [i32; 3]) -> ([i32; 2], [i32; 2]) {
    // position = chunk · 16 + offset, so the chunks run from ceil((min − offset) / 16) to
    // floor((max − offset) / 16). Every value is far from overflowing.
    let lo = |block: i32, offset: i32| (block - offset + 15).div_euclid(16);
    let hi = |block: i32, offset: i32| (block - offset).div_euclid(16);
    (
        [lo(min[0], offset[0]), lo(min[1], offset[2])],
        [hi(max[0], offset[0]), hi(max[1], offset[2])],
    )
}

/// The starts of `query` in `session` whose position is in `min..=max`, by set, then in chunk
/// order, decided with terrain if `confirm`.
pub(super) fn starts_in(
    session: &Session<'_>,
    query: &StructureQuery,
    min: [i32; 2],
    max: [i32; 2],
    confirm: bool,
) -> Vec<StructureStart> {
    session.starts_by_set(
        &query.targets,
        |offset| chunk_range(min, max, offset),
        confirm,
    )
}

/// Whether `place` is a disc around a `find` query's target.
fn around_here(place: &Place) -> bool {
    matches!(
        place,
        Place::Within {
            anchor: Anchor::Here,
            ..
        }
    )
}

/// The terrain heights (`WORLD_SURFACE_WG`) of `area`'s grid points at spacing `step`.
fn heights(session: &Session<'_>, area: &Area, step: u32) -> Vec<i32> {
    area.grid(step)
        .iter()
        .map(|&(p, _)| session.height_at(p, Heightmap::WorldSurfaceWg))
        .collect()
}

/// The slime chunks whose centre is in `min..=max`.
fn slime_chunks(session: &Session<'_>, min: [i32; 2], max: [i32; 2]) -> Vec<[i32; 2]> {
    // A chunk's centre is chunk · 16 + 8, so these are the chunks as `starts_in` finds them,
    // with an offset of 8.
    let lo = min.map(|block| (block - 8 + 15).div_euclid(16));
    let hi = max.map(|block| (block - 8).div_euclid(16));
    session.slime_chunks(lo, hi)
}

/// Judges whether `target` is (`present`) or isn't in `area`'s biome samples. A tied sample
/// possibly matches: presence holds in the best case with a possible match and in the worst
/// with a certain one, and absence the other way round.
fn biome_presence(
    session: &Session<'_>,
    present: bool,
    area: &Area,
    sampling: Sampling,
    target: &BiomeQuery,
) -> Judged {
    // The nearest sample that possibly matches, and the nearest that certainly does.
    let mut possible: Option<([i32; 3], u32)> = None;
    let mut certain: Option<([i32; 3], u32)> = None;
    for (point, distance) in area.grid(sampling.step) {
        let position = [point[0], sampling.y, point[1]];
        let (maybe, sure) = sample(session, position, target);
        let nearer = |nearest: Option<([i32; 3], u32)>| {
            nearest.is_none_or(|(_, nearest_distance)| distance < nearest_distance)
        };
        if maybe && nearer(possible) {
            possible = Some((position, distance));
        }
        if sure && nearer(certain) {
            certain = Some((position, distance));
        }
    }
    let radius = area.radius();
    let sat = |hit: Option<([i32; 3], u32)>| hit.map_or(0, |(_, d)| points(d, radius) as u32);
    let mut features = Vec::new();
    for (position, _) in possible.into_iter().chain(certain) {
        if !features
            .iter()
            .any(|f| matches!(f, Feature::Biome { position: p, .. } if *p == position))
        {
            // Certain when every candidate of a tied cell is the target, as a tag's or a
            // list's can be.
            let lookup = lookup(session, position);
            features.push(Feature::Biome {
                position,
                biome: session.biome_names(&lookup),
                certain: certain.is_some_and(|(p, _)| p == position),
            });
        }
    }
    if present {
        Judged {
            best: possible.is_some(),
            worst: certain.is_some(),
            best_sat: sat(possible),
            worst_sat: sat(certain),
            features,
        }
    } else {
        let all_or_nothing = |holds: bool| if holds { 1000 } else { 0 };
        Judged {
            best: certain.is_none(),
            worst: possible.is_none(),
            best_sat: all_or_nothing(certain.is_none()),
            worst_sat: all_or_nothing(possible.is_none()),
            features,
        }
    }
}

/// Judges whether `target` covers at least `percent` of `area`'s biome samples: the best case
/// counts the samples that possibly match, the worst those that certainly do.
fn coverage(
    session: &Session<'_>,
    percent: u32,
    area: &Area,
    sampling: Sampling,
    target: &BiomeQuery,
) -> Judged {
    let grid = area.grid(sampling.step);
    let (mut possible, mut certain) = (0_u64, 0_u64);
    for &(point, _) in &grid {
        let (maybe, sure) = sample(session, [point[0], sampling.y, point[1]], target);
        possible += u64::from(maybe);
        certain += u64::from(sure);
    }
    // In hundredths of a sample, so the percentage needs no division: `matching` samples are
    // enough when 100 · matching ≥ samples · percent.
    let needed = grid.len() as u64 * u64::from(percent);
    let holds = |matching: u64| 100 * matching >= needed;
    let sat = |matching: u64| (100_000 * matching / needed).min(1000) as u32;
    Judged {
        best: holds(possible),
        worst: holds(certain),
        best_sat: sat(possible),
        worst_sat: sat(certain),
        features: Vec::new(),
    }
}

/// Judges a flower field (`docs/specs/search.md#flower-fields`): at each sampled height, the
/// grid points where `flower` grows with at least `chance`% chance, and the largest set of them
/// joined side to side. The best case counts a point where some biome of its tie qualifies,
/// the worst only where every one does.
fn flower_field(
    session: &Session<'_>,
    flower: &str,
    size: u32,
    chance: u32,
    [low, high]: [i32; 2],
    area: &Area,
    step: u32,
) -> Result<Judged> {
    let flowers = session.world.flowers()?;
    // Biomes whose bone meal features can place the flower at all: elsewhere, no noise.
    let can_grow: Vec<bool> = (0..session.world.source.biome_names().names().len())
        .map(|b| {
            let biome = spyglass_biome::BiomeId(u16::try_from(b).expect("biome ids fit a u16"));
            flowers.biome_features(biome).iter().any(|&f| {
                flowers
                    .feature_states(f)
                    .iter()
                    .any(|&s| crate::flowers::block_id(flowers.state_name(s)) == flower)
            })
        })
        .collect();
    // Whether a biome grows the flower at `pos` with at least `chance`%: a·100 ≥ chance·b.
    let qualifies = |biome: spyglass_biome::BiomeId, pos: [i32; 3]| -> Result<bool> {
        if !can_grow[usize::from(biome.0)] {
            return Ok(false);
        }
        let odds = flowers
            .odds(biome, pos)
            .map_err(|e| Error::Data(crate::Cause(Box::new(e))))?;
        let total = odds
            .iter()
            .filter(|o| crate::flowers::block_id(flowers.state_name(o.state)) == flower)
            .fold(spyglass_feature::flowers::Chance::new_zero(), |sum, o| {
                sum.plus(o.chance)
            });
        Ok(total.numerator * 100 >= u128::from(chance) * total.denominator)
    };
    let zoom = BiomeZoom::new(session.seed);
    let grid: Vec<[i32; 2]> = area.grid(step).into_iter().map(|(p, _)| p).collect();
    let cell = u64::from(step) * u64::from(step);
    let mut heights: Vec<i32> = (0..)
        .map(|i| low.saturating_add(i * spyglass_search::FLOWER_Y_STEP))
        .take_while(|&y| y < high)
        .collect();
    heights.push(high);
    // The largest field in each case: its size in points and one of its points, with its y.
    let mut best: (usize, [i32; 3]) = (0, [0; 3]);
    let mut worst: (usize, [i32; 3]) = (0, [0; 3]);
    for y in heights {
        let mut maybe = Vec::with_capacity(grid.len());
        let mut sure = Vec::with_capacity(grid.len());
        for &[x, z] in &grid {
            let pos = [x, y, z];
            let lookup = session.block_lookup(&zoom, pos);
            let mut any = false;
            let mut all = true;
            for &biome in lookup.candidates() {
                let q = qualifies(biome, pos)?;
                any |= q;
                all &= q;
            }
            maybe.push(any);
            sure.push(all);
        }
        for (mask, largest) in [(&maybe, &mut best), (&sure, &mut worst)] {
            let (count, at) = largest_field(&grid, mask, step);
            if count > largest.0 {
                *largest = (count, [at[0], y, at[1]]);
            }
        }
    }
    let blocks = |points: usize| points as u64 * cell;
    let holds = |points: usize| blocks(points) >= u64::from(size);
    let sat = |points: usize| (1000 * blocks(points) / u64::from(size)).min(1000) as u32;
    let mut features = Vec::new();
    let shown = if holds(worst.0) { worst } else { best };
    if shown.0 > 0 {
        features.push(Feature::FlowerField {
            position: shown.1,
            flower: flower.to_string(),
            blocks: blocks(shown.0),
            certain: holds(worst.0),
        });
    }
    Ok(Judged {
        best: holds(best.0),
        worst: holds(worst.0),
        best_sat: sat(best.0),
        worst_sat: sat(worst.0),
        features,
    })
}

/// The largest set of `grid`'s points where `mask` holds, joined through neighbours `step`
/// apart along x or z: its size, and its first point in grid order.
fn largest_field(grid: &[[i32; 2]], mask: &[bool], step: u32) -> (usize, [i32; 2]) {
    let index: std::collections::HashMap<[i32; 2], usize> = grid
        .iter()
        .enumerate()
        .filter(|&(i, _)| mask[i])
        .map(|(i, &p)| (p, i))
        .collect();
    let mut seen = vec![false; grid.len()];
    let mut largest = (0, [0, 0]);
    let step = i32::try_from(step).expect("steps are at most 4096");
    for start in 0..grid.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let mut count = 0;
        while let Some(i) = stack.pop() {
            count += 1;
            let [x, z] = grid[i];
            for next in [[x + step, z], [x - step, z], [x, z + step], [x, z - step]] {
                if let Some(&j) = index.get(&next)
                    && !seen[j]
                {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if count > largest.0 {
            largest = (count, grid[start]);
        }
    }
    largest
}

pub(super) fn lookup(session: &Session<'_>, [x, y, z]: [i32; 3]) -> spyglass_biome::Lookup {
    session.biomes.biome_at(x >> 2, y >> 2, z >> 2)
}

/// Whether the sample at `position` possibly, and certainly, is one of `target`'s biomes: some
/// of its tied candidates are, or all of them (for a single biome, only an untied cell can be).
pub(super) fn sample(
    session: &Session<'_>,
    position: [i32; 3],
    target: &BiomeQuery,
) -> (bool, bool) {
    if !target.possible() {
        return (false, false);
    }
    let lookup = lookup(session, position);
    let candidates = lookup.candidates();
    (
        candidates.iter().any(|&b| target.matches(b)),
        candidates.iter().all(|&b| target.matches(b)),
    )
}

/// Whether block `position` possibly, and certainly, is in one of `target`'s biomes: the
/// biome the game's level gives the block, through the seed's zoom (`Session::biome_at_block`),
/// as [`sample`] judges a quart's.
pub(super) fn block_sample(
    session: &Session<'_>,
    position: [i32; 3],
    target: &BiomeQuery,
) -> (bool, bool) {
    if !target.possible() {
        return (false, false);
    }
    let lookup = session.block_lookup(&BiomeZoom::new(session.seed), position);
    let candidates = lookup.candidates();
    (
        candidates.iter().any(|&b| target.matches(b)),
        candidates.iter().all(|&b| target.matches(b)),
    )
}

/// A spot constraint's judgement: the largest group of `starts`, whose spawning spaces are
/// `spaces`, with a spot in `area` within `radius` of every block of each (ADR 0080). The best
/// case groups every start horizontally, since unknown heights can't be ruled out. The worst
/// case groups the certain starts whose heights are known, in three dimensions.
fn spot_group(
    starts: &[StructureStart],
    spaces: &[SpawningSpace],
    cap: usize,
    radius: u32,
    area: Area,
) -> Judged {
    let column = |x: i32| area.column(x);
    let all: Vec<BoundingBox> = spaces.iter().map(|s| s.bounds).collect();
    let (group, spot) = largest_spot_group(&all, radius, cap, |boxes| {
        smallest_spot_horizontal(boxes, radius, column)
    });
    let known: Vec<usize> = (0..starts.len())
        .filter(|&i| starts[i].certain && spaces[i].height_known)
        .collect();
    let known_boxes: Vec<BoundingBox> = known.iter().map(|&i| all[i]).collect();
    let (worst_group, worst_spot) = largest_spot_group(&known_boxes, radius, cap, |boxes| {
        smallest_spot(boxes, radius, column)
    });
    let share = |grouped: usize| (1000 * grouped / cap) as u32; // at most cap
    // The worst case's group, with its height, when it's whole; otherwise the best case's.
    let (shown, spot) = match worst_spot {
        Some(spot) if worst_group.len() >= cap => (
            worst_group.iter().map(|&k| known[k]).collect::<Vec<_>>(),
            Some(FoundSpot {
                position: [spot.position[0], spot.position[2]],
                y: Some(spot.position[1]),
                farthest_sqr: spot.farthest_sqr,
            }),
        ),
        _ => (
            group.clone(),
            spot.map(|spot| FoundSpot {
                position: spot.position,
                y: None,
                farthest_sqr: spot.farthest_sqr,
            }),
        ),
    };
    let features = spot
        .map(Feature::Spot)
        .into_iter()
        .chain(shown.iter().map(|&i| Feature::Structure(starts[i].clone())))
        .collect();
    Judged {
        best: group.len() >= cap,
        worst: worst_group.len() >= cap,
        best_sat: share(group.len()),
        worst_sat: share(worst_group.len()),
        features,
    }
}

fn xz(s: &StructureStart) -> [i32; 2] {
    [s.position[0], s.position[2]]
}

/// Start `s` in `dimension`, at `position` (its own, or converted into another dimension).
fn candidate(s: &StructureStart, dimension: Dimension, position: [i32; 2]) -> Candidate {
    Candidate {
        position,
        certain: s.certain,
        start: Some((dimension, s.set.clone(), s.chunk)),
    }
}

/// Judges a count over `candidates` in `within`, and lists the matches in the best case,
/// nearest first.
fn count_matches(
    count: Count,
    within: &Within,
    candidates: &[Candidate],
) -> (Vec<Matched>, Judged) {
    let mut matched: Vec<Matched> = candidates
        .iter()
        .enumerate()
        .filter_map(|(index, c)| {
            let (best, worst) = within.matches(c)?;
            Some(Matched { index, best, worst })
        })
        .collect();
    matched.sort_by_key(|m| m.best);
    let best: Vec<u32> = matched.iter().map(|m| m.best).collect();
    let worst: Vec<u32> = matched.iter().filter_map(|m| m.worst).collect();
    let judged = match count {
        Count::AtLeast(n) => {
            let radius = within.radius();
            Judged {
                best: best.len() >= n as usize,
                worst: worst.len() >= n as usize,
                best_sat: graded(best, n, radius),
                worst_sat: graded(worst, n, radius),
                features: Vec::new(),
            }
        }
        // "No" holds in the best case if nothing certain matched, and in the worst if nothing
        // matched at all.
        Count::No => {
            let all_or_nothing = |holds: bool| if holds { 1000 } else { 0 };
            Judged {
                best: worst.is_empty(),
                worst: best.is_empty(),
                best_sat: all_or_nothing(worst.is_empty()),
                worst_sat: all_or_nothing(best.is_empty()),
                features: Vec::new(),
            }
        }
    };
    (matched, judged)
}

/// Whether a constraint depends on where the spawn is.
pub(super) fn uses_spawn(kind: &Kind) -> bool {
    let place = |p: &Place| {
        matches!(
            p,
            Place::Within {
                anchor: Anchor::Spawn,
                ..
            }
        )
    };
    let region = |r: &Region| place(r.place());
    match kind {
        Kind::Structures { region: r, .. } | Kind::Slime { region: r, .. } => region(r),
        Kind::Cluster { place: p, .. }
        | Kind::Spot { place: p, .. }
        | Kind::Features { place: p, .. }
        | Kind::FeatureCluster { place: p, .. }
        | Kind::Loot { place: p, .. }
        | Kind::Biome { place: p, .. }
        | Kind::Coverage { place: p, .. }
        | Kind::Height { place: p, .. }
        | Kind::Flat { place: p, .. }
        | Kind::FlowerField { place: p, .. } => place(p),
        Kind::Spawn { .. } => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_from_both_cases() {
        let judged = |best, worst| Judged {
            best,
            worst,
            best_sat: 900,
            worst_sat: 400,
            features: Vec::new(),
        };
        let outcome = |best, worst, uncertain| {
            judged(best, worst)
                .result(Dimension::Overworld, uncertain)
                .outcome
        };
        assert_eq!(outcome(true, true, false), Outcome::Met);
        assert_eq!(outcome(true, false, false), Outcome::PossiblyMet);
        assert_eq!(outcome(false, false, false), Outcome::Failed);
        // A platform-dependent spawn: possibly met either way, and nothing in the worst case.
        for (best, worst) in [(true, true), (false, false)] {
            let r = judged(best, worst).result(Dimension::Overworld, true);
            assert_eq!((r.outcome, r.best, r.worst), (Outcome::PossiblyMet, 900, 0));
        }
    }

    #[test]
    fn points_grade_by_distance() {
        assert_eq!(points(0, 100), 1000);
        assert_eq!(points(100, 100), 500);
        assert_eq!(points(33, 100), 835);
        assert_eq!(points(7, 0), 1000);
        // Two of three wanted, at the centre and at the edge.
        assert_eq!(graded(vec![100, 0], 3, 100), 500);
        assert_eq!(graded(vec![0, 0, 0, 100], 3, 100), 1000);
        assert_eq!(graded(vec![], 1, 100), 0);
    }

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
