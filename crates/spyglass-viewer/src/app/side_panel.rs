//! The panel beside the rail: its header, Find's Nearest, and exporting the view. Layers is
//! `layers_panel`'s, Find's searches `search_panel`'s, Places `markers_panel`'s, Area
//! `area_panel`'s and World `world_panel`'s.

use super::*;
use crate::style::{self, Section, Summary};

impl App {
    /// The open panel: its header, then its contents, scrolling.
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        let panel = self.settings.panel.open;
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(panel.name())
                .heading()
                .color(style::TEXT),
        );
        ui.add_space(4.0);
        if panel == Panel::Find {
            self.find_switch(ui);
            ui.add_space(4.0);
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Room on the right for the scroll bar, which floats over the contents.
                ui.set_max_width(ui.available_width() - SCROLL_BAR_ROOM);
                ui.add_space(4.0);
                match panel {
                    Panel::Layers => self.layers_tab(ui),
                    Panel::Find if self.settings.panel.nearest => self.locate_section(ui),
                    Panel::Find => self.search_section(ui),
                    Panel::Places => self.markers_tab(ui),
                    Panel::Area => self.area_tab(ui),
                    Panel::World => self.world_tab(ui),
                }
                ui.add_space(8.0);
            });
    }

    /// Find's three ways to find: the nearest of something, places in this seed that fit a
    /// query, and seeds that fit one.
    fn find_switch(&mut self, ui: &mut egui::Ui) {
        #[derive(Clone, Copy, PartialEq)]
        enum View {
            Nearest,
            InThisSeed,
            Seeds,
        }
        let current = match (self.settings.panel.nearest, self.settings.search.mode) {
            (true, _) => View::Nearest,
            (false, search::Mode::ThisSeed) => View::InThisSeed,
            (false, search::Mode::Seeds) => View::Seeds,
        };
        let choices = [
            (View::Nearest, "Nearest"),
            (View::InThisSeed, "In this seed"),
            (View::Seeds, "Seeds"),
        ];
        if let Some(picked) = style::segmented(ui, current, &choices) {
            self.settings.panel.nearest = picked == View::Nearest;
            match picked {
                View::Nearest => {}
                View::InThisSeed => self.settings.search.mode = search::Mode::ThisSeed,
                View::Seeds => self.settings.search.mode = search::Mode::Seeds,
            }
        }
    }

    /// What exporting the view now would draw.
    pub(super) fn export(&self) -> Option<Export> {
        let (world, shown) = (self.world?, self.shown.as_ref()?);
        let source = match &self.save {
            Some(report) => Source::Save(report.save.dir.clone()),
            None => Source::Seed {
                seed: shown.session.seed(),
                version: world.version().to_string(),
            },
        };
        let terrain = self.terrain_allowed();
        let area = visible_area(&self.settings.view, self.map_size)?;
        Some(Export {
            area,
            source,
            dimension: world.dimension_kind(),
            bundles: (self.settings.bundles != Settings::default().bundles)
                .then(|| self.bundles_dir()),
            structures: if self.structures_generate() {
                self.settings.structures.clone()
            } else {
                Vec::new()
            },
            features: self.settings.features.clone(),
            loot: self
                .selection
                .loot
                .as_ref()
                .map_or(String::new(), |q| q.argument().to_string()),
            highlight: self.settings.highlight.clone(),
            ties: self.settings.ties,
            slime_chunks: self.settings.slime_chunks && self.slime_allowed(),
            generated: self.settings.generated && self.generated_allowed(),
            inhabited: self.settings.inhabited,
            spawn: self.settings.spawn && self.spawn_allowed(),
            confirm: self.settings.confirm,
            relief: self.settings.relief && terrain,
            surface: self.settings.surface && terrain,
            veins: self.underground().veins,
            noise_caves: self.underground().noise_caves,
            carvers: self.underground().carvers,
            flowers: self.settings.flowers,
            flower: self
                .settings
                .flower
                .clone()
                .filter(|_| self.settings.flowers),
            pins: if self.settings.export_markers {
                self.export_pins(world.dimension_kind(), &area)
            } else {
                Vec::new()
            },
        })
    }

    /// The user's markers an image of `area` in `dimension` shows: those whose pin reaches it,
    /// and not done ones while done things are hidden.
    fn export_pins(&self, dimension: Dimension, area: &spyglass::MapArea) -> Vec<spyglass::Pin> {
        let Some(here) = self.here() else {
            return Vec::new();
        };
        let reach = i64::from(spyglass::MARKER_REACH);
        let inside = |[px, pz]: [i64; 2]| {
            (-reach..i64::from(area.size[0]) + reach).contains(&px)
                && (-reach..i64::from(area.size[1]) + reach).contains(&pz)
        };
        here.live_markers()
            .filter(|m| m.dimension == dimension.id() && (self.settings.show_done || !m.done))
            .map(|m| spyglass::Pin {
                position: [m.x, m.z],
                colour: m.colour,
            })
            .filter(|p| inside(area.pixel(p.position)))
            .collect()
    }

    /// Draws `export` with the library and writes it to `path`, in the background.
    pub(super) fn start_export(&mut self, ctx: &egui::Context, export: Export, path: PathBuf) {
        let (Some(shown), Some(world)) = (&self.shown, self.world) else {
            return;
        };
        let session = shown.session.clone();
        self.exporting = Some(Pending::spawn(ctx, move || {
            let layers = Layers {
                loot: if export.loot.is_empty() || export.area.scale > spyglass::MAX_FEATURE_SCALE {
                    None
                } else {
                    Some(
                        world
                            .item_query(&export.loot, None)
                            .map_err(|e| e.to_string())?,
                    )
                },
                biomes: true,
                ties: export.ties,
                highlight: export
                    .highlight
                    .iter()
                    .map(|b| world.biome_query(b))
                    .collect::<spyglass::Result<_>>()
                    .map_err(|e| e.to_string())?,
                structures: export
                    .structures
                    .iter()
                    .map(|s| world.structure_query(s))
                    .collect::<spyglass::Result<_>>()
                    .map_err(|e| e.to_string())?,
                features: if export.area.scale <= spyglass::MAX_FEATURE_SCALE {
                    export
                        .features
                        .iter()
                        .filter_map(|f| world.feature_query(f).ok())
                        .collect()
                } else {
                    Vec::new()
                },
                slime_chunks: export.slime_chunks && export.area.scale <= spyglass::MAX_SLIME_SCALE,
                generated: export.generated
                    && export.area.scale <= spyglass::MAX_SLIME_SCALE
                    && session.save().is_some(),
                inhabited: export.inhabited,
                spawn: export.spawn,
                confirm: export.confirm,
                relief: export.relief,
                surface: export.surface,
                veins: export.veins && export.area.scale <= MAX_UNDERGROUND_SCALE,
                noise_caves: export.noise_caves && export.area.scale <= MAX_UNDERGROUND_SCALE,
                carvers: export.carvers && export.area.scale <= MAX_UNDERGROUND_SCALE,
                flowers: export.flowers,
                flower: export.flower.clone(),
                pins: export.pins.clone(),
            };
            let image = session
                .render(&export.area, &layers)
                .map_err(|e| e.to_string())?;
            let file = std::fs::File::create(&path)
                .map_err(|e| format!("creating {}: {e}", path.display()))?;
            image
                .write_png(std::io::BufWriter::new(file))
                .map_err(|e| format!("writing {}: {e}", path.display()))?;
            Ok(path)
        }));
    }

    /// The last locate's answer: click a hit to go there. Locates start from the map's
    /// right-click menu.
    pub(super) fn locate_section(&mut self, ui: &mut egui::Ui) {
        if self.locating.is_some() {
            style::progress(ui, None, "Locating…", false);
            return;
        }
        let mut go = None;
        let mut close = false;
        match &self.found {
            Some(Ok(found)) => {
                let [x, y, z] = found.from;
                ui.label(style::strong(found.target.name()));
                ui.label(egui::RichText::new(format!("from {x} {y} {z}")).color(style::MUTED));
                ui.add_space(4.0);
                if found.nearest.is_empty() {
                    if let Some(answer) = found.hits.iter().find_map(|h| h.answer) {
                        ui.label(egui::RichText::new(answer).color(style::MUTED));
                    }
                    go = go.or(hit_table(ui, "locate hits", &found.hits));
                } else {
                    let count = |n: usize| Summary::new(format!("{n} found"));
                    let folded = &mut self.settings.folded;
                    let nearest = Section::new("locate.nearest", "Nearest")
                        .summary(count(found.nearest.len()));
                    if style::section(ui, folded, nearest, |_| {}) {
                        go = go.or(style::section_body(ui, |ui| {
                            hit_table(ui, "nearest hits", &found.nearest)
                        }));
                    }
                    let gives = Section::new("locate.gives", "/locate gives")
                        .summary(count(found.hits.len()));
                    if style::section(ui, folded, gives, |_| {}) {
                        go = go.or(style::section_body(ui, |ui| {
                            hit_table(ui, "locate hits", &found.hits)
                        }));
                    }
                }
                if let Some(note) = &found.note {
                    style::hint(ui, note);
                }
                ui.add_space(4.0);
                if ui.button("Clear").clicked() {
                    close = true;
                }
            }
            Some(Err(e)) => {
                ui.colored_label(style::ERROR, e);
            }
            None => {
                ui.label("Right-click the map to find the nearest structure, feature or biome from there.");
            }
        }
        if let Some([x, z]) = go {
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        }
        if close {
            self.found = None;
        }
    }

    /// A section of the side panel, folded as the settings keep it: whether it's open.
    pub(super) fn section(&mut self, ui: &mut egui::Ui, section: Section<'_>) -> bool {
        style::section(ui, &mut self.settings.folded, section, |_| {})
    }
}

/// A locate answer's hits as a table: where, how far, and whether certain. Returns the block
/// of the hit clicked, to go to.
fn hit_table(ui: &mut egui::Ui, id: &str, hits: &[locate::Hit]) -> Option<[i32; 2]> {
    let mut go = None;
    egui::Grid::new(id)
        .num_columns(3)
        .spacing([12.0, 4.0])
        .striped(true)
        .show(ui, |ui| {
            ui.label(style::label("Where"));
            ui.label(style::label("Away"));
            ui.label("");
            ui.end_row();
            for hit in hits {
                let y = hit.y.map_or("~".to_string(), |y| y.to_string());
                if ui
                    .selectable_label(false, style::mono(format!("{} {y} {}", hit.x, hit.z)))
                    .on_hover_text(&hit.what)
                    .clicked()
                {
                    go = Some([hit.x, hit.z]);
                }
                ui.label(style::mono(hit.blocks_away.to_string()));
                Certainty::found(hit.saved, hit.certain).show(ui);
                ui.end_row();
            }
        });
    go
}

/// The width kept clear at the panel's right for its scroll bar.
const SCROLL_BAR_ROOM: f32 = 10.0;
