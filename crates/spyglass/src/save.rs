//! World saves through the public API: reading a save, matching it to a bundle, and saying what
//! makes it unpredictable. See `docs/specs/world-saves.md`.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use spyglass_data::bundle::Bundle;
use spyglass_world::{BorderRead, LevelSummary, PackContents, SaveSource, region};

use crate::{BundleInfo, Dimension, Error, Game, PRESET, Pack, Result, World, bundles_in};

mod details;

pub use details::{
    Answer, DimensionDetails, PackUse, SaveDetails, SaveHoldings, SavePack, SaveSetting,
    VersionCount, answers_fed_by,
};

/// A position in a dimension, from a save.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveLocation {
    /// The dimension, e.g. `minecraft:overworld`.
    pub dimension: String,
    /// The position, in blocks.
    pub pos: [f64; 3],
}

impl SaveLocation {
    /// The dimension, if it's one of the Default preset's.
    pub fn dimension_kind(&self) -> Option<Dimension> {
        Dimension::from_id(&self.dimension)
    }

    /// The block containing the position.
    pub fn block(&self) -> [i32; 3] {
        self.pos.map(|v| v.floor() as i32)
    }
}

/// What a world save says about itself.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SaveInfo {
    /// The save's directory.
    pub dir: PathBuf,
    /// The name shown in the world list.
    pub name: String,
    /// The data version it was last saved in; `None` before 1.9.
    pub data_version: Option<i32>,
    /// The game version name, e.g. `26.3`, if recorded.
    pub version_name: Option<String>,
    /// The world seed.
    pub seed: i64,
    /// Whether structures generate.
    pub generate_structures: bool,
    /// Enabled data packs, in load order.
    pub enabled_packs: Vec<String>,
    /// The world spawn.
    pub spawn: Option<SaveLocation>,
    /// The single player, in single-player saves.
    pub player: Option<SaveLocation>,
}

/// Why spyglass can't apply an enabled data pack as the game does, or applies it with a caveat.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackConcern {
    /// Its zip or folder is missing from `datapacks/`. The game drops it too, but the world may
    /// have been generated with it.
    Missing,
    /// A mod's pack, or a built-in pack the bundle doesn't have: its files aren't in the save.
    Mod,
    /// spyglass couldn't read it: larger than it reads, not a zip, or an I/O error.
    Unreadable {
        /// Why.
        reason: String,
    },
    /// The game doesn't load it either, so it changes nothing; said so it isn't a surprise.
    Skipped {
        /// Why the game skips it.
        reason: String,
    },
    /// Applied, but its formats don't include the version's: the game loads it anyway, and
    /// marks it incompatible.
    OtherFormat {
        /// The formats it says it supports, e.g. `48.0-57.0`, or why they're unknown.
        formats: String,
        /// The version's format.
        version: String,
    },
}

impl PackConcern {
    /// A short machine-readable kind, e.g. `missing`.
    pub fn kind(&self) -> &'static str {
        match self {
            PackConcern::Missing => "missing",
            PackConcern::Mod => "mod",
            PackConcern::Unreadable { .. } => "unreadable",
            PackConcern::Skipped { .. } => "skipped",
            PackConcern::OtherFormat { .. } => "other_format",
        }
    }

    /// Whether answers may differ from the game's because of it: not for a pack the game skips
    /// too, or one applied whatever its format.
    pub fn inexact(&self) -> bool {
        matches!(
            self,
            PackConcern::Missing | PackConcern::Mod | PackConcern::Unreadable { .. }
        )
    }
}

