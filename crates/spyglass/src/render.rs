//! Map images (`docs/specs/render.md`, ADR 0017): biomes on a world-aligned grid, with
//! structure, slime-chunk and spawn overlays from the existing queries. The viewer and
//! `spyglass render` both draw through here, so they make the same image.

mod flowers;
mod known;
mod palette;
mod underground;

use std::collections::BTreeMap;
use std::io;

use spyglass_biome::{BiomeId, Lookup};

pub use flowers::{FlowerCount, FlowerMap, FlowerPixel, FlowerShare, flower_colour};
pub use known::Known;
use known::{known_at, sealed::Pixels};
pub use palette::{biome_colour, display_name, feature_colour, structure_colour};
pub use underground::{
    CarverKind, CarvingMap, MAX_UNDERGROUND_SCALE, UndergroundMap, Vein, VeinPart, vein_colour,
};

use crate::{
    BiomeAt, BiomeQuery, Dimension, Error, FeatureOptions, FeatureQuery, FoundContainer,
    FoundFeature, GeneratedChunk, Halt, Heightmap, ItemQuery, Result, Session, SpawnOrigin,
    StructureQuery, StructureStart, World,
};

/// The height biomes are sampled at unless asked otherwise.
pub const DEFAULT_MAP_Y: i32 = 64;
/// The largest scale, in blocks per pixel.
pub const MAX_SCALE: u32 = 256;
/// The largest width or height, in pixels.
pub const MAX_SIDE: u32 = 16_384;
/// The most pixels in one area.
pub const MAX_PIXELS: u64 = 1 << 26;
/// The largest scale slime chunks are drawn at: a chunk is at least a pixel.
pub const MAX_SLIME_SCALE: u32 = 16;
/// The largest scale features (dungeons, geodes and the rest) are drawn at: each chunk they
/// could be in is placed, at about 30 ms a chunk (`docs/specs/render.md#layers`).
pub const MAX_FEATURE_SCALE: u32 = 2;
/// How many pixels a marker reaches from its centre. An area includes the features whose
/// centre is within this of it.
pub const MARKER_REACH: u32 = 5;

/// Refuses `area` if its scale is past `max`, the largest `what` (`"loot is"`) is drawn at.
fn check_layer_scale(area: &MapArea, max: u32, what: &str) -> Result<()> {
    if area.scale > max {
        return Err(invalid(format!(
            "{what} drawn at scales up to {max}, not {}",
            area.scale
        )));
    }
    Ok(())
}

/// The chunks `area` covers, inclusive.
fn area_chunks(area: &MapArea) -> ([i32; 2], [i32; 2]) {
    let end = area.end();
    let min = area.min.map(|m| m >> 4);
    let max = [0, 1].map(|d| saturate((end[d] - 1) >> 4));
    (min, max)
}

/// The chunks a marker reaching `area` can be in, inclusive.
fn reach_chunks(area: &MapArea) -> ([i32; 2], [i32; 2]) {
    let [[x0, x1], [z0, z1]] = area.reach_blocks();
    (
        [saturate(x0 >> 4), saturate(z0 >> 4)],
        [saturate(x1 >> 4), saturate(z1 >> 4)],
    )
}

const BACKGROUND: [u8; 3] = [0x20, 0x20, 0x20];
/// A column with no blocks, where heights are drawn: the void (`docs/specs/render.md#layers`).
const VOID: [u8; 3] = [0x0b, 0x0b, 0x12];
const SLIME: [u8; 3] = [0x40, 0xe0, 0x40];
const SLIME_ALPHA: u32 = 128;

/// A save's generated chunks (`docs/specs/render.md#layers`): finished, generated partway, by an
/// older version, and unreadable.
const GENERATED: [u8; 3] = [0xff, 0x30, 0xff];
const GENERATED_OLDER: [u8; 3] = [0xff, 0xa0, 0x20];
const GENERATED_UNREADABLE: [u8; 3] = [0xff, 0x20, 0x20];
/// A finished chunk's alpha, and a chunk generated partway's.
const GENERATED_ALPHA: u32 = 112;
const GENERATED_PARTIAL_ALPHA: u32 = 48;

/// How the generated-chunks layer draws a chunk the current version finished, and one it
/// generated partway: its color and alpha over the map, for a legend.
pub fn generated_colours() -> [([u8; 3], u32); 2] {
    [
        (GENERATED, GENERATED_ALPHA),
        (GENERATED, GENERATED_PARTIAL_ALPHA),
    ]
}

/// A generated chunk's alpha by the time players spent near it (`InhabitedTime`, in ticks):
/// 32, plus 16 for each doubling of the minutes, up to 224 (about 170 hours). Integers, so every
/// platform draws the same.
fn inhabited_alpha(ticks: i64) -> u32 {
    let minutes = u64::try_from(ticks / 1200).unwrap_or(0);
    (32 + 16 * (minutes + 1).ilog2()).min(224)
}
const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
/// The ring around a loot container holding the item asked for: gold.
const LOOT: [u8; 3] = [0xff, 0xc8, 0x30];

/// A rectangle of the map: which blocks, at what scale, and the height biomes are sampled at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapArea {
    /// The block `(x, z)` at the top-left pixel's corner; a multiple of `scale`.
    pub min: [i32; 2],
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// Blocks per pixel: a power of two up to [`MAX_SCALE`].
    pub scale: u32,
    /// The block height biomes are sampled at.
    pub y: i32,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidMap(message.into())
}

fn check_scale(scale: u32) -> Result<()> {
    if scale.is_power_of_two() && scale <= MAX_SCALE {
        Ok(())
    } else {
        Err(invalid(format!(
            "scale {scale} isn't a power of two from 1 to {MAX_SCALE}"
        )))
    }
}

impl MapArea {
    /// The area of `size` pixels with block `centre` in pixel `size / 2`, on the scale's grid.
    pub fn centred_on(centre: [i32; 2], size: [u32; 2], scale: u32, y: i32) -> Result<MapArea> {
        check_scale(scale)?;
        let blocks_per_pixel = i64::from(scale);
        // The corner, rounded down onto the scale's grid so the area's pixels are the
        // world-aligned ones every area at this scale shares.
        let min = |d: usize| {
            let corner = i64::from(centre[d]) - i64::from(size[d] / 2) * blocks_per_pixel;
            i32::try_from(corner.div_euclid(blocks_per_pixel) * blocks_per_pixel)
                .map_err(|_| invalid("the area goes past the edge of the world's coordinates"))
        };
        let area = MapArea {
            min: [min(0)?, min(1)?],
            size,
            scale,
            y,
        };
        area.check()?;
        Ok(area)
    }

