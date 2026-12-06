//! Map icons from the chosen icon set (ADR 0084): Pixel, built in and the default; Classic,
//! the badges of ADR 0044; and sets from the icon sets folder, beside the user data file. A
//! structure's picture is the chosen set's, else Pixel's, else a dot in its set's colour; a
//! feature's is the chosen set's, else the map's diamond. Whatever the set, the viewer draws
//! what a marker means over its picture: a dashed ring for a likely start, a blue corner for one
//! the user's world has generated, the hover halo; a done one is faded by the painter it's
//! drawn with.
//!
//! Pixel art is drawn at whole multiples of its size in physical pixels, with no smoothing, so
//! it stays exact at any display scale.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Color32, CornerRadius, ImageSource, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureFilter, TextureHandle, TextureOptions, Vec2, emath::GuiRounding, load::Bytes,
    load::SizeHint, load::TexturePoll,
};
use serde::{Deserialize, Serialize};
use spyglass::structure_colour;

use crate::icon_set::{IconSet, MAX_FILE_BYTES, Picture};
use crate::icons;
use crate::style;

/// A ×1 icon's side, in points: Pixel's pictures are 12 pixels.
pub const UNIT: f32 = 12.0;
/// The folder icon sets are kept in, beside the user data file (ADR 0048).
pub const FOLDER: &str = "icon-sets";
/// The most sets read from the folder.
const MAX_SETS: usize = 64;
/// The most files read from one set's folder.
const MAX_FILES: usize = 1024;

/// Pixel art: no smoothing up close, smoothing when drawn smaller than it is.
const PIXELATED: TextureOptions = TextureOptions {
    magnification: TextureFilter::Nearest,
    minification: TextureFilter::Linear,
    ..TextureOptions::NEAREST
};

/// A texture's whole picture.
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// The Pixel set's files, embedded.
macro_rules! pixel_files {
    ($($name:literal),* $(,)?) => {
        &[
            ("icon-set.json", include_bytes!("../icons/pixel/icon-set.json")),
            $((concat!($name, ".png"), include_bytes!(concat!("../icons/pixel/", $name, ".png")))),*
        ]
    };
}

/// The Pixel set: original 12 × 12 pixel art drawn for spyglass, one picture per structure
/// family. Its seed and world pictures aren't map icons, so its manifest doesn't name them.
const PIXEL: &[(&str, &[u8])] = pixel_files![
    "abandoned_camp",
    "ancient_city",
    "bastion_remnant",
    "buried_treasure",
    "desert_pyramid",
    "end_city",
    "igloo",
    "jungle_temple",
    "mineshaft",
    "nether_fortress",
    "nether_fossil",
    "ocean_monument",
    "ocean_ruins",
    "pillager_outpost",
    "ruined_portal",
    "shipwreck",
    "stronghold",
    "swamp_hut",
    "trail_ruins",
    "trial_chambers",
    "village",
    "woodland_mansion",
];

/// A picture of what's on the map rather than of something in it, from Pixel's folder: the
/// world switcher's seed and Minecraft world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emblem {
    /// A seed, shown with a game version.
    Seed,
    /// A Minecraft world, from a save.
    World,
}

impl Emblem {
    /// Its PNG file, and the name its texture is kept under.
    fn file(self) -> (&'static [u8], &'static str) {
        match self {
            Emblem::Seed => (include_bytes!("../icons/pixel/seed.png"), "seed"),
            Emblem::World => (include_bytes!("../icons/pixel/world.png"), "world"),
        }
    }
}

/// Which set draws the map's icons.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Choice {
    /// The built-in pixel art.
    #[default]
    Pixel,
    /// The built-in badges, as before icon sets.
    Classic,
    /// A set from the icon sets folder, by its folder's name.
    Folder(String),
}

/// How large icons are drawn on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IconSize {
    /// Pixel art at ×2 up close.
    #[default]
    Normal,
    /// One step larger: ×3 up close.
    Large,
}

