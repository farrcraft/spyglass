//! The user's own data on screen (`docs/specs/user-data.md`): the Places panel, the marker
//! editor, the worlds menu, sharing a view as text, and importing and exporting the data file.
//! Also keeping the data in step with the world shown.

use super::map::portal_layer::PortalRef;
use super::*;
use crate::icons::Tool;
use crate::share::{Flags, SharedView};
use crate::style::{self, Section, Summary};
use crate::userdata::{COLOURS, Kind, MarkerKind, Place, WorldData, WorldKey};

/// What the map's context menu was opened on, besides a block.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum MenuTarget {
    /// One of the user's markers, by id.
    Marker(String),
    /// Something that can be marked done.
    Place(Place),
}

impl App {
    /// The world shown, as the user data keys it.
    fn shown_key(&self) -> Option<WorldKey> {
        let shown = self.shown.as_ref()?;
        Some(WorldKey {
            seed: shown.session.seed(),
            save: self.save.as_ref().map(|r| r.save.name.clone()),
        })
    }

    /// The user data of the world shown.
    pub(super) fn here(&self) -> Option<&WorldData> {
        self.store.data.world(self.world_key.as_ref()?)
    }

    /// The user data of the world shown, to change; the change is written soon.
    pub(super) fn here_mut(&mut self) -> Option<&mut WorldData> {
        let key = self.world_key.clone()?;
        self.store.changed();
        Some(self.store.data.world_entry(&key))
    }

    /// Notes that the world shown was opened now: keeps the views of the world before it, if
    /// this is another, and the version it's shown in.
    pub(super) fn remember_world(&mut self) {
        let Some(key) = self.shown_key() else {
            return;
        };
        if self.world_key.as_ref() != Some(&key) {
            self.keep_views();
        }
        let version = self.world.map(|w| w.version().to_string());
        let dir = self.save.as_ref().map(|r| r.save.dir.clone());
        let world = self.store.data.world_entry(&key);
        world.touch(version.as_deref());
        if let Some(dir) = dir {
            world.set_save_dir(&dir);
        }
        self.world_key = Some(key);
        self.store.changed();
    }

    /// Keeps the views of the world shown in its user data, to go back to.
    pub(super) fn keep_views(&mut self) {
        let mut views = self.settings.views.clone();
        views.insert(self.settings.dimension.clone(), self.settings.view);
        let dimension = self.settings.dimension.clone();
        let Some(world) = self
            .world_key
            .as_ref()
            .and_then(|k| self.store.data.world_mut(k))
        else {
            return;
        };
        if world.views != views || world.dimension != dimension {
            world.views = views;
            world.dimension = dimension;
            self.store.changed();
        }
    }

    /// Shows `seed` in `version` (else the version shown), in `dimension` with `view`.
    fn show(
        &mut self,
        ctx: &egui::Context,
        seed: i64,
        version: Option<&str>,
        dimension: Dimension,
        view: View,
        views: BTreeMap<String, View>,
    ) {
        self.keep_views();
        self.settings.seed = seed.to_string();
        self.save = None;
        self.settings.dimension = dimension.id().to_string();
        self.settings.view = view.sanitized();
        self.settings.views = views;
        self.found = None;
        self.menu_block = None;
        let wanted = version.and_then(|v| {
            self.bundles
                .as_ref()
                .ok()?
                .iter()
                .find(|b| b.version == v)
                .cloned()
        });
        let bundle = match (wanted, version) {
            (Some(bundle), _) => Some(bundle),
            (None, Some(v)) => {
                let here = self.current_bundle();
                let toast = toast::Toast::info(format!(
                    "There's no game version {v} here; showing it in {}.",
                    here.as_ref().map_or("no version", |b| b.version.as_str())
                ));
                self.toast(ctx, toast);
                here
            }
            (None, None) => self.current_bundle(),
        };
        self.world = None;
        self.shown = None;
        if let Some(bundle) = bundle {
            self.open(ctx, &bundle);
        }
    }

