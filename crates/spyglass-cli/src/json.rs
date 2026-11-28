//! The `--json` output, as types (`docs/specs/cli-json.md`). Every answer is a [`Header`] and the
//! command's own fields. Keys are printed sorted, so field order here doesn't matter.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::Serialize;
use spyglass::{
    Dimension, SaveDetails, SaveHoldings, SaveLocation, SaveReport, SaveSubject, SaveWarning,
    SpawnOrigin, StructureLayout, UncheckedVersion,
};

/// The `--json` format version.
pub const FORMAT: u32 = 1;

/// Prints `value` as pretty JSON with sorted keys.
pub fn print(value: &impl Serialize) -> Result<()> {
    // Through Value, whose maps are sorted, so the order never depends on field order.
    out!(
        "{}",
        serde_json::to_string_pretty(&serde_json::to_value(value)?)?
    );
    Ok(())
}

/// A path as a JSON string. Text that isn't valid Unicode is replaced.
pub fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A command's answer: the header, then its fields.
#[derive(Serialize)]
pub struct Answer<'a, T: Serialize> {
    #[serde(flatten)]
    pub header: Header<'a>,
    #[serde(flatten)]
    pub body: T,
}

/// The fields every locate answer starts with.
#[derive(Serialize)]
pub struct Header<'a> {
    pub format: u32,
    pub command: &'a str,
    pub version: &'a str,
    pub dimension: &'a str,
    pub seed: i64,
    /// With `--world`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldRef>,
    /// With `--world`, or for a bundle whose version wasn't checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<Warning>>,
}

/// The save an answer is for.
#[derive(Serialize)]
pub struct WorldRef {
    pub name: String,
    pub dir: String,
}

#[derive(Serialize)]
pub struct Warning {
    pub kind: &'static str,
    pub message: String,
    /// For a `data_pack` warning, why (`PackConcern::kind`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concern: Option<&'static str>,
    /// For a warning about one dimension.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimension: Option<&'static str>,
    /// For a save's warning, the item of `world info`'s report it's about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
}

/// What a save's warning is about (`SaveWarning::subject`).
#[derive(Serialize)]
pub struct About {
    /// `setting`, `pack`, `dimension` or `holdings`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimension: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
}

impl About {
    fn new(subject: &SaveSubject) -> Self {
        About {
            kind: subject.kind(),
            setting: subject.setting().map(spyglass::Setting::kind),
            dimension: subject.dimension().map(Dimension::id),
            pack: subject.pack().map(str::to_string),
        }
    }
}

impl Warning {
    pub fn new(w: &SaveWarning) -> Self {
        Warning {
            kind: w.kind(),
            message: w.to_string(),
            concern: match w {
                SaveWarning::DataPack { concern, .. } => Some(concern.kind()),
                _ => None,
            },
            dimension: w.dimension().map(Dimension::id),
            about: Some(About::new(&w.subject())),
        }
    }
}

pub fn warnings(report: &SaveReport) -> Vec<Warning> {
    report.warnings.iter().map(Warning::new).collect()
}

/// The save's warnings with `--world`, and the bundle's if its version wasn't checked. `None`
/// when there's no save and nothing to say, so the field is left out.
pub fn all_warnings(
    report: Option<&SaveReport>,
    unchecked: Option<UncheckedVersion>,
) -> Option<Vec<Warning>> {
    let mut all = report.map(warnings);
    if let Some(unchecked) = unchecked {
        all.get_or_insert_default().push(Warning {
            kind: unchecked.kind(),
            message: unchecked.to_string(),
            concern: None,
            dimension: None,
            about: None,
        });
    }
    all
}

#[derive(Serialize)]
pub struct Xz {
    pub x: i32,
    pub z: i32,
}

#[derive(Serialize)]
pub struct Xyz {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Serialize)]
pub struct StructureAnswer<'a> {
    pub target: &'a str,
    /// `locate` (the game's `/locate` answer) or `nearest`.
    pub mode: &'static str,
    pub from: [i32; 3],
    pub radius: i32,
    pub confirmed: bool,
    pub complete: bool,
    pub certain_answer: Option<usize>,
    pub hits: Vec<StructureHit<'a>>,
}

#[derive(Serialize)]
pub struct StructureHit<'a> {
    pub position: Xz,
    pub chunk: [i32; 2],
    pub set: &'a str,
    pub structures: &'a [String],
    pub certain: bool,
    /// `save` where the start is the save's own (ADR 0071), else `seed`.
    pub source: &'static str,
    pub blocks_away: i32,
    /// With `--bounds`, where the structure that starts is known and is a jigsaw or a
    /// mineshaft.
    pub bounds: Option<Bounds>,
}

/// A jigsaw structure's or a mineshaft's bounds.
#[derive(Serialize)]
pub struct Bounds {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub pieces: usize,
}

impl Bounds {
    pub fn new(layout: &StructureLayout) -> Self {
        Bounds {
            min: layout.bounds.min,
            max: layout.bounds.max,
            pieces: layout.pieces.len(),
        }
    }
}

