//! Icon sets (ADR 0084): a manifest, `icon-set.json`, naming the picture of each structure set,
//! structure and placed feature it covers, and the PNG and SVG files it names. The reader takes
//! a set's files as names and bytes, never the file system, so it can be fuzzed: a set from the
//! icon sets folder is a stranger's files. Anything outside the limits, or that can't be read,
//! is skipped and recorded as a problem; only a set with no usable manifest fails as a whole.
//!
//! This module draws nothing and knows no egui: the viewer's `icons` module turns its pictures
//! into textures.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use serde_json::{Map, Value};

/// The manifest's file name.
pub const MANIFEST: &str = "icon-set.json";
/// The manifest format this reader knows. A change that breaks sets raises it.
pub const FORMAT: u64 = 1;
/// The most icons a set gives: the entries of its three tables together.
pub const MAX_ICONS: usize = 512;
/// The largest file read, the manifest's included.
pub const MAX_FILE_BYTES: usize = 256 * 1024;
/// A PNG's side, in pixels: it must be square.
pub const PNG_SIDES: RangeInclusive<u32> = 8..=128;

/// The tables a manifest maps game ids to files in.
const TABLES: [&str; 3] = ["sets", "structures", "features"];

/// What an icon looks like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// A PNG's pixels: `side` × `side`, RGBA, not premultiplied, row by row.
    Pixels { side: u32, rgba: Vec<u8> },
    /// An SVG file that `resvg` reads, rasterized at the size it's drawn.
    Svg(Arc<[u8]>),
}

/// One picture of a set, from one of its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// The file it came from, as the manifest names it.
    pub file: String,
    /// Its picture.
    pub picture: Picture,
}

/// An icon set, read.
#[derive(Debug, Clone, Default)]
pub struct IconSet {
    /// What the set is called, for Settings.
    pub name: String,
    /// Who made it.
    pub author: String,
    /// The license its art is under.
    pub license: String,
    /// Whether its PNG files are pixel art, drawn at whole multiples of their size with no
    /// smoothing.
    pub pixelated: bool,
    /// Its pictures, each file once; lookups give indexes into it.
    pub icons: Vec<Icon>,
    /// A structure set's icon, by structure set id, as an index into `icons`.
    sets: BTreeMap<String, usize>,
    /// A structure's icon, by structure id, overriding its set's.
    structures: BTreeMap<String, usize>,
    /// A placed feature's icon, by placed feature id.
    features: BTreeMap<String, usize>,
    /// What was skipped, and why: one line each, naming the file or entry.
    pub problems: Vec<String>,
}