    /// Fails unless the area is valid (`docs/specs/render.md#map-areas`).
    pub fn check(&self) -> Result<()> {
        check_scale(self.scale)?;
        let [w, h] = self.size;
        if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
            return Err(invalid(format!(
                "{w} × {h} pixels: each side must be 1 to {MAX_SIDE}"
            )));
        }
        if u64::from(w) * u64::from(h) > MAX_PIXELS {
            return Err(invalid(format!(
                "{w} × {h} pixels is more than {MAX_PIXELS}"
            )));
        }
        let blocks_per_pixel = i64::from(self.scale);
        for d in 0..2 {
            if i64::from(self.min[d]) % blocks_per_pixel != 0 {
                return Err(invalid(format!(
                    "the corner {:?} isn't a multiple of the scale {blocks_per_pixel}",
                    self.min
                )));
            }
        }
        if self.end().iter().any(|&e| e - 1 > i64::from(i32::MAX)) {
            return Err(invalid(
                "the area goes past the edge of the world's coordinates",
            ));
        }
        Ok(())
    }

    /// The block just past the area, per axis.
    fn end(&self) -> [i64; 2] {
        [0, 1].map(|d| i64::from(self.min[d]) + i64::from(self.size[d]) * i64::from(self.scale))
    }

    /// The block at pixel `(i, j)`'s corner, which its biome is sampled at.
    pub fn block(&self, [i, j]: [u32; 2]) -> [i32; 2] {
        let blocks_per_pixel = i64::from(self.scale);
        [
            (i64::from(self.min[0]) + i64::from(i) * blocks_per_pixel) as i32,
            (i64::from(self.min[1]) + i64::from(j) * blocks_per_pixel) as i32,
        ]
    }

    /// The pixel containing block `(x, z)`, which may be outside the area.
    pub fn pixel(&self, [x, z]: [i32; 2]) -> [i64; 2] {
        let blocks_per_pixel = i64::from(self.scale);
        [
            (i64::from(x) - i64::from(self.min[0])).div_euclid(blocks_per_pixel),
            (i64::from(z) - i64::from(self.min[1])).div_euclid(blocks_per_pixel),
        ]
    }

    /// Whether a marker centred on block `(x, z)` is drawn in this area.
    fn reaches(&self, block: [i32; 2]) -> bool {
        let reach = i64::from(MARKER_REACH);
        let [px, pz] = self.pixel(block);
        (-reach..i64::from(self.size[0]) + reach).contains(&px)
            && (-reach..i64::from(self.size[1]) + reach).contains(&pz)
    }

    /// The blocks within marker reach of the area, inclusive, per axis.
    fn reach_blocks(&self) -> [[i64; 2]; 2] {
        let margin = i64::from(MARKER_REACH) * i64::from(self.scale);
        let end = self.end();
        [0, 1].map(|d| [i64::from(self.min[d]) - margin, end[d] - 1 + margin])
    }
}

/// What to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layers {
    /// Biomes; otherwise a flat background.
    pub biomes: bool,
    /// Show tied cells as a checker of their candidates.
    pub ties: bool,
    /// Biomes to keep bright; every other one is dimmed. Empty: nothing is dimmed.
    pub highlight: Vec<BiomeQuery>,
    /// Structures to mark, by id or tag.
    pub structures: Vec<StructureQuery>,
    /// Features to mark, at scales up to [`MAX_FEATURE_SCALE`]: their certain and likely
    /// answers.
    pub features: Vec<FeatureQuery>,
    /// An item whose containers to ring, at scales up to [`MAX_FEATURE_SCALE`]: those holding
    /// it, and candidates that might ([`Session::containers_holding`]).
    pub loot: Option<ItemQuery>,
    /// Slime chunks, at scales up to [`MAX_SLIME_SCALE`].
    pub slime_chunks: bool,
    /// The chunks the session's save has generated ([`Session::with_save`]), at scales up to
    /// [`MAX_SLIME_SCALE`]: an error for a session without a save.
    pub generated: bool,
    /// Shade [`generated`](Self::generated) chunks by the time players spent near them
    /// (`InhabitedTime`), instead of by whether they're finished.
    pub inhabited: bool,
    /// The world spawn's origin.
    pub spawn: bool,
    /// Decide structure starts with the seed's terrain, as confirmed locate does, so markers
    /// are candidates only behind ties and platform-dependent results.
    pub confirm: bool,
    /// Shade the map by terrain height, lit from the north-west; with biomes off, the base is
    /// grey by height. Each pixel needs its column's height, which is slow
    /// ([`Session::height_map`]).
    pub relief: bool,
    /// Sample biomes at the surface rather than at the area's `y`. Each pixel needs its
    /// column's height, which is slow ([`Session::height_map`]). Where
    /// [`World::biomes_always_at_surface`], they're drawn there whatever this says
    /// ([`Layers::surface_biomes`]).
    pub surface: bool,
    /// Ore veins at the area's `y`, in dimensions that have them. Scales up to
    /// [`MAX_UNDERGROUND_SCALE`].
    pub veins: bool,
    /// Noise caves at the area's `y`: the density graph's caves, before carvers. Scales up to
    /// [`MAX_UNDERGROUND_SCALE`].
    pub noise_caves: bool,
    /// The caves and ravines carvers cut, at the area's `y`. Scales up to
    /// [`MAX_UNDERGROUND_SCALE`].
    pub carvers: bool,
    /// The flower bone meal grows at each pixel's block, at the area's `y`: the block above
    /// the grass ([`Session::flower_map`]).
    pub flowers: bool,
    /// With [`flowers`](Self::flowers), one flower to show, by block id (e.g.
    /// `minecraft:cornflower`): blocks that can't grow it are dimmed.
    pub flower: Option<String>,
    /// Pins a front end puts on the map, drawn last, in this order.
    pub pins: Vec<Pin>,
}

/// A pin on the map: a block and a colour, for places a front end keeps, such as its user's
/// markers (`docs/specs/render.md#layers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pin {
    /// The block x and z.
    pub position: [i32; 2],
    /// Its colour, as red, green and blue.
    pub colour: [u8; 3],
}

impl Default for Layers {
    /// Biomes only.
    fn default() -> Self {
        Layers {
            biomes: true,
            ties: false,
            highlight: Vec::new(),
            structures: Vec::new(),
            features: Vec::new(),
            loot: None,
            slime_chunks: false,
            generated: false,
            inhabited: false,
            spawn: false,
            confirm: false,
            relief: false,
            surface: false,
            veins: false,
            noise_caves: false,
            carvers: false,
            flowers: false,
            flower: None,
            pins: Vec::new(),
        }
    }
}

impl Layers {
    /// Whether biomes are drawn at the surface in `world`: as [`surface`](Self::surface)
    /// asks, and always where [`World::biomes_always_at_surface`] (the End).
    pub fn surface_biomes(&self, world: &World) -> bool {
        self.biomes && (self.surface || world.biomes_always_at_surface())
    }

    /// Whether these layers need each pixel's terrain height in `world`.
    pub fn need_heights(&self, world: &World) -> bool {
        self.relief || self.surface_biomes(world)
    }

    /// Fails unless `world`'s dimension has every layer asked for
    /// (`docs/specs/render.md#dimensions`): slime chunks and the spawn are the Overworld's, a
    /// dimension with a ceiling has no terrain layers, and one without ore veins no vein layer.
    pub fn check(&self, world: &World) -> Result<()> {
        let overworld = world.dimension_kind() == Dimension::Overworld;
        let refuse = |layer: &str| {
            Err(invalid(format!(
                "{layer} aren't drawn in {}",
                world.dimension_kind().name()
            )))
        };
        if self.slime_chunks && !overworld {
            return refuse("slime chunks");
        }
        if self.spawn && !overworld {
            return refuse("spawn markers");
        }
        if self.need_heights(world) && world.has_ceiling() {
            return refuse("terrain layers (relief, surface biomes)");
        }
        if self.veins && !world.block_settings()?.has_veins() {
            return refuse("ore veins");
        }
        if let (true, Some(flower)) = (self.flowers, &self.flower) {
            world.check_flower(flower)?;
        }
        Ok(())
    }
}