/// `blocks --at`: one block.
#[derive(Serialize)]
pub struct BlockAnswer<'a> {
    pub carvers: bool,
    pub position: [i32; 3],
    pub block: &'a str,
    pub certain: bool,
}

/// `blocks --column` and `--chunk`: columns of blocks.
#[derive(Serialize)]
pub struct BlocksAnswer {
    pub carvers: bool,
    pub min_y: i32,
    pub columns: Vec<BlockColumn>,
}

/// A column's blocks from `min_y` up, as runs of one state, and the y of each block that
/// depends on a tied biome.
#[derive(Serialize)]
pub struct BlockColumn {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<(String, usize)>,
    pub uncertain: Vec<i32>,
}

impl BlockColumn {
    pub fn new([x, z]: [i32; 2], column: &spyglass::BlockColumn) -> Self {
        let mut blocks: Vec<(String, usize)> = Vec::new();
        for b in &column.blocks {
            match blocks.last_mut() {
                Some((block, n)) if *block == b.block => *n += 1,
                _ => blocks.push((b.block.clone(), 1)),
            }
        }
        let uncertain = (column.min_y..)
            .zip(&column.blocks)
            .filter(|(_, b)| !b.certain)
            .map(|(y, _)| y)
            .collect();
        BlockColumn {
            x,
            z,
            blocks,
            uncertain,
        }
    }
}

/// `heights`: rows of columns, z outer and x inner.
#[derive(Serialize)]
pub struct HeightsAnswer<'a> {
    pub heightmap: &'static str,
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub heights: Vec<&'a [i32]>,
}

#[derive(Serialize)]
pub struct BiomeAnswer<'a> {
    pub target: &'a str,
    pub from: [i32; 3],
    pub radius: i32,
    pub hits: Vec<BiomeHit<'a>>,
}

#[derive(Serialize)]
pub struct BiomeHit<'a> {
    pub position: Xyz,
    pub biome: &'a str,
    pub tied: &'a [String],
    pub certain: bool,
    pub blocks_away: i32,
}

#[derive(Serialize)]
pub struct FeatureLocateAnswer<'a> {
    pub target: &'a str,
    pub from: [i32; 3],
    pub radius: i32,
    pub complete: bool,
    pub hits: Vec<FeatureHit<'a>>,
}

#[derive(Serialize)]
pub struct FeaturesInAnswer<'a> {
    pub target: &'a str,
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub features: Vec<FeatureHit<'a>>,
}

#[derive(Serialize)]
pub struct FeatureHit<'a> {
    pub feature: &'a str,
    pub position: Xyz,
    pub certain: bool,
    pub likely: bool,
    pub reason: Option<&'a str>,
    pub neighbours_checked: bool,
    pub neighbours: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks_away: Option<i32>,
}

impl<'a> FeatureHit<'a> {
    pub fn new(f: &'a spyglass::FoundFeature, from: Option<[i32; 3]>) -> Self {
        let [x, y, z] = f.position;
        FeatureHit {
            feature: &f.feature,
            position: Xyz { x, y, z },
            certain: f.certain,
            likely: f.likely,
            reason: f.reason.as_deref(),
            neighbours_checked: f.neighbours != spyglass::Neighbours::NotChecked,
            neighbours: match &f.neighbours {
                spyglass::Neighbours::Could(why) => Some(why),
                _ => None,
            },
            blocks_away: from.map(|o| {
                let (dx, dz) = (i64::from(x - o[0]), i64::from(z - o[2]));
                ((dx * dx + dz * dz) as f64).sqrt() as i32
            }),
        }
    }
}

#[derive(Serialize)]
pub struct SlimeAnswer {
    pub from: [i32; 3],
    pub radius: i32,
    pub chunks: Vec<[i32; 2]>,
}

#[derive(Serialize)]
pub struct SpawnAnswer {
    pub chunk: [i32; 2],
    pub position: Option<Xz>,
    pub platform_dependent: bool,
}

impl SpawnAnswer {
    pub fn new(origin: &SpawnOrigin) -> Self {
        SpawnAnswer {
            chunk: origin.chunk,
            position: origin.position.map(|[x, _, z]| Xz { x, z }),
            platform_dependent: origin.platform_dependent,
        }
    }
}

/// `render`.
#[derive(Serialize)]
pub struct RenderAnswer<'a> {
    pub output: String,
    pub area: Area,
    pub layers: RenderLayers<'a>,
    pub structures: Vec<StructureMark<'a>>,
    pub features: Vec<FeatureHit<'a>>,
    pub containers: Vec<Container<'a>>,
    pub slime_chunks: Vec<[i32; 2]>,
    pub generated: Vec<GeneratedChunk>,
    pub spawn: Option<SpawnAnswer>,
    pub pins: Vec<PinMark>,
}

/// A pin on a map.
#[derive(Serialize)]
pub struct PinMark {
    pub position: Xz,
    /// `#rrggbb`.
    pub colour: String,
}