/// Something that makes spyglass's answers for a save inexact, or impossible.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SaveWarning {
    /// No bundle has the save's data version. Blocks answers.
    NoBundle {
        /// The save's data version.
        data_version: Option<i32>,
        /// Its version name, to extract.
        version_name: Option<String>,
    },
    /// A dimension's generator isn't the Default preset's. Blocks answers in that dimension.
    UnsupportedGenerator {
        /// The dimension.
        dimension: Dimension,
        /// The bundled preset it matches, e.g. `minecraft:large_biomes`, if any.
        preset: Option<String>,
        /// The generator's type, and for noise generators their settings, e.g.
        /// `minecraft:flat` or `minecraft:noise (minecraft:amplified)`.
        generator: String,
    },
    /// The save doesn't generate structures: structure answers don't exist in it.
    StructuresDisabled,
    /// An enabled data pack spyglass can't apply, or applies with a caveat.
    DataPack {
        /// The pack, e.g. `file/terralith.zip`.
        name: String,
        /// Why.
        concern: PackConcern,
    },
    /// A modded game has opened the world; mods can change worldgen without data packs.
    Modded,
    /// Chunks generated by older versions: their terrain and structures follow that version.
    OlderChunks {
        /// The dimension whose region files have them.
        dimension: Dimension,
        /// Chunks older than the save's data version.
        older: usize,
        /// Chunks in the dimension's region files.
        total: usize,
    },
    /// Region files that couldn't be opened or read, so their chunks weren't counted for
    /// [`OlderChunks`](Self::OlderChunks).
    UnreadableRegions {
        /// The dimension whose region files they are.
        dimension: Dimension,
        /// How many.
        files: usize,
    },
    /// A note: a dimension's world border is still moving, so answers use the size it ends at.
    MovingBorder {
        /// The dimension.
        dimension: Dimension,
    },
    /// An answerable dimension that can't be opened with the applied packs: a pack holds a type
    /// spyglass doesn't support, or a file it can't read. Blocks answers in that dimension.
    /// Only [`SaveReport::details`] raises it, since finding it opens every dimension.
    PackError {
        /// The dimension.
        dimension: Dimension,
        /// The pack whose file the error names, where it names one a pack provides.
        pack: Option<String>,
        /// That file, e.g. `data/terralith/worldgen/configured_feature/boulder.json`.
        file: Option<String>,
        /// The error.
        message: String,
    },
}

/// What a [`SaveWarning`] is about: the item of [`SaveDetails`] it's shown beside.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SaveSubject {
    /// A setting.
    Setting(Setting),
    /// An enabled pack, by name.
    Pack(String),
    /// A dimension, as a whole.
    Dimension(Dimension),
    /// What a dimension's region files hold.
    Holdings(Dimension),
}

impl SaveSubject {
    /// A short machine-readable kind: `setting`, `pack`, `dimension` or `holdings`.
    pub fn kind(&self) -> &'static str {
        match self {
            SaveSubject::Setting(_) => "setting",
            SaveSubject::Pack(_) => "pack",
            SaveSubject::Dimension(_) => "dimension",
            SaveSubject::Holdings(_) => "holdings",
        }
    }

    /// The setting, for a setting.
    pub fn setting(&self) -> Option<Setting> {
        match self {
            SaveSubject::Setting(setting) => Some(*setting),
            _ => None,
        }
    }

    /// The pack's name, for a pack.
    pub fn pack(&self) -> Option<&str> {
        match self {
            SaveSubject::Pack(name) => Some(name),
            _ => None,
        }
    }

    /// The dimension it's in: a dimension's, its holdings', or a per-dimension setting's.
    pub fn dimension(&self) -> Option<Dimension> {
        match self {
            SaveSubject::Setting(setting) => setting.dimension(),
            SaveSubject::Dimension(d) | SaveSubject::Holdings(d) => Some(*d),
            SaveSubject::Pack(_) => None,
        }
    }
}

/// One of the values spyglass reads from a save, as [`SaveDetails::settings`] lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Setting {
    /// `Data.Version.Name`.
    Version,
    /// `Data.DataVersion`.
    DataVersion,
    /// The world seed.
    Seed,
    /// Whether structures generate.
    Structures,
    /// A dimension's generator.
    Generator(Dimension),
    /// A dimension's world border.
    Border(Dimension),
    /// The world spawn.
    Spawn,
    /// The single player.
    Player,
    /// `Data.WasModded`.
    Modded,
}

