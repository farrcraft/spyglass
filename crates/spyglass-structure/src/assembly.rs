//! Jigsaw assembly after the start piece (`JigsawPlacement.addPieces` and its `Placer`): every
//! piece's box, and the start's bounds. See `docs/specs/structure-placement.md`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use spyglass_data::anchor::AnchorHeights;
use spyglass_data::bundle::Bundle;
use spyglass_data::codec::LoadResult;
use spyglass_noise::NormalNoiseParameters;
use spyglass_rng::{LegacyRandomSource, PositionalRandomFactory, RandomSource, worldgen};
use spyglass_terrain::Heightmap;

use crate::corner::CornerSamplers;
use crate::jigsaw::{
    AliasBinding, BoundingBox, EMPTY_POOL, GenerationHeights, Jigsaw, JigsawLoader, Pool,
    PoolElement, Projection, Rotation, shuffle,
};
use crate::load::StructureSets;

/// Every template pool the jigsaw structures of a [`StructureSets`] can reach, with their
/// templates: what assembly needs beyond the start pool. Loading them reads most of a bundle's
/// structure templates, so it's separate from loading the sets.
#[derive(Debug, Clone)]
pub struct JigsawPools {
    /// Every reachable pool the bundle has, by id.
    pools: HashMap<String, Arc<Pool>>,
    /// The noises corner constraints' functions use.
    noises: HashMap<String, NormalNoiseParameters>,
    /// How the dimension's `RandomState` binds them.
    legacy_random_source: bool,
    /// The dimension's heights, which the functions' anchors resolve against.
    anchors: AnchorHeights,
}

impl JigsawPools {
    /// Loads every pool reachable from the sets' jigsaw structures: start pools, alias targets,
    /// fallbacks and every pool a template's jigsaw block names. A pool missing from the bundle
    /// is left out, and assembly skips the jigsaw blocks that name it, as the game does.
    pub fn load(bundle: &Bundle, sets: &StructureSets) -> LoadResult<Self> {
        let mut loader = JigsawLoader::new(bundle);
        let mut pools = HashMap::new();
        let mut queue: Vec<String> = Vec::new();
        for structure in sets.structures() {
            if let Some(jigsaw) = &structure.jigsaw {
                queue.extend(jigsaw.named_pools());
            }
        }
        while let Some(id) = queue.pop() {
            if pools.contains_key(&id) {
                continue;
            }
            if let Some(pool) = loader.optional_pool(&id)? {
                queue.extend(JigsawLoader::pools_named_by(&pool));
                pools.insert(id, pool);
            }
        }
        let jigsaw_pools = JigsawPools {
            pools,
            noises: loader.noises().clone(),
            legacy_random_source: sets.legacy_random_source(),
            anchors: sets.heights().anchors(),
        };
        // Binding depends on the dimension, not the seed: bind every corner constraint's
        // functions once, so assembly can't fail to.
        let mut samplers = jigsaw_pools.corner_samplers(0);
        #[expect(
            clippy::iter_over_hash_type,
            reason = "binding is memoized and order-free; only which error comes first varies"
        )]
        for pool in jigsaw_pools.pools.values() {
            for element in &pool.templates {
                for function in element
                    .corner_constraint()
                    .into_iter()
                    .flat_map(|c| c.functions())
                {
                    samplers.bind(function)?;
                }
            }
        }
        drop(samplers);
        Ok(jigsaw_pools)
    }

    /// Corner constraints' functions, bound for `seed` as the dimension's `RandomState` binds.
    fn corner_samplers(&self, seed: i64) -> CornerSamplers<'_> {
        CornerSamplers::new(&self.noises, seed, self.legacy_random_source, self.anchors)
    }

    /// Every element of every pool, each as often as its weight.
    pub fn elements(&self) -> impl Iterator<Item = &PoolElement> {
        self.pools.values().flat_map(|p| p.templates.iter())
    }

    fn get(&self, id: &str) -> Option<&Pool> {
        self.pools.get(id).map(|p| &**p)
    }
}

