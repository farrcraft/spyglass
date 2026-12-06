//! The Layers panel: what's drawn on the map, in six groups in the order the viewer design
//! gives (`docs/specs/viewer-design.md#layers`): Structures, Biomes, Terrain and caves,
//! Features and loot, Flowers, and Overlays. Rows are switches for layers and checkboxes for
//! picking structures; what each shows is behind its "i", and a layer that can't show here says
//! why in its row.

use super::*;
use crate::style::{self, Section, Summary};
use crate::zoom::{self, Row};

/// A group of the Layers panel's body.
type GroupBody = fn(&mut App, &mut egui::Ui);

/// Structure families listed before "Show all".
const FIRST_FAMILIES: usize = 8;
/// The fold the structure list keeps showing every family under (see `style::is_folded`):
/// folded, it shows the first [`FIRST_FAMILIES`].
const ALL_FAMILIES: &str = "layers.structures.all";

/// Why a terrain layer can't show: the surface under a ceiling is the ceiling.
const CEILING: &str = "Not under a ceiling";
/// Why a layer can't show outside the Overworld.
const OVERWORLD_ONLY: &str = "Overworld only";
/// Why a save's layer can't show with only a seed.
const OPEN_A_WORLD: &str = "Open a Minecraft world";

impl App {
    /// What's drawn on the map: Structures, open by default, then the other groups, folded
    /// until the user opens them.
    pub(super) fn layers_tab(&mut self, ui: &mut egui::Ui) {
        let mut clear = false;
        let chosen = !self.settings.structures.is_empty();
        let structures =
            Section::new("layers.structures", "Structures").summary(self.structures_summary());
        let open = style::section(ui, &mut self.settings.folded, structures, |ui| {
            clear = chosen
                && ui
                    .add(style::small_button("Clear", style::ButtonKind::Ghost))
                    .on_hover_text("Show no structures")
                    .clicked();
        });
        if clear {
            self.settings.structures.clear();
            self.select();
        }
        if open {
            style::section_body(ui, |ui| {
                self.structure_list(ui);
                ui.add_space(4.0);
                self.terrain_check(ui);
            });
        }

        let groups: [(&str, &str, GroupBody, Summary); 5] = [
            (
                "layers.biomes",
                "Biomes",
                Self::biomes_group,
                self.biomes_summary(),
            ),
            (
                "layers.terrain",
                "Terrain and caves",
                Self::terrain_group,
                self.terrain_summary(),
            ),
            (
                "layers.features",
                "Features and loot",
                Self::features_group,
                self.features_summary(),
            ),
            (
                "layers.flowers",
                "Flowers",
                Self::flowers_group,
                self.flowers_summary(),
            ),
            (
                "layers.overlays",
                "Overlays",
                Self::overlays_group,
                self.overlays_summary(),
            ),
        ];
        for (id, title, body, summary) in groups {
            let group = Section::new(id, title).summary(summary).folded_by_default();
            if self.section(ui, group) {
                style::section_body(ui, |ui| body(self, ui));
            }
        }
    }

    /// Check with terrain: the one setting, which the map, Find › Nearest and In this seed
    /// use, and a seed search starts from.
    fn terrain_check(&mut self, ui: &mut egui::Ui) {
        let why = format!(
            "Decides structure starts with the seed's terrain, as the game does. Off, most \
             surface structures are only likely. Find › Nearest and In this seed use it, and \
             seed searches start from it. Structure outlines are drawn when it's on, at 1:{} \
             or closer.",
            zoom::BOUNDS.0
        );
        style::toggle(ui, &mut self.settings.confirm, "Check with terrain", |ui| {
            style::info(ui, &why);
        });
    }

    /// What the folded Structures group says: how many families are on, and how many starts
    /// are in view.
    fn structures_summary(&self) -> Summary {
        let Some(world) = self.world else {
            return Summary::default();
        };
        if self.settings.structures.is_empty() {
            return Summary::new("Off");
        }
        let families: BTreeSet<String> = self
            .settings
            .structures
            .iter()
            .filter(|id| world.structure_generates(id))
            .map(|id| icons::family_name(id))
            .collect();
        let in_view: usize = self.in_view.values().sum();
        Summary::new(format!("{} on · {in_view} in view", families.len()))
    }