impl Setting {
    /// A short machine-readable name, e.g. `data_version`, `generator`.
    pub fn kind(self) -> &'static str {
        match self {
            Setting::Version => "version",
            Setting::DataVersion => "data_version",
            Setting::Seed => "seed",
            Setting::Structures => "structures",
            Setting::Generator(_) => "generator",
            Setting::Border(_) => "border",
            Setting::Spawn => "spawn",
            Setting::Player => "player",
            Setting::Modded => "modded",
        }
    }

    /// The dimension it's about, for a per-dimension setting.
    pub fn dimension(self) -> Option<Dimension> {
        match self {
            Setting::Generator(d) | Setting::Border(d) => Some(d),
            _ => None,
        }
    }

    /// A short name for people, e.g. `data version`.
    pub fn label(self) -> &'static str {
        match self {
            Setting::Version => "version",
            Setting::DataVersion => "data version",
            Setting::Seed => "seed",
            Setting::Structures => "structures",
            Setting::Generator(_) => "generator",
            Setting::Border(_) => "world border",
            Setting::Spawn => "spawn",
            Setting::Player => "single player",
            Setting::Modded => "modded",
        }
    }

    /// What it decides in spyglass's answers (`docs/specs/world-saves.md`, "Settings").
    pub fn decides(self) -> &'static str {
        match self {
            Setting::Version => "what to extract when no bundle matches",
            Setting::DataVersion => "which bundle answers",
            Setting::Seed => "every prediction",
            Setting::Structures => "whether structure answers exist",
            Setting::Generator(_) => "whether spyglass answers in that dimension",
            Setting::Border(_) => "where portals can be found and built",
            Setting::Spawn => "--from spawn, and the spawn origin",
            Setting::Player => "--from player",
            Setting::Modded => "nothing, but mods can change generation",
        }
    }
}

impl SaveWarning {
    /// Whether the warning says only what spyglass did, not that answers may be inexact: a data
    /// pack the game skips too, or one applied whatever its format.
    pub fn is_note(&self) -> bool {
        match self {
            SaveWarning::DataPack { concern, .. } => !concern.inexact(),
            SaveWarning::MovingBorder { .. } => true,
            _ => false,
        }
    }

    /// Whether spyglass refuses to answer: in [`dimension`](Self::dimension), or in the whole
    /// save if the warning has none.
    pub fn blocks_answers(&self) -> bool {
        matches!(
            self,
            SaveWarning::NoBundle { .. }
                | SaveWarning::UnsupportedGenerator { .. }
                | SaveWarning::PackError { .. }
        )
    }

    /// The dimension the warning is about, or `None` if it's about the whole save.
    pub fn dimension(&self) -> Option<Dimension> {
        match self {
            SaveWarning::UnsupportedGenerator { dimension, .. }
            | SaveWarning::OlderChunks { dimension, .. }
            | SaveWarning::UnreadableRegions { dimension, .. }
            | SaveWarning::MovingBorder { dimension }
            | SaveWarning::PackError { dimension, .. } => Some(*dimension),
            _ => None,
        }
    }

    /// The item of the report it's about, which a front end shows it beside
    /// (`docs/specs/world-saves.md`, "Warnings and their subjects").
    pub fn subject(&self) -> SaveSubject {
        match self {
            SaveWarning::NoBundle { .. } => SaveSubject::Setting(Setting::DataVersion),
            SaveWarning::UnsupportedGenerator { dimension, .. } => {
                SaveSubject::Setting(Setting::Generator(*dimension))
            }
            SaveWarning::StructuresDisabled => SaveSubject::Setting(Setting::Structures),
            SaveWarning::DataPack { name, .. } => SaveSubject::Pack(name.clone()),
            SaveWarning::Modded => SaveSubject::Setting(Setting::Modded),
            SaveWarning::OlderChunks { dimension, .. }
            | SaveWarning::UnreadableRegions { dimension, .. } => SaveSubject::Holdings(*dimension),
            SaveWarning::MovingBorder { dimension } => {
                SaveSubject::Setting(Setting::Border(*dimension))
            }
            SaveWarning::PackError {
                dimension, pack, ..
            } => match pack {
                Some(pack) => SaveSubject::Pack(pack.clone()),
                None => SaveSubject::Dimension(*dimension),
            },
        }
    }

    /// Whether spyglass refuses to answer in `dimension` because of this warning.
    pub fn blocks(&self, dimension: Dimension) -> bool {
        self.blocks_answers() && self.dimension().is_none_or(|d| d == dimension)
    }

    /// A short machine-readable kind, e.g. `no_bundle`.
    pub fn kind(&self) -> &'static str {
        match self {
            SaveWarning::NoBundle { .. } => "no_bundle",
            SaveWarning::UnsupportedGenerator { .. } => "unsupported_generator",
            SaveWarning::StructuresDisabled => "structures_disabled",
            SaveWarning::DataPack { .. } => "data_pack",
            SaveWarning::Modded => "modded",
            SaveWarning::OlderChunks { .. } => "older_chunks",
            SaveWarning::UnreadableRegions { .. } => "unreadable_regions",
            SaveWarning::MovingBorder { .. } => "moving_border",
            SaveWarning::PackError { .. } => "pack_error",
        }
    }
}

