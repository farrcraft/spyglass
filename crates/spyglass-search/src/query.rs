//! A query's syntax tree and its canonical text (`docs/specs/search.md`).

use std::fmt;
use std::ops::Range;

use spyglass_data::dimension::Dimension;

use crate::parse::{self, ParseError};

/// The largest coordinate, radius or distance a query may name: the world border.
pub const MAX_COORDINATE: i32 = 30_000_000;
/// The most blocks a place's bounding box may span on each side, so every count is bounded.
pub const MAX_PLACE_SIDE: u32 = 65_536;
/// The height biomes are sampled at unless a constraint says `at y`, as on the map.
pub const DEFAULT_Y: i32 = 64;
/// The biome grid's spacing in blocks unless a constraint says `step`.
pub const DEFAULT_STEP: u32 = 16;
/// The most grid points a biome constraint may have, counted over its place's bounding box.
pub const MAX_SAMPLES: u64 = 1 << 20;
/// The most grid points a terrain condition may have: a column's height costs far more than its
/// biome.
pub const MAX_HEIGHT_SAMPLES: u64 = 1 << 14;
/// A flower field's grid spacing in blocks unless the constraint says `step`.
pub const DEFAULT_FLOWER_STEP: u32 = 4;
/// The heights a flower field's range is sampled at: every this many blocks from its lowest,
/// and its highest.
pub const FLOWER_Y_STEP: i32 = 4;
/// The most samples a flower field may have: grid points, times heights.
pub const MAX_FLOWER_SAMPLES: u64 = 1 << 20;
/// The largest field a flower constraint may ask for, in blocks.
pub const MAX_FIELD: u32 = 1 << 24;
/// The most blocks `flat` may allow heights to differ by, and the largest height magnitude.
pub const MAX_HEIGHT: i32 = 4096;
/// The largest radius of a spot (ADR 0080): a farm's spawning spaces are within 128 blocks of
/// the player, and 256 keeps the groups within four placement regions.
pub const MAX_SPOT_RADIUS: u32 = 256;
/// The most structure anchors a region may chain, one within a radius of the next (ADR 0082).
pub const MAX_ANCHORS: usize = 3;
/// The fewest and the most members an any-of group may have (ADR 0082).
pub const GROUP_MEMBERS: std::ops::RangeInclusive<usize> = 2..=16;
/// How far apart a `find` query's biome and point matches are unless it says `apart`.
pub const DEFAULT_APART: u32 = 256;
/// The most blocks a feature count's place, or a `find` line's feature place, may span on each
/// side: placing features takes tens of milliseconds a chunk.
pub const MAX_FEATURE_SIDE: u32 = 1024;
/// The most blocks a feature place with `in biome` may span on each side: only the chunks
/// where the biome can be are placed, after a scan of the place's biomes (ADR 0079).
pub const MAX_FEATURE_BIOME_SIDE: u32 = 4096;
/// The most blocks a loot count's place, or a `find` line's loot place, may span on each side:
/// an item a dungeon can hold places every chunk (ADR 0065).
pub const MAX_LOOT_SIDE: u32 = 2048;
/// The highest enchantment level a loot item may ask for.
pub const MAX_ENCHANTMENT_LEVEL: u32 = 255;

/// A parsed query: its `find` line, if any, its constraints in order, and its any-of groups.
#[derive(Debug, Clone)]
pub struct Query {
    /// The `find` line's number and what it asks for, if there is one.
    find: Option<(usize, Find)>,
    /// The constraints, in the order written, groups' members included.
    constraints: Vec<Constraint>,
    /// Each constraint's line, from 1, by index into `constraints`.
    lines: Vec<usize>,
    /// The any-of groups, in the order written.
    groups: Vec<AnyOf>,
}

/// `require any of { … }` or `prefer any of { … } [weight N]`: one member constraint per line,
/// met when one of them is, and scored as the best of them (ADR 0082).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnyOf {
    /// Required, or preferred with a weight; never [`Importance::Member`].
    pub importance: Importance,
    /// Its members, by index into [`Query::constraints`]: 2 to 16 of them, in the order
    /// written. Each has [`Importance::Member`] with this group's index.
    pub members: Range<usize>,
    /// The lines of its `{` and its `}`, from 1.
    pub lines: [usize; 2],
}