    /// Opens a world from the user data: its seed, or its save, where it was last left.
    pub(super) fn open_world_entry(&mut self, ctx: &egui::Context, key: &WorldKey) {
        let Some(world) = self.store.data.world(key).cloned() else {
            return;
        };
        if let Some(name) = &key.save {
            match world.save_dir.as_deref().map(PathBuf::from) {
                Some(dir) if dir.join("level.dat").is_file() => {
                    self.keep_views();
                    self.open_save(ctx, dir);
                }
                _ => {
                    let toast = toast::Toast::failure(format!(
                        "The save {name} isn't where it was; open it with Open save…."
                    ));
                    let toast = match world.save_dir.as_deref() {
                        Some(dir) => toast.with_details(format!("It was at {dir}.")),
                        None => toast,
                    };
                    self.toast(ctx, toast);
                }
            }
            return;
        }
        let dimension = Dimension::from_id(&world.dimension).unwrap_or(Dimension::Overworld);
        let mut views = world.views.clone();
        let view = views.remove(dimension.id()).unwrap_or_default();
        self.show(
            ctx,
            key.seed,
            world.version.as_deref(),
            dimension,
            view,
            views,
        );
    }

    /// The view shown, as a view text carries it.
    pub(super) fn shared_view(&self) -> Option<SharedView> {
        let (shown, world) = (self.shown.as_ref()?, self.world?);
        let settings = &self.settings;
        Some(SharedView {
            seed: shown.session.seed(),
            version: Some(world.version().to_string()),
            dimension: world.dimension_kind(),
            centre: settings.view.centre.map(|c| c.floor() as i32),
            scale: settings.view.scale,
            y: settings.view.y,
            structures: settings.structures.clone(),
            highlight: settings.highlight.clone(),
            features: settings.features.clone(),
            flower: settings.flower.clone(),
            flags: Flags {
                ties: settings.ties,
                slime: settings.slime_chunks,
                spawn: settings.spawn,
                confirm: settings.confirm,
                relief: settings.relief,
                surface: settings.surface,
                veins: settings.veins,
                caves: settings.noise_caves,
                carvers: settings.carvers,
                flowers: settings.flowers,
            },
        })
    }

    /// Opens the view in `text`, or says why it can't.
    pub(super) fn open_view_text(&mut self, ctx: &egui::Context, text: &str) -> bool {
        match SharedView::decode(text) {
            Ok(view) => {
                let settings = &mut self.settings;
                settings.structures = view.structures.clone();
                settings.highlight = view.highlight.clone();
                settings.features = view.features.clone();
                settings.ties = view.flags.ties;
                settings.slime_chunks = view.flags.slime;
                settings.spawn = view.flags.spawn;
                settings.confirm = view.flags.confirm;
                settings.relief = view.flags.relief;
                settings.surface = view.flags.surface;
                settings.veins = view.flags.veins;
                settings.noise_caves = view.flags.caves;
                settings.carvers = view.flags.carvers;
                settings.flowers = view.flags.flowers;
                settings.flower = view.flower.clone();
                let centre = view.centre.map(|c| f64::from(c) + 0.5);
                let shown = View {
                    centre,
                    scale: view.scale,
                    y: view.y,
                };
                self.show(
                    ctx,
                    view.seed,
                    view.version.as_deref(),
                    view.dimension,
                    shown,
                    BTreeMap::new(),
                );
                true
            }
            Err(e) => {
                self.toast(ctx, toast::Toast::failure(e));
                false
            }
        }
    }

    /// Adds a marker at `block` of the dimension shown, and opens it to edit.
    pub(super) fn add_marker(&mut self, block: [i32; 2]) {
        let Some(world) = self.world else {
            return;
        };
        let dimension = world.dimension_kind().id();
        if let Some(here) = self.here_mut() {
            let id = here.add_marker(dimension, block, String::new());
            self.editing = Some(id);
        }
    }

    /// Adds a portal marker with its lowest block at `[x, y, z]` of the dimension shown, 2 × 3
    /// along x, and opens it to edit.
    pub(super) fn add_portal(&mut self, [x, y, z]: [i32; 3]) {
        let Some(world) = self.world else {
            return;
        };
        let dimension = world.dimension_kind().id();
        if let Some(here) = self.here_mut() {
            let id = here.add_marker(dimension, [x, z], String::new());
            if let Some(marker) = here.marker_mut(&id) {
                marker.y = Some(y);
                marker.kind = MarkerKind::PORTAL;
            }
            self.editing = Some(id);
        }
    }

