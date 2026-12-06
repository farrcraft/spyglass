//! The rail (the viewer design's layout): Layers, Find, Places, Area and World, each an icon with
//! its name under it, and Keys at the bottom. The chosen one's panel opens beside the rail;
//! clicking it again, or `[`, folds the panel away and gives the map the room. Which panel is
//! chosen, the fold and the panel's width are kept in the settings.

use std::ops::RangeInclusive;

use super::commands::{self, Command};
use super::*;
use crate::icons::{self, Tool};
use crate::style;

/// The rail's width, in points.
pub(super) const WIDTH: f32 = 68.0;
/// The panel's width until the user drags its edge.
pub(super) const PANEL_WIDTH: f32 = 328.0;
/// How narrow and how wide the panel can be dragged.
pub(super) const PANEL_WIDTHS: RangeInclusive<f32> = 280.0..=460.0;
/// A window narrower than this at start opens with the panel folded, so the map has room: the
/// smallest window, 640 wide, would otherwise be half panel.
const FOLDED_BELOW: f32 = 900.0;
/// Each item's height, its icon, its name and their margins, when the window is tall enough.
const ITEM_HEIGHT: f32 = 54.0;
/// The least an item shrinks to in a short window, so all six fit at the smallest, 400 high.
const ITEM_SHORTEST: f32 = 44.0;
/// Space above the first item and below Keys.
const RAIL_MARGIN: f32 = 6.0;
/// Space between items.
const ITEM_GAP: f32 = 2.0;
/// The icons' size, in points.
const ICON: f32 = 20.0;
/// Between an item's icon and its name.
const LABEL_GAP: f32 = 3.0;

/// The panels, in the rail's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum Panel {
    /// What the map shows.
    #[default]
    Layers,
    /// The nearest of something, places in the seed shown, and seed searches.
    Find,
    /// The user's markers and done places.
    Places,
    /// What's in an area: biome shares, structures by type and biome patches.
    Area,
    /// The Minecraft world shown, or an invitation to open one.
    World,
}

impl Panel {
    /// Every panel, top to bottom.
    pub(super) const ALL: [Panel; 5] = [
        Panel::Layers,
        Panel::Find,
        Panel::Places,
        Panel::Area,
        Panel::World,
    ];

    /// Its name, under its icon and in its header.
    pub(super) fn name(self) -> &'static str {
        match self {
            Panel::Layers => "Layers",
            Panel::Find => "Find",
            Panel::Places => "Places",
            Panel::Area => "Area",
            Panel::World => "World",
        }
    }

    fn icon(self) -> Tool {
        match self {
            Panel::Layers => Tool::Layers,
            Panel::Find => Tool::Find,
            Panel::Places => Tool::Places,
            Panel::Area => Tool::Area,
            Panel::World => Tool::World,
        }
    }
}

/// The panel beside the rail, as the user left it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct PanelSettings {
    /// The panel chosen: open, or the one that comes back when unfolded.
    pub(super) open: Panel,
    /// Whether the panel is folded away, leaving only the rail.
    pub(super) folded: bool,
    /// The panel's width, in points, edges included.
    pub(super) width: f32,
    /// Whether Find shows Nearest, rather than the query search's own mode (In this seed or
    /// Seeds, which the search settings keep).
    pub(super) nearest: bool,
}

impl Default for PanelSettings {
    fn default() -> Self {
        PanelSettings {
            open: Panel::default(),
            folded: false,
            width: PANEL_WIDTH,
            nearest: false,
        }
    }
}

/// What an item shows over its icon's corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Badge {
    /// Nothing.
    None,
    /// A count, shown when it isn't 0.
    Count(usize),
    /// Warnings, in the warning color, shown when there are some.
    Warnings(usize),
    /// Something running: a spinner.
    Busy,
}