impl Query {
    /// Parses a query's text. Errors name the line and column.
    pub fn parse(text: &str) -> Result<Query, ParseError> {
        let parsed = parse::query(text)?;
        let (lines, constraints) = parsed.constraints.into_iter().unzip();
        Ok(Query {
            find: parsed.find,
            constraints,
            lines,
            groups: parsed.groups,
        })
    }

    /// The `find` line: what a search within one seed judges the constraints around. `None` for
    /// a seed search's query.
    pub fn find(&self) -> Option<&Find> {
        self.find.as_ref().map(|(_, f)| f)
    }

    /// The line (from 1) the `find` line was written on.
    pub fn find_line(&self) -> Option<usize> {
        self.find.as_ref().map(|&(line, _)| line)
    }

    /// The constraints, in the order written.
    pub fn constraints(&self) -> &[Constraint] {
        &self.constraints
    }

    /// The line (from 1) each constraint was written on, by index into
    /// [`constraints`](Self::constraints).
    pub fn lines(&self) -> &[usize] {
        &self.lines
    }

    /// The any-of groups, in the order written; their members are among the
    /// [`constraints`](Self::constraints).
    pub fn groups(&self) -> &[AnyOf] {
        &self.groups
    }

    /// Forgets the dimension written on constraint `index`, as the canonical text does when
    /// it's the one inferred (`docs/specs/search.md#dimensions`). False if there's no such
    /// constraint.
    pub fn forget_dimension(&mut self, index: usize) -> bool {
        self.constraints
            .get_mut(index)
            .map(|c| c.dimension = None)
            .is_some()
    }
}

/// What a line of a query's canonical text is ([`Query::text_lines`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLine {
    /// The `find` line.
    Find,
    /// A constraint, by index into [`Query::constraints`]: on its own, or a group's member.
    Constraint(usize),
    /// A group's `require any of {` or `prefer any of {`, by index into [`Query::groups`].
    GroupStart(usize),
    /// A group's `}`, with its weight if it isn't 1.
    GroupEnd(usize),
}

impl Query {
    /// The canonical text's lines, each with what it is: the `find` line, then one constraint
    /// per line, a group's members indented by two spaces between its `{` and `}` lines.
    pub fn text_lines(&self) -> Vec<(TextLine, String)> {
        let mut out = Vec::new();
        if let Some(find) = self.find() {
            out.push((TextLine::Find, find.to_string()));
        }
        for (i, c) in self.constraints.iter().enumerate() {
            let Importance::Member { group: g } = c.importance else {
                out.push((TextLine::Constraint(i), c.to_string()));
                continue;
            };
            let group = &self.groups[g];
            if i == group.members.start {
                let word = match group.importance {
                    Importance::Required => "require",
                    _ => "prefer",
                };
                out.push((TextLine::GroupStart(g), format!("{word} any of {{")));
            }
            out.push((TextLine::Constraint(i), format!("  {c}")));
            if i + 1 == group.members.end {
                let end = match group.importance {
                    Importance::Preferred { weight } if weight != 1 => {
                        format!("}} weight {weight}")
                    }
                    _ => "}".to_string(),
                };
                out.push((TextLine::GroupEnd(g), end));
            }
        }
        out
    }
}

/// The canonical text: [`Query::text_lines`], each ending in a newline.
impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (_, line) in self.text_lines() {
            writeln!(f, "{line}")?;
        }
        Ok(())
    }
}

/// A query's `find` line: the targets a search within one seed judges its constraints around,
/// with `here` set to each in turn (ADR 0047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    /// What's looked for.
    pub target: Target,
    /// Where. `within R` with no `of` is around the origin the search is given
    /// ([`Anchor::Origin`]).
    pub place: Place,
    /// The grid of a biome or point target; the default for a structure.
    pub sampling: Sampling,
    /// A match within this many blocks of an earlier one is skipped.
    pub apart: u32,
}

/// What a `find` line looks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Each start of the structures: full ids, or `#` and full tag ids.
    Structure(Names),
    /// `biome B`: each grid sample whose biome matches. Full biome ids, or `#` and tags.
    Biome(Names),
    /// `feature F [in biome B] [at y A [to B]]`: each feature placed, or likely placed.
    Feature {
        /// A full placed or configured feature id.
        feature: String,
        /// The biome the feature's block must be in, if written: a full biome id, or `#` and
        /// a tag.
        biome: Option<Names>,
        /// The heights the feature may be at, if written.
        heights: Option<Heights>,
    },
    /// `loot I`: each container that holds the item, or might.
    Loot(LootItem),
    /// `point`: each grid point.
    Point,
}

