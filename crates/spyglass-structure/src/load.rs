//! Loading structure sets and structures from a bundle, mirroring the game's codecs (ADR 0010).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value};
use spyglass_biome::{BiomeNames, BiomeSource, SpawnTargets};
use spyglass_data::anchor::AnchorHeights;
use spyglass_data::bundle::Bundle;
use spyglass_data::codec::{
    self, At, LoadErrorKind, LoadResult, field, full_id, id, int_field, int_in, object,
};

use spyglass_noise::NormalNoiseParameters;

use crate::biomes::{BiomeSet, Tags};
use crate::corner::CornerSamplers;
use crate::jigsaw::{GenerationHeights, HeightProvider, Jigsaw, JigsawLoader, Template};
use crate::mineshaft::Mineshaft;
use crate::ocean_ruin::OceanRuin;
use crate::placement::{
    ConcentricRings, ExclusionZone, FrequencyReduction, Placement, PlacementKind, RandomSpread,
    SpreadType,
};
use crate::portal::RuinedPortal;
use crate::template_piece;

const STRUCTURE_SET: &str = "worldgen/structure_set";
const STRUCTURE: &str = "worldgen/structure";

/// The type a structure's `type` names (`StructureType`). Each has its own placement logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StructureType {
    /// `minecraft:buried_treasure`
    BuriedTreasure,
    /// `minecraft:desert_pyramid`
    DesertPyramid,
    /// `minecraft:end_city`
    EndCity,
    /// `minecraft:fortress`
    Fortress,
    /// `minecraft:igloo`
    Igloo,
    /// `minecraft:jigsaw`
    Jigsaw,
    /// `minecraft:jungle_temple`
    JungleTemple,
    /// `minecraft:mineshaft`
    Mineshaft,
    /// `minecraft:nether_fossil`
    NetherFossil,
    /// `minecraft:ocean_monument`
    OceanMonument,
    /// `minecraft:ocean_ruin`
    OceanRuin,
    /// `minecraft:ruined_portal`
    RuinedPortal,
    /// `minecraft:shipwreck`
    Shipwreck,
    /// `minecraft:stronghold`
    Stronghold,
    /// `minecraft:swamp_hut`
    SwampHut,
    /// `minecraft:woodland_mansion`
    WoodlandMansion,
}

impl StructureType {
    fn from_id(id: &str) -> Option<Self> {
        use StructureType::*;
        Some(match full_id(id).as_str() {
            "minecraft:buried_treasure" => BuriedTreasure,
            "minecraft:desert_pyramid" => DesertPyramid,
            "minecraft:end_city" => EndCity,
            "minecraft:fortress" => Fortress,
            "minecraft:igloo" => Igloo,
            "minecraft:jigsaw" => Jigsaw,
            "minecraft:jungle_temple" => JungleTemple,
            "minecraft:mineshaft" => Mineshaft,
            "minecraft:nether_fossil" => NetherFossil,
            "minecraft:ocean_monument" => OceanMonument,
            "minecraft:ocean_ruin" => OceanRuin,
            "minecraft:ruined_portal" => RuinedPortal,
            "minecraft:shipwreck" => Shipwreck,
            "minecraft:stronghold" => Stronghold,
            "minecraft:swamp_hut" => SwampHut,
            "minecraft:woodland_mansion" => WoodlandMansion,
            _ => return None,
        })
    }
}

/// A structure (`Structure`): its type and the biomes it may start in.
#[derive(Debug, Clone)]
pub struct Structure {
    /// Its id, e.g. `minecraft:village_plains`.
    pub id: String,
    /// Its type.
    pub kind: StructureType,
    /// `biomes`: where its start may be.
    pub biomes: BiomeSet,
    /// For [`StructureType::Jigsaw`], its start settings.
    pub jigsaw: Option<Jigsaw>,
    /// For [`StructureType::Shipwreck`], `is_beached`: checked on `WORLD_SURFACE_WG` rather
    /// than `OCEAN_FLOOR_WG`.
    pub beached: bool,
    /// For [`StructureType::RuinedPortal`], its setups and templates.
    pub ruined_portal: Option<RuinedPortal>,
    /// The templates a [`StructureType::Shipwreck`] picks from (`STRUCTURE_LOCATION_BEACHED`
    /// or `_OCEAN`), a [`StructureType::Igloo`]'s top, ladder and laboratory, or a
    /// [`StructureType::EndCity`]'s or a [`StructureType::WoodlandMansion`]'s pieces, or a
    /// [`StructureType::OceanRuin`]'s, warm or cold; empty for other types.
    pub templates: Vec<Arc<Template>>,
    /// Whether its `terrain_adaptation` isn't `none`, which grows its bounds by 12.
    pub adapts_terrain: bool,
    /// For [`StructureType::NetherFossil`], `height`: where its scan starts.
    pub height: Option<HeightProvider>,
    /// For [`StructureType::Mineshaft`], its type and terrain adaptation.
    pub mineshaft: Option<Mineshaft>,
    /// For [`StructureType::OceanRuin`], its kind and how often it's large or clustered.
    pub ocean_ruin: Option<OceanRuin>,
    /// For [`StructureType::Mineshaft`], `#mineshaft_blocking`: biomes where its pieces aren't
    /// placed (`isInInvalidLocation`). Empty for other types.
    pub mineshaft_blocking: BiomeSet,
    /// `spawn_overrides`' `monster` entry's `bounding_box`, if it has one: where the
    /// structure's own monsters spawn, such as a swamp hut's witches.
    pub monster_spawns: Option<SpawnArea>,
    /// `step`: the decoration step it places its pieces in, before that step's features, as
    /// an index into [`STEPS`].
    pub step: usize,
    /// Its place among every structure of the registry in its step, which the registry orders
    /// by id (path, then namespace): the index its random is seeded with when decorating
    /// (`setFeatureSeed`).
    pub step_index: usize,
}