    /// The structures to mark: a filter and a checkable row per family, with its icon and how
    /// many are in view, opening to its kinds. The first few families and any with something
    /// chosen, then "Show all"; a filter shows every match.
    fn structure_list(&mut self, ui: &mut egui::Ui) {
        let Some(world) = self.world else {
            return;
        };
        if !self.structures_generate() {
            style::hint(ui, "Structures don't generate in this world.");
        }
        ui.add(
            style::text_box(&mut self.structure_filter)
                .hint_text("Filter structures")
                .desired_width(f32::INFINITY),
        );
        // One row per family, its kinds under it when opened.
        let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        // Only what can generate here: the sets are every dimension's.
        for id in world
            .structures()
            .filter(|id| world.structure_generates(id))
        {
            groups.entry(icons::family_name(id)).or_default().push(id);
        }
        let needle = self.structure_filter.to_lowercase();
        let all = !style::is_folded(&self.settings.folded, ALL_FAMILIES, true);
        let total = groups.len();
        let mut changed = false;
        for (index, (name, ids)) in groups.into_iter().enumerate() {
            // Past the first few, a family shows only while something in it is chosen.
            let chosen = ids
                .iter()
                .any(|id| self.settings.structures.iter().any(|s| s == id));
            if needle.is_empty() && !all && index >= FIRST_FAMILIES && !chosen {
                continue;
            }
            changed |= self.structure_family(ui, world, &name, ids, &needle);
        }
        if needle.is_empty() && total > FIRST_FAMILIES {
            let text = if all {
                "Show fewer".to_string()
            } else {
                format!("Show all {total}")
            };
            if ui
                .add(style::small_button(text, style::ButtonKind::Ghost))
                .clicked()
            {
                style::set_folded(&mut self.settings.folded, ALL_FAMILIES, true, all);
            }
        }
        if changed {
            self.select();
        }
    }

    /// One structure family's row in the list, `ids` its structures, and its kinds under it
    /// when opened or when `needle` (the filter, lower-case) matches only them. Hidden if
    /// nothing in it matches. Whether the structures chosen changed.
    fn structure_family(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        name: &str,
        mut ids: Vec<&str>,
        needle: &str,
    ) -> bool {
        let mut changed = false;
        let matches = |id: &str| {
            spyglass::display_name(id).to_lowercase().contains(needle) || id.contains(needle)
        };
        if !name.to_lowercase().contains(needle) && !ids.iter().any(|id| matches(id)) {
            return false;
        }
        ids.sort_unstable_by_key(|id| spyglass::display_name(id));
        let on = ids
            .iter()
            .filter(|id| self.settings.structures.iter().any(|s| s == **id))
            .count();
        let open = self.expanded.contains(name);
        let row = self.family_row(ui, world, name, &ids, on, open);
        if let Some(all) = row.set_all {
            self.settings
                .structures
                .retain(|s| !ids.contains(&s.as_str()));
            if all {
                self.settings
                    .structures
                    .extend(ids.iter().map(|id| id.to_string()));
            }
            self.settings.structures.sort();
            changed = true;
        }
        if row.toggle_open {
            if open {
                self.expanded.remove(name);
            } else {
                self.expanded.insert(name.to_string());
            }
        }
        if open || (!needle.is_empty() && !name.to_lowercase().contains(needle)) {
            ui.indent(name, |ui| {
                for id in ids.iter().filter(|id| open || matches(id)) {
                    changed |= self.kind_checkbox(ui, id);
                }
            });
        }
        changed
    }