impl Target {
    /// `apart` when a `find` line doesn't say: 0 for structures, [`DEFAULT_APART`] for the
    /// grid targets, so one biome patch isn't a match per sample.
    pub fn default_apart(&self) -> u32 {
        match self {
            Target::Structure(_) | Target::Feature { .. } | Target::Loot(_) => 0,
            Target::Biome(_) | Target::Point => DEFAULT_APART,
        }
    }
}

/// One line of a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constraint {
    /// Required, or preferred with a weight.
    pub importance: Importance,
    /// The dimension written after `require` or `prefer`, if any.
    pub dimension: Option<Dimension>,
    /// What it asks for.
    pub kind: Kind,
}

/// Whether a constraint must hold or adds to the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Importance {
    /// `require`: a seed is reported only if it holds.
    Required,
    /// `prefer … weight N`: adds `weight × satisfaction` to the score.
    Preferred {
        /// 1 to 1,000; 1 when not written.
        weight: u32,
    },
    /// A member of an any-of group, which adds nothing on its own: the group is required or
    /// preferred, and its outcome and score are its best member's (ADR 0082).
    Member {
        /// The group's index in [`Query::groups`].
        group: usize,
    },
}

/// A count of features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// `N`: at least N, 1 to 10,000; 1 when not written.
    AtLeast(u32),
    /// `no`: none.
    No,
}

/// What a constraint asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// `[count] STRUCTURE region`: structure starts.
    Structures {
        /// How many.
        count: Count,
        /// The structures: full ids, or `#` and full tag ids.
        structure: Names,
        /// Where.
        region: Region,
    },
    /// `cluster N STRUCTURE within D of each other place`.
    Cluster {
        /// N, 2 to 64.
        size: u32,
        /// The structures: full ids, or `#` and full tag ids.
        structure: Names,
        /// D: the most any two may be apart.
        apart: u32,
        /// Where all of them are.
        place: Place,
    },
    /// `cluster N STRUCTURE within R of one spot place`: N starts whose spawning spaces are
    /// all in range of one block in the place (ADR 0080).
    Spot {
        /// N, 2 to 64.
        size: u32,
        /// The structures: full ids, or `#` and full tag ids.
        structure: Names,
        /// R, 1 to [`MAX_SPOT_RADIUS`]: the most any block of a start's spawning space may be
        /// from the spot.
        radius: u32,
        /// Where the spot is.
        place: Place,
    },
    /// `[count] feature FEATURE place [in biome B] [at y A [to B]]`: features placed, or
    /// likely placed.
    Features {
        /// How many.
        count: Count,
        /// A full placed or configured feature id.
        feature: String,
        /// Where.
        place: Place,
        /// The biomes their blocks must be in, if written: full ids, or `#` and tags.
        biome: Option<Names>,
        /// The heights they may be at, if written.
        heights: Option<Heights>,
    },
    /// `cluster N feature FEATURE within D of each other place [in biome B] [at y A [to B]]`.
    FeatureCluster {
        /// N, 2 to 64.
        size: u32,
        /// A full placed or configured feature id.
        feature: String,
        /// D: the most any two may be apart.
        apart: u32,
        /// Where all of them are.
        place: Place,
        /// The biomes their blocks must be in, if written: full ids, or `#` and tags.
        biome: Option<Names>,
        /// The heights they may be at, if written.
        heights: Option<Heights>,
    },
    /// `[count] loot ITEM place`: containers that hold the item, or might.
    Loot {
        /// How many.
        count: Count,
        /// What they hold.
        item: LootItem,
        /// Where.
        place: Place,
    },
    /// `[count] slime region`: slime chunks.
    Slime {
        /// How many.
        count: Count,
        /// Where.
        region: Region,
    },
    /// `[no] biome BIOME place [sampling]`: present, or absent.
    Biome {
        /// Whether the biome must be present (`false` for `no biome`).
        present: bool,
        /// A full biome id.
        biome: Names,
        /// Where.
        place: Place,
        /// The grid.
        sampling: Sampling,
    },
    /// `biome BIOME covers P% place [sampling]`.
    Coverage {
        /// A full biome id.
        biome: Names,
        /// P, 1 to 100.
        percent: u32,
        /// Where.
        place: Place,
        /// The grid.
        sampling: Sampling,
    },
    /// `spawn place`: the spawn is in the place, which isn't anchored at the spawn.
    Spawn {
        /// Where.
        place: Place,
    },
    /// `height A to B place [step S]`: every sampled column's terrain height is in `A..=B`.
    Height {
        /// The lower of A and B.
        min: i32,
        /// The higher.
        max: i32,
        /// Where.
        place: Place,
        /// The grid's spacing.
        step: u32,
    },
    /// `flower FLOWER field N [chance P%] place [at y A [to B]] [step S]`: a field of at least
    /// N blocks at one height where bone meal grows the flower with at least P% chance.
    FlowerField {
        /// A full block id, e.g. `minecraft:cornflower`.
        flower: String,
        /// N: the least blocks, 1 to [`MAX_FIELD`].
        size: u32,
        /// P, 1 to 100: 100 asks for the flower to be certain.
        chance: u32,
        /// The lowest and highest heights the field may be at: the flower's block, one above
        /// the grass.
        heights: [i32; 2],
        /// Where.
        place: Place,
        /// The grid's spacing.
        step: u32,
    },
    /// `flat D place [step S]`: the sampled columns' heights differ by at most D.
    Flat {
        /// D.
        range: u32,
        /// Where.
        place: Place,
        /// The grid's spacing.
        step: u32,
    },
}