/// A set that's been read, and the textures of its pixel pictures, made when first drawn.
pub struct Loaded {
    /// The set.
    pub set: IconSet,
    /// Names its textures and SVG files apart from other sets': `pixel`, or the folder's name.
    key: String,
    /// Each icon's texture, and its muted one for likely starts.
    textures: Vec<[OnceCell<TextureHandle>; 2]>,
}

impl Loaded {
    fn new(set: IconSet, key: String) -> Self {
        let textures = set.icons.iter().map(|_| Default::default()).collect();
        Loaded { set, key, textures }
    }

    /// Paints icon `index` centred on `centre`, about `multiple` × `UNIT` points, muted if
    /// `muted`. Returns where it went.
    fn paint(
        &self,
        painter: &Painter,
        index: usize,
        centre: Pos2,
        multiple: u32,
        muted: bool,
    ) -> Rect {
        let ctx = painter.ctx();
        let icon = &self.set.icons[index];
        let ppp = ctx.pixels_per_point();
        let target = UNIT * multiple as f32 * ppp;
        match &icon.picture {
            Picture::Pixels { side, rgba } => {
                let side_px = pixel_side(*side, target, self.set.pixelated);
                let rect = snapped(centre, side_px, ppp);
                let texture = self.textures[index][usize::from(muted)].get_or_init(|| {
                    let rgba = if muted { mute(rgba) } else { rgba.clone() };
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [*side as usize, *side as usize],
                        &rgba,
                    );
                    let options = if self.set.pixelated {
                        PIXELATED
                    } else {
                        TextureOptions::LINEAR
                    };
                    let state = if muted { "muted" } else { "certain" };
                    let name = format!("icon-sets/{}/{}/{state}", self.key, icon.file);
                    ctx.load_texture(name, image, options)
                });
                painter.image(texture.id(), rect, WHOLE, Color32::WHITE);
                rect
            }
            Picture::Svg(bytes) => {
                let rect = snapped(centre, target.round(), ppp);
                let source = ImageSource::Bytes {
                    uri: format!("bytes://icon-sets/{}/{}", self.key, icon.file).into(),
                    bytes: Bytes::Shared(bytes.clone()),
                };
                let tint = if muted { MUTED_TINT } else { Color32::WHITE };
                paint_svg(painter, source, rect, tint);
                rect
            }
        }
    }
}

/// An SVG picture's tint when muted: a little darker and greyer.
const MUTED_TINT: Color32 = Color32::from_rgb(0xb4, 0xb4, 0xb0);

/// A PNG picture's side on screen, in physical pixels, for a picture `side` pixels across
/// drawn about `target` physical pixels. Pixel art no larger than that is drawn at the nearest
/// whole multiple of its size (half rounds down, so ×2.5 is ×2), at least ×1.
fn pixel_side(side: u32, target: f32, pixelated: bool) -> f32 {
    let side = side as f32;
    if pixelated && side <= target {
        side * (target / side - 0.01).round().max(1.0)
    } else {
        target.round()
    }
}

/// A square `side_px` physical pixels across, centred on `centre`, its corner on a physical
/// pixel so its pixels line up with the screen's.
fn snapped(centre: Pos2, side_px: f32, ppp: f32) -> Rect {
    let side = side_px / ppp;
    let min = (centre - Vec2::splat(side / 2.0)).round_to_pixels(ppp);
    Rect::from_min_size(min, Vec2::splat(side))
}

/// Pixels muted for a likely start: most of their colour taken out, and a little darker.
fn mute(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let [r, g, b, a] = p.map(i32::from);
            let grey = (299 * r + 587 * g + 114 * b) / 1000;
            let channel =
                |c: i32| ((grey * 100 + (c - grey) * 35) * 92 / 10_000).clamp(0, 255) as u8;
            [channel(r), channel(g), channel(b), a as u8]
        })
        .collect()
}

/// Paints an SVG rasterized at `rect`'s size in physical pixels, tinted, once it's loaded.
fn paint_svg(painter: &Painter, source: ImageSource<'_>, rect: Rect, tint: Color32) {
    let ctx = painter.ctx();
    let size = (rect.size() * ctx.pixels_per_point()).round();
    let hint = SizeHint::Size {
        width: size.x as u32,
        height: size.y as u32,
        maintain_aspect_ratio: false,
    };
    if let Ok(TexturePoll::Ready { texture }) = source.load(ctx, TextureOptions::LINEAR, hint) {
        painter.image(texture.id, rect, WHOLE, tint);
    }
}