    /// A structure family's own row: its checkbox (mixed when `on` of `ids` are chosen), icon
    /// and name, and on the right the disclosure that opens its kinds ("2 of 5 kinds") and how
    /// many start in view.
    fn family_row(
        &self,
        ui: &mut egui::Ui,
        world: &World,
        name: &str,
        ids: &[&str],
        on: usize,
        open: bool,
    ) -> FamilyRow {
        let mut all = on == ids.len();
        let mut flip = false;
        let mut toggle_open = false;
        ui.horizontal(|ui| {
            flip = ui
                .add(egui::Checkbox::new(&mut all, "").indeterminate(on > 0 && on < ids.len()))
                .changed();
            let set = world.structure_set(ids[0]).unwrap_or_default();
            let look = self
                .icons
                .chosen(&self.settings.icon_set)
                .structure(ids[0], set);
            let opacity = if on > 0 { 1.0 } else { 0.45 };
            map_icons::show(ui, look, set, 2, opacity);
            ui.label(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let seen: usize = ids.iter().filter_map(|id| self.in_view.get(*id)).sum();
                let count = if seen > 0 {
                    style::mono(seen.to_string()).color(style::MUTED)
                } else {
                    egui::RichText::new("")
                };
                ui.add_sized([COUNT_WIDTH, 18.0], egui::Label::new(count))
                    .on_hover_text("Starts in view");
                if ids.len() > 1 {
                    toggle_open = style::pill_button(ui, kinds_label(on, ids.len(), open))
                        .on_hover_text("Choose among its kinds")
                        .clicked();
                }
            });
        });
        FamilyRow {
            set_all: flip.then_some(all),
            toggle_open,
        }
    }

    /// One kind's checkbox under its open family. Whether the structures chosen changed.
    fn kind_checkbox(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let mut kind = self.settings.structures.iter().any(|s| s == id);
        let label = spyglass::display_name(id);
        if !ui.checkbox(&mut kind, label).changed() {
            return false;
        }
        if kind {
            self.settings.structures.push(id.to_string());
            self.settings.structures.sort();
        } else {
            self.settings.structures.retain(|s| s != id);
        }
        true
    }

    /// The Biomes group: the highlighted biomes, and tied cells.
    fn biomes_group(&mut self, ui: &mut egui::Ui) {
        self.highlight_chips(ui);
        style::toggle(ui, &mut self.settings.ties, "Show tied cells", |ui| {
            style::info(
                ui,
                "Where the biome the game gives depends on what it generated before, a checker \
                 of the biomes it may be.",
            );
        });
    }

    /// What the folded Biomes group says: how many biomes are highlighted, and tied cells.
    fn biomes_summary(&self) -> Summary {
        let mut parts = Vec::new();
        match self.settings.highlight.len() {
            0 => {}
            n => parts.push(format!("{n} highlighted")),
        }
        if self.settings.ties {
            parts.push("Tied cells".to_string());
        }
        if parts.is_empty() {
            return Summary::new("None highlighted");
        }
        Summary::new(parts.join(" · "))
    }

    /// The highlighted biomes as removable chips, and a menu to add one.
    fn highlight_chips(&mut self, ui: &mut egui::Ui) {
        let Some(world) = self.world else {
            return;
        };
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for id in &self.settings.highlight {
                let [r, g, b] = spyglass::biome_colour(id);
                egui::Frame::new()
                    .fill(style::SURFACE)
                    .corner_radius(style::ROUND)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 2,
                        top: 1,
                        bottom: 1,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (swatch, _) =
                            ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                        ui.painter()
                            .rect_filled(swatch, 2.0, Color32::from_rgb(r, g, b));
                        ui.label(spyglass::display_name(id)).on_hover_text(id);
                        if ui
                            .add(egui::Button::new("×").frame(false))
                            .on_hover_text("Stop highlighting it")
                            .clicked()
                        {
                            remove = Some(id.clone());
                        }
                    });
            }
            let mut biomes: Vec<&str> = world.biomes().iter().map(String::as_str).collect();
            biomes.sort_unstable();
            style::menu_button(
                ui,
                style::small_button("+ Highlight a biome", style::ButtonKind::Secondary),
                |ui| {
                    ui.add(
                        style::text_box(&mut self.biome_filter)
                            .hint_text("Filter biomes")
                            .desired_width(200.0),
                    )
                    .request_focus();
                    let needle = self.biome_filter.to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for id in biomes {
                                let name = spyglass::display_name(id);
                                if !name.to_lowercase().contains(&needle) && !id.contains(&needle) {
                                    continue;
                                }
                                let mut on = self.settings.highlight.iter().any(|h| h == id);
                                if style::menu_checkbox(ui, &mut on, name).changed() {
                                    if on {
                                        self.settings.highlight.push(id.to_string());
                                        self.settings.highlight.sort();
                                    } else {
                                        self.settings.highlight.retain(|h| h != id);
                                    }
                                }
                            }
                        });
                },
            );
        });
        if let Some(id) = remove {
            self.settings.highlight.retain(|h| *h != id);
        }
    }

    /// The Terrain and caves group: relief shading, ore veins, noise caves, carved caves and
    /// ravines, and biomes at the surface where biomes vary with height (not the End, where
    /// they're always drawn there). The height they're drawn at is the map's height slider.
    fn terrain_group(&mut self, ui: &mut egui::Ui) {
        let scale = self.settings.view.scale;
        let ceiling = (!self.terrain_allowed()).then_some(CEILING);
        zoom::layer(
            ui,
            &mut self.settings.relief,
            Row::new(
                "Relief shading",
                "Shades the map by terrain height, lit from the north-west. Slow to draw.",
            )
            .unavailable(ceiling),
            scale,
        );
        let veins_here = self.veins_allowed();
        zoom::layer(
            ui,
            &mut self.settings.veins,
            Row::new(
                "Ore veins",
                "Copper and iron veins at the map's height: bright where ore is, faint where \
                 filler is. Slow to draw.",
            )
            .limit(zoom::UNDERGROUND)
            .unavailable((!veins_here).then_some("Not in this dimension")),
            scale,
        );
        zoom::layer(
            ui,
            &mut self.settings.noise_caves,
            Row::new(
                "Noise caves",
                "Caves in the terrain itself at the map's height: air and fluid with ground \
                 above. Slow to draw.",
            )
            .limit(zoom::UNDERGROUND),
            scale,
        );
        zoom::layer(
            ui,
            &mut self.settings.carvers,
            Row::new(
                "Carved caves and ravines",
                "The caves and ravines cut into the terrain at the map's height: caves in \
                 yellow, ravines in magenta. Slow to draw.",
            )
            .limit(zoom::UNDERGROUND),
            scale,
        );
        if self.surface_choosable() {
            zoom::layer(
                ui,
                &mut self.settings.surface,
                Row::new(
                    "Biomes at the surface",
                    "Draws each column's biome at its terrain height instead of at the map's \
                     height. Slow to draw: the biomes at the map's height show until it's done.",
                )
                .unavailable(ceiling),
                scale,
            );
        }
    }

    /// Whether Biomes at the surface is a choice here: not where biomes are the same at every
    /// height, which are always drawn at the surface (see `App::surface_biomes`).
    fn surface_choosable(&self) -> bool {
        self.world.is_none_or(World::biomes_vary_with_height)
    }

    /// What the folded Terrain and caves group says: what's on, by name while it's one or two,
    /// and how far to zoom in when the caves are paused.
    fn terrain_summary(&self) -> Summary {
        let terrain = self.terrain_allowed();
        let underground = self.underground();
        let names: Vec<&str> = [
            (self.settings.relief && terrain, "Relief"),
            (underground.veins, "Ore veins"),
            (underground.noise_caves, "Noise caves"),
            (underground.carvers, "Carved caves"),
            (
                self.settings.surface && terrain && self.surface_choosable(),
                "Surface biomes",
            ),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        let mut text = match names.len() {
            0 => return Summary::new("Off"),
            1 | 2 => names.join(", "),
            n => format!("{n} on"),
        };
        if underground.any() && !zoom::UNDERGROUND.shows(self.settings.view.scale) {
            text = format!("{text} · {}", zoom::UNDERGROUND.pill());
        }
        Summary::new(text)
    }

    /// The Features and loot group: the five feature kinds, containers, and rings around those
    /// holding an item.
    fn features_group(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let scale = self.settings.view.scale;
        for (name, placed) in icons::FEATURE_KINDS {
            let mut on = placed
                .iter()
                .all(|p| self.settings.features.iter().any(|f| f == p));
            let info = format!(
                "Where {} are, up close: certain ones filled, likely ones outlined. Slow to \
                 draw: each chunk is placed.",
                name.to_lowercase()
            );
            let row = Row::new(name, &info).limit(zoom::FEATURES);
            if zoom::layer(ui, &mut on, row, scale).changed() {
                self.settings
                    .features
                    .retain(|f| !placed.contains(&f.as_str()));
                if on {
                    self.settings
                        .features
                        .extend(placed.iter().map(|p| p.to_string()));
                }
                changed = true;
            }
        }
        let containers = Row::new(
            "Containers",
            "Every chest, barrel and other loot container structures and dungeons place. Click \
             one on the map for its contents. Slow to draw: each chunk is placed.",
        )
        .limit(zoom::LOOT);
        changed |= zoom::layer(ui, &mut self.settings.containers, containers, scale).changed();
        changed |= self.loot_ring(ui);
        if changed {
            self.select();
        }
        if let Some(error) = &self.selection.loot_error {
            ui.colored_label(style::ERROR, error);
        }
    }

    /// Ring those holding: an item id, whose containers get a gold ring. Whether it changed.
    fn loot_ring(&mut self, ui: &mut egui::Ui) -> bool {
        let near = zoom::LOOT.shows(self.settings.view.scale);
        let far = format!("{} to see them.", zoom::LOOT.hint());
        let mut changed = false;
        style::enabled_or(ui, (!near).then_some(far.as_str()), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(style::SMALL_HEIGHT);
                ui.label("Ring those holding");
                style::info(
                    ui,
                    "An item id, or an item #tag: containers that certainly hold it get a full \
                     gold ring, those that might a thin one.",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let edit = ui.add(
                        style::small_text_box(&mut self.settings.loot)
                            .hint_text("minecraft:diamond")
                            .desired_width(140.0),
                    );
                    changed =
                        edit.lost_focus() || (edit.changed() && self.settings.loot.is_empty());
                });
            })
            .response
        });
        changed
    }

    /// What the folded Features and loot group says: how many are on, and whether they're
    /// paused.
    fn features_summary(&self) -> Summary {
        let kinds = icons::FEATURE_KINDS
            .iter()
            .filter(|(_, placed)| {
                placed
                    .iter()
                    .all(|p| self.settings.features.iter().any(|f| f == p))
            })
            .count();
        let on = kinds
            + usize::from(self.settings.containers)
            + usize::from(!self.settings.loot.trim().is_empty());
        let scale = self.settings.view.scale;
        let paused = if zoom::FEATURES.shows(scale) { 0 } else { on };
        Summary::new(zoom::summary(on, paused, zoom::FEATURES))
    }

    /// The Flowers group: what bone meal grows at each block at the map's height, the key of
    /// those in view (click one to show only it), and the heights where the one shown covers
    /// most of the view.
    fn flowers_group(&mut self, ui: &mut egui::Ui) {
        style::toggle(ui, &mut self.settings.flowers, "Bone meal flowers", |ui| {
            style::info(
                ui,
                "The flower bone meal grows on grass at each block, at the map's height (the \
                 flower's own block, one above the grass): opaque where it's certain, fainter as \
                 it's less likely, dimmed where none grows. Hover the map for the answer at a \
                 block.",
            );
        });
        if !self.settings.flowers {
            return;
        }
        if let Some(error) = &self.flower_error {
            ui.colored_label(style::ERROR, error);
        }
        let mut toggle = None;
        ui.add_space(2.0);
        if let Some(flower) = &self.settings.flower
            && !self.flowers_in_view.iter().any(|f| f.flower == *flower)
            && flower_row(ui, flower, true, "not in view").clicked()
        {
            toggle = Some(flower.clone());
        }
        let pixels = self.flowers_in_view_pixels.max(1);
        for count in self.flowers_in_view.iter().take(KEY_ROWS) {
            let selected = self.settings.flower.as_ref() == Some(&count.flower);
            let note = if count.certain > 0 {
                format!(
                    "{} certain · up to {}",
                    percent(count.certain, pixels),
                    percent(count.possible, pixels)
                )
            } else {
                format!("up to {}", percent(count.possible, pixels))
            };
            if flower_row(ui, &count.flower, selected, &note)
                .on_hover_text(
                    "The share of the view it's certain to grow in, and the most it could grow \
                     in. Click to show only it.",
                )
                .clicked()
            {
                toggle = Some(count.flower.clone());
            }
        }
        if let Some(flower) = toggle {
            self.settings.flower = if self.settings.flower.as_ref() == Some(&flower) {
                None
            } else {
                Some(flower)
            };
            self.best_heights = None;
        }
        ui.add_space(4.0);
        self.best_height(ui);
    }

    /// What the folded Flowers group says.
    fn flowers_summary(&self) -> Summary {
        Summary::new(match (&self.settings.flowers, &self.settings.flower) {
            (false, _) => "Off".to_string(),
            (true, Some(flower)) => spyglass::display_name(flower),
            (true, None) => "On".to_string(),
        })
    }

    /// Best height: the heights where the flower shown covers most of the view, worked out in
    /// the background over the view at a coarser scale. Clicking a height moves the map to it.
    fn best_height(&mut self, ui: &mut egui::Ui) {
        let flower = self.settings.flower.clone();
        let running = self.flower_heights.is_some();
        ui.horizontal(|ui| {
            let why = if flower.is_none() {
                Some("Click a flower above to show only it.")
            } else if running {
                Some("Working out the heights…")
            } else {
                None
            };
            if style::add_or(
                ui,
                why,
                style::button("Best height", style::ButtonKind::Primary),
            )
            .clicked()
                && let Some(flower) = &flower
            {
                self.start_best_height(ui.ctx(), flower.clone());
            }
            let over = match &self.best_heights {
                Some(Ok(best)) if Some(&best.flower) == flower.as_ref() => best.over.clone(),
                _ => String::new(),
            };
            style::info(
                ui,
                &format!(
                    "The heights where this flower covers most of the view: certain first, \
                     then possible. {over}"
                ),
            );
        });
        let Some(flower) = flower else {
            return;
        };
        if running && style::progress(ui, None, "Working out the heights…", true) {
            self.stop_best_height();
        }
        let mut go = None;
        match &self.best_heights {
            Some(Ok(best)) if best.flower == flower => {
                let rows = best.best();
                if rows.is_empty() {
                    ui.label(
                        egui::RichText::new("It doesn't grow anywhere in view, at any height.")
                            .color(style::MUTED),
                    );
                } else {
                    egui::Grid::new("best heights")
                        .num_columns(3)
                        .striped(true)
                        .show(ui, |ui| {
                            for share in rows {
                                let percent = |n: u64| percent(n, share.pixels);
                                if ui
                                    .selectable_label(
                                        self.settings.view.y == share.y,
                                        style::mono(format!("y {}", share.y)),
                                    )
                                    .on_hover_text("Show the map at this height")
                                    .clicked()
                                {
                                    go = Some(share.y);
                                }
                                ui.label(format!("{} certain", percent(share.certain)));
                                ui.label(
                                    egui::RichText::new(format!(
                                        "up to {}",
                                        percent(share.possible)
                                    ))
                                    .color(style::MUTED),
                                );
                                ui.end_row();
                            }
                        });
                }
            }
            Some(Err(e)) => {
                ui.colored_label(style::ERROR, e);
            }
            _ => {}
        }
        if let Some(y) = go {
            self.settings.view.y = y;
        }
    }

    /// Starts working out `flower`'s best heights over the view, every
    /// [`BEST_HEIGHT_STEP`] blocks through the level.
    fn start_best_height(&mut self, ctx: &egui::Context, flower: String) {
        let (Some(shown), Some(world)) = (&self.shown, self.world) else {
            return;
        };
        let Some(view) = visible_area(&self.settings.view, self.map_size) else {
            return;
        };
        let area = coarser(view, BEST_HEIGHT_PIXELS);
        let over = format!(
            "Over the {} × {} blocks in view, every {BEST_HEIGHT_STEP} blocks of height.",
            u64::from(view.size[0]) * u64::from(view.scale),
            u64::from(view.size[1]) * u64::from(view.scale),
        );
        let [min_y, height] = world.level();
        let range = [min_y, min_y + height - 1];
        let session = shown.session.clone();
        self.stop_best_height();
        let stop = Stop::new();
        let stopping = stop.clone();
        let pending = Pending::spawn(ctx, move || {
            let shares = session
                .stopping(&stopping)
                .flower_heights(&area, &flower, range, BEST_HEIGHT_STEP)
                .map_err(|e| e.to_string())?;
            Ok(BestHeights {
                flower,
                over,
                shares,
            })
        });
        self.flower_heights = Some((stop, pending));
    }

    /// Stops working out best height. The heights last worked out stay.
    fn stop_best_height(&mut self) {
        if let Some((stop, _)) = self.flower_heights.take() {
            stop.stop();
        }
    }

    /// The Overlays group: the world spawn, slime chunks, a Minecraft world's generated chunks,
    /// and Done.
    fn overlays_group(&mut self, ui: &mut egui::Ui) {
        let scale = self.settings.view.scale;
        let overworld_only = |allowed: bool| (!allowed).then_some(OVERWORLD_ONLY);
        let (spawn_here, slime_here) = (self.spawn_allowed(), self.slime_allowed());
        zoom::layer(
            ui,
            &mut self.settings.spawn,
            Row::new("World spawn", "Where the game's spawn search starts.")
                .unavailable(overworld_only(spawn_here)),
            scale,
        );
        zoom::layer(
            ui,
            &mut self.settings.slime_chunks,
            Row::new(
                "Slime chunks",
                "The chunks slimes spawn in below y 40, as squares.",
            )
            .limit(zoom::SLIME_CHUNKS)
            .unavailable(overworld_only(slime_here)),
            scale,
        );
        let generated_here = self.generated_allowed();
        let open_a_world = (!generated_here).then_some(OPEN_A_WORLD);
        zoom::layer(
            ui,
            &mut self.settings.generated,
            Row::new(
                "Generated chunks",
                "The chunks your world has generated: magenta, fainter where generated partway, \
                 amber where an older version generated them.",
            )
            .limit(zoom::GENERATED)
            .unavailable(open_a_world),
            scale,
        );
        ui.indent("inhabited", |ui| {
            let unavailable = if !generated_here {
                Some(OPEN_A_WORLD)
            } else if !self.settings.generated {
                Some("Turn on generated chunks")
            } else {
                None
            };
            zoom::layer(
                ui,
                &mut self.settings.inhabited,
                Row::new(
                    "By time played",
                    "Shades each generated chunk by the time players spent near it: faint \
                     where they passed through, strong where they lived.",
                )
                .limit(zoom::GENERATED)
                .unavailable(unavailable),
                scale,
            );
        });
        zoom::layer(
            ui,
            &mut self.settings.show_done,
            Row::new(
                "Done",
                "Structures, pins and markers you've marked done, dimmed. Off, they're hidden.",
            ),
            scale,
        );
    }

    /// What the folded Overlays group says: how many are on, and whether slime or generated
    /// chunks are paused.
    fn overlays_summary(&self) -> Summary {
        let scale = self.settings.view.scale;
        let slime = self.settings.slime_chunks && self.slime_allowed();
        let generated = self.settings.generated && self.generated_allowed();
        let on = [
            self.settings.spawn && self.spawn_allowed(),
            slime,
            generated,
            self.settings.show_done,
        ];
        let paused = [
            slime && !zoom::SLIME_CHUNKS.shows(scale),
            generated && !zoom::GENERATED.shows(scale),
        ];
        let count = |flags: &[bool]| flags.iter().filter(|&&f| f).count();
        Summary::new(zoom::summary(
            count(&on),
            count(&paused),
            zoom::SLIME_CHUNKS,
        ))
    }
}