/// `StructureSpawnOverride.BoundingBoxType`: where a structure's spawn override applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnArea {
    /// `piece`: inside one of its pieces' boxes.
    Piece,
    /// `full`: inside the whole start's box.
    Full,
}

/// `GenerationStep.Decoration`, in order.
pub const STEPS: [&str; 11] = [
    "raw_generation",
    "lakes",
    "local_modifications",
    "underground_structures",
    "surface_structures",
    "strongholds",
    "underground_ores",
    "underground_decoration",
    "fluid_springs",
    "vegetal_decoration",
    "top_layer_modification",
];

/// One weighted entry of a structure set (`StructureSet.StructureSelectionEntry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Index into [`StructureSets::structures`].
    pub structure: usize,
    /// `weight`, positive.
    pub weight: i32,
}

/// A structure set (`StructureSet`): where structures may go, and which.
#[derive(Debug, Clone)]
pub struct StructureSet {
    /// Its id, e.g. `minecraft:villages`.
    pub id: String,
    /// `placement`.
    pub placement: Placement,
    /// `structures`, in file order, which is the order the weighted pick walks.
    pub entries: Vec<Entry>,
    /// Whether the dimension can generate it: some structure's biomes intersect the biome
    /// source's (`ChunkGeneratorStructureState.hasBiomesForStructureSet`).
    pub possible: bool,
}

/// Every structure set in a bundle, and the structures they name, for one dimension's biome
/// source. Independent of the seed.
#[derive(Debug, Clone)]
pub struct StructureSets {
    /// Every set, sorted by id.
    sets: Vec<StructureSet>,
    /// Every structure a set names, in the order first named; entries index it.
    structures: Vec<Structure>,
    /// The dimension's heights, as structures see them.
    heights: GenerationHeights,
    /// The noise settings' `sea_level`.
    sea_level: i32,
    /// The noise settings' `noise.min_y` (`ChunkGenerator.getMinY`).
    generator_min_y: i32,
    /// The noise settings' `legacy_random_source`.
    legacy_random_source: bool,
    /// The noises the start pools' corner constraints use.
    corner_noises: HashMap<String, NormalNoiseParameters>,
    /// `#minecraft:required_ocean_monument_surrounding`, empty if the bundle lacks it.
    monument_surroundings: BiomeSet,
    /// The dimension's spawn targets, if a set is placed at the dimension origin.
    spawn: Option<SpawnTargets>,
}

impl StructureSets {
    /// The overworld of the default world preset (`minecraft:normal`), for its biome source.
    pub fn overworld(bundle: &Bundle, source: &BiomeSource) -> LoadResult<Self> {
        Self::load(bundle, "minecraft:normal", "minecraft:overworld", source)
    }

    /// Loads every structure set in the bundle, sorted by id, for `dimension` of world preset
    /// `preset` and its biome source. Sets the dimension can't generate are kept (an exclusion
    /// zone may name one) with `possible` false.
    pub fn load(
        bundle: &Bundle,
        preset: &str,
        dimension: &str,
        source: &BiomeSource,
    ) -> LoadResult<Self> {
        Self::load_with(bundle, preset, dimension, source.biome_names())
    }