    /// Marks `place` in the dimension shown done or not. Unmarking says so, with Undo.
    pub(super) fn set_done(&mut self, ctx: &egui::Context, place: &Place, done: bool) {
        let (Some(world), Some(key)) = (self.world, self.world_key.clone()) else {
            return;
        };
        let dimension = world.dimension_kind().id();
        if let Some(here) = self.here_mut() {
            here.set_done(dimension, place, done);
        }
        if !done {
            let text = format!("{} is no longer done", place_name(world, place));
            let undo = toast::Undo::Done(key, dimension.to_string(), place.clone());
            self.toast(ctx, toast::Toast::info(text).with_undo(undo));
        }
    }

    /// Changes the marker `id` with `change`, and notes it.
    pub(super) fn change_marker(&mut self, id: &str, change: impl FnOnce(&mut Marker)) {
        if let Some(marker) = self.here_mut().and_then(|h| h.marker_mut(id)) {
            change(marker);
            marker.changed();
        }
    }

    /// The marker being edited, in a card beside it on the map, which follows it as the map
    /// moves. Done, Enter in its name, Esc or a click on the map closes it.
    pub(super) fn marker_editor(&mut self, ctx: &egui::Context) {
        let Some(id) = self.editing.clone() else {
            return;
        };
        let Some(mut marker) = self
            .here()
            .and_then(|h| h.live_markers().find(|m| m.id == id))
            .cloned()
        else {
            self.editing = None;
            return;
        };
        let before = marker.clone();
        let (mut close, mut delete, mut copy, mut link_area) = (false, false, false, false);
        let at = markers::pixel_centre(&self.settings.view, self.map_centre, [marker.x, marker.z]);
        let room = self.map_rect.shrink(12.0);
        // Right of the marker, or left of it where there's no room on the right.
        let left = if at.x + EDITOR_GAP + EDITOR_WIDTH <= room.right() {
            at.x + EDITOR_GAP
        } else {
            at.x - EDITOR_GAP - EDITOR_WIDTH
        };
        let corner = Pos2::new(left, at.y - 60.0);
        let view_y = self.settings.view.y;
        let shown_dimension = self.world.map(|w| w.dimension_kind().id());
        egui::Area::new(egui::Id::unique("marker editor"))
            .order(egui::Order::Middle)
            .fixed_pos(corner)
            .constrain_to(room)
            .show(ctx, |ui| {
                style::popover().inner_margin(14).show(ui, |ui| {
                    ui.set_width(EDITOR_WIDTH - 28.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.horizontal(|ui| {
                        let what = match marker.kind {
                            MarkerKind::Pin => "Marker",
                            MarkerKind::Portal { .. } => "Nether portal",
                        };
                        ui.label(style::label(what));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                style::mono(status_bar::block_position(
                                    marker.x, marker.y, marker.z,
                                ))
                                .small()
                                .color(style::MUTED),
                            );
                        });
                    });
                    let edit = ui.add(
                        style::text_box(&mut marker.name)
                            .hint_text("Name")
                            .char_limit(200)
                            .desired_width(f32::INFINITY),
                    );
                    if marker.name.is_empty() && before.modified == marker.modified {
                        edit.request_focus();
                    }
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        close = true;
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (name, colour) in COLOURS {
                            if swatch(ui, colour, marker.colour == colour)
                                .on_hover_text(name)
                                .clicked()
                            {
                                marker.colour = colour;
                            }
                        }
                    });
                    link_area = portal_controls(ui, &mut marker, view_y);
                    ui.horizontal(|ui| {
                        ui.label("Done");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            style::switch(ui, &mut marker.done)
                                .on_hover_text("Dimmed on the map, and listed in Places");
                        });
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        delete = ui
                            .add(style::button("Delete", style::ButtonKind::Danger).small())
                            .clicked();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            close |= ui
                                .add(style::button("Done", style::ButtonKind::Primary).small())
                                .clicked();
                            copy = ui
                                .add(
                                    style::button("Copy /tp", style::ButtonKind::Secondary).small(),
                                )
                                .on_hover_text("Its position, ready for /tp in the game")
                                .clicked();
                        });
                    });
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if delete {
            self.delete_marker(ctx, &id);
            return;
        }
        if copy {
            self.copy_position(ctx, marker.x, marker.y, marker.z);
        }
        if link_area {
            self.show_link_area(ctx, PortalRef::Marker(id.clone()));
        }
        if (
            marker.name.as_str(),
            marker.colour,
            marker.done,
            marker.kind,
            marker.y,
        ) != (
            before.name.as_str(),
            before.colour,
            before.done,
            before.kind,
            before.y,
        ) {
            self.change_marker(&id, |m| {
                m.name = marker.name;
                m.colour = marker.colour;
                m.done = marker.done;
                m.kind = marker.kind;
                m.y = marker.y;
            });
        }
        // A marker of another dimension isn't on the map: nothing to edit beside.
        if close || shown_dimension != Some(marker.dimension.as_str()) {
            self.editing = None;
        }
    }

    /// Pins the world shown as `name`: it waits in the world switcher.
    fn pin(&mut self, ctx: &egui::Context, name: &str) {
        if let Some(here) = self.here_mut() {
            here.set_name(Some(name.to_string()));
        }
        self.world_name = (None, String::new());
        self.toast(ctx, toast::Toast::done(format!("Pinned {}", name.trim())));
    }

    /// Unpins the world shown, keeping its markers, with Undo.
    fn unpin(&mut self, ctx: &egui::Context) {
        let (Some(key), Some(name)) = (
            self.world_key.clone(),
            self.here().and_then(|h| h.name.clone()),
        ) else {
            return;
        };
        if let Some(here) = self.here_mut() {
            here.set_name(None);
        }
        self.world_name = (None, String::new());
        let toast =
            toast::Toast::info(format!("Unpinned {name}")).with_undo(toast::Undo::Unpin(key, name));
        self.toast(ctx, toast);
    }

    /// Forgets the world shown: its name, markers and done places. Asked first, since Undo
    /// can't bring that many things back.
    fn forget_world(&mut self) {
        if let Some(key) = self.world_key.take() {
            self.store.data.forget(&key);
            self.store.changed();
            self.world_name = (None, String::new());
            self.editing = None;
            self.remember_world();
        }
    }

    /// Deletes marker `id`, and says so with Undo.
    pub(super) fn delete_marker(&mut self, ctx: &egui::Context, id: &str) {
        let Some(key) = self.world_key.clone() else {
            return;
        };
        let Some(marker) = self
            .here()
            .and_then(|h| h.live_markers().find(|m| m.id == id))
            .cloned()
        else {
            return;
        };
        self.change_marker(id, Marker::delete);
        if self.editing.as_deref() == Some(id) {
            self.editing = None;
        }
        let text = if marker.name.is_empty() {
            "Deleted a marker".to_string()
        } else {
            format!("Deleted marker \u{201c}{}\u{201d}", marker.name)
        };
        let toast = toast::Toast::info(text).with_undo(toast::Undo::Marker(key, Box::new(marker)));
        self.toast(ctx, toast);
    }

    /// Places: the world shown, pinned or not, then its markers, portals and done places in
    /// the dimension shown.
    pub(super) fn places_panel(&mut self, ui: &mut egui::Ui) {
        let (Some(world), Some(here)) = (self.world, self.here().cloned()) else {
            empty_state(
                ui,
                "Nothing shown yet",
                "Open a seed or a Minecraft world to keep markers in it.",
            );
            return;
        };
        let dimension = world.dimension_kind().id();
        self.this_seed(ui, world, &here);

        let (portals, pins): (Vec<Marker>, Vec<Marker>) = here
            .live_markers()
            .filter(|m| m.dimension == dimension)
            .cloned()
            .partition(|m| matches!(m.kind, MarkerKind::Portal { .. }));
        let seed_or_world = if here.key.save.is_some() {
            "world"
        } else {
            "seed"
        };
        let mut go: Option<([i32; 2], Option<String>)> = None;

        let header =
            Section::new("places.markers", "Markers").summary(Summary::new(pins.len().to_string()));
        if self.section(ui, header) {
            if pins.is_empty() {
                let mut add = false;
                empty_state_with(
                    ui,
                    &format!("No markers in this {seed_or_world} yet"),
                    |ui| {
                        add = ui
                            .add(style::button(
                                "Add at the center",
                                style::ButtonKind::Secondary,
                            ))
                            .clicked();
                        ui.label(
                            egui::RichText::new("or press M over the map")
                                .small()
                                .color(style::FAINT),
                        );
                    },
                );
                if add {
                    let centre = self.settings.view.centre.map(|c| c.floor() as i32);
                    self.add_marker(centre);
                }
            }
            for marker in &pins {
                let selected = self.editing.as_ref() == Some(&marker.id);
                let row = place_row(
                    ui,
                    selected,
                    |ui| colour_dot(ui, marker.colour),
                    marker_name(marker, "Unnamed"),
                    |ui| position(ui, marker.x, marker.z),
                );
                if row.on_hover_text("Go there and edit it").clicked() {
                    go = Some(([marker.x, marker.z], Some(marker.id.clone())));
                }
            }
        }

        let header = Section::new("places.portals", "Portals")
            .summary(Summary::new(portals.len().to_string()));
        if self.section(ui, header) {
            if portals.is_empty() {
                empty_state_with(ui, "No Nether portals marked here", |ui| {
                    ui.label(
                        egui::RichText::new("Right-click the map to add one")
                            .small()
                            .color(style::FAINT),
                    );
                });
            }
            let links = if portals.is_empty() {
                HashMap::new()
            } else {
                self.marker_links()
            };
            for marker in &portals {
                let selected = self.editing.as_ref() == Some(&marker.id);
                let link = links.get(&marker.id);
                let row = place_row(
                    ui,
                    selected,
                    portal_mark,
                    marker_name(marker, "Unnamed portal"),
                    |ui| match link.map(|l| l.pill()) {
                        Some((text, color, why)) => {
                            style::pill(ui, text, color).on_hover_text(why);
                        }
                        None => position(ui, marker.x, marker.z),
                    },
                );
                let hover = status_bar::block_position(marker.x, marker.y, marker.z);
                if row.on_hover_text(hover).clicked() {
                    go = Some(([marker.x, marker.z], Some(marker.id.clone())));
                }
            }
        }

        let done: Vec<Place> = here
            .done
            .iter()
            .filter(|d| d.done && d.dimension == dimension)
            .map(|d| d.place.clone())
            .collect();
        let mut undone = None;
        let header = Section::new("places.done", "Done")
            .summary(Summary::new(format!("{} · dimmed on the map", done.len())));
        if self.section(ui, header) {
            if done.is_empty() {
                empty_state_with(ui, "Nothing done here yet", |ui| {
                    ui.label(
                        egui::RichText::new("Right-click a structure to mark it done")
                            .small()
                            .color(style::FAINT),
                    );
                });
            }
            let icons = self.icons.chosen(&self.settings.icon_set);
            for place in &done {
                let row = place_row(
                    ui,
                    false,
                    |ui| {
                        if place.kind == Kind::Structure {
                            // Faded, as done things are on the map.
                            let member = set_member(world, &place.id);
                            let look = icons.structure(&member, &place.id);
                            map_icons::show(ui, look, &place.id, 2, markers::DONE_OPACITY);
                        } else {
                            ui.add_space(LEAD);
                        }
                    },
                    egui::RichText::new(place_name(world, place)).color(style::MUTED),
                    |ui| {
                        if style::icon_button(ui, Tool::Close, 22.0, "Mark not done").clicked() {
                            undone = Some(place.clone());
                        }
                        position(ui, place.at[0], place.at[1]);
                    },
                );
                if row.on_hover_text(&place.id).clicked() {
                    go = Some((place.at, None));
                }
            }
        }
        if let Some(place) = undone {
            self.set_done(ui.ctx(), &place, false);
        }
        if let Some(([x, z], edit)) = go {
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
            if edit.is_some() {
                self.editing = edit;
            }
        }
    }

    /// The world shown, as a card: Pin with a name, or, pinned, its name (to rename it),
    /// Unpin, and Forget.
    fn this_seed(&mut self, ui: &mut egui::Ui, world: &World, here: &WorldData) {
        // Edited in a buffer of its own, so spaces typed at its end stay while the stored name is
        // trimmed; it's the stored name again whenever the world changes.
        if self.world_name.0 != self.world_key {
            self.world_name = (
                self.world_key.clone(),
                here.name.clone().unwrap_or_default(),
            );
        }
        let default_name = match &here.key.save {
            Some(save) => save.clone(),
            None => format!("Seed {}", here.key.seed),
        };
        let detail = match &here.key.save {
            Some(_) => format!("Minecraft world · {}", world.version()),
            None => format!("seed {} · {}", here.key.seed, world.version()),
        };
        let (mut pin, mut unpin, mut forget) = (None, false, false);
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(style::SURFACE)
            .stroke(egui::Stroke::new(1.0, style::LINE))
            .corner_radius(8)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let name = &mut self.world_name.1;
                match &here.name {
                    Some(_) => {
                        ui.horizontal(|ui| {
                            ui.add(icons::tool(Tool::Pin, 15.0, style::ACCENT));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    unpin = ui
                                        .add(
                                            style::button("Unpin", style::ButtonKind::Ghost)
                                                .small(),
                                        )
                                        .on_hover_text("Its markers stay; it moves to recent")
                                        .clicked();
                                    let edit = ui
                                        .add(
                                            egui::TextEdit::singleline(name)
                                                .id_salt("pinned name")
                                                .frame(egui::Frame::NONE)
                                                .font(egui::TextStyle::Heading)
                                                .char_limit(200)
                                                .desired_width(f32::INFINITY),
                                        )
                                        .on_hover_text("Its name: click to change it");
                                    if edit.changed() && !name.trim().is_empty() {
                                        pin = Some(None);
                                    }
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(style::mono(&detail).small().color(style::FAINT));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    forget = ui
                                        .add(
                                            style::button("Forget…", style::ButtonKind::Ghost)
                                                .small(),
                                        )
                                        .on_hover_text("Remove it, its markers and done places")
                                        .clicked();
                                },
                            );
                        });
                    }
                    None => {
                        ui.horizontal(|ui| {
                            let pinned = ui
                                .add(
                                    style::button("Pin", style::ButtonKind::Primary)
                                        .min_size(egui::vec2(56.0, 0.0)),
                                )
                                .on_hover_text("Keep it in the world switcher");
                            let edit = ui.add(
                                style::text_box(name)
                                    .id_salt("pin name")
                                    .hint_text(&default_name)
                                    .char_limit(200)
                                    .desired_width(f32::INFINITY),
                            );
                            let entered =
                                edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            if pinned.clicked() || entered {
                                pin = Some(Some(if name.trim().is_empty() {
                                    default_name.clone()
                                } else {
                                    name.clone()
                                }));
                            }
                        });
                        ui.label(style::mono(&detail).small().color(style::FAINT));
                    }
                }
            });
        match pin {
            // Renamed: the new name, quietly.
            Some(None) => {
                let name = self.world_name.1.clone();
                if let Some(here) = self.here_mut() {
                    here.set_name(Some(name));
                }
            }
            Some(Some(name)) => self.pin(ui.ctx(), &name),
            None => {}
        }
        if unpin {
            self.unpin(ui.ctx());
        }
        if forget {
            let things = here.live_markers().count() + here.done.iter().filter(|d| d.done).count();
            if things == 0 {
                self.forget_world();
            } else {
                self.confirm_forget = true;
            }
        }
        if self.confirm_forget {
            self.confirm_forget_modal(ui.ctx(), here);
        }
        ui.add_space(4.0);
    }

    /// Asks before forgetting the world shown with its markers and done places.
    fn confirm_forget_modal(&mut self, ctx: &egui::Context, here: &WorldData) {
        let name = here
            .name
            .clone()
            .unwrap_or_else(|| "this world".to_string());
        let markers = here.live_markers().count();
        let done = here.done.iter().filter(|d| d.done).count();
        let what = match (markers, done) {
            (0, d) => count(d, "done place", "done places"),
            (m, 0) => count(m, "marker", "markers"),
            (m, d) => format!(
                "{} and {}",
                count(m, "marker", "markers"),
                count(d, "done place", "done places")
            ),
        };
        let (mut cancel, mut confirm) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("forget world")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(style::strong(format!("Forget {name}?")));
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Its {what} go with it. This can't be undone."))
                        .color(style::MUTED),
                )
                .wrap(),
            );
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                confirm = ui
                    .add(style::button("Forget", style::ButtonKind::Danger))
                    .clicked();
                cancel = ui
                    .add(style::button("Cancel", style::ButtonKind::Secondary))
                    .clicked();
            });
        });
        if confirm {
            self.confirm_forget = false;
            self.forget_world();
        } else if cancel || modal.should_close() {
            self.confirm_forget = false;
        }
    }

    /// The data file: where it is, what went wrong reading it, and import and export.
    pub(super) fn data_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.store.path().display().to_string())
                .monospace()
                .color(style::MUTED),
        )
        .on_hover_text("Your markers, done places and pinned seeds are kept here.");
        if self.store.read_only {
            ui.colored_label(
                style::WARN,
                "Not saving changes: the file was written by a newer spyglass, or couldn't be \
                 read.",
            );
        }
        if let Some(e) = &self.store.error {
            ui.colored_label(style::ERROR, format!("Saving your markers failed: {e}"));
        }
        if !self.store.problems.is_empty() {
            ui.colored_label(style::WARN, data_problems_line(&self.store.problems))
                .on_hover_ui(|ui| {
                    ui.label(style::mono(problem_list(&self.store.problems)));
                });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Export all…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("spyglass data", &["json"])
                    .set_file_name("spyglass-data.json")
                    .save_file()
            {
                self.export_data(ui.ctx(), &path, None);
            }
            let key = self.world_key.clone();
            let why = key.is_none().then_some("Open a seed or a save first");
            if style::add_or(ui, why, egui::Button::new("Export this world…")).clicked()
                && let Some(key) = key
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("spyglass data", &["json"])
                    .set_file_name(format!("spyglass-{}.json", key.seed))
                    .save_file()
            {
                self.export_data(ui.ctx(), &path, Some(&key));
            }
            let why = self.store.read_only.then_some(
                "Not saving changes: the file was written by a newer spyglass, or couldn't be read",
            );
            if style::add_or(ui, why, egui::Button::new("Import…"))
                .on_hover_text("Merge a file exported from spyglass into yours")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("spyglass data", &["json"])
                    .pick_file()
            {
                self.import_data(ui.ctx(), &path);
            }
        });
    }

    /// Tells of problems reading the user data, once, at start: a toast with the problems as
    /// its details. Settings lists them too.
    pub(super) fn tell_data_problems(&mut self, ctx: &egui::Context) {
        if self.store.problems.is_empty() {
            return;
        }
        let toast = toast::Toast::failure(data_problems_line(&self.store.problems))
            .with_details(problem_list(&self.store.problems));
        self.toast(ctx, toast);
    }

    /// Tells of a failure to save the user data, once each time it fails anew. Settings says
    /// so too, until a save works.
    pub(super) fn tell_store_error(&mut self, ctx: &egui::Context) {
        if self.store.error == self.told_store_error {
            return;
        }
        self.told_store_error = self.store.error.clone();
        if let Some(e) = &self.store.error {
            let toast = toast::Toast::failure("Saving your markers failed").with_details(e.clone());
            self.toast(ctx, toast);
        }
    }
}