/// What a click on a structure family's row asked for.
struct FamilyRow {
    /// Choose every structure in the family (`true`) or none, when its checkbox was clicked.
    set_all: Option<bool>,
    /// Open or close its list of kinds.
    toggle_open: bool,
}

/// The width kept for a family's count in view, so the kinds disclosures line up.
const COUNT_WIDTH: f32 = 28.0;

/// A family's kinds disclosure: "Hide" while open, "2 of 5 kinds" with some chosen, else
/// "5 kinds".
fn kinds_label(on: usize, kinds: usize, open: bool) -> String {
    if open {
        "Hide".to_string()
    } else if on > 0 && on < kinds {
        format!("{on} of {kinds} kinds")
    } else {
        format!("{kinds} kinds")
    }
}

/// The most flowers the key lists.
const KEY_ROWS: usize = 12;
/// The most pixels a side Best height samples the view at: it coarsens the scale until the
/// view fits.
const BEST_HEIGHT_PIXELS: u32 = 128;
/// Blocks between the heights Best height tries.
const BEST_HEIGHT_STEP: u32 = 2;
/// The heights Best height lists.
const BEST_HEIGHT_ROWS: usize = 6;

/// Best height's answer for a flower.
pub(super) struct BestHeights {
    /// The flower, by block id.
    pub flower: String,
    /// What it was worked out over, for the panel.
    pub over: String,
    /// Each height's share, lowest first.
    pub shares: Vec<spyglass::FlowerShare>,
}