impl PinMark {
    pub fn new(pin: &spyglass::Pin) -> PinMark {
        let [r, g, b] = pin.colour;
        PinMark {
            position: Xz {
                x: pin.position[0],
                z: pin.position[1],
            },
            colour: format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }
}

#[derive(Serialize)]
pub struct Area {
    pub min: [i32; 2],
    pub size: [u32; 2],
    pub scale: u32,
    pub y: i32,
}

#[derive(Serialize)]
pub struct RenderLayers<'a> {
    pub biomes: bool,
    pub ties: bool,
    pub highlight: &'a [String],
    pub structures: &'a [String],
    pub features: &'a [String],
    pub loot: Option<&'a str>,
    pub slime_chunks: bool,
    pub generated: bool,
    pub inhabited: bool,
    pub spawn: bool,
    pub confirm: bool,
    pub relief: bool,
    pub surface: bool,
    pub veins: bool,
    pub noise_caves: bool,
    pub carvers: bool,
    pub flowers: bool,
    pub flower: Option<&'a str>,
}

/// A structure marker on a map.
#[derive(Serialize)]
pub struct StructureMark<'a> {
    pub position: Xz,
    pub chunk: [i32; 2],
    pub set: &'a str,
    pub structures: &'a [String],
    pub certain: bool,
    /// `save` or `seed`, as a locate hit's.
    pub source: &'static str,
}

/// A chunk a `--world` save has generated, on a map.
#[derive(Serialize)]
pub struct GeneratedChunk {
    pub chunk: [i32; 2],
    pub full: bool,
    pub older: bool,
    pub readable: bool,
    pub inhabited_time: Option<i64>,
}

impl GeneratedChunk {
    pub fn new(c: &spyglass::GeneratedChunk) -> Self {
        GeneratedChunk {
            chunk: c.chunk,
            full: c.full,
            older: c.older,
            readable: c.readable,
            inhabited_time: c.inhabited_time,
        }
    }
}

/// A save's summary: what it says, and what spyglass makes of it.
#[derive(Serialize)]
pub struct Save<'a> {
    pub name: &'a str,
    pub dir: String,
    pub data_version: Option<i32>,
    pub version_name: Option<&'a str>,
    pub seed: i64,
    pub generate_structures: bool,
    pub data_packs: &'a [String],
    /// Deprecated: `world info`'s `packs` has each pack, applied or not.
    pub applied_packs: Vec<AppliedPack<'a>>,
    pub spawn: Option<Location<'a>>,
    pub player: Option<Location<'a>>,
    pub bundle: Option<String>,
    pub answerable: bool,
    pub answerable_dimensions: Vec<&'static str>,
    pub warnings: Vec<Warning>,
}

/// A data pack spyglass applies to the save.
#[derive(Serialize)]
pub struct AppliedPack<'a> {
    pub name: &'a str,
    /// SHA-1 over the pack's files, to tell versions of a pack apart.
    pub hash: &'a str,
    pub worldgen_files: usize,
}

#[derive(Serialize)]
pub struct Location<'a> {
    pub dimension: &'a str,
    pub position: [f64; 3],
}

impl<'a> Save<'a> {
    pub fn new(report: &'a SaveReport) -> Self {
        let save = &report.save;
        let location = |l: &'a SaveLocation| Location {
            dimension: &l.dimension,
            position: l.pos,
        };
        Save {
            name: &save.name,
            dir: path(&save.dir),
            data_version: save.data_version,
            version_name: save.version_name.as_deref(),
            seed: save.seed,
            generate_structures: save.generate_structures,
            data_packs: &save.enabled_packs,
            applied_packs: report
                .packs
                .iter()
                .map(|p| AppliedPack {
                    name: p.name(),
                    hash: p.hash(),
                    worldgen_files: p.worldgen_files(),
                })
                .collect(),
            spawn: save.spawn.as_ref().map(location),
            player: save.player.as_ref().map(location),
            bundle: report.bundle.as_ref().map(|b| path(&b.dir)),
            answerable: report.answerable(),
            answerable_dimensions: Dimension::ALL
                .into_iter()
                .filter(|&d| report.bundle.is_some() && report.answerable_in(d))
                .map(Dimension::id)
                .collect(),
            warnings: warnings(report),
        }
    }
}

/// `world info`: the save's summary, and the report of what spyglass read from it
/// (`SaveReport::details`).
#[derive(Serialize)]
pub struct WorldInfo<'a> {
    pub format: u32,
    pub command: &'static str,
    #[serde(flatten)]
    pub save: Save<'a>,
    /// Dimensions the save's packs can't be applied in, and why: the `pack_error` warnings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pack_errors: Vec<PackError>,
    pub settings: Vec<Setting<'a>>,
    pub packs: Vec<SavePack<'a>>,
    pub dimensions: Vec<SaveDimension<'a>>,
}