/// A jigsaw start's pieces: `JigsawPlacement.addPieces`, as `StructureStart` holds them before
/// any is placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Each piece's box, in the game's order: the start piece first.
    pub pieces: Vec<BoundingBox>,
    /// What each piece places and where, in the same order; empty for a mineshaft, whose pieces
    /// aren't pool elements.
    pub placed: Vec<LaidPiece>,
    /// `StructureStart.getBoundingBox`: the box around every piece, grown by 12 on every side if
    /// the structure adapts terrain.
    pub bounds: BoundingBox,
}

/// A placed piece (`PoolElementStructurePiece`): what it places, from where, turned how.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidPiece {
    /// Its element.
    pub element: PoolElement,
    /// Its template origin (`position`).
    pub pos: [i32; 3],
    /// How it's turned.
    pub rotation: Rotation,
}

/// What assembly found.
#[derive(Debug, Clone, PartialEq)]
pub enum Assembly {
    /// No start: no start piece, a start outside the padding or failing its corner constraint,
    /// or `size` 0.
    NoStart,
    /// The start's pieces.
    Built(Layout),
    /// A height was needed that the caller couldn't give.
    NeedsTerrain,
}

/// A placed piece (`PoolElementStructurePiece`), as far as assembly needs it.
struct Piece<'a> {
    /// What it places.
    element: &'a PoolElement,
    /// Its template origin: where its jigsaws and box are measured from.
    pos: [i32; 3],
    /// How it's turned.
    rotation: Rotation,
    /// The blocks it takes.
    bbox: BoundingBox,
}

/// A free space (the game's `VoxelShape` in a `MutableObject`): the blocks of `bound` that
/// aren't in any of `taken`. The game builds it from whole blocks, and tests a piece by its box
/// shrunk by a quarter, so a piece fits exactly when each of its blocks is free.
struct Free {
    /// The space's outer limit.
    bound: BoundingBox,
    /// The pieces' boxes already in it.
    taken: Vec<BoundingBox>,
}

impl Free {
    fn fits(&self, piece: &BoundingBox) -> bool {
        self.bound.contains_box(piece) && !self.taken.iter().any(|t| t.intersects(piece))
    }
}

/// A piece waiting for its children (`PieceState`).
struct Waiting {
    /// Its index in the placer's pieces.
    piece: usize,
    /// The index of the free space its children take room in.
    free: usize,
    /// How deep in the tree it is: the start is 0.
    depth: i32,
}

/// The game's `SequencedPriorityIterator`: highest priority first, first in first out among
/// equals.
#[derive(Default)]
struct Queue {
    /// `(priority, order pushed, index in items)`: the max-heap pops the highest priority, then
    /// the earliest pushed.
    heap: BinaryHeap<(i32, Reverse<u64>, usize)>,
    /// The waiting pieces, taken out as they're popped.
    items: Vec<Option<Waiting>>,
    /// The next push's place in the order.
    next: u64,
}

impl Queue {
    fn push(&mut self, waiting: Waiting, priority: i32) {
        self.heap
            .push((priority, Reverse(self.next), self.items.len()));
        self.items.push(Some(waiting));
        self.next += 1;
    }

    fn pop(&mut self) -> Option<Waiting> {
        let (_, _, index) = self.heap.pop()?;
        self.items[index].take()
    }
}