/// What a toast and Settings say about the problems reading the user data: the problem, if
/// there's one, else how many.
fn data_problems_line(problems: &[String]) -> String {
    match problems {
        [one] => {
            let mut chars = one.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        }
        many => format!(
            "{} problems reading your markers and worlds; the file was backed up first",
            many.len()
        ),
    }
}

/// The first problems, one a line, and how many more there are.
fn problem_list(problems: &[String]) -> String {
    const SHOWN: usize = 30;
    let mut list = problems[..problems.len().min(SHOWN)].join("\n");
    if problems.len() > SHOWN {
        list.push_str(&format!("\nand {} more", problems.len() - SHOWN));
    }
    list
}

/// A structure in the structure set `set`, for its family's name.
fn set_member(world: &World, set: &str) -> String {
    world
        .structures()
        .find(|id| world.structure_set(id) == Some(set))
        .unwrap_or(set)
        .to_string()
}

/// How wide the marker editor is.
const EDITOR_WIDTH: f32 = 280.0;
/// How far the marker editor keeps from its marker.
const EDITOR_GAP: f32 = 26.0;

/// One of the marker editor's colors: a disc, ringed when it's the marker's.
fn swatch(ui: &mut egui::Ui, [r, g, b]: [u8; 3], chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
    let painter = ui.painter();
    if chosen {
        painter.circle_stroke(rect.center(), 12.0, egui::Stroke::new(2.0, style::TEXT));
    }
    painter.circle_filled(rect.center(), 9.0, Color32::from_rgb(r, g, b));
    if [r, g, b] == COLOURS[COLOURS.len() - 1].1 {
        // Black needs an edge to be seen on the dark card.
        painter.circle_stroke(rect.center(), 9.0, egui::Stroke::new(1.0, style::BORDER));
    }
    response
}