impl<'a> WorldInfo<'a> {
    pub fn new(report: &'a SaveReport, details: &'a SaveDetails) -> Self {
        let mut save = Save::new(report);
        save.warnings = details.warnings.iter().map(Warning::new).collect();
        WorldInfo {
            format: FORMAT,
            command: "world info",
            save,
            pack_errors: details
                .warnings
                .iter()
                .filter_map(|w| match w {
                    SaveWarning::PackError {
                        dimension, message, ..
                    } => Some(PackError {
                        dimension: dimension.id(),
                        message: message.clone(),
                    }),
                    _ => None,
                })
                .collect(),
            settings: details
                .settings
                .iter()
                .map(|s| Setting {
                    setting: s.setting.kind(),
                    dimension: s.setting.dimension().map(Dimension::id),
                    value: &s.value,
                    file: &s.source.file,
                    field: &s.source.field,
                    present: s.source.present,
                    decides: s.decides(),
                })
                .collect(),
            packs: details
                .packs
                .iter()
                .map(|p| {
                    let applied = report.packs.iter().find(|a| a.name() == p.name);
                    SavePack {
                        name: &p.name,
                        used: p.used.kind(),
                        hash: applied.map(spyglass::Pack::hash),
                        answers: p.answers.iter().map(|a| a.name()).collect(),
                        changes: p.changes.as_ref().map(|c| &c.registries),
                    }
                })
                .collect(),
            dimensions: details
                .dimensions
                .iter()
                .map(|d| SaveDimension {
                    dimension: d.dimension.id(),
                    region: path(&d.region),
                    answerable: d.answerable,
                    holdings: d.holdings.as_ref().map(Holdings::new),
                })
                .collect(),
        }
    }
}

/// A value `world info` read from the save.
#[derive(Serialize)]
pub struct Setting<'a> {
    pub setting: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimension: Option<&'static str>,
    pub value: &'a str,
    pub file: &'a str,
    pub field: &'a str,
    pub present: bool,
    pub decides: &'static str,
}

/// An enabled pack in `world info`.
#[derive(Serialize)]
pub struct SavePack<'a> {
    pub name: &'a str,
    /// `bundle`, `applied`, `feature` or `not_applied`.
    pub used: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<&'a str>,
    pub answers: Vec<&'static str>,
    /// For an applied pack, by registry: `replaced`, `added`, `merged`, `hidden`, `shadowed`
    /// and `unreadable` ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<&'a BTreeMap<String, spyglass::RegistryChanges>>,
}

/// A dimension in `world info`.
#[derive(Serialize)]
pub struct SaveDimension<'a> {
    pub dimension: &'static str,
    pub region: String,
    pub answerable: bool,
    /// `null` with `--quick`.
    pub holdings: Option<Holdings<'a>>,
}

/// What a dimension's region files hold.
#[derive(Serialize)]
pub struct Holdings<'a> {
    pub chunks: usize,
    pub full: usize,
    pub proto: usize,
    pub unreadable: usize,
    pub unreadable_files: usize,
    pub versions: Vec<VersionCount<'a>>,
    pub inhabited_ticks: i64,
    pub bounds: Option<[[i32; 2]; 2]>,
    pub starts: Vec<Count<'a>>,
    pub dropped_starts: Vec<Count<'a>>,
    pub older_starts: Vec<Count<'a>>,
    pub sealed_containers: Vec<Count<'a>>,
}

impl<'a> Holdings<'a> {
    fn new(h: &'a SaveHoldings) -> Self {
        let counts = |c: &'a [(String, usize)]| {
            c.iter()
                .map(|(id, count)| Count { id, count: *count })
                .collect()
        };
        Holdings {
            chunks: h.chunks,
            full: h.full,
            proto: h.proto,
            unreadable: h.unreadable,
            unreadable_files: h.unreadable_files,
            versions: h
                .versions
                .iter()
                .map(|v| VersionCount {
                    data_version: v.data_version,
                    version: v.version.as_deref(),
                    chunks: v.chunks,
                })
                .collect(),
            inhabited_ticks: h.inhabited_ticks,
            bounds: h.bounds,
            starts: counts(&h.starts),
            dropped_starts: counts(&h.dropped_starts),
            older_starts: counts(&h.older_starts),
            sealed_containers: counts(&h.sealed_containers),
        }
    }
}

#[derive(Serialize)]
pub struct VersionCount<'a> {
    pub data_version: Option<i32>,
    pub version: Option<&'a str>,
    pub chunks: usize,
}

#[derive(Serialize)]
pub struct Count<'a> {
    pub id: &'a str,
    pub count: usize,
}

/// A dimension the save's data packs can't be applied in.
#[derive(Serialize)]
pub struct PackError {
    pub dimension: &'static str,
    pub message: String,
}

/// `world list`.
#[derive(Serialize)]
pub struct WorldList<'a> {
    pub format: u32,
    pub command: &'static str,
    pub saves: Vec<ListedSave<'a>>,
}