impl App {
    /// The rail: each panel's item, and Keys at the bottom.
    pub(super) fn rail(&mut self, ui: &mut egui::Ui) {
        let panel = self.settings.panel;
        // Six items: the panels and Keys, shrunk to fit a short window.
        let items = Panel::ALL.len() as f32 + 1.0;
        let room = ui.available_height() - 2.0 * RAIL_MARGIN - (items - 1.0) * ITEM_GAP;
        let height = (room / items).clamp(ITEM_SHORTEST, ITEM_HEIGHT);
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = ITEM_GAP;
            ui.add_space(RAIL_MARGIN);
            for item in Panel::ALL {
                let selected = item == panel.open && !panel.folded;
                let badge = self.badge(item);
                let response = rail_item(ui, height, item.icon(), item.name(), badge, selected)
                    .on_hover_text(if selected {
                        commands::hint(Command::FoldPanel)
                    } else {
                        item.name().to_string()
                    });
                if response.clicked() {
                    self.choose_panel(item);
                }
            }
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.add_space(RAIL_MARGIN);
            let keys = rail_item(ui, height, Tool::Keys, "Keys", Badge::None, self.keys_open)
                .on_hover_text(commands::hint(Command::ShowKeys));
            if keys.clicked() {
                self.keys_open = !self.keys_open;
            }
        });
    }

    /// Clicking `panel` in the rail: the chosen one folds or unfolds, another opens.
    pub(super) fn choose_panel(&mut self, panel: Panel) {
        let settings = &mut self.settings.panel;
        if settings.open == panel {
            settings.folded = !settings.folded;
        } else {
            settings.open = panel;
            settings.folded = false;
        }
    }

    /// Opens `panel`, unfolded, whatever was open: something asked to show it.
    pub(super) fn open_panel(&mut self, panel: Panel) {
        self.settings.panel.open = panel;
        self.settings.panel.folded = false;
    }

    /// Folds the panel when the window starts too narrow for it and the map.
    pub(super) fn fold_if_narrow(&mut self, width: f32) {
        if width < FOLDED_BELOW {
            self.settings.panel.folded = true;
        }
    }

    /// What `panel`'s item shows: Find its active mode's results, Places the markers here,
    /// World the shown world's warnings, and a spinner for work running.
    fn badge(&self, panel: Panel) -> Badge {
        match panel {
            Panel::Layers => Badge::None,
            Panel::Find => self.find_badge(),
            Panel::Places => {
                let dimension = self.world.map(|w| w.dimension_kind().id());
                Badge::Count(self.here().map_or(0, |h| {
                    h.live_markers()
                        .filter(|m| Some(m.dimension.as_str()) == dimension)
                        .count()
                }))
            }
            Panel::Area if self.area.busy() => Badge::Busy,
            Panel::Area => Badge::None,
            Panel::World => Badge::Warnings(self.world_warnings()),
        }
    }

    /// Find's badge: its active mode's work running, or its results.
    fn find_badge(&self) -> Badge {
        if self.settings.panel.nearest {
            return match (&self.locating, &self.found) {
                (Some(_), _) => Badge::Busy,
                (None, Some(Ok(found))) => Badge::Count(found.hits.len()),
                _ => Badge::None,
            };
        }
        match self.settings.search.mode {
            search::Mode::ThisSeed => match &self.find_run {
                Some(run) if run.running.is_some() => Badge::Busy,
                Some(run) => run
                    .outcome
                    .as_ref()
                    .and_then(|o| o.as_ref().ok())
                    .map_or(Badge::None, |o| Badge::Count(o.matches.len())),
                None => Badge::None,
            },
            search::Mode::Seeds => match &self.search_run {
                Some(run) if run.running.is_some() => Badge::Busy,
                Some(run) => run
                    .outcome
                    .as_ref()
                    .and_then(|o| o.as_ref().ok())
                    .map_or(Badge::None, |o| Badge::Count(o.hits.len())),
                None => Badge::None,
            },
        }
    }

    /// What's open around the keyboard list now.
    fn around(&self, ctx: &egui::Context) -> Around {
        Around {
            panel: (!self.settings.panel.folded).then_some(self.settings.panel.open),
            settings: self.settings_open,
            switcher: self.switcher_open,
            bar: self.bar.open,
            popup: egui::Popup::is_any_open(ctx),
            world: self.world_key.clone(),
        }
    }

    /// Closes the keyboard list when something else has opened since it did: a panel, Settings,
    /// the world switcher, the command bar, a menu, or another world. It's a sheet over the
    /// window, and left open it ends up over or under what opened.
    fn close_keys_if_overtaken(&mut self, ctx: &egui::Context) {
        if !self.keys_open {
            self.keys_around = None;
            return;
        }
        let now = self.around(ctx);
        match &self.keys_around {
            None => self.keys_around = Some(now),
            Some(then) if *then != now => {
                self.keys_open = false;
                self.keys_around = None;
            }
            Some(_) => {}
        }
    }

    /// The keyboard list, from the rail's Keys or `?`: each command in the table that has keys.
    pub(super) fn keys_window(&mut self, ctx: &egui::Context) {
        self.close_keys_if_overtaken(ctx);
        let mut open = self.keys_open;
        // Esc closes it, as it does Settings and the command bar, unless a text field has it.
        if open
            && ctx.memory(|m| m.focused().is_none())
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            open = false;
        }
        egui::Window::new("Keyboard shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(WIDTH + 8.0, -40.0))
            .show(ctx, |ui| {
                keyboard_grid(ui);
                ui.add_space(4.0);
                style::hint(ui, "Map keys work when no text field has focus.");
            });
        self.keys_open = open;
    }
}