/// One or more structures, or one or more biomes, written `a | b | c` (ADR 0082): each a full
/// id, or `#` and a full tag id, in the order written, none twice. A list means every
/// structure or biome any of them names, as one tag would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names(Vec<String>);

impl Names {
    /// The names, unless there are none or one is written twice.
    pub fn new(names: Vec<String>) -> Option<Names> {
        let repeated = names
            .iter()
            .enumerate()
            .any(|(i, name)| names[..i].contains(name));
        (!names.is_empty() && !repeated).then_some(Names(names))
    }

    /// A single name.
    pub fn one(name: impl Into<String>) -> Names {
        Names(vec![name.into()])
    }

    /// The names in the order written.
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    /// The single name, if there's only one.
    pub fn single(&self) -> Option<&str> {
        match &self.0[..] {
            [name] => Some(name),
            _ => None,
        }
    }
}

/// The names joined by ` | `, as the canonical text writes a list.
impl fmt::Display for Names {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, name) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, " | ")?;
            }
            write!(f, "{name}")?;
        }
        Ok(())
    }
}

/// The item a loot constraint or target asks for: `ITEM [with ENCHANTMENT [LEVEL]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LootItem {
    /// A full item id, or `#` and a full item tag id.
    pub item: String,
    /// A full enchantment id the item must have, on it or stored in a book, and the least
    /// level, 1 to [`MAX_ENCHANTMENT_LEVEL`], if one is written.
    pub enchantment: Option<(String, Option<u32>)>,
}

/// Where structures or slime chunks are counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Region {
    /// A disc or box.
    Place(Place),
    /// `within R of STRUCTURE [within R2 of STRUCTURE2 …] place`: within R of some start of the
    /// structure that is itself within R2 of a start of the next, and so on, the last anchor's
    /// starts in the place (ADR 0082).
    NearStructure {
        /// The anchors, outermost first: 1 to [`MAX_ANCHORS`].
        anchors: Vec<StructureAnchor>,
        /// Where the innermost anchor's starts are.
        place: Place,
    },
}

impl Region {
    /// The place the region is anchored in: its own, or its innermost anchor's.
    pub fn place(&self) -> &Place {
        match self {
            Region::Place(place) | Region::NearStructure { place, .. } => place,
        }
    }
}

/// One anchor of a region: `within R of STRUCTURE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureAnchor {
    /// R: the most what it anchors may be from one of its starts.
    pub radius: u32,
    /// The structures: full ids, or `#` and full tag ids.
    pub structure: Names,
}

/// A disc or box of blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `within R of anchor`.
    Within {
        /// R.
        radius: u32,
        /// The centre.
        anchor: Anchor,
    },
    /// `in X1,Z1 to X2,Z2`, corners included, stored with `min` the smaller on each axis.
    Box {
        /// The smaller x and z.
        min: [i32; 2],
        /// The larger x and z.
        max: [i32; 2],
    },
}

/// The centre of a disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The spawn.
    Spawn,
    /// A block `x,z`.
    Point([i32; 2]),
    /// `here`: the target a `find` query is judging.
    Here,
    /// A `find` line's `within R` with no `of`: the origin the search is given.
    Origin,
}