/// The features an area draws, from [`Session::map_features`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapFeatures {
    /// Structure starts and candidates, in drawing order: by set id, then chunk z, then x.
    pub structures: Vec<StructureStart>,
    /// Features, certain and likely, in drawing order: by z, then x, then y, then placed
    /// feature.
    pub features: Vec<FoundFeature>,
    /// Loot containers holding [`Layers::loot`]'s item, or that might, in drawing order: by z,
    /// then x, then y.
    pub containers: Vec<FoundContainer>,
    /// Slime chunks overlapping the area, by z, then x.
    pub slime_chunks: Vec<[i32; 2]>,
    /// The save's generated chunks overlapping the area, by z, then x.
    pub generated: Vec<GeneratedChunk>,
    /// Whether [`generated`](Self::generated) is shaded by inhabited time ([`Layers::inhabited`]).
    pub inhabited: bool,
    /// The spawn's origin, if its marker reaches the area.
    pub spawn: Option<SpawnOrigin>,
    /// The pins whose marker reaches the area, in the order given.
    pub pins: Vec<Pin>,
}

impl SpawnOrigin {
    /// The block a map's spawn marker is centred on: the climate search's position, or the
    /// centre of the origin chunk when there's none.
    pub fn map_block(&self) -> [i32; 2] {
        match self.position {
            Some([x, _, z]) => [x, z],
            None => self.chunk.map(|c| c.wrapping_shl(4).wrapping_add(8)),
        }
    }
}

/// The biome under each pixel of an area, from [`Session::biome_map`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiomeMap {
    /// The world it was drawn in, so it isn't coloured with another's palette.
    world: u64,
    /// The area it covers.
    area: MapArea,
    /// Each pixel column's grid column: at scales under 4, several pixels share a quart.
    columns: Vec<u32>,
    /// Each pixel row's grid row.
    rows: Vec<u32>,
    /// How many quarts a grid row has.
    grid_width: usize,
    /// Each sampled quart's biome (a tied cell's first), x fastest.
    cells: Vec<BiomeId>,
    /// Tied cells' sets, by cell index.
    ties: BTreeMap<usize, Box<[BiomeId]>>,
    /// The height sampled, or `None` for biomes at the surface.
    sampled_at: Option<i32>,
}

impl Pixels for BiomeMap {
    type Pixel = Lookup;
    type Kind = Option<i32>;
    const EDGE: u32 = 0;

    fn world(&self) -> u64 {
        self.world
    }

    fn map_area(&self) -> &MapArea {
        &self.area
    }

    fn kind(&self) -> Option<i32> {
        self.sampled_at
    }

    fn pixel_at(&self, [i, j]: [i64; 2]) -> Lookup {
        match self.cell([i as u32, j as u32]) {
            [one] => Lookup::Unique(*one),
            tie => Lookup::Tied(tie.into()),
        }
    }
}

impl BiomeMap {
    /// The map of `lookups`, one per grid cell, x fastest: a tied cell's first biome in
    /// `cells`, and its set in `ties`.
    fn from_lookups(
        world: u64,
        area: MapArea,
        [columns, rows]: [Vec<u32>; 2],
        grid_width: usize,
        lookups: Vec<Lookup>,
        sampled_at: Option<i32>,
    ) -> BiomeMap {
        let mut ties = BTreeMap::new();
        let cells = lookups
            .into_iter()
            .enumerate()
            .map(|(i, lookup)| match lookup {
                Lookup::Unique(b) => b,
                Lookup::Tied(set) => {
                    let first = set[0];
                    ties.insert(i, set);
                    first
                }
            })
            .collect();
        BiomeMap {
            world,
            area,
            columns,
            rows,
            grid_width,
            cells,
            ties,
            sampled_at,
        }
    }

    /// The area.
    pub fn area(&self) -> &MapArea {
        &self.area
    }

    /// A pixel's candidates: one biome, or a tie.
    fn cell(&self, [i, j]: [u32; 2]) -> &[BiomeId] {
        let row = self.rows[j as usize] as usize;
        let index = row * self.grid_width + self.columns[i as usize] as usize;
        match self.ties.get(&index) {
            Some(set) => set,
            None => std::slice::from_ref(&self.cells[index]),
        }
    }

    /// The biome at a pixel, as an index into [`World::biomes`]: where the cell is tied, the
    /// first of the tie. Panics outside the area.
    pub fn biome(&self, pixel: [u32; 2]) -> usize {
        usize::from(self.cell(pixel)[0].0)
    }

    /// Every biome the game may give at a pixel, as indices into [`World::biomes`]: one, or
    /// a tie. Panics outside the area.
    pub fn candidates(&self, pixel: [u32; 2]) -> impl Iterator<Item = usize> + '_ {
        self.cell(pixel).iter().map(|b| usize::from(b.0))
    }

    /// The image of these biomes (`docs/specs/render.md#layers`): tied cells as a checker of
    /// their candidates with `ties`, and biomes not in `highlight` dimmed unless it's empty.
    pub fn colorize(&self, world: &World, ties: bool, highlight: &[BiomeQuery]) -> Result<Image> {
        if self.world != world.id {
            return Err(Error::OtherWorld("a biome map".to_string()));
        }
        let mut bright = vec![false; world.palette.len()];
        for query in highlight {
            if query.world != world.id {
                return Err(Error::OtherWorld(query.id.clone()));
            }
            for &BiomeId(b) in &query.biomes {
                bright[usize::from(b)] = true;
            }
        }
        let dim = !highlight.is_empty();
        let [w, h] = self.area.size;
        let blocks_per_pixel = i64::from(self.area.scale);
        // The checker is counted from the world's pixel grid, not the area's corner, so two
        // areas side by side draw a tie with the same pattern across their edge.
        let [first_column, first_row] = self.area.min.map(|m| i64::from(m) / blocks_per_pixel);
        let mut image = Image::filled(self.area.size, BACKGROUND);
        for j in 0..h {
            for i in 0..w {
                let candidates = self.cell([i, j]);
                let shown = if ties && candidates.len() > 1 {
                    let parity = (first_column + i64::from(i) + first_row + i64::from(j))
                        .rem_euclid(candidates.len() as i64);
                    candidates[parity as usize]
                } else {
                    candidates[0]
                };
                let mut colour = world.palette[usize::from(shown.0)];
                if dim && !candidates.iter().any(|b| bright[usize::from(b.0)]) {
                    colour = dimmed(colour);
                }
                image.set([i, j], colour);
            }
        }
        Ok(image)
    }
}

/// The terrain height at each pixel of an area, from [`Session::height_map`]: `WORLD_SURFACE_WG`
/// at the pixel's corner block, and for one pixel beyond the area's west and north edges, which
/// relief shading compares against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightMap {
    /// The world it was computed in.
    world: u64,
    /// The area it covers.
    area: MapArea,
    /// `(width + 1) × (height + 1)` heights from pixel `(−1, −1)`, x fastest.
    heights: Vec<i32>,
    /// The level's lowest y and its height, for the grey base.
    level: [i32; 2],
}

impl Pixels for HeightMap {
    type Pixel = i32;
    type Kind = ();
    const EDGE: u32 = 1;

    fn world(&self) -> u64 {
        self.world
    }

    fn map_area(&self) -> &MapArea {
        &self.area
    }

    fn kind(&self) {}

