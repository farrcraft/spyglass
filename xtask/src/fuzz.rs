//! `cargo xtask fuzz <target>`: fuzz a reader of untrusted files with cargo-fuzz on nightly
//! (docs/adr/0036-fuzzing-with-cargo-fuzz.md). The targets are in `fuzz/`, a workspace of their
//! own; what fuzzing makes (the corpus, crashing inputs) stays in its gitignored folders.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use spyglass_data::nbt::{self, Compound, Tag};

use crate::{command, repo_root};

#[derive(clap::Args)]
pub struct Fuzz {
    /// The target: `nbt` (the NBT reader), `region` (a region file's chunk scan), `poi` (a
    /// points-of-interest region file), `pack` (a data pack zip) or `icon_set` (the viewer's
    /// icon sets).
    target: String,
    /// How long to fuzz, in seconds.
    #[arg(long, default_value_t = 60)]
    seconds: u64,
}

pub fn run(args: &Fuzz) -> Result<()> {
    let seeds: fn() -> Vec<(&'static str, Vec<u8>)> = match args.target.as_str() {
        "nbt" => nbt_seeds,
        "region" => region_seeds,
        "poi" => poi_seeds,
        "pack" => pack_seeds,
        "icon_set" => icon_set_seeds,
        other => bail!("no fuzz target {other:?}: use nbt, region, poi, pack or icon_set"),
    };
    let dir = repo_root().join("fuzz");
    let corpus = dir.join("corpus").join(&args.target);
    fs::create_dir_all(&corpus)?;
    // Valid inputs to start from, so the fuzzer explores past the first length check.
    for (name, bytes) in seeds() {
        let path = corpus.join(name);
        if !path.exists() {
            fs::write(&path, bytes)?;
        }
    }
    let mut cmd = command("cargo");
    cmd.current_dir(&dir)
        .args(["+nightly", "fuzz", "run", &args.target]);
    cmd.arg("--")
        .arg(format!("-max_total_time={}", args.seconds));
    if cfg!(windows) {
        // The sanitizer's runtime ships with Visual Studio's MSVC tools, not on PATH.
        let runtime = asan_runtime_dir().context(
            "no clang_rt.asan_dynamic-x86_64.dll found; install Visual Studio's MSVC build tools",
        )?;
        let mut path = OsString::from(runtime);
        path.push(";");
        path.push(std::env::var_os("PATH").unwrap_or_default());
        cmd.env("PATH", path);
    }
    let status = cmd
        .status()
        .context("failed to run cargo +nightly fuzz; install it with rustup toolchain install nightly and cargo install cargo-fuzz")?;
    if !status.success() {
        bail!(
            "fuzzing {} failed; a crashing input is in fuzz/artifacts/{}/",
            args.target,
            args.target
        );
    }
    Ok(())
}

/// Where Visual Studio keeps the 64-bit AddressSanitizer runtime: the newest MSVC tools'
/// `bin/Hostx64/x64` under any edition of any version.
fn asan_runtime_dir() -> Option<PathBuf> {
    let roots = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join("Microsoft Visual Studio"));
    let mut found: Vec<PathBuf> = Vec::new();
    for root in roots {
        for version in children(&root) {
            for edition in children(&version) {
                for tools in children(&edition.join("VC/Tools/MSVC")) {
                    let bin = tools.join("bin/Hostx64/x64");
                    if bin.join("clang_rt.asan_dynamic-x86_64.dll").is_file() {
                        found.push(bin);
                    }
                }
            }
        }
    }
    found.sort();
    found.pop()
}

/// The entries of `dir`, none if it can't be read.
fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect()
}

/// A small `level.dat`-like compound, plain and gzipped.
fn nbt_seeds() -> Vec<(&'static str, Vec<u8>)> {
    let root = sample_chunk(3955);
    vec![
        ("seed-plain.nbt", nbt::write("", &root)),
        ("seed-gzip.nbt", nbt::write_compressed("", &root)),
    ]
}

/// A region file with two uncompressed chunks, one external chunk with no `.mcc` file, and
/// empty locations.
fn region_seeds() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        "seed.mca",
        region_file(vec![
            (0, 3, nbt::write("", &sample_chunk(3955))),
            (1, 3, nbt::write("", &sample_chunk(4189))),
            (2, 3 | 128, Vec::new()),
        ]),
    )]
}

/// A points-of-interest region file: one chunk with a valid section of portal records and a
/// section that isn't valid, and the same chunk zlib-compressed.
fn poi_seeds() -> Vec<(&'static str, Vec<u8>)> {
    let record = |pos: [i32; 3], kind: &str| {
        Tag::Compound(Compound::from([
            ("pos".to_string(), Tag::IntArray(pos.to_vec())),
            ("type".to_string(), Tag::String(kind.to_string())),
            ("free_tickets".to_string(), Tag::Int(0)),
        ]))
    };
    let section = |valid: i8, records: Vec<Tag>| {
        Tag::Compound(Compound::from([
            ("Valid".to_string(), Tag::Byte(valid)),
            ("Records".to_string(), Tag::List(records)),
        ]))
    };
    let chunk = Tag::Compound(Compound::from([
        ("DataVersion".to_string(), Tag::Int(4671)),
        (
            "Sections".to_string(),
            Tag::Compound(Compound::from([
                (
                    "4".to_string(),
                    section(
                        1,
                        vec![
                            record([3, 70, 5], "minecraft:nether_portal"),
                            record([3, 71, 5], "minecraft:nether_portal"),
                            record([9, 64, 9], "minecraft:home"),
                        ],
                    ),
                ),
                ("-1".to_string(), section(0, vec![])),
            ])),
        ),
    ]));
    let plain = nbt::write("", &chunk);
    let mut zlib = Vec::new();
    {
        use std::io::Write as _;
        let mut encoder = flate2::write::ZlibEncoder::new(&mut zlib, flate2::Compression::fast());
        encoder.write_all(&plain).expect("in memory");
        encoder.finish().expect("in memory");
    }
    vec![("seed.mca", region_file(vec![(0, 3, plain), (33, 2, zlib)]))]
}

