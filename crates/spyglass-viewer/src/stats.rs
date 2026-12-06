//! The Area tab's request: the area, sampling and what to count, as the library's
//! `AreaRequest` and as the `spyglass stats` command that gives the same numbers
//! (`docs/specs/area-statistics.md`).

use std::path::PathBuf;

use spyglass::{AreaRequest, BiomeHeight, Dimension, MapArea, StatsArea, World};

use crate::export::{Source, quote};

/// Which seeds the Area tab counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seeds {
    /// The seed shown, from its save where it has one.
    #[default]
    Shown,
    /// The pinned seeds.
    Pinned,
    /// The last search's results.
    Results,
}

/// What the Area tab asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsJob {
    /// The area: the visible map's blocks, or a rectangle dragged on it.
    pub area: StatsArea,
    /// The step, or `None` for the library's choice.
    pub step: Option<u32>,
    /// Whether biomes are sampled at the surface, as the map draws them with surface biomes.
    pub surface: bool,
    /// The height biomes are sampled at otherwise: the map's.
    pub y: i32,
    /// Structure ids and `#tags` to count (none when empty), or `None` for every one the
    /// dimension generates. The command can't ask for none, so it then counts every one: the
    /// panel's numbers are still the command's, which only has more.
    pub structures: Option<Vec<String>>,
    /// Decide starts with each seed's terrain.
    pub confirm: bool,
    /// Feature ids to count.
    pub features: Vec<String>,
    /// Count slime chunks.
    pub slime: bool,
    /// Biome ids and `#tags` whose patches to find.
    pub patches: Vec<String>,
    /// Where the world comes from: for a seed, the version; for a save, its folder.
    pub source: Source,
    /// The seeds, when they aren't the source's own.
    pub seeds: Vec<i64>,
    /// The dimension.
    pub dimension: Dimension,
    /// The bundles folder, if it isn't the CLI's default.
    pub bundles: Option<PathBuf>,
}

/// The blocks of `area`, corners included, as the box statistics are taken over.
pub fn area_box(area: &MapArea) -> StatsArea {
    let scale = i64::from(area.scale);
    let max = [0, 1].map(|d| {
        let end = i64::from(area.min[d]) + i64::from(area.size[d]) * scale - 1;
        end.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    });
    StatsArea::Box { min: area.min, max }
}

/// The rectangle from one dragged corner to the other, both blocks included.
pub fn dragged_box(from: [i32; 2], to: [i32; 2]) -> StatsArea {
    StatsArea::Box {
        min: [from[0].min(to[0]), from[1].min(to[1])],
        max: [from[0].max(to[0]), from[1].max(to[1])],
    }
}

impl StatsJob {
    /// The library's request, resolved against `world`.
    pub fn request(&self, world: &World) -> Result<AreaRequest, String> {
        let text = |e: spyglass::Error| e.to_string();
        let mut request = AreaRequest::new(self.area);
        request.step = self.step;
        request.biome_height = if self.surface {
            BiomeHeight::Surface
        } else {
            BiomeHeight::At(self.y)
        };
        if let Some(structures) = &self.structures {
            request.structures = Some(
                structures
                    .iter()
                    .map(|s| world.structure_query(s))
                    .collect::<Result<_, _>>()
                    .map_err(text)?,
            );
        }
        request.confirm = self.confirm;
        request.features = self
            .features
            .iter()
            .map(|f| world.feature_query(f))
            .collect::<Result<_, _>>()
            .map_err(text)?;
        request.slime_chunks = self.slime;
        request.patches = self
            .patches
            .iter()
            .map(|b| world.biome_query(b))
            .collect::<Result<_, _>>()
            .map_err(text)?;
        Ok(request)
    }