/// `PoolAliasLookup.create(bindings, pos, seed)`: each binding resolved in order with a random
/// of its own, `LegacyRandomSource(seed).forkPositional().at(pos)`.
fn resolve_aliases(bindings: &[AliasBinding], pos: [i32; 3], seed: i64) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if bindings.is_empty() {
        return map;
    }
    let mut random = LegacyRandomSource::new(seed)
        .fork_positional()
        .at(pos[0], pos[1], pos[2]);
    // WeightedList.getRandomOrThrow: nextInt(total), then the entry that index falls in.
    fn pick<'t, T>(list: &'t [(T, i32)], random: &mut LegacyRandomSource) -> &'t T {
        let total: i32 = list.iter().map(|(_, w)| w).sum();
        let mut draw = random.next_int_bounded(total);
        for (item, weight) in list {
            draw -= weight;
            if draw < 0 {
                return item;
            }
        }
        unreachable!("an index below the total weight falls in some entry")
    }
    fn resolve(
        binding: &AliasBinding,
        random: &mut LegacyRandomSource,
        map: &mut HashMap<String, String>,
    ) {
        match binding {
            AliasBinding::Direct { alias, target } => {
                map.insert(alias.clone(), target.clone());
            }
            AliasBinding::Random { alias, targets } => {
                map.insert(alias.clone(), pick(targets, random).clone());
            }
            AliasBinding::RandomGroup { groups } => {
                for binding in pick(groups, random) {
                    resolve(binding, random, map);
                }
            }
        }
    }
    for binding in bindings {
        resolve(binding, &mut random, &mut map);
    }
    map
}

/// The game's `Placer`, for one start.
struct Placer<'a, 'h> {
    /// The structure's settings: its depth, and whether it uses the expansion hack.
    jigsaw: &'a Jigsaw,
    /// Every pool a jigsaw block can name.
    pools: &'a JigsawPools,
    /// This start's pool aliases, resolved: alias to pool id.
    aliases: HashMap<String, String>,
    /// The start's random, after the start piece's draws; every shuffle draws from it.
    random: LegacyRandomSource,
    /// Every piece placed so far, the start first.
    pieces: Vec<Piece<'a>>,
    /// The free spaces: the start's, then one for each piece with a jigsaw facing into itself.
    free: Vec<Free>,
    /// Pieces waiting for their children.
    queue: Queue,
    /// `ChunkGenerator.getFirstFreeHeight(x, z, WORLD_SURFACE_WG)`, or `None` without terrain.
    first_free: &'h mut dyn FnMut(i32, i32, Heightmap) -> Option<i32>,
    /// For pieces with a corner constraint.
    corners: CornerSamplers<'a>,
}

/// Assembly stopped for want of a height.
struct NoTerrain;