/// One save in `world list`: its summary, or why it couldn't be read.
#[derive(Serialize)]
#[serde(untagged)]
pub enum ListedSave<'a> {
    Read {
        launcher: &'a str,
        #[serde(flatten)]
        save: Box<Save<'a>>,
    },
    Unreadable {
        launcher: &'a str,
        dir: String,
        error: String,
    },
}

/// `search`'s answer. Unlike the others, it has no `seed`: it's about many.
#[derive(Serialize)]
pub struct SearchAnswer<'a> {
    pub format: u32,
    pub command: &'a str,
    pub version: &'a str,
    pub dimension: &'a str,
    pub query: &'a str,
    pub source: Source,
    pub from: u64,
    pub certain: bool,
    pub confirm: bool,
    pub top: usize,
    pub next: Option<u64>,
    pub evaluated: u64,
    pub prefiltered: u64,
    pub checked: u64,
    pub reported: u64,
    pub elapsed_seconds: f64,
    pub hits: Vec<SearchHit<'a>>,
    pub partial: bool,
    /// For a bundle whose version wasn't checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<Warning>>,
}

/// `find`'s answer.
#[derive(Serialize)]
pub struct FindAnswer<'a> {
    #[serde(flatten)]
    pub header: Header<'a>,
    pub query: &'a str,
    pub origin: Xz,
    pub certain: bool,
    pub confirm: bool,
    pub top: usize,
    pub targets: usize,
    pub judged: usize,
    pub complete: bool,
    pub elapsed_seconds: f64,
    pub matches: Vec<FindMatch<'a>>,
}

#[derive(Serialize)]
pub struct FindMatch<'a> {
    pub position: Xz,
    pub distance: u32,
    pub target: Option<FeatureAnswer<'a>>,
    pub score: u64,
    pub verdict: &'static str,
    pub constraints: Vec<ConstraintAnswer<'a>>,
    pub groups: Vec<GroupAnswer>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    All,
    Range { first: i64, last: i64 },
    List { count: usize },
}

#[derive(Serialize)]
pub struct SearchHit<'a> {
    pub index: u64,
    pub seed: i64,
    pub score: u64,
    pub verdict: &'static str,
    pub constraints: Vec<ConstraintAnswer<'a>>,
    pub groups: Vec<GroupAnswer>,
}

#[derive(Serialize)]
pub struct ConstraintAnswer<'a> {
    pub constraint: &'a str,
    pub dimension: &'static str,
    pub required: bool,
    pub group: Option<usize>,
    pub outcome: &'static str,
    pub best: u32,
    pub worst: u32,
    pub features: Vec<FeatureAnswer<'a>>,
}

/// An any-of group's answer ([`ConstraintAnswer::group`] names it by index).
#[derive(Serialize)]
pub struct GroupAnswer {
    pub required: bool,
    pub weight: Option<u32>,
    pub outcome: &'static str,
    pub best: u32,
    pub worst: u32,
    pub members: Vec<usize>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FeatureAnswer<'a> {
    Structure(StructureMark<'a>),
    Feature(FeatureHit<'a>),
    Container(Container<'a>),
    SlimeChunk {
        chunk: [i32; 2],
    },
    Biome {
        position: Xyz,
        biome: &'a str,
        tied: &'a [String],
        certain: bool,
    },
    Spawn(SpawnAnswer),
    FlowerField {
        position: Xyz,
        flower: &'a str,
        blocks: u64,
        certain: bool,
    },
    Spot {
        position: Xz,
        y: Option<i32>,
        farthest: f64,
    },
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchecked_versions_are_warnings() {
        assert!(all_warnings(None, None).is_none());
        let unchecked = UncheckedVersion::of("99.1", 99_999);
        let value = serde_json::to_value(all_warnings(None, unchecked)).unwrap();
        assert_eq!(value[0]["kind"], "unchecked_version");
        assert!(
            value[0]["message"]
                .as_str()
                .unwrap()
                .contains("99.1 is newer")
        );
        assert!(value[0].get("dimension").is_none());
    }
}

#[derive(Serialize)]
pub struct LootAtAnswer<'a> {
    pub position: [i32; 3],
    /// Every container spyglass answers there: one, or each candidate.
    pub containers: Vec<Container<'a>>,
}

#[derive(Serialize)]
pub struct LootInAnswer<'a> {
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub item: Option<&'a str>,
    pub containers: Vec<Container<'a>>,
}

#[derive(Serialize)]
pub struct LootFindAnswer<'a> {
    pub item: &'a str,
    pub from: [i32; 3],
    pub radius: i32,
    pub complete: bool,
    pub hits: Vec<Container<'a>>,
}

/// A loot container (`docs/specs/locate.md#loot`).
#[derive(Serialize)]
pub struct Container<'a> {
    pub position: Xyz,
    pub chunk: [i32; 2],
    pub holder: &'a str,
    pub source: ContainerSource<'a>,
    pub table: &'a str,
    pub loot_seed: Option<i64>,
    pub certain: bool,
    pub reason: Option<&'a str>,
    pub contents: Option<Vec<Stack<'a>>>,
    pub contents_certain: bool,
    pub contents_doubt: Option<&'a str>,
    /// How a `--world` save holds it, where the save has placed its chunk's features.
    pub saved: Option<SavedContainer<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks_away: Option<i32>,
}