/// A region file holding `chunks`, each a header index, a compression byte and its body, in
/// sectors after the header.
fn region_file(chunks: Vec<(usize, u8, Vec<u8>)>) -> Vec<u8> {
    let mut file = vec![0_u8; 8192];
    let mut sector = 2_u32;
    for (index, compression, body) in chunks {
        let mut chunk = u32::try_from(body.len() + 1)
            .expect("a small chunk")
            .to_be_bytes()
            .to_vec();
        chunk.push(compression);
        chunk.extend(body);
        let sectors = u32::try_from(chunk.len().div_ceil(4096)).expect("a small chunk");
        let entry = (sector << 8) | sectors;
        file[index * 4..index * 4 + 4].copy_from_slice(&entry.to_be_bytes());
        chunk.resize(sectors as usize * 4096, 0);
        file.extend(chunk);
        sector += sectors;
    }
    file
}

/// Pack zips: one with overlays, a filter and worldgen files, and one of the older format.
fn pack_seeds() -> Vec<(&'static str, Vec<u8>)> {
    use std::io::Write as _;
    let zip = |files: &[(&str, &str)]| {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("a zip in memory");
            zip.write_all(text.as_bytes()).expect("a zip in memory");
        }
        zip.finish().expect("a zip in memory").into_inner()
    };
    vec![
        (
            "seed-overlays.zip",
            zip(&[
                (
                    "pack.mcmeta",
                    r#"{"pack": {"description": "", "min_format": 121, "max_format": [127, 0]},
                        "overlays": {"entries": [{"directory": "o", "min_format": 125, "max_format": 127}]},
                        "filter": {"block": [{"namespace": "minecraft", "path": "worldgen/biome/.*"}]}}"#,
                ),
                ("data/x/worldgen/noise/a.json", "{}"),
                ("o/data/x/worldgen/noise/a.json", "{}"),
                ("data/x/tags/worldgen/biome/b.json", r#"{"values": []}"#),
            ]),
        ),
        (
            "seed-old.zip",
            zip(&[
                (
                    "pack.mcmeta",
                    r#"{"pack": {"description": "", "pack_format": 48, "supported_formats": [48, 57]}}"#,
                ),
                ("data/x/worldgen/biome/c.json", "{}"),
            ]),
        ),
    ]
}

/// Icon sets as the target splits its input into files (`fuzz_targets/icon_set.rs`): a
/// manifest, then `a.png`, `b.svg` and `c.png`, from the viewer's own Pixel set and Classic
/// glyphs.
fn icon_set_seeds() -> Vec<(&'static str, Vec<u8>)> {
    const SEPARATOR: &[u8] = b"\xff\x00\xff";
    let icons = repo_root().join("crates/spyglass-viewer/icons");
    let read = |path: &str| fs::read(icons.join(path)).expect("the viewer's icons");
    let join = |files: &[&[u8]]| files.join(SEPARATOR);
    let manifest = br#"{"format": 1, "name": "Seed", "author": "spyglass", "license": "MIT",
        "pixelated": true,
        "sets": {"minecraft:villages": "a.png", "minecraft:igloos": "b.svg"},
        "structures": {"minecraft:fortress": "c.png", "mod:tower": "missing.png"},
        "features": {"minecraft:monster_room": "a.png"}}"#;
    let village = read("pixel/village.png");
    let igloo = read("igloo.svg");
    let fortress = read("pixel/nether_fortress.png");
    vec![
        ("seed-set", join(&[manifest, &village, &igloo, &fortress])),
        ("seed-pixel-manifest", read("pixel/icon-set.json")),
    ]
}

/// A compound with the shapes saves use: a data version, a string, a list and arrays.
fn sample_chunk(data_version: i32) -> Tag {
    Tag::Compound(Compound::from([
        ("DataVersion".to_string(), Tag::Int(data_version)),
        ("Status".to_string(), Tag::String("minecraft:full".into())),
        (
            "sections".to_string(),
            Tag::List(vec![Tag::Compound(Compound::from([(
                "Y".to_string(),
                Tag::Byte(-4),
            )]))]),
        ),
        ("Heightmaps".to_string(), Tag::LongArray(vec![0, -1, 7])),
        ("Biomes".to_string(), Tag::IntArray(vec![1, 2, 3])),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_are_valid() {
        for (_, bytes) in nbt_seeds() {
            assert!(nbt::read(&bytes).is_ok() || nbt::read_compressed(&bytes).is_ok());
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("r.0.0.mca");
        fs::write(&path, &region_seeds()[0].1).unwrap();
        let counts = spyglass_world::region::file_versions(&path).unwrap();
        assert_eq!(
            counts.by_version.into_iter().collect::<Vec<_>>(),
            [(3955, 1), (4189, 1)]
        );
        assert_eq!(counts.unreadable, 1);
        fs::write(&path, &poi_seeds()[0].1).unwrap();
        let index = spyglass_world::poi::read(dir.path(), -4..=19);
        assert_eq!(index.chunks.len(), 2);
        assert_eq!(index.unreadable_chunks, 0);
        assert_eq!(index.portals().count(), 4);
    }
}