impl fmt::Display for SaveWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveWarning::NoBundle {
                data_version,
                version_name,
            } => {
                let version = version_name.as_deref().unwrap_or("its version");
                match data_version {
                    Some(v) => write!(
                        f,
                        "no bundle for data version {v}; extract one for {version} with spyglass-extract"
                    ),
                    None => write!(
                        f,
                        "the save is from before 1.9, which spyglass can't predict"
                    ),
                }
            }
            SaveWarning::UnsupportedGenerator {
                dimension,
                preset,
                generator,
            } => {
                let name = dimension.name();
                match preset {
                    Some(p) => write!(
                        f,
                        "{name} uses the {p} preset ({generator}); spyglass supports only the Default preset"
                    ),
                    None => write!(
                        f,
                        "{name} uses a custom generator ({generator}); spyglass supports only the Default preset"
                    ),
                }
            }
            SaveWarning::StructuresDisabled => write!(f, "structures are turned off in this world"),
            SaveWarning::DataPack { name, concern } => match concern {
                PackConcern::Missing => write!(
                    f,
                    "data pack {name} is enabled but missing from datapacks/, so spyglass can't apply it"
                ),
                PackConcern::Mod => write!(
                    f,
                    "data pack {name} is from a mod, so spyglass can't apply it; it may change generation"
                ),
                PackConcern::Unreadable { reason } => {
                    write!(
                        f,
                        "data pack {name} couldn't be read, so it isn't applied: {reason}"
                    )
                }
                PackConcern::Skipped { reason } => write!(
                    f,
                    "data pack {name} isn't loaded by the game either, so it changes nothing: {reason}"
                ),
                PackConcern::OtherFormat { formats, version } => write!(
                    f,
                    "data pack {name} is for formats {formats}, not this version's {version}; the game loads it anyway, and so does spyglass"
                ),
            },
            SaveWarning::Modded => write!(
                f,
                "the world has been opened with a modded game; mods can change generation"
            ),
            SaveWarning::OlderChunks {
                dimension,
                older,
                total,
            } => write!(
                f,
                "{older} of {total} chunks in {} were generated by older versions and follow their rules",
                dimension.name()
            ),
            SaveWarning::UnreadableRegions { dimension, files } => write!(
                f,
                "{files} region files in {} couldn't be read, so their chunks weren't checked",
                dimension.name()
            ),
            SaveWarning::MovingBorder { dimension } => write!(
                f,
                "the world border in {} is still moving; spyglass answers with the size it ends at",
                dimension.name()
            ),
            SaveWarning::PackError {
                dimension, message, ..
            } => write!(
                f,
                "{} can't be opened with the save's packs: {message}",
                dimension.name()
            ),
        }
    }
}

/// A save and what spyglass makes of it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SaveReport {
    /// What the save says.
    pub save: SaveInfo,
    /// The bundle with the save's data version, if there is one.
    pub bundle: Option<BundleInfo>,
    /// Everything that makes answers inexact or impossible, most serious first.
    pub warnings: Vec<SaveWarning>,
    /// The enabled data packs spyglass applies, in load order (`docs/specs/data-packs.md`):
    /// `file/` packs from the save's `datapacks/`, and built-in feature packs from the bundle.
    /// [`open_world`](Self::open_world) and [`open_game`](Self::open_game) apply them.
    pub packs: Vec<Pack>,
    /// Each dimension's folders and, after [`Scan::Chunks`], its chunks, by
    /// [`Dimension::index`].
    pub(crate) dimensions: [SaveDimension; 3],
    /// What [`Save::read`](spyglass_world::Save::read) read, for [`details`](Self::details).
    pub(crate) read: spyglass_world::Save,
    /// The bundle's preset each dimension's generator matches, by [`Dimension::index`].
    pub(crate) presets: [Option<String>; 3],
    /// Each dimension's world border and where it's read from, by [`Dimension::index`]; `None`
    /// where `level.dat` couldn't be read again.
    pub(crate) borders: [Option<(BorderRead, SaveSource)>; 3],
    /// The data version and game version of every bundle in the inspector's folder, for naming
    /// chunks' versions.
    pub(crate) known_versions: Vec<(i32, String)>,
}