impl IconSet {
    /// Reads a set from its files, each a name (no folders) and its bytes. Fails only when there's
    /// no manifest, it isn't JSON, or its format is one this reader doesn't know; anything else
    /// wrong is skipped and listed in `problems`.
    pub fn read<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) -> Result<IconSet, String> {
        let files: BTreeMap<&str, &[u8]> = files.into_iter().collect();
        IconSet::read_with(|name| {
            files
                .get(name)
                .map(|bytes| Cow::Borrowed(*bytes))
                .ok_or_else(|| "not in the set's folder".to_string())
        })
    }

    /// Reads a set as `read` does, asking `fetch` for each file by name, and only for those the
    /// manifest names: its bytes, or why there are none ("not in the set's folder", say).
    pub fn read_with<'a>(
        mut fetch: impl FnMut(&str) -> Result<Cow<'a, [u8]>, String>,
    ) -> Result<IconSet, String> {
        let manifest = fetch(MANIFEST).map_err(|why| format!("{MANIFEST}: {why}"))?;
        if manifest.len() > MAX_FILE_BYTES {
            return Err(format!("{MANIFEST} is over {} KB", MAX_FILE_BYTES / 1024));
        }
        let manifest: Value =
            serde_json::from_slice(&manifest).map_err(|e| format!("{MANIFEST} isn't JSON: {e}"))?;
        let Value::Object(manifest) = manifest else {
            return Err(format!("{MANIFEST} isn't a JSON object"));
        };
        match manifest.get("format").and_then(Value::as_u64) {
            Some(FORMAT) => {}
            Some(newer) if newer > FORMAT => {
                return Err(format!(
                    "it's format {newer}, made for a newer spyglass (this one reads format {FORMAT})"
                ));
            }
            _ => return Err(format!("{MANIFEST} needs \"format\": {FORMAT}")),
        }
        let mut set = IconSet {
            pixelated: manifest
                .get("pixelated")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ..IconSet::default()
        };
        set.name = set.text(&manifest, "name");
        set.author = set.text(&manifest, "author");
        set.license = set.text(&manifest, "license");
        if set.name.is_empty() {
            set.name = "Untitled".to_string();
        }
        // Each file is read once, however many ids name it.
        let mut read: BTreeMap<String, Option<usize>> = BTreeMap::new();
        let mut entries = 0;
        for table in TABLES {
            let Some(value) = manifest.get(table) else {
                continue;
            };
            let Value::Object(entries_of) = value else {
                set.problems
                    .push(format!("\"{table}\" isn't an object of ids and files"));
                continue;
            };
            for (id, file) in entries_of {
                let Some(file) = file.as_str() else {
                    set.problems.push(format!(
                        "{table} › {id}: the file should be a name in quotes"
                    ));
                    continue;
                };
                if !id.contains(':') {
                    set.problems.push(format!(
                        "{table} › {id}: ids have a namespace, as in minecraft:{id}"
                    ));
                    continue;
                }
                entries += 1;
                if entries == MAX_ICONS + 1 {
                    set.problems
                        .push(format!("more than {MAX_ICONS} icons: the rest are skipped"));
                }
                if entries > MAX_ICONS {
                    continue;
                }
                let index = match read.get(file) {
                    Some(index) => *index,
                    None => {
                        let index = match picture(file, &mut fetch) {
                            Ok(picture) => {
                                set.icons.push(Icon {
                                    file: file.to_string(),
                                    picture,
                                });
                                Some(set.icons.len() - 1)
                            }
                            Err(why) => {
                                set.problems.push(format!("{file}: {why}"));
                                None
                            }
                        };
                        read.insert(file.to_string(), index);
                        index
                    }
                };
                if let Some(index) = index {
                    let into = match table {
                        "sets" => &mut set.sets,
                        "structures" => &mut set.structures,
                        _ => &mut set.features,
                    };
                    into.insert(id.clone(), index);
                }
            }
        }
        for key in manifest.keys() {
            if ![
                "format",
                "name",
                "author",
                "license",
                "pixelated",
                "sets",
                "structures",
                "features",
            ]
            .contains(&key.as_str())
            {
                set.problems
                    .push(format!("{MANIFEST}: \"{key}\" isn't something sets give"));
            }
        }
        Ok(set)
    }

    /// The manifest's text field `key`, empty if there's none; a field that isn't text is a
    /// problem.
    fn text(&mut self, manifest: &Map<String, Value>, key: &str) -> String {
        match manifest.get(key) {
            None => String::new(),
            Some(Value::String(text)) => text.chars().take(200).collect(),
            Some(_) => {
                self.problems
                    .push(format!("{MANIFEST}: \"{key}\" should be text in quotes"));
                String::new()
            }
        }
    }

    /// The icon for structure `id` of structure set `set`, as an index into `icons`: its own,
    /// else its set's, if this set has either.
    pub fn structure(&self, id: &str, set: &str) -> Option<usize> {
        self.structures
            .get(id)
            .or_else(|| self.sets.get(set))
            .copied()
    }

    /// The icon for placed feature `placed`, as an index into `icons`, if this set has one.
    pub fn feature(&self, placed: &str) -> Option<usize> {
        self.features.get(placed).copied()
    }
}

/// The picture in the set's file named `file`, its bytes from `fetch`, or why it can't be read.
fn picture<'a>(
    file: &str,
    fetch: &mut impl FnMut(&str) -> Result<Cow<'a, [u8]>, String>,
) -> Result<Picture, String> {
    if file.contains(['/', '\\']) || file.starts_with('.') {
        return Err("files are named without folders, beside icon-set.json".into());
    }
    let bytes = fetch(file)?;
    let bytes = &bytes[..];
    if bytes.len() > MAX_FILE_BYTES {
        return Err(format!("over {} KB", MAX_FILE_BYTES / 1024));
    }
    let extension = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match extension.as_deref() {
        Some("png") => png_pixels(bytes),
        Some("svg") => svg(bytes),
        _ => Err("icons are .png or .svg files".into()),
    }
}