/// A set from the icon sets folder: its folder's name, and the set or why it can't be read.
pub struct FolderSet {
    /// The folder's name, which the setting keeps.
    pub folder: String,
    /// The set, or why there's none.
    pub set: Result<Loaded, String>,
}

/// Every set there is to choose from.
pub struct Icons {
    /// The built-in Pixel set.
    pixel: Loaded,
    /// The sets in the icon sets folder, by folder name.
    pub folder_sets: Vec<FolderSet>,
    /// Why the folder itself couldn't be read, if it couldn't.
    pub folder_problem: Option<String>,
    /// The icon sets folder, if there's a folder for user data.
    dir: Option<PathBuf>,
    /// The emblems' textures, made when first drawn: the seed's, then the world's.
    emblems: [OnceCell<TextureHandle>; 2],
}

impl Icons {
    /// The built-in sets and those in `data_dir`'s icon sets folder.
    pub fn new(data_dir: Option<&Path>) -> Self {
        let pixel = IconSet::read(PIXEL.iter().copied()).expect("the Pixel set reads");
        let mut icons = Icons {
            pixel: Loaded::new(pixel, "pixel".to_string()),
            folder_sets: Vec::new(),
            folder_problem: None,
            dir: data_dir.map(|dir| dir.join(FOLDER)),
            emblems: Default::default(),
        };
        icons.reload();
        icons
    }

    /// Paints `emblem` centred on `centre`, `multiple` × `UNIT` points square, in whole pixels
    /// as the map's pixel art is.
    pub fn paint_emblem(&self, painter: &Painter, emblem: Emblem, centre: Pos2, multiple: u32) {
        let side = UNIT * multiple as f32;
        let (bytes, name) = emblem.file();
        let ctx = painter.ctx();
        let texture = self.emblems[emblem as usize].get_or_init(|| {
            let (side, rgba) = match crate::icon_set::png_pixels(bytes) {
                Ok(Picture::Pixels { side, rgba }) => (side as usize, rgba),
                // The files are spyglass's own and a test reads them.
                _ => (1, vec![0; 4]),
            };
            let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &rgba);
            ctx.load_texture(format!("emblems/{name}"), image, PIXELATED)
        });
        let ppp = ctx.pixels_per_point();
        let side_px = pixel_side(texture.size()[0] as u32, side * ppp, true);
        let at = snapped(centre, side_px, ppp);
        painter.image(texture.id(), at, WHOLE, Color32::WHITE);
    }

    /// Reads the icon sets folder again.
    pub fn reload(&mut self) {
        let (sets, problem) = match &self.dir {
            Some(dir) => read_folder(dir),
            None => (Vec::new(), None),
        };
        self.folder_sets = sets
            .into_iter()
            .map(|(folder, set)| FolderSet {
                set: set.map(|set| Loaded::new(set, folder.clone())),
                folder,
            })
            .collect();
        self.folder_problem = problem;
    }

    /// The icon sets folder, if there's a folder for user data.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The built-in Pixel set.
    #[cfg(test)]
    pub fn pixel(&self) -> &Loaded {
        &self.pixel
    }

    /// The icons `choice` draws: a folder set that's gone or can't be read draws Pixel's.
    pub fn chosen(&self, choice: &Choice) -> Chosen<'_> {
        let folder = match choice {
            Choice::Folder(name) => self
                .folder_sets
                .iter()
                .find(|s| &s.folder == name)
                .and_then(|s| s.set.as_ref().ok()),
            _ => None,
        };
        Chosen {
            pixel: &self.pixel,
            folder,
            classic: *choice == Choice::Classic,
        }
    }
}

/// A folder's set: the folder's name, and the set or why it can't be read.
type FolderRead = (String, Result<IconSet, String>);

