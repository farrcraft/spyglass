//! The user's own data on screen (`docs/specs/user-data.md`): the Markers tab, the marker
//! editor, the worlds menu, sharing a view as text, and importing and exporting the data file.
//! Also keeping the data in step with the world shown.

use super::map::portal_layer::PortalRef;
use super::*;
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

    /// Copies the view text of the view shown.
    pub(super) fn copy_view(&mut self, ctx: &egui::Context) {
        if let Some(view) = self.shared_view() {
            ctx.copy_text(view.encode());
            self.toast(
                ctx,
                toast::Toast::done(
                    "Copied the view text: paste it into another spyglass to open this view",
                ),
            );
        }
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

    /// Marks `place` in the dimension shown done or not.
    pub(super) fn set_done(&mut self, place: &Place, done: bool) {
        let Some(world) = self.world else {
            return;
        };
        let dimension = world.dimension_kind().id();
        if let Some(here) = self.here_mut() {
            here.set_done(dimension, place, done);
        }
    }

    /// Changes the marker `id` with `change`, and notes it.
    pub(super) fn change_marker(&mut self, id: &str, change: impl FnOnce(&mut Marker)) {
        if let Some(marker) = self.here_mut().and_then(|h| h.marker_mut(id)) {
            change(marker);
            marker.changed();
        }
    }

    /// The marker being edited, in a window over the map.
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
        let mut open = true;
        let mut delete = false;
        let mut go = false;
        let mut link_area = false;
        egui::Window::new("Marker")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(260.0)
            .show(ctx, |ui| {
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
                    self.editing = None;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (name, colour) in COLOURS {
                        let [r, g, b] = colour;
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
                        ui.painter()
                            .circle_filled(rect.center(), 8.0, Color32::from_rgb(r, g, b));
                        if marker.colour == colour {
                            ui.painter().circle_stroke(
                                rect.center(),
                                9.5,
                                egui::Stroke::new(2.0, style::TEXT),
                            );
                        }
                        if response.on_hover_text(name).clicked() {
                            marker.colour = colour;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(style::mono(format!("{}, {}", marker.x, marker.z)).color(style::MUTED));
                link_area = portal_controls(ui, &mut marker, self.settings.view.y);
                ui.checkbox(&mut marker.done, "Done");
                ui.horizontal(|ui| {
                    go = ui.button("Go to it").clicked();
                    delete = ui
                        .add(style::button("Delete", style::ButtonKind::Danger))
                        .clicked();
                });
            });
        if go {
            self.settings.view.centre = [f64::from(marker.x) + 0.5, f64::from(marker.z) + 0.5];
        }
        if delete {
            self.change_marker(&id, Marker::delete);
            self.editing = None;
            return;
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
        if !open {
            self.editing = None;
        }
    }

    /// The This world section: the world's name, and forgetting it. Whether it was forgotten,
    /// which leaves nothing more to show.
    fn this_world(&mut self, ui: &mut egui::Ui, stored: &Option<String>, named: bool) -> bool {
        // Edited in a buffer of its own, so spaces typed at its end stay while the stored name is
        // trimmed; it's the stored name again whenever the world changes.
        if self.world_name.0 != self.world_key {
            self.world_name = (self.world_key.clone(), stored.clone().unwrap_or_default());
        }
        let name = &mut self.world_name.1;
        let edit = ui
            .add(
                style::text_box(name)
                    .id_salt("world name")
                    .hint_text("Name it to keep it in Worlds")
                    .char_limit(200)
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("Named worlds stay in the Worlds menu; unnamed ones are recent.");
        if edit.changed() {
            let name = Some(name.clone()).filter(|n| !n.trim().is_empty());
            if let Some(here) = self.here_mut() {
                here.set_name(name);
            }
        }
        if named
            && ui
                .add(style::button("Forget this world", style::ButtonKind::Danger).small())
                .on_hover_text("Remove its name, markers and done places from your data")
                .clicked()
        {
            if let Some(key) = self.world_key.clone() {
                self.store.data.forget(&key);
                self.store.changed();
                self.world_key = None;
                self.world_name = (None, String::new());
                self.remember_world();
            }
            return true;
        }
        false
    }

    /// The Markers tab: the world shown, its markers in this dimension, and what's done.
    pub(super) fn markers_tab(&mut self, ui: &mut egui::Ui) {
        let (Some(world), Some(here)) = (self.world, self.here().cloned()) else {
            ui.label("Open a seed or a save to keep markers in it.");
            return;
        };
        let dimension = world.dimension_kind().id();

        let summary = Summary::new(here.name.clone().unwrap_or_else(|| "not named".to_string()));
        let named = here.name.is_some();
        if self.section(
            ui,
            Section::new("markers.world", "This world").summary(summary),
        ) && style::section_body(ui, |ui| self.this_world(ui, &here.name, named))
        {
            return;
        }

        let markers: Vec<Marker> = here
            .live_markers()
            .filter(|m| m.dimension == dimension)
            .cloned()
            .collect();
        let mut add = false;
        let header = Section::new("markers.markers", "Markers")
            .summary(Summary::new(format!("{} here", markers.len())));
        let open = style::section(ui, &mut self.settings.folded, header, |ui| {
            add = ui
                .small_button("Add at centre")
                .on_hover_text("Or right-click the map, or press M over it")
                .clicked();
        });
        if add {
            let centre = self.settings.view.centre.map(|c| c.floor() as i32);
            self.add_marker(centre);
        }
        let mut go = None;
        if open {
            style::section_body(ui, |ui| {
                if markers.is_empty() {
                    style::hint(
                        ui,
                        "No markers here. Right-click the map, or press M over it.",
                    );
                }
                for marker in &markers {
                    ui.horizontal(|ui| {
                        let [r, g, b] = marker.colour;
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                        ui.painter()
                            .circle_filled(rect.center(), 5.5, Color32::from_rgb(r, g, b));
                        let name = if marker.name.is_empty() {
                            egui::RichText::new("Unnamed").italics().color(style::MUTED)
                        } else if marker.done {
                            egui::RichText::new(&marker.name)
                                .strikethrough()
                                .color(style::MUTED)
                        } else {
                            egui::RichText::new(&marker.name)
                        };
                        if ui
                            .add(egui::Button::new(name).frame(false))
                            .on_hover_text(format!(
                                "{}, {} · click to go there",
                                marker.x, marker.z
                            ))
                            .clicked()
                        {
                            go = Some([marker.x, marker.z]);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Edit").clicked() {
                                self.editing = Some(marker.id.clone());
                            }
                            ui.label(
                                style::mono(format!("{}, {}", marker.x, marker.z))
                                    .color(style::MUTED),
                            );
                        });
                    });
                }
            });
        }

        let done: Vec<Place> = here
            .done
            .iter()
            .filter(|d| d.done && d.dimension == dimension)
            .map(|d| d.place.clone())
            .collect();
        let mut undo = None;
        let header = Section::new("markers.done", "Done")
            .summary(Summary::new(format!("{} here", done.len())));
        if self.section(ui, header) {
            style::section_body(ui, |ui| {
                style::toggle(
                    ui,
                    &mut self.settings.show_done,
                    "Show done things on the map",
                    |_| {},
                )
                .on_hover_text("Done things are drawn dimmed; off, they're hidden.");
                if done.is_empty() {
                    style::hint(
                        ui,
                        "Nothing done here. Right-click a structure, locate pin or search match to mark \
                 it done.",
                    );
                }
                for place in &done {
                    ui.horizontal(|ui| {
                        if place.kind == Kind::Structure {
                            // Faded, as done things are on the map.
                            let member = set_member(world, &place.id);
                            let look = self
                                .icons
                                .chosen(&self.settings.icon_set)
                                .structure(&member, &place.id);
                            map_icons::show(ui, look, &place.id, 2, markers::DONE_OPACITY);
                        }
                        let what = match place.kind {
                            Kind::Structure => icons::family_name(&set_member(world, &place.id)),
                            Kind::Biome => spyglass::display_name(&place.id),
                            Kind::Place => "A place".to_string(),
                        };
                        if ui
                            .add(egui::Button::new(what).frame(false))
                            .on_hover_text(format!("{} · click to go there", place.id))
                            .clicked()
                        {
                            go = Some(place.at);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Not done").clicked() {
                                undo = Some(place.clone());
                            }
                            ui.label(
                                style::mono(format!("{}, {}", place.at[0], place.at[1]))
                                    .color(style::MUTED),
                            );
                        });
                    });
                }
            });
        }
        if let Some(place) = undo {
            self.set_done(&place, false);
        }
        if let Some([x, z]) = go {
            self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        }
    }

    /// The worlds menu: saved worlds by name, then recent ones, to open where they were left.
    pub(super) fn worlds_menu(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        ui.menu_button("Worlds", |ui| {
            let mut worlds: Vec<&WorldData> = self.store.data.worlds.iter().collect();
            worlds.sort_by_key(|w| std::cmp::Reverse(w.opened));
            let (saved, recent): (Vec<&WorldData>, Vec<&WorldData>) =
                worlds.into_iter().partition(|w| w.name.is_some());
            let row = |ui: &mut egui::Ui, w: &WorldData| {
                let title = match (&w.name, &w.key.save) {
                    (Some(name), _) => name.clone(),
                    (None, Some(save)) => format!("Save: {save}"),
                    (None, None) => w.key.seed.to_string(),
                };
                let markers = w.live_markers().count();
                let mut detail = vec![w.version.clone().unwrap_or_default()];
                if markers > 0 {
                    detail.push(format!(
                        "{markers} marker{}",
                        if markers == 1 { "" } else { "s" }
                    ));
                }
                let current = self.world_key.as_ref() == Some(&w.key);
                let text = format!("{title}   {}", detail.join(" · "));
                ui.add(egui::Button::new(text).selected(current))
                    .on_hover_text(format!("Seed {}", w.key.seed))
                    .clicked()
            };
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    style::heading(ui, "Saved");
                    if saved.is_empty() {
                        style::hint(ui, "Name a world in the Markers tab to keep it here.");
                    }
                    for world in &saved {
                        if row(ui, world) {
                            chosen = Some(world.key.clone());
                            ui.close();
                        }
                    }
                    ui.add_space(4.0);
                    style::heading(ui, "Recent");
                    for world in &recent {
                        if row(ui, world) {
                            chosen = Some(world.key.clone());
                            ui.close();
                        }
                    }
                });
        });
        if let Some(key) = chosen {
            self.open_world_entry(ui.ctx(), &key);
        }
    }

    /// Sharing the view as text, and opening a text someone shared.
    pub(super) fn share_menu(&mut self, ui: &mut egui::Ui) {
        let mut open = None;
        ui.menu_button("Share", |ui| {
            let why = self.shown.is_none().then_some("Nothing is on the map yet");
            if style::add_or(ui, why, egui::Button::new("Copy the view text"))
                .on_hover_text("A line that opens this view in another spyglass")
                .clicked()
            {
                self.copy_view(ui.ctx());
                ui.close();
            }
            ui.separator();
            ui.label("Open a view text");
            let edit = ui.add(
                style::text_box(&mut self.share_text)
                    .hint_text("spyglass:1;s=…")
                    .desired_width(280.0),
            );
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if (ui.button("Open").clicked() || entered) && !self.share_text.trim().is_empty() {
                open = Some(self.share_text.clone());
                ui.close();
            }
            style::hint(ui, "Or paste one onto the map.");
        });
        if let Some(text) = open
            && self.open_view_text(ui.ctx(), &text)
        {
            self.share_text.clear();
        }
    }

    /// The data file: where it is, what went wrong reading it, and import and export.
    pub(super) fn data_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.store.path().display().to_string())
                .monospace()
                .color(style::MUTED),
        )
        .on_hover_text("Markers, done places and saved worlds are kept here.");
        if self.store.read_only {
            ui.colored_label(
                style::WARN,
                "Not saving changes: the file was written by a newer spyglass, or couldn't be \
                 read.",
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Export all…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("spyglass data", &["json"])
                    .set_file_name("spyglass-data.json")
                    .save_file()
            {
                let result = self.store.export(&path, None);
                let toast =
                    toast::Toast::of(result, |()| format!("Exported to {}", path.display()));
                self.toast(ui.ctx(), toast);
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
                let result = self.store.export(&path, Some(&key));
                let toast =
                    toast::Toast::of(result, |()| format!("Exported to {}", path.display()));
                self.toast(ui.ctx(), toast);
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
                let result = self.store.import(&path);
                let toast = toast::Toast::of(result, |(worlds, skipped)| {
                    let mut note = format!(
                        "Imported {worlds} world{} from {}.",
                        if worlds == 1 { "" } else { "s" },
                        path.display()
                    );
                    if !skipped.is_empty() {
                        note.push_str(&format!(" {} parts couldn't be read.", skipped.len()));
                    }
                    note
                });
                self.toast(ui.ctx(), toast);
            }
        });
    }

    /// Notices about the user data, for the toolbar's row.
    pub(super) fn data_notices(&self, lines: &mut Vec<(Color32, String)>) {
        if !self.store.problems.is_empty() && !self.data_problems_seen {
            lines.push((
                style::WARN,
                format!(
                    "Some of your saved markers and worlds couldn't be read ({} problems; the \
                     file is backed up first). {}",
                    self.store.problems.len(),
                    self.store.problems.first().cloned().unwrap_or_default()
                ),
            ));
        }
        if let Some(e) = &self.store.error {
            lines.push((style::ERROR, format!("Saving your markers failed: {e}")));
        }
    }
}

/// A structure in the structure set `set`, for its family's name.
fn set_member(world: &World, set: &str) -> String {
    world
        .structures()
        .find(|id| world.structure_set(id) == Some(set))
        .unwrap_or(set)
        .to_string()
}

/// The marker editor's kind controls: a pin or a portal, and a portal's height, axis and size.
/// A portal needs a height, the view's when it has none. Returns whether its link area was
/// asked for.
fn portal_controls(ui: &mut egui::Ui, marker: &mut Marker, view_y: i32) -> bool {
    let mut portal = matches!(marker.kind, MarkerKind::Portal { .. });
    ui.horizontal(|ui| {
        ui.selectable_value(&mut portal, false, "Pin");
        ui.selectable_value(&mut portal, true, "Nether portal")
            .on_hover_text("Its lowest block is the marker's, so it needs a height");
    });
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