/// `at y A [to B]` on a feature count, cluster or target: the heights, both included, a
/// feature's position may be at. Features elsewhere aren't counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heights {
    /// The lower of A and B.
    pub min: i32,
    /// The higher; `min` when only A is written.
    pub max: i32,
}

impl Heights {
    /// Whether a feature at height `y` is in the range.
    pub fn contains(&self, y: i32) -> bool {
        (self.min..=self.max).contains(&y)
    }
}

/// ` at y A`, and ` to B` when B isn't A.
impl fmt::Display for Heights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, " at y {}", self.min)?;
        if self.max != self.min {
            write!(f, " to {}", self.max)?;
        }
        Ok(())
    }
}

/// ` at y A [to B]` if written; nothing otherwise.
struct MaybeHeights(Option<Heights>);

impl fmt::Display for MaybeHeights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(heights) => write!(f, "{heights}"),
            None => Ok(()),
        }
    }
}

/// ` in biome B` if written; nothing otherwise.
struct MaybeBiome<'a>(Option<&'a Names>);

impl fmt::Display for MaybeBiome<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(biome) => write!(f, " in biome {biome}"),
            None => Ok(()),
        }
    }
}

/// A biome grid's height and spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sampling {
    /// `at y`.
    pub y: i32,
    /// `step`, 1 to 4,096.
    pub step: u32,
}

impl Default for Sampling {
    fn default() -> Self {
        Sampling {
            y: DEFAULT_Y,
            step: DEFAULT_STEP,
        }
    }
}

impl Place {
    /// Whether the place's bounding box is at most [`MAX_FEATURE_SIDE`] blocks on each side, or
    /// [`MAX_FEATURE_BIOME_SIDE`] for features in a biome.
    pub fn fits_features(&self, in_biome: bool) -> bool {
        self.fits(if in_biome {
            MAX_FEATURE_BIOME_SIDE
        } else {
            MAX_FEATURE_SIDE
        })
    }

    /// Whether the place's bounding box is at most [`MAX_LOOT_SIDE`] blocks on each side.
    pub fn fits_loot(&self) -> bool {
        self.fits(MAX_LOOT_SIDE)
    }

    /// Whether the place's bounding box is at most `side` blocks on each side.
    fn fits(&self, side: u32) -> bool {
        match *self {
            Place::Within { radius, .. } => 2 * u64::from(radius) < u64::from(side),
            Place::Box { min, max } => (0..2).all(|i| max[i].abs_diff(min[i]) < side),
        }
    }

    /// How many grid points at spacing `step` the place's bounding box holds: what
    /// [`MAX_SAMPLES`] limits.
    pub fn grid_bound(&self, step: u32) -> u64 {
        let step = u64::from(step);
        match *self {
            Place::Within { radius, .. } => {
                let side = 2 * (u64::from(radius) / step) + 1;
                side * side
            }
            Place::Box { min, max } => {
                let side = |a: i32, b: i32| u64::from(b.abs_diff(a)) / step + 1;
                side(min[0], max[0]) * side(min[1], max[1])
            }
        }
    }
}

impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.importance {
            Importance::Required => write!(f, "require ")?,
            Importance::Preferred { .. } => write!(f, "prefer ")?,
            Importance::Member { .. } => {}
        }
        if let Some(d) = self.dimension {
            write!(f, "{} ", keyword(d))?;
        }
        match self.importance {
            Importance::Preferred { weight } if weight != 1 => {
                write!(f, "{} weight {weight}", self.kind)
            }
            _ => write!(f, "{}", self.kind),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::Structures {
                count,
                structure,
                region,
            } => write!(f, "{count}{structure} {region}"),
            Kind::Cluster {
                size,
                structure,
                apart,
                place,
            } => write!(
                f,
                "cluster {size} {structure} within {apart} of each other {place}"
            ),
            Kind::Spot {
                size,
                structure,
                radius,
                place,
            } => write!(
                f,
                "cluster {size} {structure} within {radius} of one spot {place}"
            ),
            Kind::Features {
                count,
                feature,
                place,
                biome,
                heights,
            } => write!(
                f,
                "{count}feature {feature} {place}{}{}",
                MaybeBiome(biome.as_ref()),
                MaybeHeights(*heights)
            ),
            Kind::FeatureCluster {
                size,
                feature,
                apart,
                place,
                biome,
                heights,
            } => write!(
                f,
                "cluster {size} feature {feature} within {apart} of each other {place}{}{}",
                MaybeBiome(biome.as_ref()),
                MaybeHeights(*heights)
            ),
            Kind::Loot { count, item, place } => write!(f, "{count}loot {item} {place}"),
            Kind::Slime { count, region } => write!(f, "{count}slime {region}"),
            Kind::Biome {
                present,
                biome,
                place,
                sampling,
            } => {
                let no = if *present { "" } else { "no " };
                write!(f, "{no}biome {biome} {place}{sampling}")
            }
            Kind::Coverage {
                biome,
                percent,
                place,
                sampling,
            } => write!(f, "biome {biome} covers {percent}% {place}{sampling}"),
            Kind::Spawn { place } => write!(f, "spawn {place}"),
            Kind::Height {
                min,
                max,
                place,
                step,
            } => write!(f, "height {min} to {max} {place}{}", Step(*step)),
            Kind::Flat { range, place, step } => {
                write!(f, "flat {range} {place}{}", Step(*step))
            }
            Kind::FlowerField {
                flower,
                size,
                chance,
                heights: [low, high],
                place,
                step,
            } => {
                write!(f, "flower {flower} field {size}")?;
                if *chance != 100 {
                    write!(f, " chance {chance}%")?;
                }
                write!(f, " {place}")?;
                if *low != DEFAULT_Y || *high != DEFAULT_Y {
                    write!(f, " at y {low}")?;
                    if high != low {
                        write!(f, " to {high}")?;
                    }
                }
                if *step != DEFAULT_FLOWER_STEP {
                    write!(f, " step {step}")?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for Find {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.target {
            Target::Structure(s) => write!(f, "find {s} {}", self.place)?,
            Target::Biome(b) => write!(f, "find biome {b} {}{}", self.place, self.sampling)?,
            Target::Feature {
                feature,
                biome,
                heights,
            } => write!(
                f,
                "find feature {feature} {}{}{}",
                self.place,
                MaybeBiome(biome.as_ref()),
                MaybeHeights(*heights)
            )?,
            Target::Loot(item) => write!(f, "find loot {item} {}", self.place)?,
            Target::Point => write!(f, "find point {}{}", self.place, self.sampling)?,
        }
        if self.apart != self.target.default_apart() {
            write!(f, " apart {}", self.apart)?;
        }
        Ok(())
    }
}

/// `ITEM`, then ` with ENCHANTMENT` and ` LEVEL` where they're written.
impl fmt::Display for LootItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.item)?;
        if let Some((enchantment, level)) = &self.enchantment {
            write!(f, " with {enchantment}")?;
            if let Some(level) = level {
                write!(f, " {level}")?;
            }
        }
        Ok(())
    }
}

/// ` step S` unless S is the default.
struct Step(u32);

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 != DEFAULT_STEP {
            write!(f, " step {}", self.0)?;
        }
        Ok(())
    }
}

/// A dimension's keyword in the language.
pub fn keyword(dimension: Dimension) -> &'static str {
    match dimension {
        Dimension::Overworld => "overworld",
        Dimension::Nether => "nether",
        Dimension::End => "end",
    }
}

/// The count and the space after it; nothing for the default of 1.
impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Count::AtLeast(1) => Ok(()),
            Count::AtLeast(n) => write!(f, "{n} "),
            Count::No => write!(f, "no "),
        }
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Region::Place(place) => write!(f, "{place}"),
            Region::NearStructure { anchors, place } => {
                for StructureAnchor { radius, structure } in anchors {
                    write!(f, "within {radius} of {structure} ")?;
                }
                write!(f, "{place}")
            }
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Within {
                radius,
                anchor: Anchor::Origin,
            } => write!(f, "within {radius}"),
            Place::Within { radius, anchor } => write!(f, "within {radius} of {anchor}"),
            Place::Box { min, max } => {
                write!(f, "in {},{} to {},{}", min[0], min[1], max[0], max[1])
            }
        }
    }
}

impl fmt::Display for Anchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Anchor::Spawn => write!(f, "spawn"),
            Anchor::Point([x, z]) => write!(f, "{x},{z}"),
            Anchor::Here => write!(f, "here"),
            Anchor::Origin => write!(f, "the origin"),
        }
    }
}

/// The options that differ from the defaults, each with a space before it.
impl fmt::Display for Sampling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.y != DEFAULT_Y {
            write!(f, " at y {}", self.y)?;
        }
        if self.step != DEFAULT_STEP {
            write!(f, " step {}", self.step)?;
        }
        Ok(())
    }
}