/// Where a save keeps one dimension's chunks, and what the scan found there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SaveDimension {
    /// Its region files' folder.
    pub(crate) region: PathBuf,
    /// Its entity region files' folder (`entities/`, since 1.17).
    pub(crate) entities: PathBuf,
    /// Its chunks, from [`Scan::Chunks`]; `None` after [`Scan::Quick`].
    pub(crate) index: Option<Arc<region::ChunkIndex>>,
}

impl SaveReport {
    /// Whether spyglass can answer for the save in every dimension: no warning blocks answers.
    pub fn answerable(&self) -> bool {
        !self.warnings.iter().any(SaveWarning::blocks_answers)
    }

    /// Whether spyglass can answer for the save in `dimension`.
    pub fn answerable_in(&self, dimension: Dimension) -> bool {
        !self.warnings.iter().any(|w| w.blocks(dimension))
    }

    /// What blocks answers in `dimension`, joined; `None` if nothing does.
    fn blocking(&self, dimension: Dimension) -> Option<String> {
        let reasons: Vec<String> = self
            .warnings
            .iter()
            .filter(|w| w.blocks(dimension))
            .map(ToString::to_string)
            .collect();
        (!reasons.is_empty()).then(|| reasons.join("; "))
    }

    /// With packs applied, each dimension spyglass would answer in that can't be opened with
    /// them, and why: a pack holds a type spyglass doesn't support, or a file it can't read
    /// (`docs/specs/data-packs.md`). Opening a dimension loads all of its data, so this takes as
    /// long as a first query in each. Empty without packs.
    pub fn pack_errors(&self) -> Vec<(Dimension, Error)> {
        if self.packs.is_empty() {
            return Vec::new();
        }
        let Ok(game) = self.open_game() else {
            return Vec::new();
        };
        Dimension::ALL
            .into_iter()
            .filter(|&d| self.answerable_in(d) && game.coordinate_scale(d).is_ok())
            .filter_map(|d| game.world(d).err().map(|e| (d, e)))
            .collect()
    }

    /// The save's bundle with its packs applied.
    fn bundle_with_packs(&self, bundle: &BundleInfo) -> Result<Bundle> {
        Ok(Bundle::open(&bundle.dir)?.with_packs(&self.packs)?)
    }

    /// The save's `dimension` as a [`World`], with the save's packs applied, or an error listing
    /// what blocks it. A pack holding a type spyglass doesn't support is an error naming its
    /// file.
    pub fn open_world(&self, dimension: Dimension) -> Result<World> {
        match (&self.bundle, self.blocking(dimension)) {
            (Some(bundle), None) => World::from_bundle(self.bundle_with_packs(bundle)?, dimension),
            (_, reasons) => Err(Error::Unsupported(reasons.unwrap_or_default())),
        }
    }

    /// The save's bundle as a [`Game`], whose [`world`](Game::world) refuses each dimension
    /// that something blocks, listing what. An error if no bundle has the save's version.
    pub fn open_game(&self) -> Result<Game> {
        match &self.bundle {
            Some(bundle) => Game::open_blocked(
                self.bundle_with_packs(bundle)?,
                Dimension::ALL.map(|d| self.blocking(d)),
            ),
            None => Err(Error::Unsupported(
                self.blocking(Dimension::Overworld).unwrap_or_default(),
            )),
        }
    }
}

/// A save found in a launcher's saves folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherSave {
    /// Which launcher, e.g. `Minecraft Launcher` or `Modrinth (Fabric 26.3)`.
    pub launcher: String,
    /// The save's folder.
    pub dir: PathBuf,
}

impl LauncherSave {
    /// Its name and version, from `level.dat` alone, for a list of saves.
    pub fn summary(&self) -> Result<LevelSummary> {
        Ok(spyglass_world::Save::read_summary(&self.dir)?)
    }
}

/// Every save in the known launchers' default saves folders: the official launcher's and each
/// Modrinth App profile's.
pub fn launcher_saves() -> Vec<LauncherSave> {
    spyglass_world::launchers::saves_dirs()
        .into_iter()
        .flat_map(|saves| {
            spyglass_world::launchers::saves_in(&saves.dir)
                .into_iter()
                .map(move |dir| LauncherSave {
                    launcher: saves.launcher.clone(),
                    dir,
                })
        })
        .collect()
}