/// The room a row's leading mark takes.
const LEAD: f32 = 24.0;
/// A Places row's height.
const ROW_HEIGHT: f32 = 30.0;

/// One row of a Places list, the whole row clickable: `lead` (a color, an icon), `name`
/// shortened to fit, and `right` at the right end (a position, a pill, a button). Raised while
/// `selected`.
fn place_row(
    ui: &mut egui::Ui,
    selected: bool,
    lead: impl FnOnce(&mut egui::Ui),
    name: egui::RichText,
    right: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if selected || response.hovered() {
        let fill = if selected {
            style::RAISED
        } else {
            style::SURFACE
        };
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(6.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 8.0;
    row.allocate_ui_with_layout(
        egui::vec2(LEAD, ROW_HEIGHT),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        lead,
    );
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        right(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(name).truncate().selectable(false));
        });
    });
    response
}

/// A marker's color as a dot.
fn colour_dot(ui: &mut egui::Ui, [r, g, b]: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 5.0, Color32::from_rgb(r, g, b));
}

/// A portal's mark: its frame, upright.
fn portal_mark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), Sense::hover());
    ui.painter().rect_stroke(
        Rect::from_center_size(rect.center(), egui::vec2(9.0, 14.0)),
        1.0,
        egui::Stroke::new(2.0, style::PORTAL),
        egui::StrokeKind::Inside,
    );
}