/// The sets in `dir`, and why `dir` itself couldn't be read if it couldn't. No folder is no
/// sets.
fn read_folder(dir: &Path) -> (Vec<FolderRead>, Option<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(e) => return (Vec::new(), Some(format!("reading {}: {e}", dir.display()))),
    };
    let mut folders: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .collect();
    folders.sort();
    let problem = (folders.len() > MAX_SETS)
        .then(|| format!("more than {MAX_SETS} icon sets: the rest aren't read"));
    folders.truncate(MAX_SETS);
    let sets = folders
        .into_iter()
        .map(|(name, path)| {
            let set = list_files(&path).and_then(|files| read_set(&path, &files));
            (name, set)
        })
        .collect();
    (sets, problem)
}

/// The files directly in `folder`, at most `MAX_FILES`: each name and its size in bytes.
fn list_files(folder: &Path) -> Result<BTreeMap<String, u64>, String> {
    let entries =
        std::fs::read_dir(folder).map_err(|e| format!("reading {}: {e}", folder.display()))?;
    let files = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some((entry.file_name().into_string().ok()?, meta.len()))
        })
        .take(MAX_FILES)
        .collect();
    Ok(files)
}

/// The set in `folder`, whose files are `files`: only the files its manifest names are read,
/// and one too large or that can't be read is that file's problem.
fn read_set(folder: &Path, files: &BTreeMap<String, u64>) -> Result<IconSet, String> {
    IconSet::read_with(|name| match files.get(name) {
        None => Err("not in the set's folder".to_string()),
        Some(&size) if size > MAX_FILE_BYTES as u64 => {
            Err(format!("over {} KB", MAX_FILE_BYTES / 1024))
        }
        Some(_) => std::fs::read(folder.join(name))
            .map(std::borrow::Cow::Owned)
            .map_err(|e| format!("couldn't read it: {e}")),
    })
}

/// The sets a choice draws with, to look icons up in.
#[derive(Clone, Copy)]
pub struct Chosen<'a> {
    /// The built-in Pixel set, which a folder set falls back on.
    pixel: &'a Loaded,
    /// The folder set chosen, if one is and it was read.
    folder: Option<&'a Loaded>,
    /// Whether Classic is chosen.
    classic: bool,
}

/// What an icon looks like, to paint.
#[derive(Clone, Copy)]
pub enum Look<'a> {
    /// Picture `index` of a set.
    Picture { from: &'a Loaded, index: usize },
    /// A Classic badge with this glyph: its URI for egui, and its SVG file.
    Badge {
        glyph: (&'static str, &'static [u8]),
    },
    /// No set has a picture: a dot in the structure set's colour.
    Dot,
}

impl<'a> Chosen<'a> {
    /// Structure `id`'s icon, `set` its structure set.
    pub fn structure(&self, id: &str, set: &str) -> Look<'a> {
        if self.classic {
            return Look::Badge {
                glyph: icons::family(id),
            };
        }
        self.folder
            .into_iter()
            .chain([self.pixel])
            .find_map(|from| {
                from.set
                    .structure(id, set)
                    .map(|index| Look::Picture { from, index })
            })
            .unwrap_or(Look::Dot)
    }

    /// Placed feature `placed`'s icon, if the chosen set has one: otherwise the map's diamond.
    pub fn feature(&self, placed: &str) -> Option<Look<'a>> {
        let from = self.folder?;
        from.set
            .feature(placed)
            .map(|index| Look::Picture { from, index })
    }
}

/// What a marker means, drawn over its picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    /// A likely start, not a certain one: muted, in a dashed ring.
    pub likely: bool,
    /// The user's world has generated it: a blue corner.
    pub in_world: bool,
    /// Under the pointer: a white halo.
    pub hovered: bool,
}