/// What's open around the keyboard list, which it closes for when any of it changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Around {
    /// The panel shown, if it isn't folded.
    panel: Option<Panel>,
    settings: bool,
    switcher: bool,
    /// The command bar's list.
    bar: bool,
    /// Any menu or popover.
    popup: bool,
    /// The world shown.
    world: Option<WorldKey>,
}

/// The keyboard list, keycaps beside what they do: in its window and in Settings.
pub(super) fn keyboard_grid(ui: &mut egui::Ui) {
    egui::Grid::new("keys")
        .num_columns(2)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            for (keys, does) in keyboard_list() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for key in keys.split("  ") {
                        style::kbd(ui, key);
                    }
                });
                ui.label(does);
                ui.end_row();
            }
        });
}

/// The keyboard list's rows: keys, keycaps separated by two spaces, and what they do. Next and
/// previous result share a row, as N and P.
fn keyboard_list() -> Vec<(String, &'static str)> {
    let mut rows = Vec::new();
    for spec in commands::TABLE.iter().filter(|s| !s.key.is_empty()) {
        match spec.command {
            Command::NextResult => rows.push((
                format!(
                    "{}  {}",
                    spec.keys(),
                    commands::spec_of(Command::PreviousResult).keys()
                ),
                "Next, previous result",
            )),
            Command::PreviousResult => {}
            _ => rows.push((spec.keys(), list_name(spec.command, spec.name))),
        }
    }
    rows
}