/// A marker's name, or `unnamed` in italics.
fn marker_name(marker: &Marker, unnamed: &str) -> egui::RichText {
    if marker.name.is_empty() {
        egui::RichText::new(unnamed).italics().color(style::FAINT)
    } else if marker.done {
        egui::RichText::new(&marker.name).color(style::MUTED)
    } else {
        egui::RichText::new(&marker.name).color(style::TEXT)
    }
}

/// A block position in a row, as the viewer writes one.
fn position(ui: &mut egui::Ui, x: i32, z: i32) {
    ui.label(
        style::mono(status_bar::block_position(x, None, z))
            .small()
            .color(style::FAINT),
    );
}

/// What a done place is, for people: its structure's family, its biome, or a place.
fn place_name(world: &World, place: &Place) -> String {
    match place.kind {
        Kind::Structure => icons::family_name(&set_member(world, &place.id)),
        Kind::Biome => spyglass::display_name(&place.id),
        Kind::Place => "A place".to_string(),
    }
}

/// `n` of something, singular or plural.
fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// What a panel shows with nothing in it: what's missing, and how to begin.
fn empty_state(ui: &mut egui::Ui, title: &str, next: &str) {
    empty_state_with(ui, title, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(next).small().color(style::FAINT)).wrap());
    });
}