    fn pixel_at(&self, [i, j]: [i64; 2]) -> i32 {
        self.around(i, j)
    }
}

impl HeightMap {
    /// The area.
    pub fn area(&self) -> &MapArea {
        &self.area
    }

    /// The height at a pixel: one above its corner block's highest block. Panics outside the
    /// area.
    pub fn height(&self, [i, j]: [u32; 2]) -> i32 {
        assert!(
            i < self.area.size[0] && j < self.area.size[1],
            "pixel ({i}, {j}) outside the area"
        );
        self.around(i64::from(i), i64::from(j))
    }

    /// The height at pixel `(i, j)`, from −1 on each axis.
    fn around(&self, i: i64, j: i64) -> i32 {
        let width = i64::from(self.area.size[0]) + 1;
        self.heights[((j + 1) * width + i + 1) as usize]
    }

    /// The relief shade at a pixel, in units of 1/256 (`docs/specs/render.md#layers`): positive
    /// where the ground rises towards the south-east, so it faces the light.
    fn shade(&self, i: i64, j: i64) -> i32 {
        let rise = 2 * self.around(i, j) - self.around(i - 1, j) - self.around(i, j - 1);
        (rise * 32)
            .div_euclid(self.area.scale as i32)
            .clamp(-SHADE_LIMIT, SHADE_LIMIT)
    }

    /// Whether pixel `(i, j)`'s column has no blocks: its height is the level's lowest y, as an
    /// empty column's is (`docs/specs/terrain.md`). The End's void.
    fn is_void(&self, i: u32, j: u32) -> bool {
        self.height([i, j]) <= self.level[0]
    }

    /// The image of the heights alone: each pixel grey by its height above the level's bottom.
    pub fn elevation(&self) -> Image {
        let [min_y, height] = self.level;
        let mut image = Image::filled(self.area.size, BACKGROUND);
        for j in 0..self.area.size[1] {
            for i in 0..self.area.size[0] {
                let above = i64::from(self.height([i, j]) - min_y).clamp(0, i64::from(height));
                let grey = (above * 255 / i64::from(height.max(1))) as u8;
                image.set([i, j], [grey; 3]);
            }
        }
        image
    }
}

/// The largest relief shade, in units of 1/256.
const SHADE_LIMIT: i32 = 128;

/// `colour` shaded by `shade`, in units of 1/256: towards white when positive, towards black
/// when negative.
fn shaded(colour: [u8; 3], shade: i32) -> [u8; 3] {
    colour.map(|c| {
        let c = i32::from(c);
        let out = if shade >= 0 {
            c + (255 - c) * shade / 256
        } else {
            c * (256 + shade) / 256
        };
        out as u8
    })
}

/// A non-highlighted colour: towards its grey, and darker.
fn dimmed([r, g, b]: [u8; 3]) -> [u8; 3] {
    let grey = (77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b)) / 256;
    [r, g, b].map(|c| ((u32::from(c) + 3 * grey) / 8) as u8)
}

/// An 8-bit RGBA image, rows top to bottom, always opaque.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    /// Width and height in pixels.
    size: [u32; 2],
    /// Four bytes a pixel, rows top to bottom.
    rgba: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Image {
    fn filled(size: [u32; 2], [r, g, b]: [u8; 3]) -> Image {
        let pixels = size[0] as usize * size[1] as usize;
        Image {
            size,
            rgba: [r, g, b, 0xff].repeat(pixels),
        }
    }

    /// Width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The pixels, four bytes each.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// One pixel's colour. Panics outside the image.
    pub fn pixel(&self, [i, j]: [u32; 2]) -> [u8; 3] {
        let at = self.index(i, j);
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    fn index(&self, i: u32, j: u32) -> usize {
        assert!(
            i < self.size[0] && j < self.size[1],
            "pixel ({i}, {j}) outside the image"
        );
        (j as usize * self.size[0] as usize + i as usize) * 4
    }

    fn set(&mut self, [i, j]: [u32; 2], [r, g, b]: [u8; 3]) {
        let at = self.index(i, j);
        self.rgba[at..at + 3].copy_from_slice(&[r, g, b]);
    }

    /// The pixel, if `(x, y)` is inside the image.
    fn inside(&self, [x, y]: [i64; 2]) -> Option<[u32; 2]> {
        let fits = |v: i64, n: u32| (0..i64::from(n)).contains(&v);
        (fits(x, self.size[0]) && fits(y, self.size[1])).then_some([x as u32, y as u32])
    }

    /// Sets each pixel `(dx, dy)` from `centre` that `shape` gives a colour for, clipped.
    fn stamp(&mut self, centre: [i64; 2], reach: i64, shape: impl Fn(i64, i64) -> Option<[u8; 3]>) {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if let (Some(colour), Some(pixel)) =
                    (shape(dx, dy), self.inside([centre[0] + dx, centre[1] + dy]))
                {
                    self.set(pixel, colour);
                }
            }
        }
    }

    /// Blends `colour` at `alpha` over one pixel (`docs/specs/render.md#colours`).
    fn blend(&mut self, pixel: [u32; 2], colour: [u8; 3], alpha: u32) {
        let below = self.pixel(pixel);
        let mixed = [0, 1, 2].map(|c| {
            ((u32::from(colour[c]) * alpha + u32::from(below[c]) * (255 - alpha) + 127) / 255) as u8
        });
        self.set(pixel, mixed);
    }

    /// Blends `colour` at `alpha` over pixels `min..=max`, clipped.
    fn blend_rect(&mut self, min: [i64; 2], max: [i64; 2], colour: [u8; 3], alpha: u32) {
        let clip = |v: i64, n: u32| v.clamp(0, i64::from(n) - 1) as u32;
        if max[0] < 0
            || max[1] < 0
            || min[0] >= i64::from(self.size[0])
            || min[1] >= i64::from(self.size[1])
        {
            return;
        }
        for j in clip(min[1], self.size[1])..=clip(max[1], self.size[1]) {
            for i in clip(min[0], self.size[0])..=clip(max[0], self.size[0]) {
                self.blend([i, j], colour, alpha);
            }
        }
    }

    /// Shades the image of `heights`' area by its relief (`docs/specs/render.md#layers`). The
    /// image must be the area's size.
    pub fn shade(&mut self, heights: &HeightMap) {
        assert_eq!(self.size, heights.area.size, "an image of the area");
        for j in 0..self.size[1] {
            for i in 0..self.size[0] {
                let shade = heights.shade(i64::from(i), i64::from(j));
                self.set([i, j], shaded(self.pixel([i, j]), shade));
            }
        }
    }

    /// Draws the columns of `heights`' area that have no blocks as the void, so islands stand out
    /// from the space around them (`docs/specs/render.md#layers`). The image must be the area's
    /// size.
    pub fn mark_void(&mut self, heights: &HeightMap) {
        assert_eq!(self.size, heights.area.size, "an image of the area");
        for j in 0..self.size[1] {
            for i in 0..self.size[0] {
                if heights.is_void(i, j) {
                    self.set([i, j], VOID);
                }
            }
        }
    }

    /// Writes the image as an 8-bit RGB PNG with no ancillary chunks.
    pub fn write_png(&self, out: impl io::Write) -> io::Result<()> {
        let mut encoder = png::Encoder::new(out, self.size[0], self.size[1]);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let (pixels, _) = self.rgba.as_chunks::<4>();
        let rgb: Vec<u8> = pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer.write_image_data(&rgb).map_err(io::Error::other)?;
        writer.finish().map_err(io::Error::other)
    }
}

