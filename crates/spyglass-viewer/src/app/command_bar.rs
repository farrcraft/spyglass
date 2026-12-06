//! The command bar (`docs/specs/viewer-design.md#command-bar`): a field in the top bar that,
//! as the user types, lists in groups what fits: a position to go to, what to find nearest,
//! layers to turn on, the actions, and seed search examples. Arrows choose, Enter runs, Esc
//! closes. The right-click menu's Find nearest from here… and `F` open it aimed from a block.
//! What it lists comes from [`commands`]; the keys that run commands are handled here too.

use super::commands::{self, Command, Entry, Group, Layer, Run};
use super::*;
use crate::icons::Tool;
use crate::search::PRESETS;
use crate::style;

/// The list's widest.
const LIST_WIDTH: f32 = 520.0;
/// The list's tallest.
const LIST_HEIGHT: f32 = 420.0;
/// A row's height in the list.
const ROW: f32 = 32.0;

/// The command bar's state between frames.
#[derive(Default)]
pub(super) struct Bar {
    /// What's typed.
    pub text: String,
    /// Whether the last Enter found nothing to run.
    pub error: bool,
    /// Whether to put the cursor in the field next frame.
    pub focus: bool,
    /// Whether the list is open.
    pub open: bool,
    /// The row chosen with the arrows, counted from the top.
    pub chosen: usize,
    /// Whether the arrows moved the choice this frame, so the list scrolls to it.
    pub moved: bool,
    /// The block finds start from, when opened from one (the menu or `F`); else the view's
    /// center.
    pub aim: Option<[i32; 3]>,
    /// Whether it was opened to type a position (`G`), which its hint says.
    pub to_go: bool,
    /// Where the field was last frame, to hang the list under.
    pub field: Option<Rect>,
    /// Where the list was last frame, so a click in it doesn't close it.
    pub list: Option<Rect>,
}

impl Bar {
    /// Puts the cursor in the field, opening the list: aimed from `aim` if given, and saying
    /// it's for positions if `to_go`.
    pub(super) fn summon(&mut self, aim: Option<[i32; 3]>, to_go: bool) {
        self.focus = true;
        self.open = true;
        self.aim = aim;
        self.to_go = to_go;
        self.chosen = 0;
    }

    /// Closes the list and forgets what was typed and where it was aimed.
    fn close(&mut self) {
        self.open = false;
        self.text.clear();
        self.error = false;
        self.chosen = 0;
        self.aim = None;
        self.to_go = false;
        self.list = None;
    }
}

impl App {
    /// The keys the table of commands handles, pressed this frame: run before anything is
    /// drawn, with the pointer and what's under it as the map left them last frame.
    pub(super) fn command_keys(&mut self, ctx: &egui::Context) {
        let text_field = ctx.memory(|m| m.focused().is_some());
        let pointer = self.cursor.is_some();
        let pressed = ctx.input_mut(|i| commands::pressed(i, text_field, pointer));
        for command in pressed {
            self.run_command(ctx, command);
        }
    }

