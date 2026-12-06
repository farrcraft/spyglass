//! Seed search (`docs/specs/search.md`, ADRs 0020, 0021, 0024 and 0025): queries resolved
//! against a world or a whole game, and seeds judged against them.

mod complete;
mod evaluate;
mod find;
mod in_biome;

use std::ops::ControlFlow;
use std::time::Duration;

use spyglass_search::{
    Anchor, Heights, Importance, Kind, LootItem, Named, Names, Place, Prefilter, Query, Region,
    RunOptions, SPAWN_REACH, Target as FindTarget,
};
use spyglass_structure::PlacementKind;

pub use complete::{Completion, CompletionKind, Completions, Vocabulary};
use evaluate::Sessions;
pub use evaluate::{ConstraintResult, Evaluation, Feature, FoundSpot, GroupResult, Outcome};
pub use find::{FindMatch, FindOptions, FindOutcome, FindProgress, MAX_FIND_TARGETS};
pub use spyglass_search::{
    Hit as RankedSeed, IdKind, Progress as SearchProgress, SeedSource, Stop,
    Throttle as SearchThrottle,
};

use crate::{
    BiomeQuery, Dimension, Error, FeatureQuery, Game, ItemQuery, Result, StructureQuery, World,
};

/// A search query parsed and resolved by [`World::search_query`] or [`Game::search_query`].
/// Its `Display` is the canonical text.
#[derive(Debug, Clone)]
pub struct SearchQuery {
    /// The id of the world each dimension the query reads was resolved against.
    worlds: [Option<u64>; 3],
    /// The parsed query.
    query: Query,
    /// Each constraint's dimension and names, by constraint.
    resolved: Vec<Resolved>,
    /// Necessary conditions on the seed's lower 48 bits, in each dimension that has any.
    prefilters: Vec<(Dimension, Prefilter)>,
    /// The statements, cheapest to check first.
    order: Vec<Statement>,
    /// Each any-of group's members, by constraint index, cheapest to check first.
    members: Vec<Vec<usize>>,
    /// A `find` query's target, resolved.
    find: Option<Found>,
}

/// A query's statement: a constraint on its own line, or an any-of group (ADR 0082).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Statement {
    /// A constraint, by index; never a group's member.
    One(usize),
    /// A group, by index into `Query::groups`.
    AnyOf(usize),
}

/// A `find` line's target, resolved: what's looked for, and the dimension it's in.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// The dimension the targets are in.
    pub dimension: Dimension,
    /// What's looked for.
    pub target: Looked,
}

/// What a `find` query looks for.
#[derive(Debug, Clone)]
pub(crate) enum Looked {
    /// A structure's starts.
    Structure(StructureQuery),
    /// The biome grid's points in a biome.
    Biome(BiomeQuery),
    /// A feature's tries that placed, or might have, in a biome if one is written.
    Feature {
        /// The feature.
        feature: FeatureQuery,
        /// The biome its blocks must be in.
        biome: Option<BiomeQuery>,
    },
    /// The containers that hold an item, or might.
    Loot(ItemQuery),
    /// Every point of the grid.
    Point,
}

/// A constraint's dimension and names, resolved.
#[derive(Debug, Clone)]
struct Resolved {
    /// The dimension it counts in, whose coordinates its places are in.
    dimension: Dimension,
    /// What's counted: a structure for structure counts and clusters, a feature for feature
    /// counts and clusters, an item for loot counts, a biome for biome constraints.
    target: Option<Target>,
    /// Each structure anchor's structures, outermost first, with the dimension its starts are
    /// in. Empty without anchors.
    anchors: Vec<(Dimension, StructureQuery)>,
}

/// What a constraint counts, resolved.
#[derive(Debug, Clone)]
enum Target {
    Structure(StructureQuery),
    Biome(BiomeQuery),
    /// A feature, and the biome its blocks must be in if one is written.
    Feature {
        feature: FeatureQuery,
        biome: Option<BiomeQuery>,
    },
    Loot(ItemQuery),
}

impl SearchQuery {
    /// The parsed query, with each dimension written only where it isn't the inferred one.
    pub fn query(&self) -> &Query {
        &self.query
    }

    /// The dimension constraint `index` counts in (`docs/specs/search.md#dimensions`), if
    /// there's such a constraint.
    pub fn dimension(&self, index: usize) -> Option<Dimension> {
        self.resolved.get(index).map(|r| r.dimension)
    }

    /// The first constraint's dimension, or a `find` query's target's if it has no constraint.
    pub fn first_dimension(&self) -> Dimension {
        self.resolved
            .first()
            .map(|r| r.dimension)
            .or_else(|| self.find.as_ref().map(|f| f.dimension))
            .unwrap_or(Dimension::Overworld)
    }

    /// For a `find` query, the dimension its targets are in, whose coordinates its origin is
    /// in. `None` for a seed search's query.
    pub fn find_dimension(&self) -> Option<Dimension> {
        self.find.as_ref().map(|f| f.dimension)
    }

    /// The resolved `find` target, if this is a `find` query.
    pub(crate) fn found(&self) -> Option<&Found> {
        self.find.as_ref()
    }
}

impl std::fmt::Display for SearchQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.query.fmt(f)
    }
}

/// `[x, z]` in a dimension of coordinate scale `from`, in one of scale `to`, as the game scales
/// a teleport: times `from / to` in `double`, rounded down, kept in `i32`.
pub(crate) fn convert([x, z]: [i32; 2], from: f64, to: f64) -> [i32; 2] {
    let scale = from / to;
    [x, z].map(|v| (f64::from(v) * scale).floor() as i32)
}

