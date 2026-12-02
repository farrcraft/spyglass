//! An icon set from any bytes, read as the viewer reads a folder from its icon sets folder
//! (ADR 0084): the input splits at each `SEPARATOR` into the manifest, then `a.png`, `b.svg`,
//! `c.png` and more PNG files, which a manifest may name. Every icon it gives is looked up. A
//! set the reader can't use is an error, and a file it can't is a problem; panics, aborts and
//! hangs aren't fine.
#![no_main]

use libfuzzer_sys::fuzz_target;

// The viewer is a program, not a library: its reader is compiled in from its source, as it
// knows no egui.
#[path = "../../crates/spyglass-viewer/src/icon_set.rs"]
mod icon_set;

/// Where the input splits into files.
const SEPARATOR: &[u8] = b"\xff\x00\xff";

/// The name of the input's `index`th file.
fn name(index: usize) -> String {
    match index {
        0 => icon_set::MANIFEST.to_string(),
        1 => "a.png".to_string(),
        2 => "b.svg".to_string(),
        3 => "c.png".to_string(),
        n => format!("f{n}.png"),
    }
}

fuzz_target!(|data: &[u8]| {
    let mut parts: Vec<&[u8]> = Vec::new();
    let mut rest = data;
    while let Some(at) = rest
        .windows(SEPARATOR.len())
        .position(|window| window == SEPARATOR)
    {
        parts.push(&rest[..at]);
        rest = &rest[at + SEPARATOR.len()..];
    }
    parts.push(rest);
    let names: Vec<String> = (0..parts.len()).map(name).collect();
    let Ok(set) = icon_set::IconSet::read(names.iter().map(String::as_str).zip(parts)) else {
        return;
    };
    // Pixel art keeps its size; anything else is scaled.
    let _drawn_whole = set.pixelated;
    for icon in &set.icons {
        if let icon_set::Picture::Pixels { side, rgba } = &icon.picture {
            assert_eq!(rgba.len(), (*side * *side * 4) as usize);
            assert!(icon_set::PNG_SIDES.contains(side));
        }
    }
    let _ = set.structure("minecraft:village_plains", "minecraft:villages");
    let _ = set.feature("minecraft:monster_room");
});