/// A save by path, or else by folder name among [`launcher_saves`] if exactly one matches.
pub fn find_save(path_or_name: &str) -> Result<PathBuf> {
    let path = PathBuf::from(path_or_name);
    if spyglass_world::Save::is_save(&path) {
        return Ok(path);
    }
    let matches: Vec<LauncherSave> = launcher_saves()
        .into_iter()
        .filter(|s| s.dir.file_name().is_some_and(|n| n == path_or_name))
        .collect();
    match matches.as_slice() {
        [one] => Ok(one.dir.clone()),
        [] => Err(Error::Unknown {
            what: "world save",
            id: path_or_name.to_string(),
        }),
        many => Err(Error::AmbiguousSave {
            name: path_or_name.to_string(),
            matches: many.iter().map(|s| s.dir.clone()).collect(),
        }),
    }
}

/// How thoroughly [`inspect_save`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    /// Also count chunks generated by older versions, from each dimension's region files.
    /// Takes about a second per 30,000 chunks.
    Chunks,
    /// Only the save's own files.
    Quick,
}

/// Reads the save in `dir` and assesses it against the bundles in `bundles` (e.g. `bundles/`).
/// To assess several saves, a [`SaveInspector`] reads each bundle once.
pub fn inspect_save(
    dir: impl AsRef<Path>,
    bundles: impl AsRef<Path>,
    scan: Scan,
) -> Result<SaveReport> {
    SaveInspector::new(bundles)?.inspect(dir, scan)
}

/// A bundle's world presets: each id and its generator for each of [`Dimension::ALL`] it has,
/// normalized.
type Presets = Vec<(String, [Option<Value>; 3])>;

/// Assesses saves against one bundles folder. Each bundle's world presets are read once, the
/// first time a save needs them.
pub struct SaveInspector {
    /// The bundles in the folder, newest first.
    bundles: Vec<BundleInfo>,
    /// Each bundle's generators by preset id, normalized, by bundle folder.
    presets: Mutex<HashMap<PathBuf, Arc<Presets>>>,
}

impl SaveInspector {
    /// An inspector for the bundles in `bundles` (e.g. `bundles/`). A missing folder has none,
    /// so every save gets [`SaveWarning::NoBundle`].
    pub fn new(bundles: impl AsRef<Path>) -> Result<Self> {
        Ok(SaveInspector {
            bundles: bundles_in(bundles)?,
            presets: Mutex::new(HashMap::new()),
        })
    }

    /// The generators of `bundle`'s world presets.
    fn presets(&self, bundle: &BundleInfo) -> Result<Arc<Presets>> {
        let mut cache = self.presets.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = cache.get(&bundle.dir) {
            return Ok(p.clone());
        }
        let opened = Bundle::open(&bundle.dir)?;
        let mut presets = Vec::new();
        for id in opened.registry_ids("worldgen/world_preset") {
            let preset = opened.resource("worldgen/world_preset", &id)?;
            let generators = Dimension::ALL.map(|dimension| {
                preset
                    .get("dimensions")
                    .and_then(|dimensions| dimensions.get(dimension.id()))
                    .and_then(|entry| entry.get("generator"))
                    .map(normalize)
            });
            presets.push((id, generators));
        }
        let presets = Arc::new(presets);
        cache.insert(bundle.dir.clone(), presets.clone());
        Ok(presets)
    }

    /// Reads the save in `dir` and assesses it.
    pub fn inspect(&self, dir: impl AsRef<Path>, scan: Scan) -> Result<SaveReport> {
        inspect(self, dir.as_ref(), scan)
    }
}