/// An empty list: what's missing, then `next`, the way to begin.
fn empty_state_with(ui: &mut egui::Ui, title: &str, next: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(title).color(style::MUTED));
    ui.horizontal_wrapped(next);
    ui.add_space(2.0);
}

/// The marker editor's kind controls: a pin or a portal, and a portal's height, axis and size.
/// A portal needs a height, the view's when it has none. Returns whether its link area was
/// asked for.
fn portal_controls(ui: &mut egui::Ui, marker: &mut Marker, view_y: i32) -> bool {
    let mut portal = matches!(marker.kind, MarkerKind::Portal { .. });
    if let Some(picked) = style::segmented(ui, portal, &[(false, "Pin"), (true, "Nether portal")]) {
        portal = picked;
    }
    match (portal, marker.kind) {
        (true, MarkerKind::Pin) => {
            marker.kind = MarkerKind::PORTAL;
            marker.y.get_or_insert(view_y);
        }
        (false, MarkerKind::Portal { .. }) => marker.kind = MarkerKind::Pin,
        _ => {}
    }
    let MarkerKind::Portal {
        axis,
        width,
        height,
    } = &mut marker.kind
    else {
        return false;
    };
    let side = 1..=spyglass::MAX_PORTAL_SIDE;
    ui.horizontal(|ui| {
        ui.label("Lowest block y");
        let y = marker.y.get_or_insert(view_y);
        ui.add(egui::DragValue::new(y).range(-30_000_000..=30_000_000));
    });
    ui.horizontal(|ui| {
        ui.label("Along");
        ui.selectable_value(axis, spyglass::Axis::X, "x");
        ui.selectable_value(axis, spyglass::Axis::Z, "z");
        ui.label("Size");
        ui.add(egui::DragValue::new(width).range(side.clone()));
        ui.label("×");
        ui.add(egui::DragValue::new(height).range(side));
    })
    .response
    .on_hover_text("Inside the frame: 2 × 3 is the smallest the game lights");
    let leads = marker.dimension != Dimension::End.id();
    leads
        && ui
            .button("Show its link area")
            .on_hover_text(
                "Where in the other dimension a new portal would link to this one, at the view's \
                 height",
            )
            .clicked()
}