/// The largest number an SVG file may hold, coordinates and sizes alike. Far past anything an
/// icon draws, and far short of what's costly: `resvg` turns an arc into curve pieces as many
/// as the sixth root of its radius over a small tolerance, so an arc of radius 10^55 is a
/// billion pieces, and parsing it runs out of memory.
const MAX_SVG_NUMBER: f64 = 1_000_000.0;

/// An SVG file, if `resvg` reads it and it holds only what's cheap to draw: no number past
/// `MAX_SVG_NUMBER`, no filters and no patterns.
fn svg(bytes: &[u8]) -> Result<Picture, String> {
    if largest_number(bytes) > MAX_SVG_NUMBER {
        return Err(format!(
            "it has a number over {MAX_SVG_NUMBER}, larger than an icon needs"
        ));
    }
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &options)
        .map_err(|e| format!("not an SVG spyglass can draw: {e}"))?;
    if !tree.filters().is_empty() || !tree.patterns().is_empty() {
        return Err("icons are paths, lines and shapes, without filters or patterns".into());
    }
    Ok(Picture::Svg(bytes.into()))
}

/// The largest absolute value of the numbers in `text`, read as SVG writes them: digits with
/// at most one point (`1.5.5` is 1.5 and .5), and an exponent (`2e9`). Signs don't matter.
fn largest_number(text: &[u8]) -> f64 {
    let mut largest: f64 = 0.0;
    let mut i = 0;
    while i < text.len() {
        if !(text[i].is_ascii_digit() || text[i] == b'.') {
            i += 1;
            continue;
        }
        let start = i;
        let mut point = false;
        while i < text.len() && (text[i].is_ascii_digit() || (text[i] == b'.' && !point)) {
            point |= text[i] == b'.';
            i += 1;
        }
        // An exponent: e or E, a sign, digits.
        if i < text.len() && (text[i] | 0x20) == b'e' {
            let mut end = i + 1;
            if end < text.len() && matches!(text[end], b'+' | b'-') {
                end += 1;
            }
            if end < text.len() && text[end].is_ascii_digit() {
                while end < text.len() && text[end].is_ascii_digit() {
                    end += 1;
                }
                i = end;
            }
        }
        let number = std::str::from_utf8(&text[start..i])
            .ok()
            .and_then(|number| number.parse::<f64>().ok());
        if let Some(number) = number {
            // An overflowing exponent reads as infinity, which is over any limit.
            largest = largest.max(number.abs());
        }
    }
    largest
}