fn inspect(inspector: &SaveInspector, dir: &Path, scan: Scan) -> Result<SaveReport> {
    let save = spyglass_world::Save::read(dir)?;
    let bundle = match save.data_version {
        Some(v) => inspector
            .bundles
            .iter()
            .find(|b| i64::from(b.data_version) == i64::from(v))
            .cloned(),
        None => None,
    };
    let mut warnings = Vec::new();
    if bundle.is_none() {
        warnings.push(SaveWarning::NoBundle {
            data_version: save.data_version,
            version_name: save.version_name.clone(),
        });
    }
    // Without a bundle there are no presets to compare with; the missing bundle already blocks
    // answers.
    let mut matched_presets = [const { None }; 3];
    if let Some(bundle) = &bundle {
        let presets = inspector.presets(bundle)?;
        let (generator_warnings, matched) = generator_warnings(&save, &presets);
        warnings.extend(generator_warnings);
        matched_presets = matched;
    }
    if !save.generate_structures {
        warnings.push(SaveWarning::StructuresDisabled);
    }
    let opened = bundle.as_ref().map(|b| Bundle::open(&b.dir)).transpose()?;
    let (packs, pack_warnings) = save_packs(&save, opened.as_ref());
    warnings.extend(pack_warnings);
    if save.was_modded {
        warnings.push(SaveWarning::Modded);
    }
    let borders = Dimension::ALL.map(|d| save.world_border_with_source(d.id()).ok());
    let mut dimensions = Vec::with_capacity(3);
    for dimension in Dimension::ALL {
        let region = save.region_dir(dimension.id())?;
        let entities = save.entities_dir(dimension.id())?;
        let index = if scan == Scan::Chunks {
            let index = region::index(&region).map_err(|source| Error::Io {
                path: region.clone(),
                source,
            })?;
            Some(Arc::new(index))
        } else {
            None
        };
        dimensions.push(SaveDimension {
            region,
            entities,
            index,
        });
    }
    if scan == Scan::Chunks {
        for (dimension, folders) in Dimension::ALL.into_iter().zip(&dimensions) {
            let chunks = folders.index.as_ref().expect("scanned").versions();
            let older = chunks.older_than(save.data_version.unwrap_or(i32::MAX));
            if older > 0 {
                warnings.push(SaveWarning::OlderChunks {
                    dimension,
                    older,
                    total: chunks.total(),
                });
            }
            if chunks.unreadable_files > 0 {
                warnings.push(SaveWarning::UnreadableRegions {
                    dimension,
                    files: chunks.unreadable_files,
                });
            }
        }
    }
    // Notes last: they don't make answers inexact.
    for (dimension, border) in Dimension::ALL.into_iter().zip(&borders) {
        if border
            .as_ref()
            .is_some_and(|(read, _)| read.settings().is_moving())
        {
            warnings.push(SaveWarning::MovingBorder { dimension });
        }
    }
    let location = |l: &spyglass_world::Location| SaveLocation {
        dimension: l.dimension.clone(),
        pos: l.pos,
    };
    let known_versions = inspector
        .bundles
        .iter()
        .filter_map(|b| Some((i32::try_from(b.data_version).ok()?, b.version.clone())))
        .collect();
    Ok(SaveReport {
        save: SaveInfo {
            dir: save.dir.clone(),
            name: save.name.clone(),
            data_version: save.data_version,
            version_name: save.version_name.clone(),
            seed: save.seed,
            generate_structures: save.generate_structures,
            enabled_packs: save.enabled_packs.clone(),
            spawn: save.spawn.as_ref().map(location),
            player: save.player.as_ref().map(location),
        },
        bundle,
        warnings,
        packs,
        dimensions: dimensions.try_into().expect("one per dimension"),
        read: save,
        presets: matched_presets,
        borders,
        known_versions,
    })
}

/// The save's enabled packs that spyglass applies, in load order, and a warning for each it
/// can't apply or applies with a caveat. Built-in feature packs come from `bundle`; without
/// one, they're left out, since the missing bundle already blocks answers.
fn save_packs(
    save: &spyglass_world::Save,
    bundle: Option<&Bundle>,
) -> (Vec<Pack>, Vec<SaveWarning>) {
    let mut packs = Vec::new();
    let mut warnings = Vec::new();
    for (name, contents) in save.packs() {
        let concern = match contents {
            PackContents::Vanilla => continue,
            PackContents::Files { pack } => {
                packs.push(*pack);
                continue;
            }
            PackContents::Other => match bundle.map(|b| b.feature_pack(&name)) {
                Some(Ok(pack)) => {
                    packs.push(pack);
                    continue;
                }
                None => continue,
                Some(Err(_)) => PackConcern::Mod,
            },
            PackContents::Missing { .. } => PackConcern::Missing,
            PackContents::Skipped { reason, .. } => PackConcern::Skipped { reason },
            PackContents::Unreadable { reason, .. } => PackConcern::Unreadable { reason },
        };
        warnings.push(SaveWarning::DataPack { name, concern });
    }
    if let Some(format) = bundle.and_then(Bundle::pack_format) {
        for pack in packs.iter().filter(|p| !p.supports(format)) {
            let meta = pack.meta();
            let formats = match (meta.formats, &meta.formats_error) {
                (Some(range), _) => format!("{} to {}", range.min, range.max),
                (None, Some(error)) => format!("unknown ({error})"),
                (None, None) => "unknown".into(),
            };
            warnings.push(SaveWarning::DataPack {
                name: pack.name().to_string(),
                concern: PackConcern::OtherFormat {
                    formats,
                    version: format.to_string(),
                },
            });
        }
    }
    (packs, warnings)
}