    /// [`load`](Self::load), given only the biome source's biomes.
    pub fn load_with(
        bundle: &Bundle,
        preset: &str,
        dimension: &str,
        biomes: &BiomeNames,
    ) -> LoadResult<Self> {
        let DimensionSettings {
            heights,
            sea_level,
            generator_min_y,
            legacy_random_source,
            noise_settings,
        } = dimension_heights(bundle, preset, dimension)?;
        let ids = bundle.registry_ids(STRUCTURE_SET);
        let index: HashMap<String, usize> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.clone(), i))
            .collect();
        let mut loader = SetLoader {
            bundle,
            tags: Tags::new(bundle, biomes),
            structures: Vec::new(),
            structure_index: HashMap::new(),
            set_index: &index,
            jigsaw: JigsawLoader::new(bundle),
        };
        let mut sets = Vec::with_capacity(ids.len());
        for id in &ids {
            let json = bundle
                .resource(STRUCTURE_SET, id)
                .map_err(|e| At::root(id).error(e.into()))?;
            sets.push(loader.set(id, &json)?);
        }
        // BiomeTags.REQUIRED_OCEAN_MONUMENT_SURROUNDING. A missing tag matches nothing, as in
        // the game.
        let monument_surroundings = loader
            .tags
            .optional_tag("minecraft:required_ocean_monument_surrounding")?;
        // The spawn search, only if a set is placed by it. Binding fails the same way for every
        // seed, so check it once here.
        let spawn = if sets
            .iter()
            .any(|s| matches!(s.placement.kind, PlacementKind::DimensionOrigin))
        {
            let targets =
                SpawnTargets::load(bundle, &noise_settings)?.within_level(AnchorHeights {
                    min_y: heights.level_min_y,
                    height: heights.level_height,
                });
            targets.with_seed(0)?;
            Some(targets)
        } else {
            None
        };
        // Each structure's index in its step, among every structure of the registry, near or not.
        let mut registry: Vec<(String, String, usize)> = Vec::new();
        for id in bundle.registry_ids(STRUCTURE) {
            let json = bundle
                .resource(STRUCTURE, &id)
                .map_err(|e| At::root(&id).error(e.into()))?;
            let name = json.get("step").and_then(Value::as_str).unwrap_or_default();
            if let Some(step) = STEPS.iter().position(|s| *s == name) {
                let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", &id));
                registry.push((path.to_string(), namespace.to_string(), step));
            }
        }
        registry.sort();
        for structure in &mut loader.structures {
            let (namespace, path) = structure.id.split_once(':').unwrap_or(("minecraft", ""));
            structure.step_index = registry
                .iter()
                .filter(|(_, _, step)| *step == structure.step)
                .position(|(p, n, _)| p == path && n == namespace)
                .unwrap_or(0);
        }
        let sets = StructureSets {
            spawn,
            sets,
            corner_noises: loader.jigsaw.noises().clone(),
            structures: loader.structures,
            heights,
            sea_level,
            generator_min_y,
            legacy_random_source,
            monument_surroundings,
        };
        // Bind the start pools' corner constraints once, so that checks can't fail to: binding
        // depends on the dimension, not the seed.
        let mut samplers = sets.corner_samplers(0);
        for structure in &sets.structures {
            let Some(jigsaw) = &structure.jigsaw else {
                continue;
            };
            for element in &jigsaw.start_pool.templates {
                for function in element
                    .corner_constraint()
                    .into_iter()
                    .flat_map(|c| c.functions())
                {
                    samplers.bind(function)?;
                }
            }
        }
        drop(samplers);
        Ok(sets)
    }

    /// Every set, sorted by id.
    pub fn sets(&self) -> &[StructureSet] {
        &self.sets
    }

    /// `ChunkGenerator.getOrigin` for `seed`: the chunk the spawn search ends in, or (0, 0)
    /// without spawn targets ([`SpawnSearch::origin`](spyglass_biome::SpawnSearch::origin)).
    /// Only called for a set placed at the dimension origin, which loaded the targets.
    pub(crate) fn dimension_origin(&self, seed: i64) -> [i32; 2] {
        let targets = self
            .spawn
            .as_ref()
            .expect("spawn targets, loaded for a dimension-origin set");
        targets
            .with_seed(seed)
            .expect("spawn targets that bound at load")
            .origin()
            .chunk
    }

    /// Every structure a set names, in the order first named.
    pub fn structures(&self) -> &[Structure] {
        &self.structures
    }

    /// A set's index by id.
    pub fn set_index(&self, id: &str) -> Option<usize> {
        let id = full_id(id);
        self.sets.iter().position(|s| s.id == id)
    }

    /// The dimension's heights, as structures see them.
    pub fn heights(&self) -> &GenerationHeights {
        &self.heights
    }

    /// The noise settings' `sea_level`.
    pub fn sea_level(&self) -> i32 {
        self.sea_level
    }

    /// The noise settings' `noise.min_y`: the generator's minimum y (`ChunkGenerator.getMinY`).
    pub fn generator_min_y(&self) -> i32 {
        self.generator_min_y
    }

    /// The noise settings' `legacy_random_source`: how the dimension's `RandomState` makes
    /// noises.
    pub fn legacy_random_source(&self) -> bool {
        self.legacy_random_source
    }

    /// The start pools' corner constraints' functions, bound for `seed` as the dimension's
    /// `RandomState` binds.
    pub(crate) fn corner_samplers(&self, seed: i64) -> CornerSamplers<'_> {
        CornerSamplers::new(
            &self.corner_noises,
            seed,
            self.legacy_random_source,
            self.heights.anchors(),
        )
    }

    /// `#minecraft:required_ocean_monument_surrounding`, which ocean monuments check.
    pub fn monument_surroundings(&self) -> &BiomeSet {
        &self.monument_surroundings
    }

    /// A structure's index by id.
    pub fn structure_index(&self, id: &str) -> Option<usize> {
        let id = full_id(id);
        self.structures.iter().position(|s| s.id == id)
    }
}