/// A PNG's pixels as RGBA, if it's square and within `PNG_SIDES`.
pub(crate) fn png_pixels(bytes: &[u8]) -> Result<Picture, String> {
    // Twice the largest picture's RGBA: room for the decoder's own buffers, and no more.
    let side_max = *PNG_SIDES.end() as usize;
    let limits = png::Limits {
        bytes: 2 * side_max * side_max * 8,
    };
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("not a PNG spyglass can read: {e}"))?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width != height || !PNG_SIDES.contains(&width) {
        return Err(format!(
            "{width} × {height} pixels; icons are square, {} to {} pixels",
            PNG_SIDES.start(),
            PNG_SIDES.end()
        ));
    }
    let size = reader.output_buffer_size().ok_or("too large to decode")?;
    let mut buffer = vec![0; size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|e| format!("not a PNG spyglass can read: {e}"))?;
    buffer.truncate(frame.buffer_size());
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        // Expanded to RGB or RGBA by the transformations above.
        png::ColorType::Indexed => return Err("a palette PNG that didn't expand".into()),
    };
    if rgba.len() != (width * width * 4) as usize {
        return Err("its pixels don't fill the picture".into());
    }
    Ok(Picture::Pixels { side: width, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `side` × `side` PNG of one colour, in `color` type.
    fn png_file(width: u32, height: u32, color: png::ColorType) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let channels = match color {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            png::ColorType::GrayscaleAlpha => 2,
            _ => 1,
        };
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![200; (width * height * channels) as usize])
            .unwrap();
        writer.finish().unwrap();
        out
    }

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M4 4h16v16H4z" fill="#fff"/></svg>"##;

    fn read(files: &[(&str, &[u8])]) -> Result<IconSet, String> {
        IconSet::read(files.iter().map(|&(name, bytes)| (name, bytes)))
    }

    #[test]
    fn a_set_maps_ids_to_its_pictures() {
        let png = png_file(12, 12, png::ColorType::Rgba);
        let gray = png_file(16, 16, png::ColorType::Grayscale);
        let manifest = br#"{
            "format": 1, "name": "Test", "author": "me", "license": "CC0", "pixelated": true,
            "sets": {"minecraft:villages": "village.png", "minecraft:igloos": "village.png"},
            "structures": {"minecraft:village_snowy": "snowy.svg", "mod:tower": "tower.png"},
            "features": {"minecraft:monster_room": "village.png"}
        }"#;
        let set = read(&[
            (MANIFEST, manifest),
            ("village.png", &png),
            ("snowy.svg", SVG),
            ("tower.png", &gray),
        ])
        .unwrap();
        assert_eq!(set.problems, Vec::<String>::new());
        assert_eq!(
            (set.name.as_str(), set.author.as_str(), set.license.as_str()),
            ("Test", "me", "CC0")
        );
        assert!(set.pixelated);
        // One file read once, however many ids use it.
        assert_eq!(set.icons.len(), 3);
        let icon = |i: Option<usize>| i.map(|i| &set.icons[i]);
        let plains = icon(set.structure("minecraft:village_plains", "minecraft:villages"));
        assert_eq!(plains.map(|i| i.file.as_str()), Some("village.png"));
        let Some(Picture::Pixels { side, rgba }) = plains.map(|i| &i.picture) else {
            panic!("pixels");
        };
        assert_eq!((*side, rgba.len()), (12, 12 * 12 * 4));
        // A structure's own entry wins over its set's.
        let snowy = icon(set.structure("minecraft:village_snowy", "minecraft:villages"));
        assert!(matches!(snowy.map(|i| &i.picture), Some(Picture::Svg(_))));
        // Grayscale is widened to RGBA.
        let tower = set.structure("mod:tower", "mod:towers");
        assert_eq!(tower, Some(2));
        let Some(Picture::Pixels { rgba, .. }) = icon(tower).map(|i| &i.picture) else {
            panic!("pixels");
        };
        assert_eq!(&rgba[..4], &[200, 200, 200, 255]);
        assert!(
            set.structure("minecraft:monument", "minecraft:ocean_monuments")
                .is_none()
        );
        assert!(set.feature("minecraft:monster_room").is_some());
        assert!(set.feature("minecraft:desert_well").is_none());
    }

    #[test]
    fn only_a_missing_or_unknown_manifest_fails_the_set() {
        assert_eq!(
            read(&[]).unwrap_err(),
            "icon-set.json: not in the set's folder"
        );
        assert!(
            read(&[(MANIFEST, b"{")])
                .unwrap_err()
                .contains("isn't JSON")
        );
        assert!(read(&[(MANIFEST, b"[]")]).unwrap_err().contains("object"));
        assert!(read(&[(MANIFEST, b"{}")]).unwrap_err().contains("format"));
        assert!(
            read(&[(MANIFEST, br#"{"format": 2}"#)])
                .unwrap_err()
                .contains("newer spyglass")
        );
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        assert!(
            read(&[(MANIFEST, &big)])
                .unwrap_err()
                .contains("over 256 KB")
        );
        // The rest are problems, and the set still loads.
        let set = read(&[(MANIFEST, br#"{"format": 1, "name": 5}"#)]).unwrap();
        assert_eq!(set.name, "Untitled");
        assert_eq!(set.problems.len(), 1);
    }

    #[test]
    fn files_outside_the_limits_are_skipped_with_a_problem() {
        let png = png_file(12, 12, png::ColorType::Rgba);
        let small = png_file(4, 4, png::ColorType::Rgba);
        let large = png_file(129, 129, png::ColorType::Rgb);
        let wide = png_file(16, 12, png::ColorType::Rgba);
        let huge = vec![0; MAX_FILE_BYTES + 1];
        let manifest = br#"{
            "format": 1, "name": "Limits", "colour": "red",
            "sets": {
                "minecraft:villages": "village.png",
                "minecraft:a": "missing.png",
                "minecraft:b": "small.png",
                "minecraft:c": "large.png",
                "minecraft:d": "wide.png",
                "minecraft:e": "huge.png",
                "minecraft:f": "notes.txt",
                "minecraft:g": "../village.png",
                "minecraft:h": "broken.svg",
                "minecraft:i": 7,
                "villages": "village.png"
            },
            "features": []
        }"#;
        let set = read(&[
            (MANIFEST, manifest),
            ("village.png", &png),
            ("small.png", &small),
            ("large.png", &large),
            ("wide.png", &wide),
            ("huge.png", &huge),
            ("notes.txt", b"hi"),
            ("broken.svg", b"<svg"),
        ])
        .unwrap();
        let problems = set.problems.join("\n");
        for expected in [
            "missing.png: not in the set's folder",
            "small.png: 4 × 4 pixels",
            "large.png: 129 × 129 pixels",
            "wide.png: 16 × 12 pixels",
            "huge.png: over 256 KB",
            "notes.txt: icons are .png or .svg",
            "../village.png: files are named without folders",
            "broken.svg: not an SVG",
            "sets › minecraft:i: the file should be a name",
            "sets › villages: ids have a namespace",
            "\"features\" isn't an object",
            "\"colour\" isn't something sets give",
        ] {
            assert!(problems.contains(expected), "{expected:?} in\n{problems}");
        }
        assert_eq!(set.problems.len(), 12, "{problems}");
        // What could be read still is.
        assert!(
            set.structure("minecraft:village_plains", "minecraft:villages")
                .is_some()
        );
        assert_eq!(set.icons.len(), 1);
    }

    #[test]
    fn svg_files_that_would_be_costly_are_refused() {
        // The fuzzer's: an arc of radius 2 × 10^55, a billion curve pieces.
        let arc = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path stroke="#fff" d="M10 18v-3a2 23333333333333333333333333333333333333333333333333333333 0 0 1 4 0v3"/></svg>"##;
        let filter = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><filter id="f"><feGaussianBlur stdDeviation="2"/></filter><path filter="url(#f)" fill="#fff" d="M4 4h16v16H4z"/></svg>"##;
        let exponent = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle r="1e9" fill="#fff"/></svg>"##;
        let manifest = br#"{"format": 1, "sets": {
            "minecraft:a": "arc.svg", "minecraft:b": "filter.svg", "minecraft:c": "exponent.svg",
            "minecraft:d": "fine.svg"}}"#;
        let set = read(&[
            (MANIFEST, manifest),
            ("arc.svg", arc),
            ("filter.svg", filter),
            ("exponent.svg", exponent),
            ("fine.svg", SVG),
        ])
        .unwrap();
        let problems = set.problems.join("\n");
        assert!(
            problems.contains("arc.svg: it has a number over"),
            "{problems}"
        );
        assert!(
            problems.contains("exponent.svg: it has a number over"),
            "{problems}"
        );
        assert!(
            problems.contains("filter.svg: icons are paths"),
            "{problems}"
        );
        assert_eq!(set.icons.len(), 1);
    }

    #[test]
    fn numbers_are_read_as_svg_writes_them() {
        assert_eq!(largest_number(b"M3 18a9 9 0 0 1 18 0z"), 18.0);
        assert_eq!(largest_number(b"1.5.5 -20.25"), 20.25);
        assert_eq!(largest_number(b"2e3 1E+2 7e-1"), 2000.0);
        assert_eq!(largest_number(b"#ff2fff stroke-width=\"2.2\" here"), 2.2);
        assert_eq!(largest_number(b"1e999"), f64::INFINITY);
        assert_eq!(largest_number(b". .."), 0.0);
    }

    #[test]
    fn a_set_gives_at_most_max_icons() {
        let png = png_file(8, 8, png::ColorType::Rgba);
        let entries: Vec<String> = (0..MAX_ICONS + 10)
            .map(|i| format!(r#""minecraft:s{i}": "a.png""#))
            .collect();
        let manifest = format!(r#"{{"format": 1, "sets": {{{}}}}}"#, entries.join(","));
        let set = read(&[(MANIFEST, manifest.as_bytes()), ("a.png", &png)]).unwrap();
        assert_eq!(set.sets.len(), MAX_ICONS);
        assert_eq!(set.problems.len(), 1);
        assert!(set.problems[0].contains("more than 512 icons"));
    }
}
