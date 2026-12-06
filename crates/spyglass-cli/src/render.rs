//! `spyglass render`: a map image of a seed or world save (`docs/specs/render.md`).

use std::fs::File;
use std::io::BufWriter;

use anyhow::{Context, Result};
use spyglass::{Layers, MapArea, SaveLocation};

use crate::args::{Centre, Render};
use crate::json::{self, Xz};
use crate::{Origin, Out};

pub fn run(args: &Render) -> Result<()> {
    // Centred on the player: by default with --world, or when asked for.
    let player = match args.centre {
        Some(Centre::Player) => true,
        Some(Centre::At(_)) => false,
        None => args.min.is_none() && args.common.world.is_some(),
    };
    if args.generated && args.common.world.is_none() {
        anyhow::bail!("--generated shows a save's chunks: give --world");
    }
    let (world, seed, report) = crate::load(&args.common, player)?;
    let session = crate::session(&world, seed, report.as_ref())?;
    let out = Out {
        session: &session,
        json: args.common.json,
        report: report.as_ref(),
    };
    let area = match args.min {
        Some(min) => {
            let area = MapArea {
                min,
                size: args.size,
                scale: args.scale,
                y: args.y,
            };
            area.check()?;
            area
        }
        None => MapArea::centred_on(out.centre(args.centre)?, args.size, args.scale, args.y)?,
    };
    let layers = Layers {
        biomes: !args.no_biomes,
        ties: args.ties,
        highlight: args
            .highlight
            .iter()
            .map(|b| world.biome_query(b))
            .collect::<spyglass::Result<_>>()?,
        structures: args
            .structures
            .iter()
            .map(|s| world.structure_query(s))
            .collect::<spyglass::Result<_>>()?,
        features: args
            .features
            .iter()
            .map(|f| world.feature_query(f))
            .collect::<spyglass::Result<_>>()?,
        loot: args
            .loot
            .as_deref()
            .map(|item| world.item_query(item, None))
            .transpose()?,
        slime_chunks: args.slime,
        generated: args.generated,
        inhabited: args.inhabited,
        spawn: args.spawn,
        confirm: args.confirm,
        relief: args.relief,
        surface: args.surface,
        veins: args.veins,
        noise_caves: args.caves,
        carvers: args.carvers,
        flowers: args.flowers || args.flower.is_some(),
        flower: args.flower.as_deref().map(full_id),
        pins: args.pins.clone(),
    };
    let features = session.map_features(&area, &layers)?;
    let image = session.render_with(&area, &layers, &features)?;
    let path = &args.output;
    let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    image
        .write_png(BufWriter::new(file))
        .with_context(|| format!("writing {}", path.display()))?;

    if out.json {
        let structures = features
            .structures
            .iter()
            .map(|s| json::StructureMark {
                position: Xz {
                    x: s.position[0],
                    z: s.position[2],
                },
                chunk: s.chunk,
                set: &s.set,
                structures: &s.structures,
                certain: s.certain,
                source: if s.from_save { "save" } else { "seed" },
            })
            .collect();
        return out.print(
            "render",
            json::RenderAnswer {
                output: json::path(path),
                area: json::Area {
                    min: area.min,
                    size: area.size,
                    scale: area.scale,
                    y: area.y,
                },
                layers: json::RenderLayers {
                    biomes: layers.biomes,
                    ties: layers.ties,
                    highlight: &args.highlight,
                    structures: &args.structures,
                    features: &args.features,
                    loot: args.loot.as_deref(),
                    slime_chunks: layers.slime_chunks,
                    generated: layers.generated,
                    inhabited: layers.inhabited,
                    spawn: layers.spawn,
                    confirm: layers.confirm,
                    relief: layers.relief,
                    surface: layers.surface_biomes(&world),
                    veins: layers.veins,
                    noise_caves: layers.noise_caves,
                    carvers: layers.carvers,
                    flowers: layers.flowers,
                    flower: layers.flower.as_deref(),
                },
                structures,
                features: features
                    .features
                    .iter()
                    .map(|f| json::FeatureHit::new(f, None))
                    .collect(),
                containers: features
                    .containers
                    .iter()
                    .map(|c| json::Container::new(c, None))
                    .collect(),
                slime_chunks: features.slime_chunks.clone(),
                generated: features
                    .generated
                    .iter()
                    .map(json::GeneratedChunk::new)
                    .collect(),
                spawn: features.spawn.map(|s| json::SpawnAnswer::new(&s)),
                pins: features.pins.iter().map(json::PinMark::new).collect(),
            },
        );
    }
    let [w, h] = area.size;
    let blocks_per_pixel = i64::from(area.scale);
    let [x0, z0] = area.min.map(i64::from);
    let (x1, z1) = (
        x0 + i64::from(w) * blocks_per_pixel - 1,
        z0 + i64::from(h) * blocks_per_pixel - 1,
    );
    let biomes = match (layers.biomes, layers.surface_biomes(&world)) {
        (false, _) => String::new(),
        (true, true) => ", biomes at the surface".to_string(),
        (true, false) => format!(", biomes at y {}", area.y),
    };
    out!(
        "wrote {}: {w} × {h} pixels, {} blocks per pixel, x {x0} to {x1}, z {z0} to {z1}\
         {biomes}{}",
        path.display(),
        area.scale,
        out.context(None),
    );
    if !layers.pins.is_empty() {
        out!(
            "  {} of {} pins in view",
            features.pins.len(),
            layers.pins.len()
        );
    }
    if layers.spawn || !layers.structures.is_empty() || layers.slime_chunks {
        let certain = features.structures.iter().filter(|s| s.certain).count();
        out!(
            "  {} structures ({certain} certain, {} candidates), {} slime chunks, spawn {}",
            features.structures.len(),
            features.structures.len() - certain,
            features.slime_chunks.len(),
            if features.spawn.is_some() {
                "shown"
            } else {
                "not in view"
            },
        );
    }
    if layers.generated {
        let count = |keep: fn(&spyglass::GeneratedChunk) -> bool| {
            features.generated.iter().filter(|c| keep(c)).count()
        };
        out!(
            "  {} generated chunks ({} finished, {} partway, {} by an older version, {} unreadable)",
            features.generated.len(),
            count(|c| c.readable && c.full),
            count(|c| c.readable && !c.full),
            count(|c| c.older),
            count(|c| !c.readable),
        );
    }
    if !layers.features.is_empty() {
        let certain = features.features.iter().filter(|f| f.certain).count();
        out!(
            "  {} features ({certain} certain, {} likely candidates)",
            features.features.len(),
            features.features.len() - certain,
        );
    }
    if let Some(item) = &args.loot {
        let certain = features
            .containers
            .iter()
            .filter(|c| c.contents_certain())
            .count();
        out!(
            "  {} containers with {item} ({certain} certain, {} candidates)",
            features.containers.len(),
            features.containers.len() - certain,
        );
    }
    out.warn();
    Ok(())
}

impl Out<'_> {
    /// Resolves `--centre`, or its default: the player, or else the spawn, of `--world`'s save
    /// when in the map's dimension; otherwise 0, 0.
    fn centre(&self, centre: Option<Centre>) -> Result<[i32; 2]> {
        let xz = |[x, _, z]: [i32; 3]| [x, z];
        match centre {
            Some(Centre::At(at)) => Ok(at),
            Some(Centre::Player) => Ok(xz(self.origin(Origin::Player)?)),
            None => {
                let save = self.report.map(|r| &r.save);
                let here = self.session.world().dimension_kind();
                let in_view = |l: &&SaveLocation| l.dimension_kind() == Some(here);
                let place = save.and_then(|s| {
                    s.player
                        .as_ref()
                        .filter(in_view)
                        .or(s.spawn.as_ref().filter(in_view))
                });
                Ok(place.map_or([0, 0], |l| xz(l.block())))
            }
        }
    }
}

/// An id with `minecraft:` added if it has no namespace.
fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}