/// A dimension's heights, sea level and random source: the dimension type's `min_y` and
/// `height`, and its noise settings' `noise.min_y`, `noise.height`, `sea_level` and
/// `legacy_random_source` (false if absent), as named by the world preset.
fn dimension_heights(
    bundle: &Bundle,
    preset: &str,
    dimension: &str,
) -> LoadResult<DimensionSettings> {
    let read = |registry: &str, id: &str| {
        bundle
            .resource(registry, id)
            .map_err(|e| At::root(id).error(e.into()))
    };
    let preset_json = read("worldgen/world_preset", preset)?;
    let at = At::root(preset);
    let dim_at = at.child(&format!("dimensions.{dimension}"));
    let dim = preset_json
        .get("dimensions")
        .and_then(|d| d.get(dimension))
        .ok_or_else(|| dim_at.error(LoadErrorKind::Missing("dimension")))?;
    let type_id = full_id(id(
        field(object(dim, &dim_at)?, "type", &dim_at)?,
        &dim_at.child("type"),
    )?);
    let settings_id = full_id(
        dim.get("generator")
            .and_then(|g| g.get("settings"))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                dim_at
                    .child("generator.settings")
                    .error(LoadErrorKind::Shape("a noise settings id"))
            })?,
    );
    let int = |json: &Value, path: &[&'static str], resource: &str| -> LoadResult<i32> {
        path.iter()
            .try_fold(json, |v, k| v.get(*k))
            .and_then(codec::int_of)
            .ok_or_else(|| {
                At::root(resource)
                    .child(&path.join("."))
                    .error(LoadErrorKind::Missing(path[path.len() - 1]))
            })
    };
    let dimension_type = read("dimension_type", &type_id)?;
    let settings = read("worldgen/noise_settings", &settings_id)?;
    let level_min_y = int(&dimension_type, &["min_y"], &type_id)?;
    let level_height = int(&dimension_type, &["height"], &type_id)?;
    let gen_min_y = int(&settings, &["noise", "min_y"], &settings_id)?;
    let gen_height = int(&settings, &["noise", "height"], &settings_id)?;
    let sea_level = int(&settings, &["sea_level"], &settings_id)?;
    let legacy_random_source = match settings.get("legacy_random_source") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| {
            At::root(&settings_id)
                .child("legacy_random_source")
                .error(LoadErrorKind::Shape("true or false"))
        })?,
    };
    Ok(DimensionSettings {
        heights: GenerationHeights {
            min_y: level_min_y.max(gen_min_y),
            height: level_height.min(gen_height),
            level_min_y,
            level_height,
        },
        sea_level,
        generator_min_y: gen_min_y,
        legacy_random_source,
        noise_settings: settings_id,
    })
}

/// What [`dimension_heights`] reads from a dimension's type and noise settings.
struct DimensionSettings {
    /// The generation and level heights.
    heights: GenerationHeights,
    /// `sea_level`.
    sea_level: i32,
    /// `noise.min_y`.
    generator_min_y: i32,
    /// `legacy_random_source`, false if absent.
    legacy_random_source: bool,
    /// The noise settings' id.
    noise_settings: String,
}

/// Loads structure sets, and each structure they name once.
struct SetLoader<'a> {
    /// Where sets and structures are read from.
    bundle: &'a Bundle,
    /// Resolves the biome sets structures and rings name.
    tags: Tags<'a>,
    /// Every structure loaded so far, in the order first named.
    structures: Vec<Structure>,
    /// Each loaded structure's index in `structures`, by id.
    structure_index: HashMap<String, usize>,
    /// Every set's index by id, for exclusion zones, which may name a set not loaded yet.
    set_index: &'a HashMap<String, usize>,
    /// Loads jigsaw pools and templates.
    jigsaw: JigsawLoader<'a>,
}