/// What decides a constraint's dimension.
#[derive(Clone, Copy)]
enum Subject<'q> {
    /// Structure ids or `#tag`s.
    Structure(&'q Names),
    /// Biome ids or `#tag`s.
    Biome(&'q Names),
    /// A placed or configured feature id.
    Feature(&'q str),
    /// Loot containers: the Overworld's unless written, in a dimension that places them
    /// (ADR 0065).
    Loot,
    /// Something only the Overworld has, described for errors.
    Overworld(&'static str),
    /// Terrain heights: the Overworld's unless written, and not under a ceiling.
    Terrain,
}

/// Where a query is resolved: one world, whose dimension every constraint is in, or a game's
/// dimensions, each opened when a constraint needs it.
#[derive(Clone, Copy)]
enum Scope<'a> {
    World(&'a World),
    Game(&'a Game),
}

impl<'a> Scope<'a> {
    fn world(self, dimension: Dimension) -> Result<&'a World> {
        match self {
            Scope::World(w) if w.dimension_kind() == dimension => Ok(w),
            Scope::World(w) => Err(Error::Unsupported(format!(
                "this needs {}, and the search is in {} only; search every dimension with a Game",
                dimension.name(),
                w.dimension_kind().name()
            ))),
            Scope::Game(g) => g.world(dimension),
        }
    }

    /// Whether `world` places `subject`: some of a structure or tag's structures can start
    /// there, its biome source has the biome, spyglass places the feature there, or it's the
    /// Overworld.
    fn places(world: &World, subject: Subject<'_>) -> Result<bool> {
        Ok(match subject {
            Subject::Structure(s) => {
                let query = structure_list(world, s)?;
                let structures = world.sets.structures();
                query
                    .targets
                    .iter()
                    .any(|&t| !structures[t].biomes.is_empty())
            }
            Subject::Biome(b) => biome_list(world, b)?.possible(),
            Subject::Feature(f) => match world.feature_query(f) {
                Ok(_) => true,
                Err(Error::NotPlaced(_) | Error::Unknown { .. }) => false,
                Err(e) => return Err(e),
            },
            Subject::Loot => world.places_containers()?,
            Subject::Overworld(_) => world.dimension_kind() == Dimension::Overworld,
            Subject::Terrain => !world.has_ceiling(),
        })
    }

    /// The dimension `subject` infers: in a world, the world's (the Overworld's for what only
    /// it has); in a game, the first of the Overworld, the Nether and the End that places it,
    /// or the Overworld if none does.
    fn infer(self, subject: Subject<'_>) -> Result<Dimension> {
        let game = match (self, subject) {
            (_, Subject::Overworld(_)) => return Ok(Dimension::Overworld),
            (Scope::World(w), _) => return Ok(w.dimension_kind()),
            (Scope::Game(_), Subject::Terrain | Subject::Loot) => return Ok(Dimension::Overworld),
            (Scope::Game(g), _) => g,
        };
        for d in Dimension::ALL {
            match game.world(d) {
                Ok(world) if Self::places(world, subject)? => return Ok(d),
                // A dimension the bundle doesn't have, or a save can't answer for, places
                // nothing that can be asked about.
                Ok(_) | Err(Error::Unknown { .. } | Error::Unsupported(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Dimension::Overworld)
    }
}

impl World {
    /// Parses a search query and resolves its structures, tags and biomes for this world's
    /// sessions. Every constraint is in this world's dimension: one written in another, or
    /// that needs another (slime chunks and the spawn are the Overworld's), is an error.
    /// Errors name the line, and the column where the text doesn't parse.
    pub fn search_query(&self, text: &str) -> Result<SearchQuery> {
        resolve(Scope::World(self), text)
    }
}

impl Game {
    /// Parses a search query and resolves it across dimensions
    /// (`docs/specs/search.md#dimensions`): each constraint's dimension, written or inferred,
    /// with its anchors converted into it. Opens the worlds it needs. Errors name the line, and
    /// the column where the text doesn't parse.
    pub fn search_query(&self, text: &str) -> Result<SearchQuery> {
        resolve(Scope::Game(self), text)
    }
}

/// Whether `place` is a disc around the spawn.
fn spawn_anchored(place: &Place) -> bool {
    matches!(
        place,
        Place::Within {
            anchor: Anchor::Spawn,
            ..
        }
    )
}

/// Whether `place` is a disc around a `find` query's target.
fn here_anchored(place: &Place) -> bool {
    matches!(
        place,
        Place::Within {
            anchor: Anchor::Here,
            ..
        }
    )
}

/// [`World::search_query`] or [`Game::search_query`].
fn resolve(scope: Scope<'_>, text: &str) -> Result<SearchQuery> {
    let mut query = Query::parse(text).map_err(|e| Error::InvalidQuery {
        line: e.line,
        column: Some(e.column),
        message: e.message,
    })?;
    let mut worlds = [None; 3];
    let find = match (query.find(), query.find_line()) {
        (Some(find), Some(line)) => {
            let at_line = |e: Error| Error::InvalidQuery {
                line,
                column: None,
                message: e.to_string(),
            };
            let subject = match &find.target {
                FindTarget::Structure(s) => Subject::Structure(s),
                FindTarget::Biome(b) => Subject::Biome(b),
                FindTarget::Feature { feature, .. } => Subject::Feature(feature),
                FindTarget::Loot(_) => Subject::Loot,
                FindTarget::Point => Subject::Terrain,
            };
            // A point target is the Overworld's in a game, like terrain, but may be under a
            // ceiling.
            let dimension = match (find.target.clone(), scope) {
                (FindTarget::Point, Scope::World(w)) => w.dimension_kind(),
                _ => scope.infer(subject).map_err(at_line)?,
            };
            let world = scope.world(dimension).map_err(at_line)?;
            worlds[dimension.index()] = Some(world.id);
            if let Place::Within {
                anchor: Anchor::Spawn,
                ..
            } = find.place
            {
                if dimension == Dimension::End {
                    return Err(at_line(Error::NotLinked {
                        from: Dimension::Overworld,
                        to: Dimension::End,
                    }));
                }
                let overworld = scope.world(Dimension::Overworld).map_err(at_line)?;
                worlds[Dimension::Overworld.index()] = Some(overworld.id);
            }
            let target = match &find.target {
                FindTarget::Structure(s) => {
                    Looked::Structure(structure_list(world, s).map_err(at_line)?)
                }
                FindTarget::Biome(b) => {
                    check_y(world, dimension, find.sampling.y).map_err(|message| {
                        Error::InvalidQuery {
                            line,
                            column: None,
                            message,
                        }
                    })?;
                    Looked::Biome(biome_list(world, b).map_err(at_line)?)
                }
                FindTarget::Feature {
                    feature,
                    biome,
                    heights,
                } => {
                    let invalid = |message| Error::InvalidQuery {
                        line,
                        column: None,
                        message,
                    };
                    check_heights(world, dimension, *heights).map_err(invalid)?;
                    Looked::Feature {
                        feature: world.feature_query(feature).map_err(at_line)?,
                        biome: feature_biome(world, dimension, biome.as_ref()).map_err(invalid)?,
                    }
                }
                FindTarget::Loot(item) => Looked::Loot(item_query(world, item).map_err(at_line)?),
                FindTarget::Point => Looked::Point,
            };
            Some(Found { dimension, target })
        }
        _ => None,
    };
    // Each constraint's dimension: written, or inferred from what it counts. Its places, and
    // any spawn, `here` or structure anchor, are then checked against the dimensions they're
    // in, and its names resolved there.
    let mut resolved = Vec::with_capacity(query.constraints().len());
    // The constraints whose written dimension is the inferred one: the canonical text leaves
    // it out.
    let mut forget = Vec::new();
    for (i, (constraint, &line)) in query.constraints().iter().zip(query.lines()).enumerate() {
        let message = |message: String| Error::InvalidQuery {
            line,
            column: None,
            message,
        };
        let at_line = |e: Error| message(e.to_string());
        // A dimension's world, noted as one the query reads.
        let mut world = |dimension: Dimension| -> Result<&World> {
            let world = scope.world(dimension).map_err(at_line)?;
            worlds[dimension.index()] = Some(world.id);
            Ok(world)
        };
        let kind = &constraint.kind;
        let subject = match kind {
            Kind::Structures { structure, .. }
            | Kind::Cluster { structure, .. }
            | Kind::Spot { structure, .. } => Subject::Structure(structure),
            Kind::Biome { biome, .. } | Kind::Coverage { biome, .. } => Subject::Biome(biome),
            Kind::Features { feature, .. } | Kind::FeatureCluster { feature, .. } => {
                Subject::Feature(feature)
            }
            Kind::Loot { .. } => Subject::Loot,
            Kind::Slime { .. } => Subject::Overworld("slime chunks are"),
            Kind::Spawn { .. } => Subject::Overworld("the spawn is"),
            Kind::Height { .. } | Kind::Flat { .. } => Subject::Terrain,
            Kind::FlowerField { .. } => Subject::Overworld("flower fields are"),
        };
        let inferred = scope.infer(subject).map_err(at_line)?;
        let dimension = constraint.dimension.unwrap_or(inferred);
        if constraint.dimension == Some(inferred) {
            forget.push(i);
        }
        if let (Subject::Overworld(what), true) = (subject, dimension != Dimension::Overworld) {
            return Err(message(format!("{what} only in the Overworld")));
        }
        let here = world(dimension)?;
        if constraint.dimension.is_some_and(|d| d != inferred)
            && !Scope::places(here, subject).map_err(at_line)?
        {
            return Err(message(match subject {
                Subject::Structure(s) => format!("{s} isn't placed in {}", dimension.name()),
                Subject::Biome(b) => format!("{} has no {b}", dimension.name()),
                Subject::Feature(f) => format!("{f} isn't placed in {}", dimension.name()),
                Subject::Loot => format!("{} places no loot containers", dimension.name()),
                Subject::Overworld(_) | Subject::Terrain => unreachable!("checked below"),
            }));
        }
        if matches!(subject, Subject::Terrain) && here.has_ceiling() {
            return Err(message(format!(
                "terrain isn't checked in {}: its surface heights are the ceiling's",
                dimension.name()
            )));
        }
        // A disc around a `find` target in `place_in` is around the target, converted.
        let here_in = |place: &Place, place_in: Dimension| -> Result<()> {
            let Some(found) = &find else {
                return Ok(());
            };
            if here_anchored(place)
                && found.dimension != place_in
                && (found.dimension == Dimension::End || place_in == Dimension::End)
            {
                return Err(at_line(Error::NotLinked {
                    from: found.dimension,
                    to: place_in,
                }));
            }
            Ok(())
        };
        // A disc around the spawn in `place_in` is around the Overworld's, converted.
        let mut spawn_in = |place: &Place, place_in: Dimension| -> Result<()> {
            if !spawn_anchored(place) {
                Ok(())
            } else if place_in == Dimension::End {
                Err(message(
                    "`spawn` isn't linked to the End: its coordinates aren't the Overworld's"
                        .to_string(),
                ))
            } else {
                world(Dimension::Overworld).map(|_| ())
            }
        };
        let anchors = match kind {
            Kind::Structures { region, .. } | Kind::Slime { region, .. } => match region {
                Region::Place(p) => {
                    spawn_in(p, dimension)?;
                    here_in(p, dimension)?;
                    Vec::new()
                }
                Region::NearStructure { anchors, place } => {
                    // Each anchor is in the dimension of what it anchors if that places it,
                    // else in its own inferred one.
                    let mut dimensions = Vec::with_capacity(anchors.len());
                    let mut inner_in = dimension;
                    for anchor in anchors {
                        let subject = Subject::Structure(&anchor.structure);
                        let inner = scope.world(inner_in).map_err(at_line)?;
                        let anchor_in = if Scope::places(inner, subject).map_err(at_line)? {
                            inner_in
                        } else {
                            scope.infer(subject).map_err(at_line)?
                        };
                        if anchor_in != inner_in
                            && (anchor_in == Dimension::End || inner_in == Dimension::End)
                        {
                            return Err(at_line(Error::NotLinked {
                                from: anchor_in,
                                to: inner_in,
                            }));
                        }
                        dimensions.push(anchor_in);
                        inner_in = anchor_in;
                    }
                    spawn_in(place, inner_in)?;
                    here_in(place, inner_in)?;
                    anchors
                        .iter()
                        .zip(dimensions)
                        .map(|(anchor, anchor_in)| {
                            let query = structure_list(world(anchor_in)?, &anchor.structure)
                                .map_err(at_line)?;
                            Ok((anchor_in, query))
                        })
                        .collect::<Result<Vec<_>>>()?
                }
            },
            Kind::Cluster { place, .. }
            | Kind::Spot { place, .. }
            | Kind::Features { place, .. }
            | Kind::FeatureCluster { place, .. }
            | Kind::Loot { place, .. }
            | Kind::Biome { place, .. }
            | Kind::Coverage { place, .. }
            | Kind::Spawn { place }
            | Kind::Height { place, .. }
            | Kind::Flat { place, .. }
            | Kind::FlowerField { place, .. } => {
                spawn_in(place, dimension)?;
                here_in(place, dimension)?;
                Vec::new()
            }
        };
        let target = match kind {
            Kind::Structures { structure, .. } | Kind::Cluster { structure, .. } => Some(
                Target::Structure(structure_list(here, structure).map_err(at_line)?),
            ),
            Kind::Spot { structure, .. } => {
                let query = structure_list(here, structure).map_err(at_line)?;
                check_spawning_spaces(here, &query).map_err(message)?;
                Some(Target::Structure(query))
            }
            Kind::Biome {
                biome, sampling, ..
            }
            | Kind::Coverage {
                biome, sampling, ..
            } => {
                check_y(here, dimension, sampling.y).map_err(message)?;
                Some(Target::Biome(biome_list(here, biome).map_err(at_line)?))
            }
            Kind::Features {
                feature,
                biome,
                heights,
                ..
            }
            | Kind::FeatureCluster {
                feature,
                biome,
                heights,
                ..
            } => {
                check_heights(here, dimension, *heights).map_err(message)?;
                Some(Target::Feature {
                    feature: here.feature_query(feature).map_err(at_line)?,
                    biome: feature_biome(here, dimension, biome.as_ref()).map_err(message)?,
                })
            }
            Kind::Loot { item, .. } => Some(Target::Loot(item_query(here, item).map_err(at_line)?)),
            Kind::Slime { .. } | Kind::Spawn { .. } | Kind::Height { .. } | Kind::Flat { .. } => {
                None
            }
            Kind::FlowerField { flower, .. } => {
                here.check_flower(flower).map_err(at_line)?;
                None
            }
        };
        resolved.push(Resolved {
            dimension,
            target,
            anchors,
        });
    }
    for i in forget {
        query.forget_dimension(i);
    }
    let constraints = query.constraints();
    let mut prefilters = Vec::new();
    // A `find` query's places are around its targets, which a seed's lower 48 bits don't
    // decide; and it judges one seed, so there's nothing to skip.
    // Each dimension's prefilter, from the constraints in it. An anchor in another dimension
    // isn't placed by this one's sets, so it's left out.
    for dimension in Dimension::ALL.into_iter().filter(|_| find.is_none()) {
        let in_dimension: Vec<usize> = (0..resolved.len())
            .filter(|&i| resolved[i].dimension == dimension)
            .collect();
        if in_dimension.is_empty() {
            continue;
        }
        let world = scope.world(dimension)?;
        let subset: Vec<_> = in_dimension
            .iter()
            .map(|&i| constraints[i].clone())
            .collect();
        let named: Vec<Named<'_>> = in_dimension
            .iter()
            .map(|&i| {
                let names = &resolved[i];
                Named {
                    target: match &names.target {
                        Some(Target::Structure(structure)) => Some(&structure.targets[..]),
                        _ => None,
                    },
                    anchors: names
                        .anchors
                        .iter()
                        .map(|(anchor_in, anchor)| {
                            (*anchor_in == dimension).then_some(&anchor.targets[..])
                        })
                        .collect(),
                }
            })
            .collect();
        let uses_spawn = in_dimension
            .iter()
            .any(|&i| evaluate::uses_spawn(&constraints[i].kind));
        let reach = if dimension == Dimension::Overworld || !uses_spawn {
            SPAWN_REACH
        } else {
            // Converted and rounded down, the spawn is at most a block further on each axis.
            let scale =
                scope.world(Dimension::Overworld)?.coordinate_scale() / world.coordinate_scale();
            (f64::from(SPAWN_REACH) * scale).ceil() as u32 + 2
        };
        // The required groups whose members are all here, by index into the subset.
        let groups: Vec<Vec<usize>> = query
            .groups()
            .iter()
            .filter(|g| g.importance == Importance::Required)
            .filter(|g| {
                g.members
                    .clone()
                    .all(|i| resolved[i].dimension == dimension)
            })
            .map(|g| {
                g.members
                    .clone()
                    .map(|i| {
                        in_dimension
                            .iter()
                            .position(|&j| j == i)
                            .expect("a member in this dimension")
                    })
                    .collect()
            })
            .collect();
        let prefilter = Prefilter::new(&world.sets, &subset, &named, &groups, reach);
        if !prefilter.is_empty() {
            prefilters.push((dimension, prefilter));
        }
    }
    let costs = (0..resolved.len())
        .map(|i| cost(scope, &constraints[i].kind, &resolved[i]))
        .collect::<Result<Vec<_>>>()?;
    // A group costs what its costliest member does, since failing it means judging them all;
    // its members are judged cheapest first.
    let mut members: Vec<Vec<usize>> = query
        .groups()
        .iter()
        .map(|g| g.members.clone().collect())
        .collect();
    for m in &mut members {
        m.sort_by_key(|&i| costs[i]);
    }
    let mut order: Vec<Statement> = Vec::new();
    for (i, c) in constraints.iter().enumerate() {
        match c.importance {
            Importance::Member { group } => {
                if query.groups()[group].members.start == i {
                    order.push(Statement::AnyOf(group));
                }
            }
            _ => order.push(Statement::One(i)),
        }
    }
    order.sort_by_key(|&s| match s {
        Statement::One(i) => costs[i],
        Statement::AnyOf(g) => members[g]
            .iter()
            .map(|&i| costs[i])
            .max()
            .expect("a group has members"),
    });
    Ok(SearchQuery {
        worlds,
        query,
        resolved,
        prefilters,
        order,
        members,
        find,
    })
}

/// Fails, saying why, unless every structure `query` names has a spawning space spyglass knows,
/// and all are of one type, so that each start has one box (ADR 0080).
fn check_spawning_spaces(world: &World, query: &StructureQuery) -> std::result::Result<(), String> {
    let all = world.sets.structures();
    let named: Vec<&spyglass_structure::Structure> =
        query.targets.iter().map(|&i| &all[i]).collect();
    if let Some(unknown) = named.iter().find(|s| !s.has_spawning_space()) {
        return Err(format!(
            "{} has no spawning space spyglass knows: spots are for swamp huts and ocean monuments",
            unknown.id
        ));
    }
    if named.windows(2).any(|w| w[0].kind != w[1].kind) {
        return Err(format!(
            "{}'s structures are of more than one type: a spot needs one",
            query.argument()
        ));
    }
    Ok(())
}

/// Fails for a `find` query, which searches within one seed, not across seeds.
pub(crate) fn reject_find(query: &SearchQuery) -> Result<()> {
    match query.query.find_line() {
        Some(line) => Err(Error::InvalidQuery {
            line,
            column: None,
            message: "a `find` query searches within one seed: run it with find".to_string(),
        }),
        None => Ok(()),
    }
}

/// A loot constraint's or target's item, resolved in `world`.
fn item_query(world: &World, item: &LootItem) -> Result<ItemQuery> {
    let enchantment = item.enchantment.as_ref().map(|(id, level)| {
        // At most 255, by the parser.
        (id.as_str(), level.map(|l| l as i32))
    });
    world.item_query(&item.item, enchantment)
}

/// Fails, saying why, unless `y` is within `world`'s build height.
fn check_y(world: &World, dimension: Dimension, y: i32) -> std::result::Result<(), String> {
    let heights = world.sets.heights();
    let (min_y, max_y) = (
        heights.level_min_y,
        heights.level_min_y + heights.level_height - 1,
    );
    if (min_y..=max_y).contains(&y) {
        Ok(())
    } else {
        Err(format!(
            "y {y} is outside the build height of {}, {min_y} to {max_y}",
            dimension.name()
        ))
    }
}

/// [`check_y`] for both ends of a feature's `at y` range, if one is written.
fn check_heights(
    world: &World,
    dimension: Dimension,
    heights: Option<Heights>,
) -> std::result::Result<(), String> {
    match heights {
        Some(Heights { min, max }) => {
            check_y(world, dimension, min)?;
            check_y(world, dimension, max)
        }
        None => Ok(()),
    }
}

/// A list of structures resolved in `world` as one query: every structure any of its names
/// names, each once, in the order written (ADR 0082). Its argument is the list's text.
fn structure_list(world: &World, names: &Names) -> Result<StructureQuery> {
    let (first, rest) = names.as_slice().split_first().expect("a list has a name");
    let mut query = world.structure_query(first)?;
    for name in rest {
        query = query.with(&world.structure_query(name)?)?;
    }
    query.argument = names.to_string();
    Ok(query)
}

/// A list of biomes resolved in `world` as one query, as [`structure_list`] does structures.
fn biome_list(world: &World, names: &Names) -> Result<BiomeQuery> {
    let (first, rest) = names.as_slice().split_first().expect("a list has a name");
    let mut query = world.biome_query(first)?;
    for name in rest {
        for biome in world.biome_query(name)?.biomes {
            if !query.biomes.contains(&biome) {
                query.biomes.push(biome);
            }
        }
    }
    query.id = names.to_string();
    Ok(query)
}

/// A feature's `in biome B`, resolved in its dimension: an error message if the dimension has
/// none of the biomes B names, since no feature could be counted (ADR 0079).
fn feature_biome(
    world: &World,
    dimension: Dimension,
    biome: Option<&Names>,
) -> std::result::Result<Option<BiomeQuery>, String> {
    let Some(biome) = biome else {
        return Ok(None);
    };
    let query = biome_list(world, biome).map_err(|e| e.to_string())?;
    if !query.possible() {
        return Err(format!("{} has no {biome}", dimension.name()));
    }
    Ok(Some(query))
}

/// A rough rank of how long a constraint takes to check, for ordering checks cheapest first:
/// structures and slime chunks, then those that need the spawn (about 1 ms), the spawn itself,
/// biome grids by size, anything on concentric rings (strongholds, about 1 s), terrain
/// conditions by size (a few milliseconds a column), features by size (tens of milliseconds a
/// chunk), and last loot by size (its chunks decorated in passes, and their containers filled).
fn cost(scope: Scope<'_>, kind: &Kind, resolved: &Resolved) -> Result<(u8, u64)> {
    let rings = |dimension: Dimension, structure: &StructureQuery| -> Result<bool> {
        Ok(scope.world(dimension)?.sets.sets().iter().any(|set| {
            set.possible
                && matches!(set.placement.kind, PlacementKind::ConcentricRings(_))
                && set
                    .entries
                    .iter()
                    .any(|entry| structure.targets.contains(&entry.structure))
        }))
    };
    let target_on_rings = match &resolved.target {
        Some(Target::Structure(structure)) => rings(resolved.dimension, structure)?,
        _ => false,
    };
    let mut anchor_on_rings = false;
    for (anchor_in, anchor) in &resolved.anchors {
        anchor_on_rings |= rings(*anchor_in, anchor)?;
    }
    Ok(match kind {
        Kind::Loot { place, .. } => (7, place.grid_bound(16)),
        Kind::Features { place, .. } | Kind::FeatureCluster { place, .. } => {
            (6, place.grid_bound(16))
        }
        Kind::Height { place, step, .. } | Kind::Flat { place, step, .. } => {
            (5, place.grid_bound(*step))
        }
        // A biome lookup and a flower's noise per sample, at each height.
        Kind::FlowerField {
            place,
            step,
            heights: [low, high],
            ..
        } => {
            let levels = (i64::from(*high) - i64::from(*low))
                / i64::from(spyglass_search::FLOWER_Y_STEP)
                + 2;
            (
                3,
                place
                    .grid_bound(*step)
                    .saturating_mul(levels.unsigned_abs()),
            )
        }
        _ if target_on_rings || anchor_on_rings => (4, 0),
        Kind::Biome {
            place, sampling, ..
        }
        | Kind::Coverage {
            place, sampling, ..
        } => (3, place.grid_bound(sampling.step)),
        Kind::Spawn { .. } => (2, 0),
        _ if evaluate::uses_spawn(kind) => (1, 0),
        _ => (0, 0),
    })
}

/// How [`World::search`] runs (`docs/specs/search.md#seed-sources`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    /// The seeds.
    pub source: SeedSource,
    /// The index in the source to start at.
    pub from: u64,
    /// Evaluate exactly this many indices, or to the end of the source.
    pub seeds: Option<u64>,
    /// Stop once this much time has passed; the outcome's `next` says where.
    pub time: Option<Duration>,
    /// How many seeds to keep; at least 1.
    pub top: usize,
    /// Worker threads; all cores if `None`.
    pub threads: Option<usize>,
    /// Report only seeds whose required constraints are certainly met, and rank by the worst
    /// case.
    pub certain: bool,
    /// Decide structure starts with each seed's terrain, as the game does. Slower: terrain is
    /// checked last, for the seeds that pass everything else.
    pub confirm: bool,
    /// Stops the search from another thread, before its next seed. [`Stop::stop`] still
    /// evaluates the best seeds found; [`Stop::stop_now`] cuts that short too.
    pub stop: Stop,
    /// Limits how many of its threads work at once, from another thread while it runs, to lend
    /// its cores to other work: [`SearchThrottle::set`]. The seeds found don't depend on it.
    pub throttle: SearchThrottle,
}

impl Default for SearchOptions {
    /// Every seed from index 0, until stopped, keeping the best 10, on all cores, unconfirmed.
    fn default() -> Self {
        SearchOptions {
            source: SeedSource::All,
            from: 0,
            seeds: None,
            time: None,
            top: 10,
            threads: None,
            certain: false,
            confirm: false,
            stop: Stop::new(),
            throttle: SearchThrottle::new(),
        }
    }
}

/// A reported seed with its evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchHit {
    /// Its index in the source.
    pub index: u64,
    /// The seed.
    pub seed: i64,
    /// The score it ranked by.
    pub score: u64,
    /// Every constraint's result, from [`Session::evaluate`](crate::Session::evaluate).
    pub evaluation: Evaluation,
}

/// How a search ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchOutcome {
    /// The counts and the ranked seeds when it stopped.
    pub progress: SearchProgress,
    /// The ranked seeds, best first, with their evaluations.
    pub hits: Vec<SearchHit>,
    /// Whether [`Stop::stop_now`] cut evaluating the ranked seeds short: then `hits` has
    /// only the best of `progress.top`, in rank order.
    pub partial: bool,
}

impl World {
    /// Searches seeds for `query`, keeping the best (ADR 0021). Runs on its own thread pool;
    /// calls `progress` between rounds of work with the best so far, and stops when the budget
    /// in `options` is spent, the source runs out, `progress` returns `Break`, or
    /// [`SearchOptions::stop`] is asked. Then the best seeds are evaluated, in parallel. The same
    /// query, source, `from` and seed count give the same hits on any machine and any number
    /// of threads. The query must be in this world's dimension only: [`Game::search`] searches
    /// any.
    pub fn search(
        &self,
        query: &SearchQuery,
        options: &SearchOptions,
        progress: impl FnMut(&SearchProgress) -> ControlFlow<()>,
    ) -> Result<SearchOutcome> {
        self.session(0)?.check_worlds(query)?;
        search(
            query,
            options,
            |seed| {
                query
                    .prefilters
                    .iter()
                    .all(|(_, p)| p.accepts(&self.sets, seed))
            },
            |seed, threshold| {
                self.search_session(seed)?
                    .check(query, options.certain, threshold, options.confirm)
            },
            |seed| self.search_session(seed)?.evaluate(query, options.confirm),
            progress,
        )
    }
}

impl Game {
    /// [`World::search`] across dimensions: each seed's dimensions are bound only as its
    /// constraints need them, and the placement prefilter runs in every dimension that has
    /// one.
    pub fn search(
        &self,
        query: &SearchQuery,
        options: &SearchOptions,
        progress: impl FnMut(&SearchProgress) -> ControlFlow<()>,
    ) -> Result<SearchOutcome> {
        self.session(0).check_worlds(query)?;
        let prefilters = query
            .prefilters
            .iter()
            .map(|(d, p)| Ok((self.world(*d)?, p)))
            .collect::<Result<Vec<_>>>()?;
        search(
            query,
            options,
            |seed| prefilters.iter().all(|(w, p)| p.accepts(&w.sets, seed)),
            |seed, threshold| {
                self.search_session(seed)
                    .check(query, options.certain, threshold, options.confirm)
            },
            |seed| self.search_session(seed).evaluate(query, options.confirm),
            progress,
        )
    }
}

/// [`World::search`] or [`Game::search`], given the prefilter, the fast path and the plain
/// evaluation for a seed. A spot constraint's walk, if the query has one, lists the groups the
/// prefilter is asked about (ADR 0080); the hits are the same as asking about every group.
fn search(
    query: &SearchQuery,
    options: &SearchOptions,
    accepts: impl Fn(i64) -> bool + Sync,
    check: impl Fn(i64, u64) -> Result<spyglass_search::Checked> + Sync,
    evaluate: impl Fn(i64) -> Result<Evaluation> + Sync,
    progress: impl FnMut(&SearchProgress) -> ControlFlow<()>,
) -> Result<SearchOutcome> {
    reject_find(query)?;
    let pool = spyglass_search::pool(options.threads)
        .map_err(|e| Error::Threads(crate::Cause(Box::new(e))))?;
    let run = RunOptions {
        source: options.source.clone(),
        from: options.from,
        seeds: options.seeds,
        time: options.time,
        top: options.top,
        stop: options.stop.clone(),
        throttle: options.throttle.clone(),
    };
    let spot_walk = query.prefilters.iter().find_map(|(_, p)| p.walk());
    let candidates = |start: u64, end: u64, out: &mut Vec<u64>| {
        if let Some(w) = spot_walk {
            w.candidates(start, end, out);
        }
    };
    let candidates = spot_walk.map(|_| &candidates as spyglass_search::Candidates<'_>);
    let progress = spyglass_search::run_walking(&pool, &run, accepts, candidates, check, progress)?;
    let stop = || options.stop.is_stopped_now();
    let hits = spyglass_search::map_prefix(&pool, &progress.top, stop, |hit| {
        let evaluation = evaluate(hit.seed)?;
        debug_assert!(
            evaluation.reported(options.certain) && evaluation.score(options.certain) == hit.score,
            "the fast path disagrees with evaluate on seed {}: {query}",
            hit.seed
        );
        Ok::<_, Error>(SearchHit {
            index: hit.index,
            seed: hit.seed,
            score: hit.score,
            evaluation,
        })
    })?;
    let partial = hits.len() < progress.top.len();
    Ok(SearchOutcome {
        progress,
        hits,
        partial,
    })
}

#[cfg(test)]
mod tests {
    use spyglass_oracle::fixtures;
    use spyglass_search::Checked;

    use crate::StructureStart;

    use super::*;

    /// Whether `world`'s prefilters accept `seed` for `query`.
    fn accepts(world: &World, query: &SearchQuery, seed: i64) -> bool {
        query
            .prefilters
            .iter()
            .all(|(_, p)| p.accepts(&world.sets, seed))
    }

    /// Queries the prefilter has something to say about, and some it doesn't.
    const QUERIES: [&str; 14] = [
        "require 3 hut within 150 of 40,-30\nprefer 2 tower within 300 of 0,0",
        "require 2 tower within 150 of hut in -400,-400 to 0,0\nprefer no hut within 100 of -50,0",
        "require cluster 3 hut within 120 of each other in -300,-300 to 300,300",
        "require 16 slime in -100,-100 to 100,100\nrequire monument within 400 of 0,0",
        "require 4 hut within 100 of spawn\nprefer biome plains covers 40% within 200 of spawn step 32",
        "require 2 keep within 2000 of 0,0\nprefer 2 hut within 300 of -200,0",
        "require cluster 3 hut within 90 of one spot within 200 of 60,-40",
        "require cluster 2 hut within 70 of one spot within 100 of spawn\nprefer 2 tower within 300 of 0,0",
        "require 3 hut | tower within 150 of 40,-30\nprefer tower | monument within 200 of hut | tower in -300,-300 to 0,0",
        "require 2 tower within 150 of hut within 200 of tower in -400,-400 to 0,0\nprefer hut within 100 of tower within 100 of hut within 100 of spawn",
        "require slime within 100 of hut within 150 of tower | hut within 300 of spawn",
        "require any of {\n3 hut within 150 of 40,-30\n2 tower within 100 of -50,0\n}\nprefer any of {\n2 tower within 300 of 0,0\nhut within 100 of tower in -200,-200 to 0,0\n} weight 3",
        "require any of {\ncluster 3 hut within 90 of one spot within 200 of 60,-40\nbiome plains covers 90% within 100 of spawn step 32\n}\nprefer 2 tower within 300 of 0,0",
        "require any of {\nno hut within 100 of spawn\n4 hut within 100 of spawn\n}\nrequire any of {\n16 slime in -100,-100 to 100,100\nmonument within 300 of 0,0\n}",
    ];

    /// Terrain only narrows a result: the confirmed best case is no better than the
    /// unconfirmed one, and the confirmed worst case no worse. The confirmed fast path relies
    /// on it.
    fn narrows(plain: &Evaluation, confirmed: &Evaluation, context: &str) {
        assert!(confirmed.best_score <= plain.best_score, "{context}");
        assert!(confirmed.worst_score >= plain.worst_score, "{context}");
        for (p, c) in plain.constraints.iter().zip(&confirmed.constraints) {
            assert!(c.best <= p.best && c.worst >= p.worst, "{context}");
            // Met stays met, failed stays failed.
            if p.outcome != Outcome::PossiblyMet {
                assert_eq!(c.outcome, p.outcome, "{context}");
            }
        }
    }

    /// For every seed in a range: a seed the prefilter rejects is never reported, the prefilter
    /// answers the same for every upper 16 bits, `check` gives `evaluate`'s answer, confirmed
    /// or not, and confirming only narrows. Counts rejected seeds, reported seeds and
    /// constraints that confirming decided.
    fn fast_path_agrees(world: &World, seeds: impl Iterator<Item = i64>) -> (usize, usize, usize) {
        let queries: Vec<SearchQuery> = QUERIES
            .iter()
            .map(|q| world.search_query(q).unwrap())
            .collect();
        let (mut rejected, mut reported, mut decided) = (0, 0, 0);
        for seed in seeds {
            let session = world.session(seed).unwrap();
            for query in &queries {
                let accepts = accepts(world, query, seed);
                let flipped = seed ^ (0x5a5a << 48);
                assert_eq!(accepts, self::accepts(world, query, flipped));
                let plain = session.evaluate(query, false).unwrap();
                let confirmed = session.evaluate(query, true).unwrap();
                narrows(&plain, &confirmed, &format!("seed {seed}: {query}"));
                decided += plain
                    .constraints
                    .iter()
                    .zip(&confirmed.constraints)
                    .filter(|(p, c)| p.outcome != c.outcome)
                    .count();
                if !accepts {
                    rejected += 1;
                    assert_eq!(plain.verdict, Outcome::Failed, "seed {seed}: {query}");
                }
                for (confirm, e) in [(false, &plain), (true, &confirmed)] {
                    for certain in [false, true] {
                        reported += usize::from(e.reported(certain));
                        for threshold in [0, 1, 500, 1000, 1500, 2501] {
                            let expected = match (e.reported(certain), e.score(certain)) {
                                (false, _) => Checked::Failed,
                                (true, s) if s >= threshold => Checked::Scored(s),
                                (true, _) => Checked::Below,
                            };
                            assert_eq!(
                                session.check(query, certain, threshold, confirm).unwrap(),
                                expected,
                                "seed {seed} confirm {confirm} certain {certain} threshold {threshold}: {query}"
                            );
                        }
                    }
                }
            }
        }
        (rejected, reported, decided)
    }

    #[test]
    fn the_fast_path_agrees_with_evaluate() {
        let fixture = fixtures::structured_overworld(false);
        let world = World::open(fixture.path()).unwrap();
        let (rejected, reported, _) = fast_path_agrees(&world, 0..200);
        assert!(rejected > 100, "the prefilter rejected only {rejected}");
        assert!(reported > 100, "only {reported} reported");
    }

    #[test]
    fn chained_anchors_are_prefiltered_in_one_dimension() {
        let fixture = fixtures::structured_overworld(false);
        let world = World::open(fixture.path()).unwrap();
        let query = world
            .search_query("require 2 tower within 60 of hut within 60 of tower in -100,-100 to 0,0")
            .unwrap();
        assert_eq!(query.prefilters.len(), 1);
        let rejected = (0..200)
            .filter(|&seed| !accepts(&world, &query, seed))
            .count();
        assert!(
            rejected > 50,
            "the chain's prefilter rejected only {rejected}"
        );

        // A chain with a level in another dimension isn't filtered.
        let bundle = fixtures::structured_overworld_and_nether();
        let game = Game::open(bundle.path()).unwrap();
        let query = game
            .search_query("require fort within 40 of tower within 300 of fort within 100 of 0,0")
            .unwrap();
        assert!(query.prefilters.is_empty());
        assert_eq!(
            query.resolved[0]
                .anchors
                .iter()
                .map(|(d, _)| *d)
                .collect::<Vec<_>>(),
            [Dimension::Overworld, Dimension::Nether]
        );
    }

    #[test]
    fn a_group_is_prefiltered_only_when_every_member_is() {
        let fixture = fixtures::structured_overworld(false);
        let world = World::open(fixture.path()).unwrap();
        let tight = "require any of {\n3 tower within 60 of -50,0\n3 hut within 60 of 40,-30\n}";
        let query = world.search_query(tight).unwrap();
        assert_eq!(query.prefilters.len(), 1);
        let rejected: Vec<i64> = (0..400).filter(|&s| !accepts(&world, &query, s)).collect();
        assert!(
            rejected.len() > 50,
            "the group rejected only {}",
            rejected.len()
        );
        // Each member's own filter rejects at least those seeds, so the group never rejects a
        // seed one of them accepts.
        for member in [
            "require 3 tower within 60 of -50,0",
            "require 3 hut within 60 of 40,-30",
        ] {
            let alone = world.search_query(member).unwrap();
            assert!(rejected.iter().all(|&s| !accepts(&world, &alone, s)));
        }
        // A member without a filter, here a biome, means any seed may meet the group.
        let query = world
            .search_query(
                "require any of {\n3 tower within 60 of -50,0\nbiome plains within 10 of 0,0\n}",
            )
            .unwrap();
        assert!(query.prefilters.is_empty());
        // A spot in a group doesn't walk.
        let query = world
            .search_query(
                "require any of {\ncluster 3 hut within 90 of one spot within 200 of 60,-40\n\
                 3 tower within 60 of -50,0\n}",
            )
            .unwrap();
        assert!(query.prefilters.iter().all(|(_, p)| p.walk().is_none()));
    }

    #[test]
    fn the_spot_prefilter_rejects_only_failed_groups() {
        let fixture = fixtures::structured_overworld(false);
        let world = World::open(fixture.path()).unwrap();
        let query = world
            .search_query("require cluster 3 hut within 82 of one spot within 120 of -180,0")
            .unwrap();
        let (mut rejected, mut kept) = (0, 0);
        for seed in 0..300 {
            let best = world
                .session(seed)
                .unwrap()
                .evaluate(&query, false)
                .unwrap()
                .constraints[0]
                .best;
            if accepts(&world, &query, seed) {
                kept += usize::from(best == 1000);
            } else {
                // The best case's group is short of four.
                assert!(best < 1000, "seed {seed}");
                rejected += 1;
            }
        }
        assert!(
            rejected > 50 && kept > 5,
            "{rejected} rejected, {kept} kept and met"
        );
    }

    /// The walk changes only which groups the prefilter is asked about: a search over `All`
    /// with it, and one asking about every group, find the same seeds and count the same. Huts
    /// placed as the game's are (spacing 32, separation 8), in pairs within 80 of one spot, so the
    /// walk skips most values; the check is cheap enough to run on every seed of every accepted
    /// group.
    /// [`walking_finds_what_trying_every_group_does`]'s comparison: `query`'s search over
    /// `groups` groups of `All` from lower 48 bits `lower`, part way into it, with its walk and
    /// asking about every group. Returns the counts prefiltered and checked.
    fn walks_like_trying(
        world: &World,
        query: &SearchQuery,
        lower: u64,
        groups: u64,
    ) -> (u64, u64) {
        let walk = query
            .prefilters
            .iter()
            .find_map(|(_, p)| p.walk())
            .expect("a walk");
        let pool = spyglass_search::pool(None).unwrap();
        let options = RunOptions {
            source: SeedSource::All,
            from: (lower << 16) + 1234,
            seeds: Some(groups << 16),
            time: None,
            top: 8,
            stop: Stop::default(),
            throttle: spyglass_search::Throttle::default(),
        };
        // Cheap enough for every seed of every accepted group: the walk changes only which
        // groups the prefilter is asked about.
        let check = |seed: i64, _| {
            let score = (seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 54;
            Ok::<_, std::convert::Infallible>(Checked::Scored(score))
        };
        let candidates =
            |start: u64, end: u64, out: &mut Vec<u64>| walk.candidates(start, end, out);
        let run = |walking: bool| {
            let p = spyglass_search::run_walking(
                &pool,
                &options,
                |seed| accepts(world, query, seed),
                walking.then_some(&candidates as spyglass_search::Candidates<'_>),
                check,
                |_| ControlFlow::Continue(()),
            )
            .unwrap();
            (
                p.evaluated,
                p.next,
                p.prefiltered,
                p.checked,
                p.reported,
                p.top,
            )
        };
        let (walked, tried) = (run(true), run(false));
        assert_eq!(walked, tried);
        (walked.2, walked.3)
    }

    /// Searches over `All` find the same seeds and count the same with the walk as asking about
    /// every group, on huts placed as the game's are (spacing 32, separation 8), in pairs within
    /// 80 of one spot, so the walk skips most values.
    #[test]
    fn walking_finds_what_trying_every_group_does() {
        let fixture = fixtures::overworld(
            &[
                fixtures::random_spread_set("huts", 32, 8, "minecraft:hut"),
                fixtures::spawning(
                    fixtures::structure("hut", "minecraft:swamp_hut", "minecraft:plains"),
                    "piece",
                ),
            ],
            false,
        );
        let world = World::open(fixture.path()).unwrap();
        let query = world
            .search_query("require cluster 2 hut within 80 of one spot within 300 of 100,-50")
            .unwrap();
        let (prefiltered, checked) = walks_like_trying(&world, &query, 5_000_000, 20_000);
        assert!(
            checked > 0 && prefiltered > 10 * checked,
            "{prefiltered} and {checked}"
        );
    }

    /// [`walking_finds_what_trying_every_group_does`] on the real game: quad huts within 2,000
    /// of 0,0, over 100,000 groups around one with four huts in range of a spot (seed
    /// 51791395715069745's lower 48 bits, 309041).
    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn walking_finds_what_trying_every_group_does_on_the_real_world() {
        let dir = spyglass_oracle::bundle_dir();
        let world =
            World::open_with_packs(dir, Dimension::Overworld, &spyglass_oracle::packs()).unwrap();
        let query = world
            .search_query(
                "require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0",
            )
            .unwrap();
        let (prefiltered, checked) = walks_like_trying(&world, &query, 309_041 - 50_000, 100_000);
        assert!(checked >= 65_536, "the quad's group: {checked} checked");
        assert!(prefiltered > 1000 * checked, "{prefiltered} and {checked}");
    }

    /// A quad of huts confirmed: seed 51791395715069745's four huts, certain with terrain, are
    /// in range of one spot horizontally, so only possibly met unconfirmed; confirmed, their
    /// heights are settled and the spot has one.
    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn a_confirmed_quad_settles_its_huts() {
        let dir = spyglass_oracle::bundle_dir();
        let world =
            World::open_with_packs(dir, Dimension::Overworld, &spyglass_oracle::packs()).unwrap();
        let query = world
            .search_query(
                "require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0",
            )
            .unwrap();
        let session = world.session(51_791_395_715_069_745).unwrap();
        let plain = session.evaluate(&query, false).unwrap();
        assert_eq!(plain.verdict, Outcome::PossiblyMet);
        let confirmed = session.evaluate(&query, true).unwrap();
        let spot = confirmed.constraints[0]
            .features
            .iter()
            .find_map(|f| match f {
                Feature::Spot(spot) => Some(*spot),
                _ => None,
            });
        println!("{:?}: {spot:?}", confirmed.verdict);
        assert_eq!(confirmed.verdict, Outcome::Met);
        assert!(spot.is_some_and(|s| s.y.is_some()), "{spot:?}");
    }

    /// The placement stage of a quad-hut search on the real game, timed: the walk and the
    /// prefilter over the lower 48 bits from 0, `SPYGLASS_WALK_BITS` of them (2³⁴ unless set;
    /// 48 for all), on every thread. Prints the rate, the values the prefilter passes, and the
    /// time all 2⁴⁸ would take.
    #[test]
    #[ignore = "a timing, not a check; needs bundles/<version>"]
    fn time_the_quad_hut_walk() {
        use rayon::prelude::*;
        let dir = spyglass_oracle::bundle_dir();
        let world =
            World::open_with_packs(dir, Dimension::Overworld, &spyglass_oracle::packs()).unwrap();
        let query = world
            .search_query(
                "require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0",
            )
            .unwrap();
        let walk = query.prefilters[0].1.walk().unwrap();
        let bits: u32 = std::env::var("SPYGLASS_WALK_BITS")
            .ok()
            .and_then(|b| b.parse().ok())
            .unwrap_or(34);
        let start = std::time::Instant::now();
        // The redrawn seeds are listed on first use.
        walk.candidates(0, 1, &mut Vec::new());
        let listed = start.elapsed();
        let slice = 1_u64 << 26;
        if std::env::var("SPYGLASS_WALK_SPLIT").is_ok() {
            let t = std::time::Instant::now();
            let found: Vec<u64> = (0..(1_u64 << bits).div_ceil(slice))
                .into_par_iter()
                .flat_map_iter(|k| {
                    let mut found = Vec::new();
                    walk.candidates(k * slice, (k + 1) * slice, &mut found);
                    found
                })
                .collect();
            let walked = t.elapsed();
            let t = std::time::Instant::now();
            let passed = found
                .par_iter()
                .filter(|&&lower| accepts(&world, &query, lower as i64))
                .count();
            println!(
                "walk {walked:?}, {} candidates; accepts {:?}, {passed} passed",
                found.len(),
                t.elapsed()
            );
            return;
        }
        let (candidates, passed) = (0..(1_u64 << bits).div_ceil(slice))
            .into_par_iter()
            .map(|k| {
                let mut found = Vec::new();
                walk.candidates(k * slice, (k + 1) * slice, &mut found);
                let passed = found
                    .iter()
                    .filter(|&&lower| accepts(&world, &query, lower as i64))
                    .count();
                (found.len(), passed)
            })
            .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let took = start.elapsed().as_secs_f64();
        let rate = (1_u64 << bits) as f64 / (took - listed.as_secs_f64());
        println!(
            "2^{bits} lower-48 values in {took:.1} s ({listed:?} listing redrawn): {rate:.3e} a second, \
             {candidates} candidates, {passed} passed; all 2^48 in {:.1} min",
            (1_u64 << 48) as f64 / rate / 60.0
        );
    }

    /// Queries across the Overworld and the Nether: spawn anchors converted, structure anchors
    /// in the other dimension both ways, a tag picked by its written dimension, and constraints
    /// in each dimension side by side.
    const GAME_QUERIES: [&str; 8] = [
        "require 2 fort within 200 of spawn\nprefer tower within 300 of spawn",
        "require fort within 40 of tower within 400 of 0,0\nrequire 2 fort in 0,0 to 47,47",
        "require tower within 300 of fort in -50,-50 to 50,50\nprefer 2 hut within 300 of fort within 60 of 0,0",
        "require nether #minecraft:mixed within 100 of spawn\nprefer cluster 2 fort within 60 of each other within 150 of 0,0",
        "require 3 slime in -64,-64 to 64,64\nrequire biome nether_wastes within 50 of spawn\nprefer no fort within 30 of 10,10",
        "require 3 fort within 50 of spawn\nrequire 2 hut within 200 of spawn\nprefer 2 fort within 30 of fort within 80 of spawn",
        "require fort within 40 of tower within 300 of fort within 100 of 0,0\nprefer hut within 300 of fort | tower within 40 of fort within 60 of 0,0",
        "require any of {\n2 fort within 100 of spawn\noverworld 2 hut within 150 of spawn\n}\nprefer any of {\nnether 3 fort in 0,0 to 47,47\ntower within 100 of 0,0\n} weight 4",
    ];

    /// [`fast_path_agrees`] for a game: every query's prefilters in every dimension, and
    /// `GameSession::check` against `GameSession::evaluate`. Counts rejected and reported seeds.
    fn game_fast_path_agrees(game: &Game, seeds: impl Iterator<Item = i64>) -> (usize, usize) {
        let queries: Vec<SearchQuery> = GAME_QUERIES
            .iter()
            .map(|q| game.search_query(q).unwrap_or_else(|e| panic!("{q}: {e}")))
            .collect();
        let accepts = |query: &SearchQuery, seed| {
            query
                .prefilters
                .iter()
                .all(|(d, p)| p.accepts(&game.world(*d).unwrap().sets, seed))
        };
        let (mut rejected, mut reported) = (0, 0);
        for seed in seeds {
            let session = game.session(seed);
            for query in &queries {
                let accepted = accepts(query, seed);
                assert_eq!(accepted, accepts(query, seed ^ (0x5a5a << 48)));
                let plain = session.evaluate(query, false).unwrap();
                let confirmed = session.evaluate(query, true).unwrap();
                narrows(&plain, &confirmed, &format!("seed {seed}: {query}"));
                if !accepted {
                    rejected += 1;
                    assert_eq!(plain.verdict, Outcome::Failed, "seed {seed}: {query}");
                }
                for (confirm, e) in [(false, &plain), (true, &confirmed)] {
                    for certain in [false, true] {
                        reported += usize::from(e.reported(certain));
                        for threshold in [0, 1, 500, 1000, 2501] {
                            let expected = match (e.reported(certain), e.score(certain)) {
                                (false, _) => Checked::Failed,
                                (true, s) if s >= threshold => Checked::Scored(s),
                                (true, _) => Checked::Below,
                            };
                            assert_eq!(
                                session.check(query, certain, threshold, confirm).unwrap(),
                                expected,
                                "seed {seed} confirm {confirm} certain {certain} threshold {threshold}: {query}"
                            );
                        }
                    }
                }
            }
        }
        (rejected, reported)
    }

    #[test]
    fn the_fast_path_agrees_with_evaluate_across_dimensions() {
        let fixture = fixtures::structured_overworld_and_nether();
        let game = Game::open(fixture.path()).unwrap();
        let (rejected, reported) = game_fast_path_agrees(&game, 0..150);
        assert!(rejected > 100, "the prefilter rejected only {rejected}");
        assert!(reported > 100, "only {reported} reported");
    }

    #[test]
    fn spawn_anchors_convert_into_the_nether() {
        let fixture = fixtures::structured_overworld_and_nether();
        let game = Game::open(fixture.path()).unwrap();
        let query = game
            .search_query("require 1 fort within 120 of spawn")
            .unwrap();
        for seed in 0..40 {
            let session = game.session(seed);
            let spawn = session
                .dimension(Dimension::Overworld)
                .unwrap()
                .spawn_origin()
                .map_block();
            let [x, z] = spawn.map(|v| v.div_euclid(8));
            let nether = session.dimension(Dimension::Nether).unwrap();
            let fort = game
                .world(Dimension::Nether)
                .unwrap()
                .structure_query("fort")
                .unwrap();
            let chunks = |v: i32| [(v - 120).div_euclid(16) - 1, (v + 120).div_euclid(16) + 1];
            let ([x0, x1], [z0, z1]) = (chunks(x), chunks(z));
            let near: Vec<StructureStart> = nether
                .structures_in(&fort, [x0, z0], [x1, z1], false)
                .unwrap()
                .into_iter()
                .filter(|s| distance_sqr_i64([x, z], [s.position[0], s.position[2]]) <= 120 * 120)
                .collect();
            let evaluation = session.evaluate(&query, false).unwrap();
            let result = &evaluation.constraints[0];
            assert_eq!(result.dimension, Dimension::Nether);
            let found: Vec<&StructureStart> = result
                .features
                .iter()
                .map(|f| match f {
                    Feature::Structure(s) => s,
                    other => panic!("{other:?}"),
                })
                .collect();
            assert_eq!(found.len(), near.len(), "seed {seed}");
            assert!(found.iter().all(|s| near.contains(s)), "seed {seed}");
        }
    }

    fn distance_sqr_i64(a: [i32; 2], b: [i32; 2]) -> i64 {
        let d = |i: usize| i64::from(a[i]) - i64::from(b[i]);
        d(0) * d(0) + d(1) * d(1)
    }

    #[test]
    fn checks_run_cheapest_first() {
        let fixture = fixtures::structured_overworld(false);
        let world = World::open(fixture.path()).unwrap();
        let query = world
            .search_query(
                "require keep within 2000 of 0,0\n\
                 require biome plains within 300 of 0,0\n\
                 prefer spawn within 10 of 0,0\n\
                 require hut within 100 of spawn\n\
                 require biome plains within 30 of 0,0\n\
                 require tower within 100 of 0,0",
            )
            .unwrap();
        let one = Statement::One;
        assert_eq!(
            query.order,
            [one(5), one(3), one(2), one(4), one(1), one(0)]
        );

        // A group is placed at its costliest member, and its members are judged cheapest
        // first.
        let query = world
            .search_query(
                "require any of {\n\
                 biome plains within 300 of 0,0\n\
                 tower within 100 of 0,0\n\
                 }\n\
                 require biome plains within 30 of 0,0\n\
                 require hut within 100 of spawn",
            )
            .unwrap();
        assert_eq!(query.order, [one(3), one(2), Statement::AnyOf(0)]);
        assert_eq!(query.members, [vec![1, 0]]);
    }

    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn the_fast_path_agrees_with_evaluate_on_the_real_world() {
        let dir = spyglass_oracle::bundle_dir();
        let world =
            World::open_with_packs(dir, Dimension::Overworld, &spyglass_oracle::packs()).unwrap();
        let queries = [
            "require 3 minecraft:swamp_hut within 1500 of 0,0\nprefer 2 #minecraft:village within 800 of 0,0",
            "require cluster 2 minecraft:swamp_hut within 300 of each other within 3000 of spawn",
            "require #minecraft:village within 300 of minecraft:pillager_outpost within 1000 of 0,0",
            "require 2 #minecraft:ocean_ruin within 200 of 0,0\nrequire 3 slime in -64,-64 to 64,64",
            "require minecraft:stronghold within 1500 of 0,0\nprefer minecraft:trial_chambers within 500 of 0,0",
            "require cluster 2 minecraft:swamp_hut within 128 of one spot within 1500 of 0,0\nprefer cluster 3 minecraft:swamp_hut within 128 of one spot within 1500 of 0,0",
            "require any of {\n#minecraft:village within 300 of spawn\nminecraft:pillager_outpost within 300 of spawn\n}\nprefer any of {\nbiome minecraft:cherry_grove within 500 of spawn step 32\nbiome minecraft:jungle | minecraft:bamboo_jungle within 500 of spawn step 32\n} weight 3",
            "require 2 minecraft:swamp_hut | minecraft:igloo within 1200 of 0,0\nprefer #minecraft:village within 300 of minecraft:pillager_outpost within 500 of minecraft:swamp_hut within 2000 of 0,0",
            "require any of {\ncluster 2 minecraft:swamp_hut within 128 of one spot within 1500 of 0,0\n3 #minecraft:ocean_ruin within 300 of 0,0\n}",
        ];
        let queries: Vec<SearchQuery> = queries
            .iter()
            .map(|q| world.search_query(q).unwrap())
            .collect();
        let (mut rejected, mut decided) = (0, 0);
        for seed in (0..40).map(|i: i64| i.wrapping_mul(0x1e37_79b9_7f4a_7c15)) {
            let session = world.session(seed).unwrap();
            for query in &queries {
                let accepts = accepts(&world, query, seed);
                let plain = session.evaluate(query, false).unwrap();
                let confirmed = session.evaluate(query, true).unwrap();
                narrows(&plain, &confirmed, &format!("seed {seed}: {query}"));
                decided += usize::from(plain != confirmed);
                if !accepts {
                    rejected += 1;
                    assert_eq!(plain.verdict, Outcome::Failed, "seed {seed}: {query}");
                }
                for (confirm, e) in [(false, &plain), (true, &confirmed)] {
                    for certain in [false, true] {
                        let expected = if e.reported(certain) {
                            Checked::Scored(e.score(certain))
                        } else {
                            Checked::Failed
                        };
                        assert_eq!(
                            session.check(query, certain, 0, confirm).unwrap(),
                            expected,
                            "seed {seed} confirm {confirm} certain {certain}: {query}"
                        );
                    }
                }
            }
        }
        assert!(rejected > 20, "the prefilter rejected only {rejected}");
        assert!(
            decided > 20,
            "confirming changed only {decided} evaluations"
        );
    }

    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn the_fast_path_agrees_across_dimensions_on_the_real_game() {
        let dir = spyglass_oracle::bundle_dir();
        let game = Game::open_with_packs(dir, &spyglass_oracle::packs()).unwrap();
        let queries = [
            "require minecraft:fortress within 300 of spawn\nprefer minecraft:bastion_remnant within 200 of minecraft:fortress within 1000 of spawn",
            "require nether #minecraft:ruined_portal within 200 of spawn\nprefer #minecraft:village within 400 of spawn",
            "require minecraft:end_city within 1500 of 0,0\nprefer biome minecraft:end_highlands within 800 of 0,0 step 64",
            "require minecraft:fortress within 150 of #minecraft:village within 1200 of spawn",
            "require 2 minecraft:nether_fossil within 100 of 0,0\nprefer biome minecraft:soul_sand_valley within 200 of spawn step 32",
            "require 3 minecraft:fortress in 0,0 to 600,600\nprefer minecraft:end_city within 2000 of 0,0",
            "require any of {\nminecraft:fortress within 200 of spawn\nminecraft:bastion_remnant within 200 of spawn\n}\nprefer minecraft:fortress within 200 of #minecraft:village within 300 of minecraft:pillager_outpost within 1500 of spawn",
            "prefer any of {\nminecraft:end_city within 1500 of 0,0\nnether minecraft:fortress | minecraft:bastion_remnant within 300 of 0,0\n} weight 2",
        ];
        let queries: Vec<SearchQuery> = queries
            .iter()
            .map(|q| game.search_query(q).unwrap_or_else(|e| panic!("{q}: {e}")))
            .collect();
        let d = |q: &SearchQuery, i| q.dimension(i).unwrap();
        assert_eq!(d(&queries[0], 1), Dimension::Nether);
        assert_eq!(d(&queries[1], 1), Dimension::Overworld);
        assert_eq!(d(&queries[2], 0), Dimension::End);
        // The End isn't linked to the others, and has no spawn anchor.
        for text in [
            "require minecraft:end_city within 100 of spawn",
            "require minecraft:end_city within 100 of minecraft:fortress in 0,0 to 10,10",
            "require minecraft:fortress within 100 of minecraft:end_city in 0,0 to 10,10",
        ] {
            assert!(game.search_query(text).is_err(), "{text}");
        }
        let (mut rejected, mut reported, mut decided) = (0, 0, 0);
        for seed in (0..30).map(|i: i64| i.wrapping_mul(0x1e37_79b9_7f4a_7c15)) {
            let session = game.session(seed);
            for query in &queries {
                let accepts = query
                    .prefilters
                    .iter()
                    .all(|(d, p)| p.accepts(&game.world(*d).unwrap().sets, seed));
                let plain = session.evaluate(query, false).unwrap();
                let confirmed = session.evaluate(query, true).unwrap();
                narrows(&plain, &confirmed, &format!("seed {seed}: {query}"));
                decided += usize::from(plain != confirmed);
                if !accepts {
                    rejected += 1;
                    assert_eq!(plain.verdict, Outcome::Failed, "seed {seed}: {query}");
                }
                for (confirm, e) in [(false, &plain), (true, &confirmed)] {
                    for certain in [false, true] {
                        reported += usize::from(e.reported(certain));
                        let expected = if e.reported(certain) {
                            Checked::Scored(e.score(certain))
                        } else {
                            Checked::Failed
                        };
                        assert_eq!(
                            session.check(query, certain, 0, confirm).unwrap(),
                            expected,
                            "seed {seed} confirm {confirm} certain {certain}: {query}"
                        );
                    }
                }
            }
        }
        println!("{rejected} rejected, {reported} reported, {decided} decided by terrain");
        assert!(rejected > 10, "the prefilter rejected only {rejected}");
        assert!(reported > 10, "only {reported} reported");
    }
}