    /// Runs `command`; one at the pointer runs at the block under it.
    pub(super) fn run_command(&mut self, ctx: &egui::Context, command: Command) {
        let y = self.settings.view.y;
        match command {
            Command::Bar => self.bar.summon(None, false),
            Command::GoTo => self.bar.summon(None, true),
            Command::FindNearestHere => {
                if let Some([x, z]) = self.cursor {
                    self.bar.summon(Some([x, y, z]), false);
                }
            }
            Command::AddMarker => {
                if let Some(block) = self.cursor {
                    self.add_marker(block);
                }
            }
            Command::MarkDone => match self.pointed.clone() {
                Some((MenuTarget::Marker(id), done)) => self.change_marker(&id, |m| m.done = !done),
                Some((MenuTarget::Place(place), done)) => self.set_done(ctx, &place, !done),
                None => {}
            },
            Command::NextResult => self.step_opened(ctx, 1),
            Command::PreviousResult => self.step_opened(ctx, -1),
            Command::FoldPanel => self.settings.panel.folded = !self.settings.panel.folded,
            Command::ShowKeys => self.keys_open = !self.keys_open,
            Command::AddPortal => {
                if let Some([x, z]) = self.cursor {
                    self.add_portal([x, y, z]);
                }
            }
            Command::CenterHere => {
                if let Some([x, z]) = self.cursor {
                    self.settings.view.centre = [f64::from(x) + 0.5, f64::from(z) + 0.5];
                }
            }
            Command::CopyCoordinates => {
                if let Some(block) = self.cursor {
                    self.copy_coordinates(ctx, block);
                }
            }
            Command::CopySeed => {
                if let Some(seed) = self.shown.as_ref().map(|s| s.session.seed()) {
                    self.copy_seed(ctx, seed);
                }
            }
            Command::CopyViewLink => self.copy_view(ctx),
            Command::GetVersion => self.open_settings(Some(settings::Section::GameVersions)),
            Command::OpenSettings => self.open_settings(None),
            Command::OpenWorld => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.open_save(ctx, dir);
                }
            }
            // The map's own input moves, zooms, draws the rectangle and opens pasted links.
            Command::MoveMap | Command::Zoom | Command::CountRectangle | Command::PasteViewLink => {
            }
        }
    }

    /// The command bar's field, `width` wide: its icon, the text, and its keys (Ctrl K) while it's not
    /// focused.
    pub(super) fn command_field(&mut self, ui: &mut egui::Ui, width: f32) {
        let id = egui::Id::unique("command bar");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if self.bar.error {
            style::ERROR
        } else if focused {
            style::ACCENT
        } else {
            style::LINE
        };
        let frame = egui::Frame::new()
            .fill(style::GROUND)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(style::CONTROL_CORNER)
            .inner_margin(egui::Margin {
                left: 10,
                right: 8,
                top: 0,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(width - 18.0);
                ui.set_height(32.0);
                // Left to right inside the bar's right-to-left half.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add(icons::tool(Tool::Find, 15.0, style::FAINT));
                    // Laid out right to left, so the keycap keeps its place and the text takes
                    // the rest.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !focused && let Some(keys) = commands::keys(Command::Bar) {
                            style::kbd(ui, &keys);
                        }
                        self.command_text(ui, id, false);
                    });
                });
            });
        self.bar.field = Some(frame.response.rect);
    }

    /// Below the command bar's narrowest: its icon, which opens the field in a popover.
    pub(super) fn command_icon(&mut self, ui: &mut egui::Ui) {
        let button = style::icon_button(ui, Tool::Find, 32.0, &commands::hint(Command::Bar));
        let popup_id = egui::Id::unique("command popover");
        if button.clicked() {
            self.bar.summon(None, false);
        }
        let shown = egui::Popup::from_toggle_button_response(&button)
            .id(popup_id)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .gap(6.0)
            .frame(style::popover().inner_margin(8))
            .open(self.bar.open)
            .show(|ui| {
                ui.set_width(260.0);
                self.command_text(ui, egui::Id::unique("command bar"), true);
            });
        if let Some(shown) = shown {
            self.bar.field = Some(shown.response.rect);
        }
    }

    /// The command bar's text, in a text box's frame when `framed` (in the popover) or in the
    /// bar's own. Either way it's centered on the field's height, as the icon is. Enter runs
    /// the row chosen, Esc closes, and the arrows choose (consumed before the field sees them).
    fn command_text(&mut self, ui: &mut egui::Ui, id: egui::Id, framed: bool) {
        let focused = ui.memory(|m| m.has_focus(id));
        if focused && self.bar.open {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    self.bar.chosen += 1;
                    self.bar.moved = true;
                }
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    self.bar.chosen = self.bar.chosen.saturating_sub(1);
                    self.bar.moved = true;
                }
            });
        }
        let hint = match self.bar.aim {
            Some([x, _, z]) => format!(
                "Find nearest from {}",
                status_bar::block_position(x, None, z)
            ),
            None if self.bar.to_go => "Go to x z  or  x y z".to_string(),
            None => "Find, go to x z, or run a command".to_string(),
        };
        let edit = style::text_box(&mut self.bar.text)
            .id(id)
            .hint_text(hint)
            .desired_width(ui.available_width());
        let edit = if framed {
            edit
        } else {
            // The bar's frame is the field's; the text needs no room of its own above or below.
            edit.frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .min_size(egui::vec2(0.0, style::CONTROL_HEIGHT))
        };
        let edit = ui.add(edit);
        if std::mem::take(&mut self.bar.focus) {
            edit.request_focus();
        }
        if edit.gained_focus() {
            self.bar.open = true;
        }
        if edit.changed() {
            self.bar.error = false;
            self.bar.chosen = 0;
            self.bar.open = true;
        }
        if edit.lost_focus() {
            let (enter, escape) =
                ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if escape {
                self.bar.close();
            } else if enter {
                self.run_chosen(ui.ctx());
            }
        }
    }

    /// Enter: runs the row chosen, or says nothing fits.
    fn run_chosen(&mut self, ctx: &egui::Context) {
        let entries = self.bar_entries();
        match entries.get(self.bar.chosen.min(entries.len().saturating_sub(1))) {
            Some(entry) => {
                let entry = entry.clone();
                self.run_entry(ctx, &entry);
            }
            None => {
                self.bar.error = true;
                self.bar.focus = true;
                let text = if self.bar.text.trim().is_empty() {
                    "Type what to find, x z to go there, or a command"
                } else {
                    "Nothing fits that. Type x z or x y z, in blocks, to go there"
                };
                self.toast(ctx, toast::Toast::failure(text));
            }
        }
    }

    /// The command bar's list, under its field, while it's open, and the map dimmed behind it.
    /// A click outside both closes it.
    pub(super) fn command_list(&mut self, ctx: &egui::Context) {
        if !self.bar.open {
            return;
        }
        let Some(field) = self.bar.field else {
            return;
        };
        let focused = ctx.memory(|m| m.has_focus(egui::Id::unique("command bar")));
        let clicked_outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().is_some_and(|p| {
                    !field.contains(p) && !self.bar.list.is_some_and(|l| l.contains(p))
                })
        });
        if !focused && clicked_outside {
            self.bar.close();
            return;
        }
        let entries = self.bar_entries();
        self.bar.chosen = self.bar.chosen.min(entries.len().saturating_sub(1));
        let screen = ctx.content_rect();
        let width = LIST_WIDTH.min(screen.width() - 24.0);
        let left = (field.center().x - width / 2.0)
            .clamp(screen.left() + 12.0, screen.right() - 12.0 - width);
        let top = field.bottom() + 6.0;
        let height = LIST_HEIGHT.min(screen.bottom() - top - 90.0).max(ROW * 3.0);
        let moved = std::mem::take(&mut self.bar.moved);
        let mut picked = None;
        let dim = self.map_rect;
        let area = egui::Area::new(egui::Id::unique("command list"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(left, top))
            .show(ctx, |ui| {
                // The map dimmed behind the list, on the list's own layer: a layer no area
                // shows isn't drawn.
                ui.ctx().layer_painter(ui.layer_id()).rect_filled(
                    dim,
                    0.0,
                    Color32::from_black_alpha(115),
                );
                style::popover().inner_margin(8).show(ui, |ui| {
                    ui.set_width(width - 16.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            picked = self.list_rows(ui, &entries, moved);
                        });
                    footer(ui);
                });
            });
        self.bar.list = Some(area.response.rect);
        if let Some(index) = picked
            && let Some(entry) = entries.get(index)
        {
            self.run_entry(ctx, &entry.clone());
        }
    }

    /// The list's rows under their groups' headings; the row clicked, if any.
    fn list_rows(&mut self, ui: &mut egui::Ui, entries: &[Entry], moved: bool) -> Option<usize> {
        if entries.is_empty() {
            ui.add_space(6.0);
            let text = if self.world.is_none() {
                "Nothing to find until a world is shown."
            } else {
                "Nothing fits. Try fewer letters, or type x z to go there."
            };
            ui.label(egui::RichText::new(text).color(style::MUTED));
            ui.add_space(6.0);
            return None;
        }
        let mut picked = None;
        let mut group = None;
        for (index, entry) in entries.iter().enumerate() {
            if group != Some(entry.group) {
                group = Some(entry.group);
                ui.add_space(if index == 0 { 2.0 } else { 8.0 });
                ui.label(style::label(entry.group.heading()));
                ui.add_space(4.0);
            }
            let chosen = index == self.bar.chosen;
            let row = self.list_row(ui, entry, chosen);
            if chosen && moved {
                row.scroll_to_me(None);
            }
            if row.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                self.bar.chosen = index;
            }
            if row.clicked() {
                picked = Some(index);
            }
        }
        picked
    }

    /// One row: its icon, name, a muted detail, and on the right its keys or what it does.
    fn list_row(&self, ui: &mut egui::Ui, entry: &Entry, chosen: bool) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click());
        if chosen {
            ui.painter()
                .rect_filled(rect, style::INNER_CORNER, style::RAISED);
        }
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 8.0;
        self.entry_icon(&mut row, entry);
        row.add(
            egui::Label::new(entry.name.as_str())
                .selectable(false)
                .truncate(),
        );
        if !entry.detail.is_empty() {
            row.add(
                egui::Label::new(
                    egui::RichText::new(entry.detail.as_str())
                        .small()
                        .color(style::FAINT),
                )
                .selectable(false)
                .truncate(),
            );
        }
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if chosen {
                style::kbd(ui, "Enter");
            } else if let Some(keys) = &entry.keys {
                style::kbd(ui, keys);
            } else if let Some(verb) = verb(&entry.run) {
                ui.label(egui::RichText::new(verb).small().color(style::MUTED));
            }
        });
        response
    }

    /// A row's icon, 24 points: a target's own, a structure's or biome's, else its group's.
    fn entry_icon(&self, ui: &mut egui::Ui, entry: &Entry) {
        let world = self.world;
        match (&entry.run, world) {
            (Run::Nearest(target), Some(world)) => self.target_icon(ui, world, target),
            (Run::Structures(ids, _), Some(world)) => {
                let target = Target::Structure {
                    name: String::new(),
                    ids: ids.clone(),
                };
                self.target_icon(ui, world, &target);
            }
            (Run::Highlight(id, _), _) => {
                nearest_panel::swatch(ui, 24.0, spyglass::biome_colour(id));
            }
            (run, _) => {
                let tool = match run {
                    Run::GoTo(..) => Tool::Places,
                    Run::Layer(..) => Tool::Layers,
                    Run::Example(_) => Tool::Find,
                    Run::Command(command) => command_tool(*command),
                    _ => Tool::Find,
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
                icons::tool(tool, 15.0, style::MUTED).paint_at(
                    ui,
                    Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0)),
                );
            }
        }
    }

    /// What the bar lists now: on an empty bar, the recent commands, Actions and the examples
    /// (or, aimed from a block, everything to find); else everything that fits what's typed,
    /// ranked, with Go to first when it's a position.
    pub(super) fn bar_entries(&self) -> Vec<Entry> {
        let typed = self.bar.text.trim();
        let all = self.every_entry();
        if typed.is_empty() {
            if self.bar.aim.is_some() {
                return all
                    .into_iter()
                    .filter(|e| e.group == Group::FindNearest)
                    .collect();
            }
            let mut listed: Vec<Entry> = self
                .settings
                .recent_commands
                .iter()
                .filter_map(|key| all.iter().find(|e| e.recent_key() == *key))
                .map(|e| Entry {
                    group: Group::Recent,
                    ..e.clone()
                })
                .collect();
            listed.extend(
                all.into_iter()
                    .filter(|e| matches!(e.group, Group::Actions | Group::Examples)),
            );
            return listed;
        }
        let mut listed = Vec::new();
        if let Some((x, y, z)) = map::parse_goto(typed) {
            listed.push(Entry::new(
                Group::GoTo,
                format!("Go to {}", status_bar::block_position(x, y, z)),
                Run::GoTo(x, y, z),
            ));
        }
        listed.extend(commands::ranked(typed, all));
        listed
    }

    /// Everything the bar can list, in its groups' order.
    fn every_entry(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        if let Some(world) = self.world {
            let from = match self.bar.aim {
                Some([x, _, z]) => format!("from {}", status_bar::block_position(x, None, z)),
                None => "from the view's center".to_string(),
            };
            for (heading, target) in self.nearest_targets(world) {
                let kind = match heading {
                    "Structures" => "structure",
                    "Features" => "feature",
                    "Loot" => "Loot item",
                    _ => "biome",
                };
                entries.push(
                    Entry::new(
                        Group::FindNearest,
                        target.name(),
                        Run::Nearest(target.clone()),
                    )
                    .detail(format!("{kind} · {from}"))
                    .words(nearest_panel::target_ids(&target)),
                );
            }
            self.layer_entries(world, &mut entries);
        }
        let seed_shown = self.shown.is_some();
        entries.extend(
            commands::actions()
                .into_iter()
                .filter(|e| seed_shown || e.run != Run::Command(Command::CopySeed)),
        );
        for (index, (name, _)) in PRESETS.iter().enumerate() {
            entries.push(
                Entry::new(Group::Examples, *name, Run::Example(index))
                    .detail("Find in this seed")
                    .words("example query search"),
            );
        }
        entries
    }

    /// Layers' entries: each structure family to show or hide, each biome to highlight or not,
    /// and each layer that can be on here.
    fn layer_entries(&self, world: &World, entries: &mut Vec<Entry>) {
        let mut families: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in world
            .structures()
            .filter(|id| world.structure_generates(id))
        {
            families
                .entry(icons::family_name(id))
                .or_default()
                .push(id.to_string());
        }
        for (name, ids) in families {
            let all_on = ids
                .iter()
                .all(|id| self.settings.structures.iter().any(|s| s == id));
            let verb = if all_on { "Hide" } else { "Show" };
            let words = ids.join(" ");
            entries.push(
                Entry::new(
                    Group::Layers,
                    format!("{verb} {name}"),
                    Run::Structures(ids, !all_on),
                )
                .words(format!("{words} structure")),
            );
        }
        let mut biomes: Vec<&String> = world.biomes().iter().collect();
        biomes.sort_unstable_by_key(|id| spyglass::display_name(id));
        for id in biomes {
            let on = self.settings.highlight.iter().any(|h| h == id);
            let name = spyglass::display_name(id);
            let name = if on {
                format!("Stop highlighting {name}")
            } else {
                format!("Highlight {name}")
            };
            entries.push(
                Entry::new(Group::Layers, name, Run::Highlight(id.clone(), !on))
                    .words(format!("{id} biome")),
            );
        }
        for layer in Layer::ALL {
            if self.layer_here(layer) {
                let on = self.layer_flag(layer);
                entries.push(
                    Entry::new(Group::Layers, layer.name(), Run::Layer(layer, !on)).words("layer"),
                );
            }
        }
    }

    /// Whether `layer` can be on in the world shown, as Layers allows it.
    fn layer_here(&self, layer: Layer) -> bool {
        match layer {
            Layer::Spawn => self.spawn_allowed(),
            Layer::SlimeChunks => self.slime_allowed(),
            Layer::Generated => self.generated_allowed(),
            _ => true,
        }
    }

    /// Whether `layer` is on.
    fn layer_flag(&self, layer: Layer) -> bool {
        let s = &self.settings;
        match layer {
            Layer::Relief => s.relief,
            Layer::Surface => s.surface,
            Layer::Veins => s.veins,
            Layer::NoiseCaves => s.noise_caves,
            Layer::Carvers => s.carvers,
            Layer::Flowers => s.flowers,
            Layer::SlimeChunks => s.slime_chunks,
            Layer::Spawn => s.spawn,
            Layer::Generated => s.generated,
            Layer::Done => s.show_done,
            Layer::Ties => s.ties,
            Layer::CheckWithTerrain => s.confirm,
        }
    }

    /// Turns `layer` on or off.
    fn set_layer(&mut self, layer: Layer, on: bool) {
        let s = &mut self.settings;
        let flag = match layer {
            Layer::Relief => &mut s.relief,
            Layer::Surface => &mut s.surface,
            Layer::Veins => &mut s.veins,
            Layer::NoiseCaves => &mut s.noise_caves,
            Layer::Carvers => &mut s.carvers,
            Layer::Flowers => &mut s.flowers,
            Layer::SlimeChunks => &mut s.slime_chunks,
            Layer::Spawn => &mut s.spawn,
            Layer::Generated => &mut s.generated,
            Layer::Done => &mut s.show_done,
            Layer::Ties => &mut s.ties,
            Layer::CheckWithTerrain => &mut s.confirm,
        };
        *flag = on;
    }

    /// Runs a row of the list, remembers it among the recent, and closes the bar.
    pub(super) fn run_entry(&mut self, ctx: &egui::Context, entry: &Entry) {
        let aim = self.bar.aim;
        self.bar.close();
        ctx.memory_mut(|m| m.surrender_focus(egui::Id::unique("command bar")));
        if entry.group != Group::GoTo {
            commands::remember(&mut self.settings.recent_commands, entry.recent_key());
        }
        match &entry.run {
            Run::GoTo(x, y, z) => {
                self.settings.view.centre = [f64::from(*x) + 0.5, f64::from(*z) + 0.5];
                if let Some(y) = y {
                    self.settings.view.y = *y;
                }
            }
            Run::Nearest(target) => {
                self.nearest.target = Some(target.clone());
                self.nearest.from = aim;
                self.open_panel(Panel::Find);
                self.settings.panel.nearest = true;
                if let Some(world) = self.world {
                    match self.why_not_find(world) {
                        Some(why) => self.toast(ctx, toast::Toast::failure(why)),
                        None => {
                            let from = self.nearest_from();
                            self.locate(ctx, target.clone(), from);
                        }
                    }
                }
            }
            Run::Structures(ids, on) => {
                self.settings.structures.retain(|s| !ids.contains(s));
                if *on {
                    self.settings.structures.extend(ids.iter().cloned());
                    self.settings.structures.sort();
                }
                self.select();
            }
            Run::Highlight(id, on) => {
                self.settings.highlight.retain(|h| h != id);
                if *on {
                    self.settings.highlight.push(id.clone());
                    self.settings.highlight.sort();
                }
            }
            Run::Layer(layer, on) => self.set_layer(*layer, *on),
            Run::Command(command) => self.run_command(ctx, *command),
            Run::Example(index) => {
                if let Some((_, query)) = PRESETS.get(*index) {
                    self.settings.search.find = (*query).to_string();
                    self.settings.search.mode = search::Mode::ThisSeed;
                    self.settings.panel.nearest = false;
                    self.open_panel(Panel::Find);
                }
            }
        }
    }
}