impl<'a> Placer<'a, '_> {
    /// `PoolAliasLookup.lookup`: an alias's target, or the id itself.
    fn lookup<'s>(&'s self, id: &'s str) -> &'s str {
        self.aliases.get(id).map_or(id, String::as_str)
    }

    /// The pool (after aliases) and its fallback, if the parent jigsaw can use them: both
    /// exist, and each is non-empty or the empty pool itself.
    fn pool_and_fallback(&self, id: &str) -> Option<(&'a Pool, &'a Pool)> {
        let pools: &'a JigsawPools = self.pools;
        let usable = |id: &str| {
            pools
                .get(id)
                .filter(|p| !p.templates.is_empty() || id == EMPTY_POOL)
        };
        let pool = usable(self.lookup(id))?;
        Some((pool, usable(&pool.fallback)?))
    }

    /// The expansion hack's height for a child's jigsaw at the origin: if it faces into the
    /// child's own box, the tallest element its pool or the pool's fallback has.
    fn expansion(&self, child_box: &BoundingBox, jigsaw: &crate::jigsaw::PlacedJigsaw<'_>) -> i32 {
        let step = jigsaw.front.step();
        let facing = [0, 1, 2].map(|i| jigsaw.pos[i].wrapping_add(step[i]));
        if !child_box.contains(facing) {
            return 0;
        }
        let Some(pool) = self.pools.get(self.lookup(&jigsaw.data.pool)) else {
            return 0;
        };
        let fallback = self.pools.get(&pool.fallback).map_or(0, |f| f.max_size);
        pool.max_size.max(fallback)
    }

    /// `tryPlacingChildren`: one piece's children, each attached to one of its jigsaw blocks.
    ///
    /// Each of the piece's jigsaws (shuffled) gets at most one child. The candidates are the
    /// jigsaw's pool, shuffled (unless the piece is at the deepest level), then its fallback
    /// pool, shuffled. For each candidate, in each of the four rotations (shuffled), each of its
    /// jigsaws (shuffled) that can attach is tried: the child moves so that jigsaw is in the
    /// block in front of the parent's, and is placed if its box fits the free space and it
    /// passes its corner constraint. The first placed is the child; an empty element reached in
    /// the list means no child. Every shuffle draws
    /// from the start's random, so the order of the loops is the order of the draws.
    fn try_placing_children(&mut self, at: Waiting) -> Result<(), NoTerrain> {
        let size = self.jigsaw.size;
        let piece = &self.pieces[at.piece];
        let (element, pos, rotation, bbox) = (piece.element, piece.pos, piece.rotation, piece.bbox);
        let rigid = element.projection() == Projection::Rigid;
        let min_y = bbox.min[1];
        // The piece's own box as free space, made once, for jigsaws that face into it.
        let mut internal: Option<usize> = None;
        'parents: for parent in element.shuffled_jigsaws(pos, rotation, &mut self.random) {
            let step = parent.front.step();
            // The block the parent jigsaw faces, where the child's jigsaw goes.
            let target = [0, 1, 2].map(|i| parent.pos[i].wrapping_add(step[i]));
            // The parent jigsaw's height above the piece's floor.
            let parent_rel_y = parent.pos[1].wrapping_sub(min_y);
            // The first free height at the parent jigsaw, asked for at most once.
            let mut surface: Option<i32> = None;
            let Some((pool, fallback)) = self.pool_and_fallback(&parent.data.pool) else {
                continue;
            };
            let free = if bbox.contains(target) {
                *internal.get_or_insert_with(|| {
                    self.free.push(Free {
                        bound: bbox,
                        taken: Vec::new(),
                    });
                    self.free.len() - 1
                })
            } else {
                at.free
            };
            let mut candidates: Vec<&'a PoolElement> = Vec::new();
            if at.depth != size {
                let mut shuffled: Vec<&PoolElement> = pool.templates.iter().collect();
                shuffle(&mut shuffled, &mut self.random);
                candidates.extend(shuffled);
            }
            let mut shuffled: Vec<&PoolElement> = fallback.templates.iter().collect();
            shuffle(&mut shuffled, &mut self.random);
            candidates.extend(shuffled);
            for candidate in candidates {
                if matches!(candidate, PoolElement::Empty) {
                    continue 'parents;
                }
                let mut rotations = Rotation::ALL;
                shuffle(&mut rotations, &mut self.random);
                for child_rotation in rotations {
                    let child_jigsaws =
                        candidate.shuffled_jigsaws([0; 3], child_rotation, &mut self.random);
                    let origin_box = candidate
                        .bounding_box([0; 3], child_rotation)
                        .expect("non-empty elements have a box");
                    // The expansion hack: a short piece reserves room above it for what its own
                    // jigsaws may grow into.
                    let expand = if self.jigsaw.use_expansion_hack && origin_box.y_span() <= 16 {
                        child_jigsaws
                            .iter()
                            .map(|j| self.expansion(&origin_box, j))
                            .max()
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    for child in &child_jigsaws {
                        if !parent.can_attach(child) {
                            continue;
                        }
                        let offset = [0, 1, 2].map(|i| target[i].wrapping_sub(child.pos[i]));
                        let child_box = candidate
                            .bounding_box(offset, child_rotation)
                            .expect("non-empty elements have a box");
                        let child_rigid = candidate.projection() == Projection::Rigid;
                        // The child jigsaw's y in its template, at the origin.
                        let child_y = child.pos[1];
                        // Where the child's floor goes: against the parent if both are rigid,
                        // else with its jigsaw on the surface.
                        let floor_offset = parent_rel_y.wrapping_sub(child_y).wrapping_add(step[1]);
                        let target_y = if rigid && child_rigid {
                            min_y.wrapping_add(floor_offset)
                        } else {
                            let surface_y = match surface {
                                Some(known) => known,
                                None => {
                                    let asked = (self.first_free)(
                                        parent.pos[0],
                                        parent.pos[2],
                                        Heightmap::WorldSurfaceWg,
                                    )
                                    .ok_or(NoTerrain)?;
                                    *surface.insert(asked)
                                }
                            };
                            surface_y.wrapping_sub(child_y)
                        };
                        let dy = target_y.wrapping_sub(child_box.min[1]);
                        let mut moved = child_box.moved([0, dy, 0]);
                        let place = [offset[0], offset[1].wrapping_add(dy), offset[2]];
                        if expand > 0 {
                            let reserved_height = expand
                                .wrapping_add(1)
                                .max(moved.max[1].wrapping_sub(moved.min[1]));
                            let top = [
                                moved.min[0],
                                moved.min[1].wrapping_add(reserved_height),
                                moved.min[2],
                            ];
                            moved = moved.encapsulate(BoundingBox { min: top, max: top });
                        }
                        if !self.free[free].fits(&moved) {
                            continue;
                        }
                        // Before 26.4-pre-2 the space is taken before the corner test, so a
                        // piece it rejects still blocks the others; from it, only a piece that
                        // passes takes it (switch `corner_constraint_before_space`).
                        let corner = candidate.corner_constraint();
                        let before_space = corner.is_some_and(|c| c.before_space);
                        if !before_space {
                            self.free[free].taken.push(moved);
                        }
                        if let Some(corner) = corner
                            && !corner.test(&moved, &mut self.corners)
                        {
                            continue;
                        }
                        if before_space {
                            self.free[free].taken.push(moved);
                        }
                        self.pieces.push(Piece {
                            element: candidate,
                            pos: place,
                            rotation: child_rotation,
                            bbox: moved,
                        });
                        if at.depth.wrapping_add(1) <= size {
                            self.queue.push(
                                Waiting {
                                    piece: self.pieces.len() - 1,
                                    free,
                                    depth: at.depth.wrapping_add(1),
                                },
                                parent.data.placement_priority,
                            );
                        }
                        continue 'parents;
                    }
                }
            }
        }
        Ok(())
    }
}