/// A structure marker: a 9 × 9 square with a black border, hollow for a candidate.
fn structure_marker(colour: [u8; 3], certain: bool) -> impl Fn(i64, i64) -> Option<[u8; 3]> {
    move |dx, dy| match dx.abs().max(dy.abs()) {
        4 => Some(BLACK),
        2 | 3 => Some(colour),
        _ if certain => Some(colour),
        _ => None,
    }
}

/// A feature marker: a diamond 9 pixels across with a black border, hollow for a candidate.
fn feature_marker(colour: [u8; 3], certain: bool) -> impl Fn(i64, i64) -> Option<[u8; 3]> {
    move |dx, dy| match dx.abs() + dy.abs() {
        4 => Some(BLACK),
        2 | 3 => Some(colour),
        0 | 1 if certain => Some(colour),
        _ => None,
    }
}

/// A loot ring: gold from radius 3 to 4 inside a black one out to 5, dotted for a candidate,
/// so a dungeon's diamond shows through it.
fn loot_marker(certain: bool) -> impl Fn(i64, i64) -> Option<[u8; 3]> {
    move |dx, dy| match dx * dx + dy * dy {
        9..=16 if certain || (dx + dy).rem_euclid(3) != 0 => Some(LOOT),
        9..=16 => Some(BLACK),
        17..=25 => Some(BLACK),
        _ => None,
    }
}

/// The spawn marker: a white cross over a wider black one.
fn spawn_marker(dx: i64, dy: i64) -> Option<[u8; 3]> {
    let (ax, ay) = (dx.abs(), dy.abs());
    if (ax == 0 && ay <= 4) || (ay == 0 && ax <= 4) {
        Some(WHITE)
    } else if (ax <= 1 && ay <= 5) || (ay <= 1 && ax <= 5) {
        Some(BLACK)
    } else {
        None
    }
}

/// A pin: a disc of radius 3 in its colour, ringed in black out to radius √20.
fn pin_marker(colour: [u8; 3]) -> impl Fn(i64, i64) -> Option<[u8; 3]> {
    move |dx, dy| match dx * dx + dy * dy {
        0..=9 => Some(colour),
        10..=20 => Some(BLACK),
        _ => None,
    }
}

/// The runs of `coordinates` (ascending) in one chunk along their axis, as indices: the bands
/// of rows a halting map call computes one at a time.
fn chunk_bands(coordinates: &[i32]) -> Vec<std::ops::Range<usize>> {
    let mut bands = Vec::new();
    let mut first = 0;
    for i in 1..=coordinates.len() {
        if i == coordinates.len() || coordinates[i] >> 4 != coordinates[first] >> 4 {
            bands.push(first..i);
            first = i;
        }
    }
    bands
}

/// The pixels of `band`'s rows that `missing(column, row)` says are still to compute, as runs a
/// lower crate fills a grid at a time: rows lacking the same columns go together, each run's
/// columns and rows ascending. With nothing known, the band's every column and row, one run.
fn missing_runs(
    band: std::ops::Range<usize>,
    width: usize,
    missing: impl Fn(usize, usize) -> bool,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut runs: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    for j in band {
        let columns: Vec<usize> = (0..width).filter(|&i| missing(i, j)).collect();
        if columns.is_empty() {
            continue;
        }
        match runs.iter_mut().find(|(c, _)| *c == columns) {
            Some((_, rows)) => rows.push(j),
            None => runs.push((columns, vec![j])),
        }
    }
    runs
}

/// The values of `of` at the indices `at`.
fn pick(at: &[usize], of: &[i32]) -> Vec<i32> {
    at.iter().map(|&k| of[k]).collect()
}