impl BestHeights {
    /// The heights to list: where the flower is certain in the most pixels, then where it can
    /// grow in the most, then the lowest; only heights where it can grow.
    pub fn best(&self) -> Vec<spyglass::FlowerShare> {
        let mut best: Vec<spyglass::FlowerShare> = self
            .shares
            .iter()
            .copied()
            .filter(|s| s.possible > 0)
            .collect();
        best.sort_by_key(|s| (std::cmp::Reverse((s.certain, s.possible)), s.y));
        best.truncate(BEST_HEIGHT_ROWS);
        best
    }
}

/// `area` at a coarser scale, covering the same blocks, until neither side is over `pixels`
/// (or the scale is [`spyglass::MAX_SCALE`]). Its corner moves back to a multiple of the new
/// scale, as a map area's must.
fn coarser(area: spyglass::MapArea, pixels: u32) -> spyglass::MapArea {
    let mut out = area;
    while (out.size[0] > pixels || out.size[1] > pixels) && out.scale < spyglass::MAX_SCALE {
        let scale = out.scale * 2;
        let step = i64::from(scale);
        for d in 0..2 {
            let min = i64::from(area.min[d]);
            let end = min + i64::from(area.size[d]) * i64::from(area.scale);
            let start = min.div_euclid(step) * step;
            out.min[d] = i32::try_from(start).expect("within the area's blocks");
            out.size[d] = u32::try_from((end - start + step - 1) / step).expect("fewer pixels");
        }
        out.scale = scale;
    }
    out
}