/// Paints `look`, an icon of a structure in structure set `set` (for its colour), centred on
/// `centre`, about `multiple` × `UNIT` points, with `marks` over it. A done one is faded by
/// `painter`'s opacity. Returns the picture's rectangle.
pub fn paint(
    painter: &Painter,
    look: Look<'_>,
    set: &str,
    centre: Pos2,
    multiple: u32,
    marks: Marks,
) -> Rect {
    let rect = match look {
        Look::Picture { from, index } => from.paint(painter, index, centre, multiple, marks.likely),
        Look::Badge { glyph } => badge(painter, glyph, set, centre, multiple, marks.likely),
        Look::Dot => dot(painter, set, centre, multiple, marks.likely),
    };
    if marks.likely {
        // A dark line under the dashes, so they show on light ground too.
        let ring = rect.expand(2.5);
        let corners = [
            ring.left_top(),
            ring.right_top(),
            ring.right_bottom(),
            ring.left_bottom(),
            ring.left_top(),
        ];
        painter.add(Shape::line(
            corners.to_vec(),
            Stroke::new(3.0, style::GROUND),
        ));
        painter.extend(Shape::dashed_line(
            &corners,
            Stroke::new(1.5, style::LIKELY),
            3.0,
            2.0,
        ));
    }
    if marks.in_world {
        let side = (rect.width() / 3.0).max(5.0);
        let corner = Rect::from_min_size(rect.max - Vec2::splat(side * 0.75), Vec2::splat(side));
        painter.rect(
            corner,
            CornerRadius::ZERO,
            style::IN_WORLD,
            Stroke::new(1.5, style::GROUND),
            StrokeKind::Outside,
        );
    }
    if marks.hovered {
        painter.rect_stroke(
            rect.expand(if marks.likely { 5.0 } else { 3.0 }),
            CornerRadius::same(4),
            Stroke::new(2.0, Color32::WHITE),
            StrokeKind::Outside,
        );
    }
    rect
}

/// `look` as a widget, `multiple` × `UNIT` points square, for lists, the legend and cards, at
/// `opacity`.
pub fn show(
    ui: &mut egui::Ui,
    look: Look<'_>,
    set: &str,
    multiple: u32,
    opacity: f32,
) -> egui::Response {
    let side = UNIT * multiple as f32;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(opacity);
    paint(
        &painter,
        look,
        set,
        rect.center(),
        multiple,
        Marks::default(),
    );
    response
}

/// A Classic badge: the glyph on a rounded square in the set's colour, its ink chosen to
/// contrast; muted toward the ground for a likely start.
fn badge(
    painter: &Painter,
    glyph: (&'static str, &'static [u8]),
    set: &str,
    centre: Pos2,
    multiple: u32,
    muted: bool,
) -> Rect {
    // 22 points at ×2, as the badges always were.
    let side = 11.0 * multiple as f32;
    let rect = Rect::from_center_size(centre, Vec2::splat(side));
    let colours = icons::badge(set);
    let (fill, ink) = if muted {
        (
            colours.fill.lerp_to_gamma(style::GROUND, 0.45),
            colours.ink.lerp_to_gamma(style::GROUND, 0.25),
        )
    } else {
        (colours.fill, colours.ink)
    };
    painter.rect(
        rect,
        CornerRadius::same((side / 3.5) as u8),
        fill,
        Stroke::new(1.5, style::GROUND),
        StrokeKind::Inside,
    );
    let (uri, bytes) = glyph;
    let source = ImageSource::Bytes {
        uri: uri.into(),
        bytes: bytes.into(),
    };
    paint_svg(
        painter,
        source,
        Rect::from_center_size(centre, Vec2::splat(side * 0.68)),
        ink,
    );
    rect
}

/// A dot in the set's colour, for a structure no set has a picture of.
fn dot(painter: &Painter, set: &str, centre: Pos2, multiple: u32, muted: bool) -> Rect {
    let [r, g, b] = structure_colour(set);
    let mut fill = Color32::from_rgb(r, g, b);
    if muted {
        fill = fill.lerp_to_gamma(style::GROUND, 0.45);
    }
    let radius = UNIT * multiple as f32 * 0.3;
    painter.circle(centre, radius, fill, Stroke::new(1.5, style::GROUND));
    Rect::from_center_size(centre, Vec2::splat(radius * 2.0))
}