/// A container as the save holds it (`spyglass::InSave`).
#[derive(Serialize)]
pub struct SavedContainer<'a> {
    /// `unopened`, `filled` or `gone`.
    pub state: &'static str,
    /// For `unopened`: whether the saved table and seed are the predicted ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_predicted: Option<bool>,
    /// For `filled`: what it holds now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Stack<'a>>>,
}

impl<'a> SavedContainer<'a> {
    fn new(saved: &'a spyglass::InSave) -> Self {
        let (state, as_predicted, items) = match saved {
            spyglass::InSave::Unopened { as_predicted } => ("unopened", Some(*as_predicted), None),
            spyglass::InSave::Filled { items } => {
                ("filled", None, Some(items.iter().map(Stack::new).collect()))
            }
            _ => ("gone", None, None),
        };
        SavedContainer {
            state,
            as_predicted,
            items,
        }
    }
}

#[derive(Serialize)]
pub struct ContainerSource<'a> {
    /// `structure` or `feature`.
    pub kind: &'static str,
    pub id: &'a str,
}

/// A filled slot.
#[derive(Serialize)]
pub struct Stack<'a> {
    pub slot: usize,
    pub item: &'a str,
    pub count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<i32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub enchantments: BTreeMap<&'a str, i32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stored_enchantments: BTreeMap<&'a str, i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub potion: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stew_effects: Vec<StewEffect<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<&'a str>,
    /// The text component, as JSON.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ominous_bottle_amplifier: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<MapAnswer<'a>>,
}

#[derive(Serialize)]
pub struct StewEffect<'a> {
    pub effect: &'a str,
    pub duration: i32,
}

#[derive(Serialize)]
pub struct MapAnswer<'a> {
    pub target: Xz,
    pub decoration: &'a str,
    pub zoom: i32,
}

impl<'a> Container<'a> {
    pub fn new(c: &'a spyglass::FoundContainer, from: Option<[i32; 3]>) -> Self {
        let [x, y, z] = c.position;
        let (kind, id) = match &c.source {
            spyglass::ContainerSource::Feature(id) => ("feature", id.as_str()),
            spyglass::ContainerSource::Structure(id) => ("structure", id.as_str()),
            _ => ("other", ""),
        };
        Container {
            position: Xyz { x, y, z },
            chunk: c.chunk,
            holder: &c.holder,
            source: ContainerSource { kind, id },
            table: &c.table,
            loot_seed: c.seed,
            certain: c.certain,
            reason: c.reason.as_deref(),
            contents: c
                .contents
                .as_ref()
                .map(|slots| slots.iter().map(Stack::new).collect()),
            contents_certain: c.contents_certain(),
            contents_doubt: c.contents_doubt.as_deref(),
            saved: c.saved.as_ref().map(SavedContainer::new),
            blocks_away: from.map(|o| {
                let (dx, dz) = (i64::from(x - o[0]), i64::from(z - o[2]));
                ((dx * dx + dz * dz) as f64).sqrt() as i32
            }),
        }
    }
}

impl<'a> Stack<'a> {
    fn new(s: &'a spyglass::Slot) -> Self {
        let item = &s.item;
        let levels =
            |list: &'a [(String, i32)]| list.iter().map(|(e, l)| (e.as_str(), *l)).collect();
        Stack {
            slot: s.slot,
            item: &item.id,
            count: item.count,
            damage: item.damage,
            enchantments: levels(&item.enchantments),
            stored_enchantments: levels(&item.stored_enchantments),
            potion: item.potion.as_deref(),
            stew_effects: item
                .stew_effects
                .iter()
                .map(|(effect, duration)| StewEffect {
                    effect,
                    duration: *duration,
                })
                .collect(),
            instrument: item.instrument.as_deref(),
            name: item
                .name
                .as_deref()
                .map(|text| serde_json::from_str(text).unwrap_or_else(|_| text.into())),
            ominous_bottle_amplifier: item.ominous_bottle_amplifier,
            map: item.map.as_ref().map(|m| MapAnswer {
                target: Xz {
                    x: m.target[0],
                    z: m.target[1],
                },
                decoration: &m.decoration,
                zoom: m.zoom,
            }),
        }
    }
}

/// A chance: exact, and as a float for convenience.
#[derive(Serialize)]
pub struct ChanceJson {
    pub numerator: u128,
    pub denominator: u128,
    pub value: f64,
}

impl From<spyglass::Chance> for ChanceJson {
    fn from(c: spyglass::Chance) -> Self {
        ChanceJson {
            numerator: c.numerator,
            denominator: c.denominator,
            value: c.as_f64(),
        }
    }
}

/// `flower at`: each biome the game may give at the block, with its features and flowers.
#[derive(Serialize)]
pub struct FlowerAnswer<'a> {
    pub position: [i32; 3],
    pub certain: Option<&'a str>,
    pub biomes: Vec<FlowerBiomeJson<'a>>,
}