/// A JSON value with ids namespaced and booleans as 0 or 1, so a save's NBT and a bundle's JSON
/// compare equal when the game would read them the same.
fn normalize(value: &Value) -> Value {
    match value {
        Value::Bool(b) => normalize(&Value::from(u8::from(*b))),
        // Every number as a double, so NBT's typed numbers and JSON's compare by value.
        Value::Number(n) => n
            .as_f64()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::Null, Value::Number),
        Value::String(s)
            if !s.contains(':')
                && !s.is_empty()
                && s.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b)
                }) =>
        {
            Value::from(format!("minecraft:{s}"))
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize(v))).collect())
        }
        other => other.clone(),
    }
}

/// A warning for each of the Default preset's dimensions whose generator in the save isn't the
/// preset's, and the preset each dimension's generator matches. `presets` are the bundle's, as
/// [`SaveInspector::presets`] gives them. A dimension the bundle's Default preset doesn't have
/// isn't checked, since no world opens for it.
fn generator_warnings(
    save: &spyglass_world::Save,
    presets: &Presets,
) -> (Vec<SaveWarning>, [Option<String>; 3]) {
    let mut matched = [const { None }; 3];
    let Some((_, supported)) = presets.iter().find(|(id, _)| id == PRESET) else {
        return (Vec::new(), matched);
    };
    let mut warnings = Vec::new();
    for dimension in Dimension::ALL {
        let index = dimension.index();
        let Some(expected) = &supported[index] else {
            continue;
        };
        let Some(generator) = save.generators.get(dimension.id()) else {
            warnings.push(SaveWarning::UnsupportedGenerator {
                dimension,
                preset: None,
                generator: "none".into(),
            });
            continue;
        };
        let ours = normalize(generator);
        if ours == *expected {
            matched[index] = Some(PRESET.to_string());
            continue;
        }
        // Other presets share some dimensions' generators with the Default one (every preset
        // has the same Nether), so the Default preset is compared first, and the others only to
        // name a mismatch.
        let preset = presets
            .iter()
            .find(|(_, theirs)| theirs[index].as_ref() == Some(&ours))
            .map(|(id, _)| id.clone());
        matched[index].clone_from(&preset);
        warnings.push(SaveWarning::UnsupportedGenerator {
            dimension,
            preset,
            generator: describe(generator),
        });
    }
    (warnings, matched)
}

/// A generator, briefly: `legacy <name>`, or its type and, for noise generators, its settings.
fn describe(generator: &Value) -> String {
    if let Some(legacy) = generator.get("legacy_generator") {
        let name = legacy
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("default");
        return format!("legacy {name}");
    }
    let kind = generator.get("type").and_then(Value::as_str).unwrap_or("?");
    match generator.get("settings").and_then(Value::as_str) {
        Some(settings) => format!("{kind} ({settings})"),
        None => kind.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalized_values_compare_like_the_game() {
        assert_eq!(
            normalize(&json!({"settings": "overworld", "features": false, "height": 1})),
            normalize(&json!({"settings": "minecraft:overworld", "features": 0, "height": 1.0}))
        );
        assert_ne!(
            normalize(&json!({"settings": "minecraft:overworld"})),
            normalize(&json!({"settings": "minecraft:amplified"}))
        );
        // Text that isn't an id is left alone.
        assert_eq!(
            normalize(&json!("3;minecraft:bedrock")),
            json!("3;minecraft:bedrock")
        );
        assert_eq!(normalize(&json!("Seed Check")), json!("Seed Check"));
    }
}