    /// The `spyglass stats` arguments that give the same numbers.
    pub fn args(&self) -> Vec<String> {
        fn pair(args: &mut Vec<String>, flag: &str, value: String) {
            args.push(flag.to_string());
            args.push(value);
        }
        let mut args = vec!["stats".to_string()];
        match &self.source {
            Source::Seed { seed, version } => {
                if self.seeds.is_empty() {
                    pair(&mut args, "--seed", seed.to_string());
                }
                pair(&mut args, "--game-version", version.clone());
            }
            Source::Save(dir) => pair(&mut args, "--world", dir.display().to_string()),
        }
        for seed in &self.seeds {
            pair(&mut args, "--seed", seed.to_string());
        }
        if let Some(dir) = &self.bundles {
            pair(&mut args, "--bundles", dir.display().to_string());
        }
        match self.dimension {
            Dimension::Overworld => {}
            Dimension::Nether => pair(&mut args, "--dimension", "nether".to_string()),
            Dimension::End => pair(&mut args, "--dimension", "end".to_string()),
        }
        match self.area {
            StatsArea::Box { min, max } => {
                pair(&mut args, "--min", format!("{},{}", min[0], min[1]));
                pair(&mut args, "--max", format!("{},{}", max[0], max[1]));
            }
            StatsArea::Disc { centre, radius } => {
                pair(
                    &mut args,
                    "--centre",
                    format!("{},{}", centre[0], centre[1]),
                );
                pair(&mut args, "--radius", radius.to_string());
            }
            _ => {}
        }
        if let Some(step) = self.step {
            pair(&mut args, "--step", step.to_string());
        }
        if self.surface {
            args.push("--surface".to_string());
        } else if self.y != 64 {
            pair(&mut args, "--y", self.y.to_string());
        }
        if let Some(structures) = self.structures.as_ref().filter(|s| !s.is_empty()) {
            pair(&mut args, "--structures", structures.join(","));
        }
        if self.confirm {
            args.push("--confirm".to_string());
        }
        if !self.features.is_empty() {
            pair(&mut args, "--features", self.features.join(","));
        }
        if self.slime {
            args.push("--slime".to_string());
        }
        if !self.patches.is_empty() {
            pair(&mut args, "--patches", self.patches.join(","));
        }
        args
    }

    /// The command line, for pasting into a shell.
    pub fn command(&self) -> String {
        let args: Vec<String> = self.args().iter().map(|a| quote(a)).collect();
        format!("spyglass {}", args.join(" "))
    }
}

/// A job counting seed 7's slime chunks and plains patches, for tests.
#[cfg(test)]
pub(crate) fn example() -> StatsJob {
    StatsJob {
        area: StatsArea::Box {
            min: [-500, -300],
            max: [700, 400],
        },
        step: Some(32),
        surface: false,
        y: 64,
        structures: None,
        confirm: false,
        features: Vec::new(),
        slime: true,
        patches: vec!["minecraft:plains".to_string()],
        source: Source::Seed {
            seed: 7,
            version: "test".to_string(),
        },
        seeds: Vec::new(),
        dimension: Dimension::Overworld,
        bundles: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::example as job;

    /// The command `spyglass-cli`'s `stats` tests run (`json_is_the_library_s_answer`): it
    /// must stay the one the viewer copies for this job, so the CLI's numbers are the panel's.
    #[test]
    fn the_copied_command_is_the_cli_s() {
        assert_eq!(
            job().command(),
            "spyglass stats --seed 7 --game-version test --min -500,-300 --max 700,400 \
             --step 32 --slime --patches minecraft:plains"
        );
        let many = StatsJob {
            seeds: vec![3, -12],
            surface: true,
            structures: Some(vec!["#minecraft:village".to_string()]),
            dimension: Dimension::Nether,
            ..job()
        };
        assert_eq!(
            many.command(),
            "spyglass stats --game-version test --seed 3 --seed -12 --dimension nether \
             --min -500,-300 --max 700,400 --step 32 --surface \
             --structures \"#minecraft:village\" --slime --patches minecraft:plains"
        );
    }

    #[test]
    fn areas_are_the_blocks_shown() {
        let area = MapArea {
            min: [-64, 32],
            size: [100, 50],
            scale: 4,
            y: 64,
        };
        assert_eq!(
            area_box(&area),
            StatsArea::Box {
                min: [-64, 32],
                max: [335, 231]
            }
        );
        assert_eq!(
            dragged_box([10, -5], [-3, 7]),
            StatsArea::Box {
                min: [-3, -5],
                max: [10, 7]
            }
        );
    }
}