#[derive(Serialize)]
pub struct FlowerBiomeJson<'a> {
    pub biome: &'a str,
    pub features: Vec<BoneMealFeatureJson<'a>>,
    pub flowers: Vec<FlowerChanceJson<'a>>,
}

#[derive(Serialize)]
pub struct BoneMealFeatureJson<'a> {
    pub id: &'a str,
    pub provider: &'a str,
    pub by_position: bool,
}

#[derive(Serialize)]
pub struct FlowerChanceJson<'a> {
    pub flower: &'a str,
    pub chance: ChanceJson,
}

/// `flower heights`: one flower's cover of an area, by height.
#[derive(Serialize)]
pub struct FlowerHeightsAnswer<'a> {
    pub flower: &'a str,
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub scale: u32,
    pub heights: Vec<FlowerShareJson>,
}

#[derive(Serialize)]
pub struct FlowerShareJson {
    pub y: i32,
    pub certain: u64,
    pub possible: u64,
    pub pixels: u64,
}

/// The fields every `portal` answer starts with: no seed or dimension, since links need
/// neither.
#[derive(Serialize)]
pub struct PortalHeader<'a> {
    pub format: u32,
    pub command: &'a str,
    pub version: &'a str,
    /// With `--world`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldRef>,
    /// With `--world`, or for a bundle whose version wasn't checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<Warning>>,
}

/// A portal: its dimension, lowest block, axis and size.
#[derive(Serialize)]
pub struct PortalJson {
    pub dimension: &'static str,
    pub corner: [i32; 3],
    pub axis: &'static str,
    pub width: i32,
    pub height: i32,
}

pub fn portal(portal: &spyglass::Portal) -> PortalJson {
    PortalJson {
        dimension: portal.dimension.id(),
        corner: portal.corner,
        axis: match portal.axis {
            spyglass::Axis::X => "x",
            spyglass::Axis::Z => "z",
        },
        width: portal.width,
        height: portal.height,
    }
}

/// A save's portal: its blocks as the rectangles the search takes, with its bounds.
#[derive(Serialize)]
pub struct SavePortalJson {
    pub dimension: &'static str,
    pub corner: [i32; 3],
    /// `[[x_lo, x_hi], [y_lo, y_hi], [z_lo, z_hi]]`.
    pub bounds: [[i32; 2]; 3],
    pub blocks: usize,
    pub rectangles: Vec<PortalJson>,
}

pub fn save_portal(save: &spyglass::SavePortal) -> SavePortalJson {
    SavePortalJson {
        dimension: save.dimension.id(),
        corner: save.corner(),
        bounds: save.bounds(),
        blocks: save.blocks,
        rectangles: save.pieces.iter().map(portal).collect(),
    }
}

/// `portal link` from a position.
#[derive(Serialize)]
pub struct PortalLinkAnswer<'a> {
    #[serde(flatten)]
    pub header: PortalHeader<'a>,
    pub portal: PortalJson,
    pub to: &'static str,
    pub exits: Exits,
    pub radius: i32,
    pub outcomes: Vec<PortalOutcome>,
}

/// The exit blocks' inclusive ranges.
#[derive(Serialize)]
pub struct Exits {
    pub x: [i32; 2],
    pub y: [i32; 2],
    pub z: [i32; 2],
}

#[derive(Serialize)]
pub struct PortalOutcome {
    pub exits: usize,
    pub tied: bool,
    pub portals: Vec<PortalRef>,
}

/// A portal an outcome lands at: a `--portal` or a save's, by index.
#[derive(Serialize)]
pub struct PortalRef {
    pub source: &'static str,
    pub index: usize,
    #[serde(flatten)]
    pub portal: PortalOrSave,
}

/// A given portal's fields, or a save portal's.
#[derive(Serialize)]
#[serde(untagged)]
pub enum PortalOrSave {
    Given(PortalJson),
    Save(SavePortalJson),
}

/// `portal link --world`, every portal of the save.
#[derive(Serialize)]
pub struct SavePortalsAnswer<'a> {
    #[serde(flatten)]
    pub header: PortalHeader<'a>,
    pub portals: Vec<SavePortalLinkJson>,
}

#[derive(Serialize)]
pub struct SavePortalLinkJson {
    pub index: usize,
    #[serde(flatten)]
    pub portal: SavePortalJson,
    pub to: &'static str,
    pub outcomes: Vec<SaveOutcome>,
    pub flags: Vec<FlagJson>,
}

#[derive(Serialize)]
pub struct SaveOutcome {
    pub exits: usize,
    pub tied: bool,
    /// Save portals, by index.
    pub portals: Vec<usize>,
}

#[derive(Serialize)]
pub struct FlagJson {
    pub kind: &'static str,
    /// For `mislinked`: the portal it leads to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<usize>,
    /// For `mislinked`: where that portal leads instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Vec<usize>>,
}