/// What the keyboard list calls a command, where its name elsewhere doesn't say it's at the
/// pointer.
fn list_name(command: Command, name: &'static str) -> &'static str {
    match command {
        Command::AddMarker => "Add a marker at the pointer",
        Command::FindNearestHere => "Find nearest from the pointer",
        Command::MarkDone => "Mark what's under the pointer done",
        Command::CopyCoordinates => "Copy the pointer's coordinates",
        Command::ShowKeys => "Show this list",
        _ => name,
    }
}

/// One rail item, `height` high: its icon over its name, the chosen one raised with the accent
/// bar on the rail's left edge, and `badge` on the icon's corner.
fn rail_item(
    ui: &mut egui::Ui,
    height: f32,
    icon: Tool,
    name: &str,
    badge: Badge,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(WIDTH - 12.0, height), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, style::CONTROL_CORNER, style::RAISED);
        let bar = Rect::from_min_size(
            egui::pos2(ui.max_rect().left() - 6.0 + 0.5, rect.top() + 12.0),
            egui::vec2(3.0, rect.height() - 24.0),
        );
        painter.rect_filled(bar, style::ROUND, style::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(rect, style::CONTROL_CORNER, style::SURFACE);
    }
    let ink = if selected || response.hovered() {
        style::TEXT
    } else {
        style::MUTED
    };
    // The icon and the name as one block, centered in the item whatever its height.
    let font = style::font(ui.ctx(), egui::TextStyle::Small);
    let label = painter.layout_no_wrap(name.to_string(), font.clone(), ink);
    let block = ICON + LABEL_GAP + label.size().y;
    let top = rect.top() + (rect.height() - block) / 2.0;
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.center().x, top + ICON / 2.0),
        egui::vec2(ICON, ICON),
    );
    icons::tool(icon, ICON, ink).paint_at(ui, icon_rect);
    painter.galley(
        egui::pos2(
            rect.center().x - label.size().x / 2.0,
            icon_rect.bottom() + LABEL_GAP,
        ),
        label,
        ink,
    );
    let corner = icon_rect.right_top() + egui::vec2(2.0, 0.0);
    match badge {
        Badge::Busy => {
            // Where a count's pill sits, a disc of its color with the spinner inside, so the
            // spinner's arc stays clear of the icon.
            let centre = corner + egui::vec2(4.0, 1.0);
            painter.circle_filled(centre, 8.0, style::BORDER);
            let spinner = Rect::from_center_size(centre, egui::vec2(10.0, 10.0));
            egui::Spinner::new().size(10.0).paint_at(ui, spinner);
        }
        Badge::Count(n) | Badge::Warnings(n) if n > 0 => {
            let text = if n > 999 {
                "999+".to_string()
            } else {
                n.to_string()
            };
            let color = if matches!(badge, Badge::Warnings(_)) {
                style::WARN
            } else {
                style::TEXT
            };
            let galley = painter.layout_no_wrap(text, font, color);
            let pill = Rect::from_min_size(
                corner - egui::vec2(4.0, 6.0),
                galley.size() + egui::vec2(8.0, 0.0),
            );
            painter.rect_filled(pill, pill.height() / 2.0, style::BORDER);
            painter.galley(pill.min + egui::vec2(4.0, 0.0), galley, color);
        }
        _ => {}
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clicking the chosen panel folds it and clicking again unfolds it; clicking another opens
    /// that one, unfolded.
    #[test]
    fn clicking_the_chosen_panel_folds_it() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        assert_eq!(app.settings.panel.open, Panel::Layers);
        app.choose_panel(Panel::Layers);
        assert!(app.settings.panel.folded);
        app.choose_panel(Panel::Layers);
        assert!(!app.settings.panel.folded);
        app.choose_panel(Panel::Layers);
        app.choose_panel(Panel::Find);
        assert_eq!(app.settings.panel.open, Panel::Find);
        assert!(!app.settings.panel.folded);
    }

    /// The panel chosen, its fold and its width are in the settings eframe saves, and come
    /// back from them.
    #[test]
    fn the_fold_and_width_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        app.settings.panel = PanelSettings {
            open: Panel::Area,
            folded: true,
            width: 401.0,
            nearest: true,
        };
        let saved = serde_json::to_string(&app.settings).unwrap();
        let settings: Settings = serde_json::from_str(&saved).unwrap();
        let again = App::with(&ctx, Some(settings), Some(dir.path().to_path_buf()));
        assert_eq!(again.settings.panel, app.settings.panel);
    }

    /// The keyboard list closes when the world switcher, Settings or another panel opens.
    #[test]
    fn the_keyboard_list_closes_when_something_else_opens() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());
        let open_keys = |app: &mut App| {
            app.keys_open = true;
            app.close_keys_if_overtaken(&ctx);
            app.close_keys_if_overtaken(&ctx);
            assert!(app.keys_open, "nothing else opened");
        };
        open_keys(&mut app);
        app.switcher_open = true;
        app.close_keys_if_overtaken(&ctx);
        assert!(!app.keys_open, "the world switcher opened");
        app.switcher_open = false;
        open_keys(&mut app);
        app.settings_open = true;
        app.close_keys_if_overtaken(&ctx);
        assert!(!app.keys_open, "Settings opened");
        app.settings_open = false;
        open_keys(&mut app);
        app.open_panel(Panel::World);
        app.close_keys_if_overtaken(&ctx);
        assert!(!app.keys_open, "World opened");
    }

    /// Settings saved before the rail open on Layers, unfolded, at the default width.
    #[test]
    fn older_settings_get_the_default_panel() {
        let settings: Settings = serde_json::from_str(r#"{"seed": "5"}"#).unwrap();
        assert_eq!(settings.panel, PanelSettings::default());
    }
}