/// How much of the structures in `structures` (each an id and its structure set) `set` gives
/// a picture of, by family: the families it covers, and how many there are.
pub fn coverage<'s>(
    set: &IconSet,
    structures: impl IntoIterator<Item = (&'s str, &'s str)>,
) -> (usize, usize) {
    let mut families: BTreeMap<String, bool> = BTreeMap::new();
    for (id, structure_set) in structures {
        let covered = set.structure(id, structure_set).is_some();
        *families.entry(icons::family_name(id)).or_insert(true) &= covered;
    }
    let covered = families.values().filter(|&&c| c).count();
    (covered, families.len())
}

/// The families a set's preview shows, by their first structure and its set: some the user
/// sees often.
pub const PREVIEW: [(&str, &str); 6] = [
    ("minecraft:village_plains", "minecraft:villages"),
    ("minecraft:ancient_city", "minecraft:ancient_cities"),
    ("minecraft:igloo", "minecraft:igloos"),
    ("minecraft:swamp_hut", "minecraft:swamp_huts"),
    ("minecraft:monument", "minecraft:ocean_monuments"),
    ("minecraft:stronghold", "minecraft:strongholds"),
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::icon_set::MANIFEST;

    #[test]
    fn pixel_art_is_drawn_at_whole_multiples() {
        // ×2 at 100%: 24 pixels.
        assert_eq!(pixel_side(12, 24.0, true), 24.0);
        // At 125%, 30 pixels wanted: ×2.5 rounds down to ×2.
        assert_eq!(pixel_side(12, 30.0, true), 24.0);
        // At 150%: 36, ×3.
        assert_eq!(pixel_side(12, 36.0, true), 36.0);
        // Never below ×1.
        assert_eq!(pixel_side(12, 8.0, false), 8.0);
        assert_eq!(pixel_side(16, 12.0, true), 12.0);
        assert_eq!(pixel_side(16, 18.0, true), 16.0);
        // Pictures that aren't pixel art fill what's wanted.
        assert_eq!(pixel_side(64, 24.0, false), 24.0);
        assert_eq!(pixel_side(64, 24.0, true), 24.0);
    }

    #[test]
    fn the_emblems_are_twelve_pixel_pictures() {
        for emblem in [Emblem::Seed, Emblem::World] {
            let (bytes, name) = emblem.file();
            let picture = crate::icon_set::png_pixels(bytes);
            assert!(
                matches!(picture, Ok(Picture::Pixels { side: 12, .. })),
                "{name}"
            );
        }
    }

    #[test]
    fn snapped_squares_start_on_a_physical_pixel() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let rect = snapped(Pos2::new(100.3, 57.9), 30.0, ppp);
            assert_eq!(rect.width() * ppp, 30.0);
            let x = rect.min.x * ppp;
            assert!((x - x.round()).abs() < 1e-3, "{ppp}: {x}");
        }
    }

    #[test]
    fn muting_keeps_alpha_and_greys_colour() {
        let muted = mute(&[255, 0, 0, 200, 10, 10, 10, 255]);
        assert_eq!(muted[3], 200);
        // Red loses most of its colour.
        assert!(muted[0] - muted[1] < 120);
        // Grey stays grey, a little darker.
        assert_eq!(&muted[4..], &[9, 9, 9, 255]);
    }

    #[test]
    fn a_folder_set_falls_back_on_pixel_then_a_dot() {
        let icons = Icons::new(None);
        let pixel = icons.chosen(&Choice::Pixel);
        let village = pixel.structure("minecraft:village_plains", "minecraft:villages");
        assert!(matches!(village, Look::Picture { from, .. } if from.key == "pixel"));
        let modded = pixel.structure("mod:tower", "mod:towers");
        assert!(matches!(modded, Look::Dot));
        // A folder set that isn't there draws Pixel's.
        let gone = icons.chosen(&Choice::Folder("gone".into()));
        let village = gone.structure("minecraft:village_plains", "minecraft:villages");
        assert!(matches!(village, Look::Picture { from, .. } if from.key == "pixel"));
        let classic = icons.chosen(&Choice::Classic);
        assert!(matches!(
            classic.structure("mod:tower", "mod:towers"),
            Look::Badge { .. }
        ));
        // Features: only a folder set gives them; otherwise the diamond.
        assert!(pixel.feature("minecraft:monster_room").is_none());
    }

    #[test]
    fn sets_in_the_folder_are_read_and_their_problems_kept() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join(FOLDER);
        let good = folder.join("good");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(
            good.join(MANIFEST),
            br#"{"format": 1, "name": "Good", "pixelated": true,
                "sets": {"minecraft:villages": "village.png", "minecraft:igloos": "gone.png"},
                "features": {"minecraft:monster_room": "village.png"}}"#,
        )
        .unwrap();
        std::fs::write(good.join("village.png"), PIXEL[1].1).unwrap();
        std::fs::create_dir_all(folder.join("empty")).unwrap();
        // A loose file in the folder isn't a set.
        std::fs::write(folder.join("notes.txt"), b"hi").unwrap();

        let icons = Icons::new(Some(data.path()));
        let names: Vec<&str> = icons
            .folder_sets
            .iter()
            .map(|s| s.folder.as_str())
            .collect();
        assert_eq!(names, ["empty", "good"]);
        let empty = icons.folder_sets[0].set.as_ref().err();
        assert_eq!(
            empty.map(String::as_str),
            Some("icon-set.json: not in the set's folder")
        );
        let good = icons.folder_sets[1].set.as_ref().unwrap();
        assert_eq!(good.set.name, "Good");
        assert_eq!(good.set.problems.len(), 1, "{:?}", good.set.problems);

        let chosen = icons.chosen(&Choice::Folder("good".into()));
        let village = chosen.structure("minecraft:village_plains", "minecraft:villages");
        assert!(matches!(village, Look::Picture { from, .. } if from.key == "good"));
        // Its missing igloo falls back on Pixel's.
        let igloo = chosen.structure("minecraft:igloo", "minecraft:igloos");
        assert!(matches!(igloo, Look::Picture { from, .. } if from.key == "pixel"));
        assert!(chosen.feature("minecraft:monster_room").is_some());
    }

    #[test]
    fn coverage_counts_whole_families() {
        let icons = Icons::new(None);
        let structures = [
            ("minecraft:village_plains", "minecraft:villages"),
            ("minecraft:village_snowy", "minecraft:villages"),
            ("minecraft:igloo", "minecraft:igloos"),
            ("mod:tower", "mod:towers"),
        ];
        assert_eq!(coverage(&icons.pixel().set, structures), (2, 3));
    }

    #[test]
    fn pixel_covers_every_family_classic_does() {
        let icons = Icons::new(None);
        let pixel = &icons.pixel().set;
        assert_eq!(pixel.problems, Vec::<String>::new());
        let covered: BTreeSet<String> = pixel
            .icons
            .iter()
            .map(|icon| icon.file.trim_end_matches(".png").to_string())
            .collect();
        // Every Classic family has a Pixel file of its own, named as its Classic glyph is.
        let classic: BTreeSet<String> = icons::family_files().map(str::to_string).collect();
        assert_eq!(covered, classic);
    }

    /// Pixel gives every structure in the oracle's bundle a picture of its own family's, so none
    /// falls back to a dot. Bundles are made locally, so this is ignored unless asked for
    /// (`cargo xtask oracle-test`).
    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn pixel_covers_every_bundled_structure() {
        let game = spyglass::Game::open_with_packs(
            spyglass_oracle::bundle_dir(),
            &spyglass_oracle::packs(),
        )
        .expect("a bundle");
        let icons = Icons::new(None);
        for dimension in spyglass::Dimension::ALL {
            let world = game.world(dimension).expect("a world");
            for id in world.structures().filter(|id| id.starts_with("minecraft:")) {
                let set = world.structure_set(id).expect("a set");
                let index = icons.pixel().set.structure(id, set);
                let Some(index) = index else {
                    panic!("{id} in {}", world.version());
                };
                // The picture is its family's: the file is named as the Classic glyph is.
                let file = &icons.pixel().set.icons[index].file;
                let glyph = icons::family(id).0;
                assert!(
                    glyph.ends_with(&format!("/{}", file.replace(".png", ".svg"))),
                    "{id}: {file} and {glyph}"
                );
            }
        }
    }
}