pub fn flag(flag: &spyglass::PortalFlag) -> FlagJson {
    match flag {
        spyglass::PortalFlag::Mislinked { to, back } => FlagJson {
            kind: flag.kind(),
            to: Some(*to),
            back: Some(back.clone()),
        },
        _ => FlagJson {
            kind: flag.kind(),
            to: None,
            back: None,
        },
    }
}

/// `stats`: the area and sampling, then each seed's statistics in the order given.
#[derive(Serialize)]
pub struct StatsAnswer<'a> {
    pub format: u32,
    pub command: &'a str,
    pub version: &'a str,
    pub dimension: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<Warning>>,
    pub area: StatsArea,
    pub step: u32,
    pub biome_height: BiomeHeight,
    pub samples: u64,
    pub seeds: Vec<SeedStats<'a>>,
}

/// A box (`min`, `max`) or a disc (`centre`, `radius`).
#[derive(Serialize)]
pub struct StatsArea {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<[i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<[i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub centre: Option<[i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u32>,
}

/// `{"kind": "y", "y": 64}` or `{"kind": "surface"}`.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BiomeHeight {
    #[serde(rename = "y")]
    At {
        y: i32,
    },
    Surface,
}

#[derive(Serialize)]
pub struct SeedStats<'a> {
    pub seed: i64,
    pub biomes: Vec<BiomeShare<'a>>,
    pub structures: Vec<StructureCount<'a>>,
    pub features: Vec<FeatureCount<'a>>,
    pub slime_chunks: Option<&'a [[i32; 2]]>,
    pub patches: Vec<PatchList<'a>>,
}

#[derive(Serialize)]
pub struct BiomeShare<'a> {
    pub biome: &'a str,
    pub samples: u64,
    pub certain: u64,
    pub possible: u64,
}

#[derive(Serialize)]
pub struct StructureCount<'a> {
    pub structure: &'a str,
    pub count: usize,
    pub certain: usize,
    pub starts: Vec<AreaStart<'a>>,
}

#[derive(Serialize)]
pub struct AreaStart<'a> {
    pub position: Xz,
    pub chunk: [i32; 2],
    pub set: &'a str,
    pub structures: &'a [String],
    /// Whether it's certainly this structure.
    pub certain: bool,
    /// `save` where the start is the save's own (ADR 0071), else `seed`.
    pub source: &'static str,
}

#[derive(Serialize)]
pub struct FeatureCount<'a> {
    pub feature: &'a str,
    pub count: usize,
    pub found: Vec<AreaFeature<'a>>,
}

#[derive(Serialize)]
pub struct AreaFeature<'a> {
    pub feature: &'a str,
    pub position: [i32; 3],
    pub certain: bool,
    pub likely: bool,
}

#[derive(Serialize)]
pub struct PatchList<'a> {
    pub biome: &'a str,
    pub patches: Vec<Patch>,
}

#[derive(Serialize)]
pub struct Patch {
    pub samples: u64,
    pub blocks: u64,
    pub certain: u64,
    pub centre: [i32; 2],
    pub min: [i32; 2],
    pub max: [i32; 2],
    pub at_edge: bool,
}

impl<'a> From<&'a spyglass::AreaStatistics> for SeedStats<'a> {
    fn from(stats: &'a spyglass::AreaStatistics) -> SeedStats<'a> {
        SeedStats {
            seed: stats.seed,
            biomes: stats
                .biomes
                .iter()
                .map(|b| BiomeShare {
                    biome: &b.biome,
                    samples: b.samples,
                    certain: b.certain,
                    possible: b.possible,
                })
                .collect(),
            structures: stats
                .structures
                .iter()
                .map(|c| StructureCount {
                    structure: &c.structure,
                    count: c.starts.len(),
                    certain: c.certain,
                    starts: c
                        .starts
                        .iter()
                        .map(|s| AreaStart {
                            position: Xz {
                                x: s.position[0],
                                z: s.position[2],
                            },
                            chunk: s.chunk,
                            set: &s.set,
                            structures: &s.structures,
                            certain: s.starting() == Some(c.structure.as_str()),
                            source: if s.from_save { "save" } else { "seed" },
                        })
                        .collect(),
                })
                .collect(),
            features: stats
                .features
                .iter()
                .map(|f| FeatureCount {
                    feature: &f.feature,
                    count: f.found.len(),
                    found: f
                        .found
                        .iter()
                        .map(|found| AreaFeature {
                            feature: &found.feature,
                            position: found.position,
                            certain: found.certain,
                            likely: found.likely,
                        })
                        .collect(),
                })
                .collect(),
            slime_chunks: stats.slime_chunks.as_deref(),
            patches: stats
                .patches
                .iter()
                .map(|list| PatchList {
                    biome: &list.biome,
                    patches: list
                        .patches
                        .iter()
                        .map(|p| Patch {
                            samples: p.samples,
                            blocks: p.blocks,
                            certain: p.certain,
                            centre: p.centre,
                            min: p.min,
                            max: p.max,
                            at_edge: p.at_edge,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}