impl SetLoader<'_> {
    /// `StructureSet.DIRECT_CODEC`: `structures` and `placement`.
    fn set(&mut self, id: &str, json: &Value) -> LoadResult<StructureSet> {
        let at = At::root(id);
        let obj = object(json, &at)?;
        let placement = self.placement(field(obj, "placement", &at)?, &at.child("placement"))?;
        let list_at = at.child("structures");
        let list = field(obj, "structures", &at)?
            .as_array()
            .ok_or_else(|| list_at.error(LoadErrorKind::Shape("a list")))?;
        let mut entries = Vec::with_capacity(list.len());
        for (i, entry) in list.iter().enumerate() {
            let at = list_at.child(&format!("[{i}]"));
            let entry_obj = object(entry, &at)?;
            let weight = codec::int_of(field(entry_obj, "weight", &at)?)
                .filter(|&w| w > 0)
                .ok_or_else(|| {
                    at.child("weight")
                        .error(LoadErrorKind::Shape("a positive integer"))
                })?;
            let structure =
                self.structure(field(entry_obj, "structure", &at)?, &at.child("structure"))?;
            entries.push(Entry { structure, weight });
        }
        let possible = entries
            .iter()
            .any(|e| !self.structures[e.structure].biomes.is_empty());
        Ok(StructureSet {
            id: id.to_string(),
            placement,
            entries,
            possible,
        })
    }

    /// `Structure.CODEC`: a reference by id, loaded once. Inline structures aren't supported.
    fn structure(&mut self, json: &Value, at: &At<'_>) -> LoadResult<usize> {
        let id = full_id(id(json, at)?);
        if let Some(&i) = self.structure_index.get(&id) {
            return Ok(i);
        }
        let file = self
            .bundle
            .resource(STRUCTURE, &id)
            .map_err(|e| At::root(&id).error(e.into()))?;
        let root = At::root(&id);
        let obj = object(&file, &root)?;
        let kind_name = id_field(obj, "type", &root)?;
        let kind = StructureType::from_id(kind_name).ok_or_else(|| {
            root.child("type").error(LoadErrorKind::Unsupported {
                what: "structure type",
                name: kind_name.to_string(),
            })
        })?;
        let biomes = self
            .tags
            .holder_set(field(obj, "biomes", &root)?, &root.child("biomes"))?;
        let jigsaw = match kind {
            StructureType::Jigsaw => Some(self.jigsaw.jigsaw(obj, &root)?),
            _ => None,
        };
        let ruined_portal = match kind {
            StructureType::RuinedPortal => Some(RuinedPortal::load(obj, &root, &mut self.jigsaw)?),
            _ => None,
        };
        let beached = kind == StructureType::Shipwreck
            && obj.get("is_beached").and_then(Value::as_bool) == Some(true);
        let ocean_ruin = match kind {
            StructureType::OceanRuin => Some(Self::ocean_ruin(obj, &root)?),
            _ => None,
        };
        let template_ids: &[&str] = match kind {
            StructureType::Shipwreck if beached => &template_piece::SHIPWRECKS_BEACHED,
            StructureType::Shipwreck => &template_piece::SHIPWRECKS_OCEAN,
            StructureType::Igloo => &template_piece::IGLOO,
            StructureType::EndCity => &crate::end_city::TEMPLATES,
            StructureType::WoodlandMansion => &crate::mansion::TEMPLATES,
            StructureType::OceanRuin if ocean_ruin.is_some_and(|r| r.cold) => {
                &crate::ocean_ruin::COLD
            }
            StructureType::OceanRuin => &crate::ocean_ruin::WARM,
            _ => &[],
        };
        let templates = template_ids
            .iter()
            .map(|id| self.jigsaw.template(&format!("minecraft:{id}")))
            .collect::<LoadResult<Vec<_>>>()?;
        let height = match kind {
            StructureType::NetherFossil => Some(HeightProvider::parse(
                field(obj, "height", &root)?,
                &root.child("height"),
            )?),
            _ => None,
        };
        let mineshaft = match kind {
            StructureType::Mineshaft => Some(Self::mineshaft(obj, &root)?),
            _ => None,
        };
        let mineshaft_blocking = match kind {
            StructureType::Mineshaft => self.tags.holder_set(
                &Value::String("#minecraft:mineshaft_blocking".into()),
                &root,
            )?,
            _ => BiomeSet::default(),
        };
        let monster_spawns = Self::monster_spawns(obj, &root)?;
        let step_name = field(obj, "step", &root)?.as_str().unwrap_or_default();
        let step = STEPS.iter().position(|s| *s == step_name).ok_or_else(|| {
            root.child("step").error(LoadErrorKind::Unsupported {
                what: "decoration step",
                name: step_name.to_string(),
            })
        })?;
        self.structures.push(Structure {
            id: id.clone(),
            kind,
            biomes,
            jigsaw,
            beached,
            ruined_portal,
            templates,
            adapts_terrain: obj
                .get("terrain_adaptation")
                .and_then(Value::as_str)
                .is_some_and(|t| t != "none"),
            height,
            mineshaft,
            ocean_ruin,
            mineshaft_blocking,
            monster_spawns,
            step,
            // Set once every structure is loaded.
            step_index: 0,
        });
        let index = self.structures.len() - 1;
        self.structure_index.insert(id, index);
        Ok(index)
    }

    /// `spawn_overrides.monster.bounding_box`, `piece` or `full`, if the structure overrides
    /// monster spawns.
    fn monster_spawns(obj: &Map<String, Value>, root: &At<'_>) -> LoadResult<Option<SpawnArea>> {
        let Some(overrides) = obj.get("spawn_overrides") else {
            return Ok(None);
        };
        let at = root.child("spawn_overrides");
        let Some(monster) = object(overrides, &at)?.get("monster") else {
            return Ok(None);
        };
        let at = at.child("monster");
        let at_box = at.child("bounding_box");
        match field(object(monster, &at)?, "bounding_box", &at)?.as_str() {
            Some("piece") => Ok(Some(SpawnArea::Piece)),
            Some("full") => Ok(Some(SpawnArea::Full)),
            other => Err(at_box.error(LoadErrorKind::Unsupported {
                what: "spawn override box",
                name: other.unwrap_or_default().to_string(),
            })),
        }
    }

    /// `MineshaftStructure.CODEC`'s own fields: `mineshaft_type` (`normal` or `mesa`), and the
    /// settings' `terrain_adaptation`, which defaults to `none`.
    fn mineshaft(obj: &Map<String, Value>, root: &At<'_>) -> LoadResult<Mineshaft> {
        let at = root.child("mineshaft_type");
        let mesa = match field(obj, "mineshaft_type", root)?.as_str() {
            Some("normal") => false,
            Some("mesa") => true,
            Some(other) => {
                return Err(at.error(LoadErrorKind::Unsupported {
                    what: "mineshaft type",
                    name: other.to_string(),
                }));
            }
            None => return Err(at.error(LoadErrorKind::Shape("a string"))),
        };
        let adapts_terrain = obj
            .get("terrain_adaptation")
            .and_then(Value::as_str)
            .is_some_and(|t| t != "none");
        Ok(Mineshaft {
            mesa,
            adapts_terrain,
        })
    }

    /// `OceanRuinStructure.CODEC`'s own fields: `biome_temp` (`warm` or `cold`), and
    /// `large_probability` and `cluster_probability`, floats from 0 to 1.
    fn ocean_ruin(obj: &Map<String, Value>, root: &At<'_>) -> LoadResult<OceanRuin> {
        let at = root.child("biome_temp");
        let cold = match field(obj, "biome_temp", root)?.as_str() {
            Some("cold") => true,
            Some("warm") => false,
            Some(other) => {
                return Err(at.error(LoadErrorKind::Unsupported {
                    what: "ocean ruin type",
                    name: other.to_string(),
                }));
            }
            None => return Err(at.error(LoadErrorKind::Shape("a string"))),
        };
        let probability = |name: &'static str| -> LoadResult<f32> {
            let at = root.child(name);
            let p = codec::float(field(obj, name, root)?, &at)?;
            if !(0.0..=1.0).contains(&p) {
                return Err(at.error(LoadErrorKind::Invalid("must be 0 to 1")));
            }
            Ok(p)
        };
        Ok(OceanRuin {
            cold,
            large_probability: probability("large_probability")?,
            cluster_probability: probability("cluster_probability")?,
        })
    }

    /// `StructurePlacement.CODEC`, dispatched on `type`.
    fn placement(&mut self, json: &Value, at: &At<'_>) -> LoadResult<Placement> {
        let obj = object(json, at)?;
        let kind_name = id_field(obj, "type", at)?;
        let kind = match full_id(kind_name).as_str() {
            // DimensionOriginStructurePlacement.CODEC is MapCodec.unit: no fields, and any
            // others are ignored, the spreading placements' too.
            "minecraft:dimension_origin" => {
                return Ok(Placement {
                    locate_offset: [0; 3],
                    frequency_reduction: FrequencyReduction::Default,
                    frequency: 1.0,
                    salt: 0,
                    exclusion_zone: None,
                    kind: PlacementKind::DimensionOrigin,
                });
            }
            // RandomSpreadStructurePlacement.CODEC: spacing and separation in 0..=4096, spacing
            // strictly larger; spread_type defaults to linear.
            "minecraft:random_spread" => {
                let spacing = int_field(obj, "spacing", (0, 4096), None, at)?;
                let separation = int_field(obj, "separation", (0, 4096), None, at)?;
                if spacing <= separation {
                    return Err(at.error(LoadErrorKind::Invalid(
                        "Spacing has to be larger than separation",
                    )));
                }
                let spread_type = match obj.get("spread_type") {
                    None => SpreadType::Linear,
                    Some(v) => match v.as_str() {
                        Some("linear") => SpreadType::Linear,
                        Some("triangular") => SpreadType::Triangular,
                        _ => {
                            return Err(at
                                .child("spread_type")
                                .error(LoadErrorKind::Shape("\"linear\" or \"triangular\"")));
                        }
                    },
                };
                PlacementKind::RandomSpread(RandomSpread {
                    spacing,
                    separation,
                    spread_type,
                })
            }
            // ConcentricRingsStructurePlacement.CODEC: distance and spread in 0..=1023, count in
            // 1..=4095, preferred_biomes required.
            "minecraft:concentric_rings" => PlacementKind::ConcentricRings(ConcentricRings {
                distance: int_field(obj, "distance", (0, 1023), None, at)?,
                spread: int_field(obj, "spread", (0, 1023), None, at)?,
                count: int_field(obj, "count", (1, 4095), None, at)?,
                preferred_biomes: self.tags.holder_set(
                    field(obj, "preferred_biomes", at)?,
                    &at.child("preferred_biomes"),
                )?,
            }),
            _ => {
                return Err(at.child("type").error(LoadErrorKind::Unsupported {
                    what: "structure placement type",
                    name: kind_name.to_string(),
                }));
            }
        };

        // AbstractSpreadingStructurePlacement.placementCodec.
        let locate_offset = match obj.get("locate_offset") {
            None => [0; 3],
            Some(v) => offset(v, &at.child("locate_offset"))?,
        };
        let frequency_reduction = match obj.get("frequency_reduction_method") {
            None => FrequencyReduction::Default,
            Some(v) => match v.as_str() {
                Some("default") => FrequencyReduction::Default,
                Some("legacy_type_1") => FrequencyReduction::LegacyType1,
                Some("legacy_type_2") => FrequencyReduction::LegacyType2,
                Some("legacy_type_3") => FrequencyReduction::LegacyType3,
                _ => {
                    return Err(at
                        .child("frequency_reduction_method")
                        .error(LoadErrorKind::Shape("a frequency reduction method")));
                }
            },
        };
        // Codec.floatRange(0, 1), default 1.
        let frequency = match obj.get("frequency") {
            None => 1.0,
            Some(v) => {
                let at = at.child("frequency");
                let frequency =
                    codec::f32_of(v).ok_or_else(|| at.error(LoadErrorKind::Shape("a number")))?;
                if !(0.0..=1.0).contains(&frequency) {
                    return Err(at.error(LoadErrorKind::OutOfRange {
                        value: v.to_string(),
                        min: "0".into(),
                        max: "1".into(),
                    }));
                }
                frequency
            }
        };
        let salt = codec::int_of(field(obj, "salt", at)?)
            .ok_or_else(|| at.child("salt").error(LoadErrorKind::Shape("an integer")))?;
        // ExclusionZone.CODEC: other_set (a structure set reference) and chunk_count in 1..=16.
        let exclusion_zone = match obj.get("exclusion_zone") {
            None => None,
            Some(v) => {
                let at = at.child("exclusion_zone");
                let zone = object(v, &at)?;
                let other = full_id(id(field(zone, "other_set", &at)?, &at.child("other_set"))?);
                let other_set = *self.set_index.get(&other).ok_or_else(|| {
                    at.child("other_set").error(LoadErrorKind::Unsupported {
                        what: "structure set",
                        name: other.clone(),
                    })
                })?;
                Some(ExclusionZone {
                    other_set,
                    chunk_count: int_field(zone, "chunk_count", (1, 16), None, &at)?,
                })
            }
        };
        Ok(Placement {
            locate_offset,
            frequency_reduction,
            frequency,
            salt,
            exclusion_zone,
            kind,
        })
    }
}

