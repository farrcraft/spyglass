//! Exporting the view: the map area on screen, drawn by the library's `Session::render`, and the
//! `spyglass render` command that draws the same image (`docs/specs/render.md`).

use std::path::PathBuf;

use spyglass::{
    Dimension, MAX_FEATURE_SCALE, MAX_SLIME_SCALE, MAX_UNDERGROUND_SCALE, MapArea, Pin,
};

use crate::view::View;

/// The map area on screen: `size` pixels, with the view's centre block in pixel `size / 2`, as
/// the map draws it.
pub fn visible_area(view: &View, size: [u32; 2]) -> Option<MapArea> {
    let [x, z] = view.block_at([0.0, 0.0]).map(|b| b as i32);
    MapArea::centred_on([x, z], size, view.scale, view.y).ok()
}

/// Where the world and seed come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A seed, with the game version of its bundle.
    Seed { seed: i64, version: String },
    /// A world save's folder.
    Save(PathBuf),
}

/// An image of the map: what to draw, as `spyglass render` takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// The blocks drawn, at the map's scale and height.
    pub area: MapArea,
    /// The world: a seed or a save.
    pub source: Source,
    /// The dimension drawn.
    pub dimension: Dimension,
    /// The bundles folder, if it isn't `spyglass render`'s default.
    pub bundles: Option<PathBuf>,
    /// Structure ids and `#tags` to mark.
    pub structures: Vec<String>,
    /// Placed feature ids, drawn up close.
    pub features: Vec<String>,
    /// The item whose loot containers are ringed, up close; empty for none.
    pub loot: String,
    /// Biome ids to keep bright.
    pub highlight: Vec<String>,
    // The layers, as the library's `Layers` names them.
    /// Tied biome cells as a checker.
    pub ties: bool,
    /// Slime chunks.
    pub slime_chunks: bool,
    /// A save's generated chunks, for a save.
    pub generated: bool,
    /// Generated chunks shaded by inhabited time.
    pub inhabited: bool,
    /// The world spawn.
    pub spawn: bool,
    /// Structure starts decided with the seed's terrain.
    pub confirm: bool,
    /// Shading by terrain height.
    pub relief: bool,
    /// Biomes at the surface.
    pub surface: bool,
    /// Ore veins at the area's height.
    pub veins: bool,
    /// Noise caves at the area's height.
    pub noise_caves: bool,
    /// Carvers' caves and canyons at the area's height.
    pub carvers: bool,
    /// The flower bone meal grows at the area's height.
    pub flowers: bool,
    /// With flowers, the one flower shown, by block id.
    pub flower: Option<String>,
    /// The user's markers in view.
    pub pins: Vec<Pin>,
}

/// `text` as one shell argument: quoted if it has spaces or quotes.
pub fn quote(text: &str) -> String {
    if !text.is_empty() && !text.contains([' ', '"', '\'', '#', '&', ';', '|', '$']) {
        text.to_string()
    } else {
        format!("\"{}\"", text.replace('"', "\\\""))
    }
}

impl Export {
    /// The `spyglass render` arguments for this image, writing `output`.
    pub fn args(&self, output: &str) -> Vec<String> {
        let mut args = vec!["render".to_string()];
        let mut add = |flag: &str, value: String| {
            args.push(flag.to_string());
            args.push(value);
        };
        match &self.source {
            Source::Seed { seed, version } => {
                add("--seed", seed.to_string());
                add("--game-version", version.clone());
            }
            Source::Save(dir) => add("--world", dir.display().to_string()),
        }
        if let Some(dir) = &self.bundles {
            add("--bundles", dir.display().to_string());
        }
        // The Overworld is the default whenever --centre is given.
        match self.dimension {
            Dimension::Overworld => {}
            Dimension::Nether => add("--dimension", "nether".to_string()),
            Dimension::End => add("--dimension", "end".to_string()),
        }
        let [w, h] = self.area.size;
        let scale = i64::from(self.area.scale);
        let centre = [0, 1].map(|axis| {
            i64::from(self.area.min[axis]) + i64::from(self.area.size[axis] / 2) * scale
        });
        add("--centre", format!("{},{}", centre[0], centre[1]));
        add("--size", format!("{w}x{h}"));
        add("--scale", self.area.scale.to_string());
        add("--y", self.area.y.to_string());
        if !self.structures.is_empty() {
            add("--structures", self.structures.join(","));
        }
        if !self.features.is_empty() && self.area.scale <= MAX_FEATURE_SCALE {
            add("--features", self.features.join(","));
        }
        if !self.loot.is_empty() && self.area.scale <= MAX_FEATURE_SCALE {
            add("--loot", self.loot.clone());
        }
        if !self.highlight.is_empty() {
            add("--highlight", self.highlight.join(","));
        }
        if self.ties {
            args.push("--ties".to_string());
        }
        if self.slime_chunks && self.area.scale <= MAX_SLIME_SCALE {
            args.push("--slime".to_string());
        }
        if self.generated
            && self.area.scale <= MAX_SLIME_SCALE
            && matches!(self.source, Source::Save(_))
        {
            args.push("--generated".to_string());
            if self.inhabited {
                args.push("--inhabited".to_string());
            }
        }
        if self.spawn {
            args.push("--spawn".to_string());
        }
        if self.confirm && !self.structures.is_empty() {
            args.push("--confirm".to_string());
        }
        if self.relief {
            args.push("--relief".to_string());
        }
        if self.surface {
            args.push("--surface".to_string());
        }
        if self.area.scale <= MAX_UNDERGROUND_SCALE {
            for (on, flag) in [
                (self.veins, "--veins"),
                (self.noise_caves, "--caves"),
                (self.carvers, "--carvers"),
            ] {
                if on {
                    args.push(flag.to_string());
                }
            }
        }
        match (&self.flower, self.flowers) {
            (Some(flower), true) => {
                args.push("--flower".to_string());
                args.push(quote(flower));
            }
            (None, true) => args.push("--flowers".to_string()),
            _ => {}
        }
        for pin in &self.pins {
            let [r, g, b] = pin.colour;
            let [x, z] = pin.position;
            args.push("--pin".to_string());
            args.push(format!("{x},{z},#{r:02x}{g:02x}{b:02x}"));
        }
        args.push("-o".to_string());
        args.push(output.to_string());
        args
    }