impl Jigsaw {
    /// `findGenerationPoint` and `addPieces` in full, for the start in `chunk` of a world with
    /// `seed`: the start piece and every piece the placer adds, drawing from a fresh
    /// `setLargeFeatureSeed` random as the game does. The biome check isn't made: this is the
    /// layout if the structure starts here. `first_free` is the generator's first free height,
    /// or `None` where it isn't known.
    pub fn assemble(
        &self,
        seed: i64,
        chunk: [i32; 2],
        heights: &GenerationHeights,
        pools: &JigsawPools,
        first_free: &mut dyn FnMut(i32, i32, Heightmap) -> Option<i32>,
    ) -> Assembly {
        let mut random = worldgen::large_feature(seed, chunk[0], chunk[1]);
        let Some(start) = self.start_piece(chunk, heights, &mut random) else {
            return Assembly::NoStart;
        };
        let [x, z] = start.center();
        let y = match &self.project_start_to_heightmap {
            None => start.pos[1],
            Some(name) => {
                let Some(heightmap) = Heightmap::ALL.into_iter().find(|h| h.key() == name) else {
                    return Assembly::NeedsTerrain;
                };
                match first_free(x, z, heightmap) {
                    Some(height) => start.start[1].wrapping_add(height),
                    None => return Assembly::NeedsTerrain,
                }
            }
        };
        // The piece moves so its box's minimum y plus the ground level delta (1) is at y.
        let dy = y.wrapping_sub(start.bbox.min[1].wrapping_add(1));
        let bbox = start.bbox.moved([0, dy, 0]);
        if !self.fits_padding(y, [start.bbox.min[1], start.bbox.max[1]], heights) {
            return Assembly::NoStart;
        }
        let mut corners = pools.corner_samplers(seed);
        if let Some(corner) = start.element.corner_constraint()
            && !corner.test(&bbox, &mut corners)
        {
            return Assembly::NoStart;
        }
        if self.size <= 0 {
            return Assembly::NoStart;
        }
        let check_y = y.wrapping_add(start.offset[1]);
        // The free space: a box around the centre, padded off the world's limits, minus the
        // start piece. AABB orders its corners.
        let (horizontal, vertical) = self.max_distance;
        let (bottom, top) = self.dimension_padding.unwrap_or((0, 0));
        let lo = check_y
            .wrapping_sub(vertical)
            .max(heights.level_min_y.wrapping_add(bottom));
        let hi = check_y
            .wrapping_add(vertical)
            .wrapping_add(1)
            .min(heights.level_max_y().wrapping_add(1).wrapping_sub(top));
        let bound = BoundingBox {
            min: [
                x.wrapping_sub(horizontal),
                lo.min(hi),
                z.wrapping_sub(horizontal),
            ],
            max: [
                x.wrapping_add(horizontal),
                lo.max(hi).wrapping_sub(1),
                z.wrapping_add(horizontal),
            ],
        };
        let pos = [start.pos[0], start.pos[1].wrapping_add(dy), start.pos[2]];
        let aliases = resolve_aliases(&self.pool_aliases, start.start, seed);
        let mut placer = Placer {
            jigsaw: self,
            pools,
            aliases,
            random,
            pieces: vec![Piece {
                element: start.element,
                pos,
                rotation: start.rotation,
                bbox,
            }],
            free: vec![Free {
                bound,
                taken: vec![bbox],
            }],
            queue: Queue::default(),
            first_free,
            corners,
        };
        // Breadth by priority: the start's children first, then each waiting piece's in the
        // queue's order, until none is left.
        let mut next = Some(Waiting {
            piece: 0,
            free: 0,
            depth: 0,
        });
        while let Some(waiting) = next {
            if placer.try_placing_children(waiting).is_err() {
                return Assembly::NeedsTerrain;
            }
            next = placer.queue.pop();
        }
        let pieces: Vec<BoundingBox> = placer.pieces.iter().map(|p| p.bbox).collect();
        let placed = placer
            .pieces
            .iter()
            .map(|p| LaidPiece {
                element: p.element.clone(),
                pos: p.pos,
                rotation: p.rotation,
            })
            .collect();
        let union = pieces
            .iter()
            .copied()
            .reduce(BoundingBox::encapsulate)
            .expect("the start piece");
        let bounds = if self.adapts_terrain {
            union.inflated(12)
        } else {
            union
        };
        Assembly::Built(Layout {
            pieces,
            placed,
            bounds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner::CornerConstraint;
    use crate::jigsaw::{Direction, HeightProvider, JigsawData, Joint, Template, VerticalAnchor};

    const HEIGHTS: GenerationHeights = GenerationHeights {
        min_y: -64,
        height: 384,
        level_min_y: -64,
        level_height: 384,
    };

    fn data(name: &str, pool: &str, target: &str) -> JigsawData {
        JigsawData {
            name: Some(name.to_string()),
            pool: pool.to_string(),
            target: target.to_string(),
            joint: Joint::Aligned,
            placement_priority: 0,
            selection_priority: 0,
        }
    }

    fn pool(templates: Vec<PoolElement>) -> Arc<Pool> {
        Arc::new(Pool {
            templates,
            fallback: EMPTY_POOL.to_string(),
            max_size: 1,
        })
    }

    /// A 5 × 1 × 5 hub with one jigsaw on its east face into `t:links`, whose one element is a
    /// 3 × 1 × 3 link: a jigsaw on its west face that attaches, and one on its east face into
    /// `t:links` again, so links chain eastwards.
    fn chain(size: i32, reach: i32, links: Projection) -> (Jigsaw, JigsawPools) {
        use Direction::{East, Up, West};
        let hub = Template::for_test(
            [5, 1, 5],
            vec![([4, 0, 2], East, Up, data("t:hub", "t:links", "t:link"))],
        );
        let link = Template::for_test(
            [3, 1, 3],
            vec![
                ([0, 0, 1], West, Up, data("t:link", EMPTY_POOL, "t:hub")),
                ([2, 0, 1], East, Up, data("t:hub", "t:links", "t:link")),
            ],
        );
        let start = pool(vec![PoolElement::Single(
            Arc::new(hub),
            Projection::Rigid,
            Arc::from("[]"),
        )]);
        let pools = JigsawPools {
            pools: HashMap::from([
                ("t:start".to_string(), start.clone()),
                (
                    "t:links".to_string(),
                    pool(vec![PoolElement::Single(
                        Arc::new(link),
                        links,
                        Arc::from("[]"),
                    )]),
                ),
                (EMPTY_POOL.to_string(), pool(Vec::new())),
            ]),
            noises: HashMap::new(),
            legacy_random_source: false,
            anchors: HEIGHTS.anchors(),
        };
        let jigsaw = Jigsaw {
            start_pool_id: "t:start".to_string(),
            start_pool: start,
            start_jigsaw_name: None,
            size,
            start_height: HeightProvider::Constant(VerticalAnchor::Absolute(64)),
            use_expansion_hack: false,
            project_start_to_heightmap: None,
            max_distance: (reach, reach),
            pool_aliases: Vec::new(),
            dimension_padding: None,
            adapts_terrain: false,
        };
        (jigsaw, pools)
    }

    fn assemble(jigsaw: &Jigsaw, pools: &JigsawPools, height: Option<i32>) -> Assembly {
        jigsaw.assemble(1, [0, 0], &HEIGHTS, pools, &mut |_, _, _| height)
    }

    fn built(a: Assembly) -> Layout {
        match a {
            Assembly::Built(layout) => layout,
            other => panic!("expected a layout, got {other:?}"),
        }
    }

    #[test]
    fn children_attach_face_to_face_up_to_the_depth() {
        let (jigsaw, pools) = chain(1, 80, Projection::Rigid);
        let layout = built(assemble(&jigsaw, &pools, None));
        let [hub, link] = layout.pieces[..] else {
            panic!("expected two pieces, got {:?}", layout.pieces);
        };
        // The start moves so its box's minimum y plus 1 is the start height; a rigid child keeps
        // its parent's floor.
        assert_eq!(hub.min[1], 63);
        assert_eq!(link.min[1], 63);
        // The link touches the hub's side without overlapping it.
        assert!(!link.intersects(&hub));
        assert!(link.intersects(&hub.inflated(1)));
        assert_eq!(layout.bounds, hub.encapsulate(link));
        // One more level of depth adds one more link; size 0 has no pieces at all.
        assert_eq!(
            built(assemble(&chain(2, 80, Projection::Rigid).0, &pools, None))
                .pieces
                .len(),
            3
        );
        let (empty, _) = chain(0, 80, Projection::Rigid);
        assert_eq!(assemble(&empty, &pools, None), Assembly::NoStart);
    }

    #[test]
    fn pieces_stay_inside_the_free_space() {
        // The hub's centre is 2 blocks from its sides, links span 3 blocks: with a reach of 6,
        // the first link (3 to 5 blocks past the hub) fits and the second doesn't.
        let (near, pools) = chain(3, 6, Projection::Rigid);
        assert_eq!(built(assemble(&near, &pools, None)).pieces.len(), 2);
        let (far, _) = chain(3, 80, Projection::Rigid);
        assert_eq!(built(assemble(&far, &pools, None)).pieces.len(), 4);
    }

    /// Switch `corner_constraint_before_space`: the hub's link pool holds a link no corner
    /// constraint lets in, five times over, and a plain one, both at the same spot. The rejected
    /// link, tried first, keeps the space from the plain one only when the space is taken
    /// before the corner test.
    #[test]
    fn a_rejected_piece_takes_its_space_only_before_the_switch() {
        let links = |before_space: bool| {
            let (jigsaw, mut pools) = chain(1, 80, Projection::Rigid);
            let plain = pools.pools["t:links"].templates[0].clone();
            let rejected = PoolElement::Constrained(
                Box::new(plain.clone()),
                Arc::new(CornerConstraint::never_for_test(before_space)),
            );
            let mut templates = vec![rejected; 5];
            templates.push(plain);
            pools.pools.insert("t:links".to_string(), pool(templates));
            built(assemble(&jigsaw, &pools, None)).pieces.len()
        };
        assert_eq!(links(false), 1);
        assert_eq!(links(true), 2);
    }

    #[test]
    fn terrain_matching_pieces_stand_on_the_surface() {
        let (jigsaw, pools) = chain(1, 80, Projection::TerrainMatching);
        assert_eq!(assemble(&jigsaw, &pools, None), Assembly::NeedsTerrain);
        // The child jigsaw's y (0 in its template) lands on the first free height.
        let layout = built(assemble(&jigsaw, &pools, Some(70)));
        assert_eq!(layout.pieces[1].min[1], 70);
    }

    #[test]
    fn the_queue_takes_the_highest_priority_first_then_the_oldest() {
        let mut queue = Queue::default();
        for (piece, priority) in [(0, 0), (1, 5), (2, 0), (3, 5)] {
            queue.push(
                Waiting {
                    piece,
                    free: 0,
                    depth: 0,
                },
                priority,
            );
        }
        let order: Vec<usize> = std::iter::from_fn(|| queue.pop().map(|w| w.piece)).collect();
        assert_eq!(order, [1, 3, 0, 2]);
    }

    #[test]
    fn a_piece_fits_where_all_its_blocks_are_free() {
        let b = |min: [i32; 3], max: [i32; 3]| BoundingBox { min, max };
        let free = Free {
            bound: b([0, 0, 0], [9, 9, 9]),
            taken: vec![b([0, 0, 0], [4, 9, 9])],
        };
        assert!(free.fits(&b([5, 0, 0], [9, 9, 9])));
        assert!(!free.fits(&b([4, 0, 0], [6, 1, 1])));
        assert!(!free.fits(&b([8, 0, 0], [10, 1, 1])));
    }

    #[test]
    fn aliases_resolve_in_order_with_their_own_random() {
        let s = |v: &str| v.to_string();
        let bindings = vec![
            AliasBinding::Direct {
                alias: s("a:direct"),
                target: s("a:one"),
            },
            AliasBinding::Random {
                alias: s("a:random"),
                targets: vec![(s("a:heavy"), 2), (s("a:light"), 1)],
            },
            AliasBinding::RandomGroup {
                groups: vec![
                    (
                        vec![AliasBinding::Direct {
                            alias: s("a:group"),
                            target: s("a:first"),
                        }],
                        1,
                    ),
                    (
                        vec![AliasBinding::Direct {
                            alias: s("a:group"),
                            target: s("a:second"),
                        }],
                        3,
                    ),
                ],
            },
        ];
        let (seed, pos) = (12345, [16, -30, -32]);
        let map = resolve_aliases(&bindings, pos, seed);
        // Replay the draws: nextInt(3) for the random binding (below 2 is the heavy target),
        // then nextInt(4) for the group (0 is the first).
        let mut random = LegacyRandomSource::new(seed)
            .fork_positional()
            .at(pos[0], pos[1], pos[2]);
        let random_target = if random.next_int_bounded(3) < 2 {
            "a:heavy"
        } else {
            "a:light"
        };
        let group_target = if random.next_int_bounded(4) < 1 {
            "a:first"
        } else {
            "a:second"
        };
        assert_eq!(map["a:direct"], "a:one");
        assert_eq!(map["a:random"], random_target);
        assert_eq!(map["a:group"], group_target);
        assert!(resolve_aliases(&[], pos, seed).is_empty());
    }
}