/// `part` of `whole` as a percentage, with a decimal below 10% so a small field doesn't read
/// as none: `0%` only for none, `<0.1%` for a sliver.
fn percent(part: u64, whole: u64) -> String {
    if part == 0 {
        return "0%".to_string();
    }
    let share = 100.0 * part as f64 / whole.max(1) as f64;
    if share < 0.1 {
        "<0.1%".to_string()
    } else if share < 10.0 {
        format!("{share:.1}%")
    } else {
        format!("{share:.0}%")
    }
}

/// A row of the flower key: its swatch, its name and `note`, selected if it's the flower shown.
fn flower_row(ui: &mut egui::Ui, flower: &str, selected: bool, note: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let [r, g, b] = spyglass::flower_colour(flower);
        let (swatch, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
        ui.painter()
            .rect_filled(swatch, 2.0, Color32::from_rgb(r, g, b));
        let response = ui
            .selectable_label(selected, spyglass::display_name(flower))
            .on_hover_text(flower);
        ui.label(egui::RichText::new(note).color(style::MUTED));
        response
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_best_height_keeps_the_heights_worked_out_before() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        app.best_heights = Some(Ok(BestHeights {
            flower: "minecraft:poppy".to_string(),
            over: "before".to_string(),
            shares: Vec::new(),
        }));
        let stop = Stop::new();
        let stopping = stop.clone();
        let pending = Pending::spawn(&ctx, move || {
            while !stopping.is_stopped() {
                thread::yield_now();
            }
            Err("stopped".to_string())
        });
        app.flower_heights = Some((stop.clone(), pending));
        app.stop_best_height();
        assert!(stop.is_stopped());
        assert!(app.flower_heights.is_none());
        app.poll_tasks(&ctx);
        let kept = app.best_heights.as_ref().and_then(|b| b.as_ref().ok());
        assert_eq!(kept.map(|b| b.over.as_str()), Some("before"));
    }

    #[test]
    fn a_family_says_how_many_of_its_kinds_are_chosen() {
        assert_eq!(kinds_label(0, 5, false), "5 kinds");
        assert_eq!(kinds_label(2, 5, false), "2 of 5 kinds");
        assert_eq!(kinds_label(5, 5, false), "5 kinds");
        assert_eq!(kinds_label(2, 5, true), "Hide");
    }

    #[test]
    fn small_shares_keep_a_decimal() {
        assert_eq!(percent(0, 100), "0%");
        assert_eq!(percent(1, 10_000), "<0.1%");
        assert_eq!(percent(25, 1_000), "2.5%");
        assert_eq!(percent(1, 3), "33%");
        assert_eq!(percent(5, 5), "100%");
    }

    #[test]
    fn best_height_samples_the_same_blocks_coarser() {
        let view = spyglass::MapArea::centred_on([100, -40], [1000, 300], 2, 64).unwrap();
        let area = coarser(view, BEST_HEIGHT_PIXELS);
        assert_eq!(area.scale, 16);
        assert!(area.size[0] <= BEST_HEIGHT_PIXELS && area.size[1] <= BEST_HEIGHT_PIXELS);
        area.check().unwrap();
        // It covers every block the view does.
        let end = |a: &spyglass::MapArea, d: usize| {
            i64::from(a.min[d]) + i64::from(a.size[d]) * i64::from(a.scale)
        };
        for d in 0..2 {
            assert!(area.min[d] <= view.min[d] && end(&area, d) >= end(&view, d));
        }
    }
}