fn id_field<'v>(
    obj: &'v Map<String, Value>,
    name: &'static str,
    at: &At<'_>,
) -> LoadResult<&'v str> {
    id(field(obj, name, at)?, &at.child(name))
}

/// `Vec3i.offsetCodec(16)`: three ints, each in -16..=16.
fn offset(json: &Value, at: &At<'_>) -> LoadResult<[i32; 3]> {
    let items = json
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| at.error(LoadErrorKind::Shape("a list of three integers")))?;
    let mut out = [0; 3];
    for (i, item) in items.iter().enumerate() {
        out[i] = int_in(item, -16, 16, &at.child(&format!("[{i}]")))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use spyglass_oracle::fixtures::TestBundle;

    use super::*;
    use crate::placement::{FrequencyReduction, PlacementKind, SpreadType};

    /// A parameter list naming plains, desert and ocean, in that order.
    fn biomes() -> BiomeNames {
        let names = ["minecraft:plains", "minecraft:desert", "minecraft:ocean"];
        BiomeNames::new(names.map(str::to_string).to_vec())
    }

    /// Loads a bundle of the given `(path, json)` files, plus a minimal preset, dimension type,
    /// noise settings and biome registry.
    fn load(files: &[(String, Value)]) -> LoadResult<StructureSets> {
        let mut all: Vec<(String, Value)> = vec![
            (
                "data/minecraft/worldgen/world_preset/normal.json".into(),
                json!({"dimensions": {"minecraft:overworld": {"type": "minecraft:overworld",
                    "generator": {"type": "minecraft:noise", "settings": "minecraft:overworld"}}}}),
            ),
            (
                "data/minecraft/dimension_type/overworld.json".into(),
                json!({"min_y": -64, "height": 384}),
            ),
            (
                "data/minecraft/worldgen/noise_settings/overworld.json".into(),
                json!({"sea_level": 63, "noise": {"min_y": -64, "height": 384}}),
            ),
        ];
        for b in ["plains", "desert", "ocean", "nether_wastes"] {
            all.push((format!("data/minecraft/worldgen/biome/{b}.json"), json!({})));
        }
        all.extend(files.iter().cloned());
        let fixture = TestBundle::new(&all);
        let bundle = fixture.open();
        StructureSets::load_with(
            &bundle,
            "minecraft:normal",
            "minecraft:overworld",
            &biomes(),
        )
    }

    fn set(id: &str, placement: Value, structures: &[&str]) -> (String, Value) {
        let entries: Vec<Value> = structures
            .iter()
            .map(|s| json!({"structure": s, "weight": 1}))
            .collect();
        (
            format!("data/minecraft/worldgen/structure_set/{id}.json"),
            json!({"placement": placement, "structures": entries}),
        )
    }

    fn structure(id: &str, kind: &str, biomes: Value) -> (String, Value) {
        (
            format!("data/minecraft/worldgen/structure/{id}.json"),
            json!({"type": kind, "biomes": biomes, "step": "surface_structures"}),
        )
    }

    fn tag(id: &str, values: Value) -> (String, Value) {
        (
            format!("data/minecraft/tags/worldgen/biome/{id}.json"),
            json!({ "values": values }),
        )
    }

    fn spread(spacing: i32, separation: i32) -> Value {
        json!({"type": "minecraft:random_spread", "salt": 7, "spacing": spacing, "separation": separation})
    }

    #[test]
    fn loads_random_spread_with_codec_defaults_and_nested_tags() {
        let sets = load(&[
            set("huts", spread(32, 8), &["minecraft:hut"]),
            structure("hut", "minecraft:swamp_hut", json!("#minecraft:has_hut")),
            tag(
                "has_hut",
                json!(["minecraft:plains", "#minecraft:dry",
                    {"id": "minecraft:missing", "required": false}]),
            ),
            tag("dry", json!(["desert"])),
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        let s = &sets.sets()[0];
        assert_eq!(s.id, "minecraft:huts");
        assert!(s.possible);
        assert_eq!(s.placement.locate_offset, [0; 3]);
        assert_eq!(s.placement.frequency, 1.0);
        assert_eq!(s.placement.frequency_reduction, FrequencyReduction::Default);
        assert!(s.placement.exclusion_zone.is_none());
        let PlacementKind::RandomSpread(spread) = s.placement.kind else {
            panic!("not random spread")
        };
        assert_eq!(spread.spread_type, SpreadType::Linear);
        let hut = &sets.structures()[s.entries[0].structure];
        let ids: Vec<u16> = hut.biomes.iter().map(|b| b.0).collect();
        assert_eq!(ids, [0, 1], "plains, and desert through the nested tag");
        assert_eq!(sets.heights().min_y, -64);
        assert_eq!(sets.sea_level(), 63);
        assert!(
            sets.monument_surroundings().is_empty(),
            "a missing code-named tag is empty"
        );
    }

    #[test]
    fn a_set_with_only_foreign_biomes_is_impossible_but_kept() {
        let mut outposts = spread(32, 8);
        outposts["exclusion_zone"] =
            json!({"other_set": "minecraft:fortresses", "chunk_count": 10});
        let sets = load(&[
            set("fortresses", spread(27, 4), &["fortress"]),
            structure("fortress", "fortress", json!("minecraft:nether_wastes")),
            set("outposts", outposts, &["fortress"]),
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(!sets.sets()[0].possible);
        let zone = sets.sets()[1].placement.exclusion_zone.unwrap();
        assert_eq!((zone.other_set, zone.chunk_count), (0, 10));
    }

    #[test]
    fn monster_spawn_overrides() {
        let with = |kind: &str, overrides: Value| {
            let (path, mut json) = structure("x", kind, json!([]));
            json["spawn_overrides"] = overrides;
            load(&[set("s", spread(32, 8), &["x"]), (path, json)])
        };
        let witches = json!({
            "creature": {"bounding_box": "full", "spawns": []},
            "monster": {"bounding_box": "piece", "spawns": []},
        });
        let sets = with("minecraft:swamp_hut", witches).unwrap_or_else(|e| panic!("{e}"));
        let hut = &sets.structures()[0];
        assert_eq!(hut.monster_spawns, Some(SpawnArea::Piece));
        // A hut's one piece, turned by the seed, at its chunk's corner.
        let space = hut.spawning_space(1, [2, -3]).unwrap();
        assert!(!space.height_known);
        assert_eq!((space.bounds.min[0], space.bounds.min[2]), (32, -48));
        let size = [0, 2].map(|i| space.bounds.max[i] - space.bounds.min[i] + 1);
        assert!(size == [7, 9] || size == [9, 7], "{size:?}");

        let full = json!({"monster": {"bounding_box": "full", "spawns": []}});
        let sets = with("minecraft:ocean_monument", full).unwrap();
        let space = sets.structures()[0].spawning_space(1, [0, 0]).unwrap();
        assert!(space.height_known);
        assert_eq!(space.bounds.min, [-29, 39, -29]);
        // Without a monster override, or with a box spyglass doesn't know, there's none.
        let sets = with("minecraft:desert_pyramid", json!({})).unwrap();
        assert_eq!(sets.structures()[0].monster_spawns, None);
        assert!(!sets.structures()[0].has_spawning_space());
        let piece = json!({"monster": {"bounding_box": "piece", "spawns": []}});
        let sets = with("minecraft:ocean_monument", piece).unwrap();
        assert!(!sets.structures()[0].has_spawning_space());

        let bad = json!({"monster": {"bounding_box": "half", "spawns": []}});
        let e = with("minecraft:swamp_hut", bad).unwrap_err();
        assert_eq!(e.path, "spawn_overrides.monster.bounding_box");
    }

    #[test]
    fn errors_name_the_resource_and_path() {
        let e = load(&[
            set("s", spread(2, 1), &["x"]),
            structure("x", "minecraft:castle", json!([])),
        ])
        .unwrap_err();
        assert_eq!(
            (e.resource.as_str(), e.path.as_str()),
            ("minecraft:x", "type")
        );
        assert!(matches!(*e.kind, LoadErrorKind::Unsupported { .. }));

        let e = load(&[set("s", spread(8, 8), &["x"])]).unwrap_err();
        assert!(matches!(*e.kind, LoadErrorKind::Invalid(_)), "{e}");

        let mut offset = spread(8, 1);
        offset["locate_offset"] = json!([0, 17, 0]);
        let e = load(&[set("s", offset, &["x"])]).unwrap_err();
        assert_eq!(e.path, "placement.locate_offset[1]");

        let e = load(&[
            set("s", spread(2, 1), &["x"]),
            structure(
                "x",
                "igloo",
                json!(["minecraft:plains", "minecraft:nowhere"]),
            ),
        ])
        .unwrap_err();
        assert_eq!(e.path, "biomes[1]");
    }

    #[test]
    fn tag_cycles_are_errors() {
        let e = load(&[
            set("s", spread(2, 1), &["x"]),
            structure("x", "igloo", json!("#a")),
            tag("a", json!(["#b"])),
            tag("b", json!(["#a"])),
        ])
        .unwrap_err();
        assert!(matches!(*e.kind, LoadErrorKind::Cycle(_)), "{e}");
    }
}