/// `i64` to `i32`, saturating.
fn saturate(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl Session<'_> {
    /// The biome under each pixel of `area` (`docs/specs/render.md#biomes`).
    pub fn biome_map(&self, area: &MapArea) -> Result<BiomeMap> {
        self.biome_map_halting(area, None, Halt::NEVER)
    }

    /// [`biome_map`](Self::biome_map), looking up only the pixels `known` lacks
    /// (`docs/specs/render.md#reuse-across-scales`): it must be for `area`, from biome maps
    /// sampled at its height.
    pub fn biome_map_with(&self, area: &MapArea, known: &Known<BiomeMap>) -> Result<BiomeMap> {
        self.biome_map_halting(area, Some(known), Halt::NEVER)
    }

    /// [`biome_map_with`](Self::biome_map_with), checking `halt` before the first lookup: a
    /// tile takes well under a tenth of a second, so it isn't checked again (ADR 0078).
    pub(crate) fn biome_map_halting(
        &self,
        area: &MapArea,
        known: Option<&Known<BiomeMap>>,
        halt: Halt<'_>,
    ) -> Result<BiomeMap> {
        area.check()?;
        if let Some(known) = known {
            known.check_for(self.world.id, area, Some(area.y))?;
        }
        // Each pixel samples the quart holding its corner block. The corner is a multiple of
        // the scale, so a grid of quarts `step` apart from it is aligned to the world: every
        // area samples the same quarts at the same blocks, and tiles drawn apart meet without
        // a seam. At scales under 4 a quart spans several pixels, which share its sample.
        let blocks_per_pixel = i64::from(area.scale);
        let step = (area.scale / 4).max(1);
        let origin = area.min.map(|m| m >> 2);
        // Each pixel's sample quart, as a grid index along one axis.
        let axis = |d: usize| -> Vec<u32> {
            (0..area.size[d])
                .map(|i| {
                    let block = i64::from(area.min[d]) + i64::from(i) * blocks_per_pixel;
                    (((block >> 2) - i64::from(origin[d])) / i64::from(step)) as u32
                })
                .collect()
        };
        let (columns, rows) = (axis(0), axis(1));
        let grid = [columns[columns.len() - 1] + 1, rows[rows.len() - 1] + 1];
        let width = grid[0] as usize;
        // A cell is known if any pixel sampling it is.
        let mut cells: Vec<Option<Lookup>> = vec![None; width * grid[1] as usize];
        if known.is_some() {
            for (j, &row) in rows.iter().enumerate() {
                for (i, &column) in columns.iter().enumerate() {
                    if let Some(lookup) = known_at(known, [i as u32, j as u32]) {
                        cells[row as usize * width + column as usize]
                            .get_or_insert_with(|| lookup.clone());
                    }
                }
            }
        }
        let qy = area.y >> 2;
        let step = step as i32;
        let mut checked = false;
        let mut lookups = Vec::with_capacity(cells.len());
        for (index, cell) in cells.into_iter().enumerate() {
            let lookup = match cell {
                Some(lookup) => lookup,
                None => {
                    if !checked {
                        halt.check()?;
                        checked = true;
                    }
                    let (x, z) = ((index % width) as i32, (index / width) as i32);
                    let qx = origin[0].wrapping_add(step.wrapping_mul(x));
                    let qz = origin[1].wrapping_add(step.wrapping_mul(z));
                    self.biomes.biome_at(qx, qy, qz)
                }
            };
            lookups.push(lookup);
        }
        Ok(BiomeMap::from_lookups(
            self.world.id,
            *area,
            [columns, rows],
            width,
            lookups,
            Some(area.y),
        ))
    }

    /// The terrain height at each pixel of `area`, and one pixel beyond its west and north
    /// edges (`docs/specs/render.md#heights`). Binds the seed's terrain. Slow at every scale,
    /// and slower as pixels spread out, until each is in a chunk of its own.
    pub fn height_map(&self, area: &MapArea) -> Result<HeightMap> {
        self.height_map_halting(area, None, Halt::NEVER)
    }

    /// [`height_map`](Self::height_map), computing only the heights `known` lacks, the edge
    /// row's included (`docs/specs/render.md#reuse-across-scales`): it must be for `area`.
    pub fn height_map_with(&self, area: &MapArea, known: &Known<HeightMap>) -> Result<HeightMap> {
        self.height_map_halting(area, Some(known), Halt::NEVER)
    }

    /// [`height_map_with`](Self::height_map_with), checking `halt` before each band of rows
    /// with a height to compute, the rows in one row of chunks. The terrain samples each
    /// chunk's columns together, whatever else it's asked for, so a band at a time, and only
    /// the columns missing, give the same heights (ADR 0078).
    pub(crate) fn height_map_halting(
        &self,
        area: &MapArea,
        known: Option<&Known<HeightMap>>,
        halt: Halt<'_>,
    ) -> Result<HeightMap> {
        area.check()?;
        if let Some(known) = known {
            known.check_for(self.world.id, area, ())?;
        }
        let blocks_per_pixel = i64::from(area.scale);
        // From one pixel before the area, which saturates at the edge of the coordinates: the
        // relief shade compares each pixel with its west and north neighbours, so a tile's
        // edge is shaded as the tile beside it would shade it.
        let axis = |d: usize| -> Vec<i32> {
            (-1..i64::from(area.size[d]))
                .map(|i| saturate(i64::from(area.min[d]) + i * blocks_per_pixel))
                .collect()
        };
        let (xs, zs) = (axis(0), axis(1));
        let width = xs.len();
        let mut heights: Vec<Option<i32>> = vec![None; width * zs.len()];
        if let Some(known) = known {
            for (j, row) in heights.chunks_mut(width).enumerate() {
                for (i, height) in row.iter_mut().enumerate() {
                    *height = known.get([i as i64 - 1, j as i64 - 1]).copied();
                }
            }
        }
        let terrain = self.terrain();
        for band in chunk_bands(&zs) {
            let runs = missing_runs(band, width, |i, j| heights[j * width + i].is_none());
            if runs.is_empty() {
                continue;
            }
            halt.check()?;
            for (columns, rows) in runs {
                let found = terrain.base_heights_on(
                    &pick(&columns, &xs),
                    &pick(&rows, &zs),
                    Heightmap::WorldSurfaceWg,
                );
                for (b, &j) in rows.iter().enumerate() {
                    for (a, &i) in columns.iter().enumerate() {
                        heights[j * width + i] = Some(found[b * columns.len() + a]);
                    }
                }
            }
        }
        let level = self.world.sets.heights();
        Ok(HeightMap {
            world: self.world.id,
            area: *area,
            heights: heights
                .into_iter()
                .map(|h| h.expect("every height computed"))
                .collect(),
            level: [level.level_min_y, level.level_height],
        })
    }

    /// The biome under each pixel of `heights`' area at the surface: the quart containing the
    /// pixel's corner block at its height, kept below the top of the level
    /// (`docs/specs/render.md#biomes`).
    pub fn surface_biome_map(&self, heights: &HeightMap) -> Result<BiomeMap> {
        self.surface_biome_map_halting(heights, None, Halt::NEVER)
    }

    /// [`surface_biome_map`](Self::surface_biome_map), looking up only the pixels `known`
    /// lacks (`docs/specs/render.md#reuse-across-scales`): it must be for `heights`' area,
    /// from surface biome maps.
    pub fn surface_biome_map_with(
        &self,
        heights: &HeightMap,
        known: &Known<BiomeMap>,
    ) -> Result<BiomeMap> {
        self.surface_biome_map_halting(heights, Some(known), Halt::NEVER)
    }

    /// [`surface_biome_map_with`](Self::surface_biome_map_with), checking `halt` before each
    /// row with a pixel to look up.
    pub(crate) fn surface_biome_map_halting(
        &self,
        heights: &HeightMap,
        known: Option<&Known<BiomeMap>>,
        halt: Halt<'_>,
    ) -> Result<BiomeMap> {
        if heights.world != self.world.id {
            return Err(Error::OtherWorld("a height map".to_string()));
        }
        let area = heights.area;
        if let Some(known) = known {
            known.check_for(self.world.id, &area, None)?;
        }
        let top = self.level_top();
        let [w, h] = area.size;
        let mut lookups = Vec::with_capacity(w as usize * h as usize);
        for j in 0..h {
            let mut checked = false;
            for i in 0..w {
                let lookup = match known_at(known, [i, j]) {
                    Some(lookup) => lookup.clone(),
                    None => {
                        if !checked {
                            halt.check()?;
                            checked = true;
                        }
                        let [x, z] = area.block([i, j]);
                        let y = heights.height([i, j]).min(top);
                        self.biomes.biome_at(x >> 2, y >> 2, z >> 2)
                    }
                };
                lookups.push(lookup);
            }
        }
        Ok(BiomeMap::from_lookups(
            self.world.id,
            area,
            [(0..w).collect(), (0..h).collect()],
            w as usize,
            lookups,
            None,
        ))
    }

    /// The level's top block's y.
    pub(crate) fn level_top(&self) -> i32 {
        let level = self.world.sets.heights();
        level
            .level_min_y
            .wrapping_add(level.level_height)
            .wrapping_sub(1)
    }

    /// The biome at the surface of column `(x, z)`, as a [surface biome
    /// map](Self::surface_biome_map) samples it: at the column's `WORLD_SURFACE_WG` height,
    /// kept below the top of the level. Binds the seed's terrain.
    pub fn surface_biome_at(&self, [x, z]: [i32; 2]) -> BiomeAt {
        let y = self
            .height_at([x, z], Heightmap::WorldSurfaceWg)
            .min(self.level_top());
        self.biome_at([x, y, z])
    }

    /// The structure starts, features, slime chunks, spawn and pins that `area` draws with
    /// `layers` (`docs/specs/render.md#layers`): structures, features, the spawn and pins whose
    /// marker reaches the area, and slime chunks that overlap it. Features place every chunk
    /// their markers could come from, which takes a while ([`Session::features_in`]).
    pub fn map_features(&self, area: &MapArea, layers: &Layers) -> Result<MapFeatures> {
        self.map_features_halting(area, layers, Halt::NEVER)
    }

    /// [`map_features`](Self::map_features), checking `halt` between structure starts and
    /// between chunks placed.
    pub(crate) fn map_features_halting(
        &self,
        area: &MapArea,
        layers: &Layers,
        halt: Halt<'_>,
    ) -> Result<MapFeatures> {
        area.check()?;
        layers.check(self.world)?;
        halt.check()?;
        let mut features = MapFeatures::default();
        if !layers.structures.is_empty() {
            features.structures =
                self.map_structures(area, &layers.structures, layers.confirm, halt)?;
        }
        if !layers.features.is_empty() {
            features.features = self.map_feature_layer(area, &layers.features, halt)?;
        }
        if let Some(query) = &layers.loot {
            features.containers = self.map_containers(area, query, halt)?;
        }
        if layers.slime_chunks {
            check_layer_scale(area, MAX_SLIME_SCALE, "slime chunks are")?;
            let (min, max) = area_chunks(area);
            features.slime_chunks = self.slime_chunks(min, max);
        }
        if layers.generated {
            check_layer_scale(area, MAX_SLIME_SCALE, "generated chunks are")?;
            let save = self
                .save()
                .ok_or_else(|| invalid("generated chunks are a save's: open one".to_string()))?;
            let (min, max) = area_chunks(area);
            features.generated = save.generated_in(min, max);
            features.inhabited = layers.inhabited;
        }
        if layers.spawn {
            let origin = self.spawn_origin();
            if area.reaches(origin.map_block()) {
                features.spawn = Some(origin);
            }
        }
        features.pins = layers
            .pins
            .iter()
            .filter(|p| area.reaches(p.position))
            .copied()
            .collect();
        Ok(features)
    }

    /// The structure starts `queries` find whose marker reaches `area`, by set, then by chunk.
    fn map_structures(
        &self,
        area: &MapArea,
        queries: &[StructureQuery],
        confirm: bool,
        halt: Halt<'_>,
    ) -> Result<Vec<StructureStart>> {
        let mut targets = Vec::new();
        for query in queries {
            self.check_world(query.world, &query.argument)?;
            for &target in &query.targets {
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
        }
        // Markers reach past the area, so starts are looked for in the blocks within reach
        // of it, then kept if their marker reaches it: a marker cut by a tile's edge is drawn
        // in both tiles.
        let [[x0, x1], [z0, z1]] = area.reach_blocks();
        let mut starts = self.starts_by_set_halting(
            &targets,
            |offset| {
                // The chunks whose position, chunk·16 + offset, is in reach.
                let chunk =
                    |block: i64, offset: i32| saturate((block - i64::from(offset)).div_euclid(16));
                (
                    [chunk(x0, offset[0]), chunk(z0, offset[2])],
                    [chunk(x1, offset[0]), chunk(z1, offset[2])],
                )
            },
            confirm,
            halt,
        )?;
        starts.retain(|s| area.reaches([s.position[0], s.position[2]]));
        starts.sort_by(|a, b| {
            (&a.set, a.chunk[1], a.chunk[0]).cmp(&(&b.set, b.chunk[1], b.chunk[0]))
        });
        Ok(starts)
    }

    /// The features `queries` find whose marker reaches `area`, each once, by position.
    fn map_feature_layer(
        &self,
        area: &MapArea,
        queries: &[FeatureQuery],
        halt: Halt<'_>,
    ) -> Result<Vec<FoundFeature>> {
        check_layer_scale(area, MAX_FEATURE_SCALE, "features are")?;
        let (min, max) = reach_chunks(area);
        let mut found_all: Vec<FoundFeature> = Vec::new();
        for query in queries {
            for found in
                self.features_in_halting(query, min, max, FeatureOptions::default(), halt)?
            {
                if area.reaches([found.position[0], found.position[2]])
                    && !found_all.contains(&found)
                {
                    found_all.push(found);
                }
            }
        }
        found_all.sort_by(|a, b| {
            let key = |f: &FoundFeature| (f.position[2], f.position[0], f.position[1]);
            key(a).cmp(&key(b)).then_with(|| a.feature.cmp(&b.feature))
        });
        Ok(found_all)
    }

    /// The containers holding `query`'s items whose marker reaches `area`, by position, one per
    /// position and certainty.
    fn map_containers(
        &self,
        area: &MapArea,
        query: &ItemQuery,
        halt: Halt<'_>,
    ) -> Result<Vec<FoundContainer>> {
        check_layer_scale(area, MAX_FEATURE_SCALE, "loot is")?;
        let (min, max) = reach_chunks(area);
        let mut found = self.containers_holding_halting(query, min, max, halt)?;
        found.retain(|c| area.reaches([c.position[0], c.position[2]]));
        found.sort_by_key(|c| (c.position[2], c.position[0], c.position[1]));
        found.dedup_by(|a, b| {
            a.position == b.position && a.contents_certain() == b.contents_certain()
        });
        Ok(found)
    }

    /// `area` drawn with `layers` (`docs/specs/render.md`). With an underground layer on,
    /// [`Session::underground_map`] carves each chunk again: front ends that change the height
    /// can keep a [`CarvingMap`] and draw the steps themselves.
    pub fn render(&self, area: &MapArea, layers: &Layers) -> Result<Image> {
        let features = self.map_features(area, layers)?;
        self.render_with(area, layers, &features)
    }

    /// [`render`](Self::render) with `features` already found for the same area and layers
    /// ([`Session::map_features`]), for a front end that lists them too.
    pub fn render_with(
        &self,
        area: &MapArea,
        layers: &Layers,
        features: &MapFeatures,
    ) -> Result<Image> {
        area.check()?;
        layers.check(self.world)?;
        let heights = if layers.need_heights(self.world) {
            Some(self.height_map(area)?)
        } else {
            None
        };
        let mut image = match &heights {
            Some(heights) if layers.surface_biomes(self.world) => self
                .surface_biome_map(heights)?
                .colorize(self.world, layers.ties, &layers.highlight)?,
            _ if layers.biomes => {
                self.biome_map(area)?
                    .colorize(self.world, layers.ties, &layers.highlight)?
            }
            Some(heights) => heights.elevation(),
            None if layers.need_underground() || layers.flowers => {
                Image::underground_background(area.size)
            }
            None => Image::background(area.size),
        };
        if let (Some(heights), true) = (&heights, layers.relief) {
            image.shade(heights);
        }
        if let Some(heights) = &heights {
            image.mark_void(heights);
        }
        if layers.need_underground() {
            image.draw_underground(&self.underground_map(area, layers, None)?, layers);
        }
        if layers.flowers {
            image.draw_flowers(&self.flower_map(area)?, layers.flower.as_deref());
        }
        image.draw_features(area, features);
        Ok(image)
    }
}

impl Image {
    /// The background drawn when the biome layer is off.
    pub fn background(size: [u32; 2]) -> Image {
        Image::filled(size, BACKGROUND)
    }

    /// The background drawn when the biome layer and relief are off but an underground layer
    /// is on: a mid grey the layers' tints show on.
    pub fn underground_background(size: [u32; 2]) -> Image {
        Image::filled(size, underground::UNDERGROUND_BACKGROUND)
    }

    /// Draws `features` over the image of `area`, which must be the image's size: generated
    /// chunks, then slime chunks, then structure markers, then feature markers, then loot rings, then the spawn, then pins. [`Session::render`] is
    /// [`BiomeMap::colorize`] (or [`background`](Self::background)), then this, with
    /// [`Session::map_features`]; front ends that cache biome maps can do the steps
    /// themselves, and leave out features they draw another way.
    pub fn draw_features(&mut self, area: &MapArea, features: &MapFeatures) {
        assert_eq!(self.size, area.size, "an image of the area");
        for chunk in &features.generated {
            let [x, z] = chunk.chunk;
            let min = area.pixel([x.wrapping_shl(4), z.wrapping_shl(4)]);
            let max = area.pixel([
                x.wrapping_shl(4).wrapping_add(15),
                z.wrapping_shl(4).wrapping_add(15),
            ]);
            let colour = match chunk {
                c if !c.readable => GENERATED_UNREADABLE,
                c if c.older => GENERATED_OLDER,
                _ => GENERATED,
            };
            let alpha = match chunk.inhabited_time {
                Some(ticks) if features.inhabited && chunk.readable => inhabited_alpha(ticks),
                _ if chunk.full || !chunk.readable => GENERATED_ALPHA,
                _ => GENERATED_PARTIAL_ALPHA,
            };
            self.blend_rect(min, max, colour, alpha);
        }
        for &[x, z] in &features.slime_chunks {
            let min = area.pixel([x.wrapping_shl(4), z.wrapping_shl(4)]);
            let max = area.pixel([
                x.wrapping_shl(4).wrapping_add(15),
                z.wrapping_shl(4).wrapping_add(15),
            ]);
            self.blend_rect(min, max, SLIME, SLIME_ALPHA);
        }
        for start in &features.structures {
            let centre = area.pixel([start.position[0], start.position[2]]);
            let marker = structure_marker(structure_colour(&start.set), start.certain);
            self.stamp(centre, 4, marker);
        }
        for found in &features.features {
            let centre = area.pixel([found.position[0], found.position[2]]);
            self.stamp(
                centre,
                4,
                feature_marker(feature_colour(&found.feature), found.certain),
            );
        }
        for container in &features.containers {
            let centre = area.pixel([container.position[0], container.position[2]]);
            self.stamp(centre, 5, loot_marker(container.contents_certain()));
        }
        if let Some(origin) = &features.spawn {
            self.stamp(area.pixel(origin.map_block()), 5, spawn_marker);
        }
        for pin in &features.pins {
            self.stamp(area.pixel(pin.position), 4, pin_marker(pin.colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inhabited_time_shades_by_doublings_of_minutes() {
        let minutes = |m: i64| inhabited_alpha(m * 1200);
        assert_eq!(inhabited_alpha(0), 32);
        assert_eq!(inhabited_alpha(-5), 32);
        assert_eq!(minutes(1), 48);
        assert_eq!(minutes(60), 112);
        assert_eq!(minutes(600), 176);
        assert_eq!(minutes(10_000), 224);
        assert_eq!(inhabited_alpha(i64::MAX), 224);
    }

    #[test]
    fn areas_are_checked() {
        let area = |min, size, scale| MapArea {
            min,
            size,
            scale,
            y: 64,
        };
        assert!(area([0, 0], [256, 256], 4).check().is_ok());
        assert!(area([-256, 512], [1, 1], 256).check().is_ok());
        assert!(area([0, 0], [256, 256], 3).check().is_err());
        assert!(area([0, 0], [256, 256], 512).check().is_err());
        assert!(area([2, 0], [256, 256], 4).check().is_err());
        assert!(area([0, 0], [0, 256], 1).check().is_err());
        assert!(area([0, 0], [MAX_SIDE + 1, 1], 1).check().is_err());
        assert!(area([0, 0], [MAX_SIDE, MAX_SIDE], 1).check().is_err());
        assert!(area([i32::MAX - 255, 0], [256, 1], 1).check().is_ok());
        assert!(area([i32::MAX - 255, 0], [257, 1], 1).check().is_err());
    }

    #[test]
    fn centred_areas_put_the_centre_in_the_middle_pixel() {
        for (centre, size, scale) in [
            ([0, 0], [256, 256], 4),
            ([-1, 7], [101, 3], 16),
            ([1000, -1000], [1, 1], 256),
        ] {
            let area = MapArea::centred_on(centre, size, scale, 64).unwrap();
            assert_eq!(
                area.pixel(centre),
                size.map(|s| i64::from(s / 2)),
                "{area:?}"
            );
            assert!(area.check().is_ok());
        }
        assert!(MapArea::centred_on([i32::MIN, 0], [256, 256], 256, 64).is_err());
    }

    #[test]
    fn pixels_and_blocks_round_trip() {
        let area = MapArea {
            min: [-64, 32],
            size: [10, 10],
            scale: 16,
            y: 64,
        };
        assert_eq!(area.block([0, 0]), [-64, 32]);
        assert_eq!(area.block([3, 1]), [-16, 48]);
        assert_eq!(area.pixel([-16, 48]), [3, 1]);
        assert_eq!(area.pixel([-1, 47]), [3, 0]);
        assert_eq!(area.pixel([-65, 32]), [-1, 0]);
    }

    #[test]
    fn dimming_and_blending_are_integer() {
        assert_eq!(dimmed([255, 255, 255]), [127, 127, 127]);
        assert_eq!(dimmed([0, 0, 0]), [0, 0, 0]);
        let mut image = Image::filled([2, 1], [0, 0, 0]);
        image.blend_rect([0, 0], [0, 0], [255, 255, 255], 128);
        assert_eq!(image.pixel([0, 0]), [128, 128, 128]);
        assert_eq!(image.pixel([1, 0]), [0, 0, 0]);
        // Entirely outside: nothing changes.
        image.blend_rect([5, 0], [9, 0], [255, 255, 255], 255);
        image.blend_rect([-9, 0], [-1, 0], [255, 255, 255], 255);
        assert_eq!(image.pixel([1, 0]), [0, 0, 0]);
    }

    #[test]
    fn markers_have_the_specified_shapes() {
        let mut image = Image::filled([9, 9], [1, 1, 1]);
        image.stamp([4, 4], 4, structure_marker([9, 9, 9], false));
        assert_eq!(image.pixel([0, 0]), BLACK);
        assert_eq!(image.pixel([1, 4]), [9, 9, 9]);
        assert_eq!(image.pixel([4, 4]), [1, 1, 1]);
        image.stamp([4, 4], 4, structure_marker([9, 9, 9], true));
        assert_eq!(image.pixel([4, 4]), [9, 9, 9]);
        let mut image = Image::filled([9, 9], [1, 1, 1]);
        image.stamp([4, 4], 4, feature_marker([9, 9, 9], false));
        assert_eq!(image.pixel([0, 0]), [1, 1, 1]);
        assert_eq!(image.pixel([0, 4]), BLACK);
        assert_eq!(image.pixel([2, 4]), [9, 9, 9]);
        assert_eq!(image.pixel([4, 5]), [1, 1, 1]);
        image.stamp([4, 4], 4, feature_marker([9, 9, 9], true));
        assert_eq!(image.pixel([4, 5]), [9, 9, 9]);
        // Clipped at the edges without panicking.
        image.stamp([-3, 10], 5, spawn_marker);
        let mut image = Image::filled([11, 11], [1, 1, 1]);
        image.stamp([5, 5], 5, spawn_marker);
        assert_eq!(image.pixel([5, 5]), WHITE);
        assert_eq!(image.pixel([1, 5]), WHITE);
        assert_eq!(image.pixel([0, 5]), BLACK);
        assert_eq!(image.pixel([5, 6]), WHITE);
        assert_eq!(image.pixel([4, 6]), BLACK);
        assert_eq!(image.pixel([0, 0]), [1, 1, 1]);
    }

    #[test]
    fn png_has_the_image() {
        let mut image = Image::filled([3, 2], [10, 20, 30]);
        image.set([2, 1], [200, 100, 50]);
        let mut bytes = Vec::new();
        image.write_png(&mut bytes).unwrap();
        let decoder = png::Decoder::new(io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(&buffer[..3], &[10, 20, 30]);
        assert_eq!(&buffer[15..18], &[200, 100, 50]);
    }
}