    /// The command line, for pasting into a shell.
    pub fn command(&self, output: &str) -> String {
        let args: Vec<String> = self.args(output).iter().map(|a| quote(a)).collect();
        format!("spyglass {}", args.join(" "))
    }
}

/// An export of seed -5 with most layers on, for tests.
#[cfg(test)]
pub(crate) fn example() -> Export {
    Export {
        area: MapArea::centred_on([1000, -336], [1013, 775], 8, 70).unwrap(),
        source: Source::Seed {
            seed: -5,
            version: "26.3".into(),
        },
        dimension: Dimension::Overworld,
        bundles: None,
        structures: vec![
            "minecraft:village_plains".into(),
            "minecraft:stronghold".into(),
        ],
        features: vec!["minecraft:monster_room".into()],
        loot: String::new(),
        highlight: vec!["minecraft:river".into()],
        ties: true,
        slime_chunks: true,
        generated: false,
        inhabited: false,
        spawn: true,
        confirm: true,
        relief: true,
        surface: false,
        veins: true,
        noise_caves: true,
        carvers: true,
        flowers: false,
        flower: None,
        pins: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_export_is_the_area_on_screen() {
        // The map puts the view's centre block in pixel size / 2, as `centred_on` does.
        let view = View {
            centre: [1000.7, -333.2],
            scale: 8,
            y: 70,
        };
        let area = visible_area(&view, [1013, 775]).unwrap();
        let [x, z] = view.block_at([0.0, 0.0]);
        assert_eq!(area.pixel([x as i32, z as i32]), [506, 387]);
        assert_eq!(area.size, [1013, 775]);
        assert_eq!((area.scale, area.y), (8, 70));
        assert_eq!(area.min, [1000 - 506 * 8, -336 - 387 * 8]);
    }

    #[test]
    fn the_command_says_what_the_export_draws() {
        let export = example();
        // Underground layers aren't drawn past scale 4, so the command doesn't ask for them;
        // terrain layers are drawn at every scale.
        assert_eq!(
            export.command("map.png"),
            "spyglass render --seed -5 --game-version 26.3 --centre 1000,-336 --size 1013x775 \
             --scale 8 --y 70 --structures minecraft:village_plains,minecraft:stronghold \
             --highlight minecraft:river --ties --slime --spawn --confirm --relief -o map.png"
        );
        let close = Export {
            area: MapArea::centred_on([0, 0], [10, 10], 4, 64).unwrap(),
            structures: Vec::new(),
            surface: true,
            ..export.clone()
        };
        assert!(close.command("map.png").ends_with(
            "--ties --slime --spawn --relief --surface --veins --caves --carvers -o map.png"
        ));
        // The CLI centres --centre with `centred_on`, which gives back the same area.
        assert_eq!(
            MapArea::centred_on([1000, -336], export.area.size, 8, 70).unwrap(),
            export.area
        );

        // Slime chunks aren't drawn past scale 16, so the command doesn't ask for them; paths
        // with spaces are quoted.
        let export = Export {
            area: MapArea::centred_on([0, 0], [10, 10], 32, 64).unwrap(),
            source: Source::Save(PathBuf::from("C:/saves/My World")),
            dimension: Dimension::Overworld,
            bundles: Some(PathBuf::from("D:/bundles")),
            structures: Vec::new(),
            features: Vec::new(),
            loot: String::new(),
            highlight: Vec::new(),
            ties: false,
            slime_chunks: true,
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
            pins: vec![
                Pin {
                    position: [-3, 4],
                    colour: [0xf0, 0xb0, 0x30],
                },
                Pin {
                    position: [10, -20],
                    colour: [0x4c, 0x8f, 0xf0],
                },
            ],
        };
        assert_eq!(
            export.command("out dir/map.png"),
            "spyglass render --world \"C:/saves/My World\" --bundles D:/bundles --centre 0,0 \
             --size 10x10 --scale 32 --y 64 --pin \"-3,4,#f0b030\" --pin \"10,-20,#4c8ff0\" \
             -o \"out dir/map.png\""
        );
        let nether = Export {
            dimension: Dimension::Nether,
            ..export
        };
        assert!(
            nether
                .command("m.png")
                .contains("--bundles D:/bundles --dimension nether --centre 0,0")
        );
    }
}