/// The list's last line: how to choose, go to a position, and close.
fn footer(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        style::kbd(ui, "↑");
        style::kbd(ui, "↓");
        ui.label(egui::RichText::new("choose").small().color(style::FAINT));
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("Type x z or x y z to go there")
                .small()
                .color(style::FAINT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new("close").small().color(style::FAINT));
            style::kbd(ui, "Esc");
        });
    });
}

/// What a row without keys says it does, on the right.
fn verb(run: &Run) -> Option<&'static str> {
    match run {
        Run::Layer(_, true) => Some("Turn on"),
        Run::Layer(_, false) => Some("Turn off"),
        Run::Example(_) => Some("Open"),
        _ => None,
    }
}

/// A command's icon in the list.
fn command_tool(command: Command) -> Tool {
    match command {
        Command::CopySeed | Command::CopyCoordinates => Tool::Copy,
        Command::CopyViewLink => Tool::Link,
        Command::OpenWorld => Tool::Folder,
        Command::GetVersion | Command::OpenSettings => Tool::Settings,
        Command::ShowKeys => Tool::Keys,
        Command::AddMarker | Command::AddPortal => Tool::Places,
        _ => Tool::Find,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Running a row does what it says, closes the bar and remembers it, except a position.
    #[test]
    fn running_a_row_does_it_and_remembers_it() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        app.bar.summon(None, false);
        app.bar.text = "100 -20".to_string();
        let go = app.bar_entries()[0].clone();
        assert_eq!(go.run, Run::GoTo(100, None, -20));
        app.run_entry(&ctx, &go);
        assert_eq!(app.settings.view.centre, [100.5, -19.5]);
        assert!(!app.bar.open && app.bar.text.is_empty());
        assert!(app.settings.recent_commands.is_empty());

        let ids = vec!["minecraft:igloo".to_string()];
        let show = Entry::new(
            Group::Layers,
            "Show Igloo",
            Run::Structures(ids.clone(), true),
        );
        app.run_entry(&ctx, &show);
        assert_eq!(app.settings.structures, ids);
        let relief = Entry::new(Group::Layers, "Relief", Run::Layer(Layer::Relief, true));
        app.run_entry(&ctx, &relief);
        assert!(app.settings.relief);
        assert_eq!(
            app.settings.recent_commands,
            [relief.recent_key(), show.recent_key()]
        );
    }

    /// Opened from a block, a find starts there, in Find › Nearest.
    #[test]
    fn a_find_aimed_from_a_block_starts_there() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        app.bar.summon(Some([30, 64, -40]), false);
        let target = Target::Biome("minecraft:desert".to_string());
        let find = Entry::new(Group::FindNearest, "Desert", Run::Nearest(target.clone()));
        app.run_entry(&ctx, &find);
        assert_eq!(app.nearest.target, Some(target));
        assert_eq!(app.nearest.from, Some([30, 64, -40]));
        assert_eq!(app.settings.panel.open, Panel::Find);
        assert!(app.settings.panel.nearest);
        assert_eq!(app.bar.aim, None);
    }

    /// The empty bar lists the recent commands first, then Actions and the examples.
    #[test]
    fn the_empty_bar_lists_recent_first() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        let settings = commands::actions()
            .into_iter()
            .find(|e| e.run == Run::Command(Command::OpenSettings))
            .unwrap();
        app.settings.recent_commands = vec![settings.recent_key()];
        let listed = app.bar_entries();
        assert_eq!(listed[0].group, Group::Recent);
        assert_eq!(listed[0].name, "Settings");
        assert!(listed.iter().any(|e| e.group == Group::Examples));
    }
}
