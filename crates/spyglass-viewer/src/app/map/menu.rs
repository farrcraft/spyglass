//! The map's right-click menu (`docs/specs/viewer-design.md#map`): the block, then what can be
//! done to what was clicked, then at the block, each item with its key from the table of
//! commands.

use super::*;
use crate::app::commands::{self, Command};
use crate::icons::Tool;

impl App {
    /// The context menu after a right-click at the block it was on, and what it asks for, done.
    /// `y` is the view's height, which a find or portal from the block starts at.
    pub(super) fn context_menu(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        world: &World,
        y: i32,
    ) {
        let Some([bx, bz]) = self.menu_block else {
            return;
        };
        let menu_target = self.menu_target.clone();
        let menu_portal = self.menu_portal.clone();
        let biome = self.shown.as_ref().map(|shown| {
            if self.settings.surface && self.terrain_allowed() {
                shown.session.surface_biome_at([bx, bz]).biome
            } else {
                shown.session.biome_at([bx, y, bz]).biome
            }
        });
        let mut action = None;
        response.context_menu(|ui| {
            action = menu(
                ui,
                [bx, bz],
                biome.as_deref(),
                menu_target.as_ref(),
                menu_portal.as_ref(),
                world,
            );
        });
        match action {
            Some(Action::FindFrom) => self.bar.summon(Some([bx, y, bz]), false),
            Some(Action::Centre) => {
                self.settings.view.centre = [f64::from(bx) + 0.5, f64::from(bz) + 0.5];
            }
            Some(Action::AddMarker) => self.add_marker([bx, bz]),
            Some(Action::AddPortal) => self.add_portal([bx, y, bz]),
            Some(Action::LinkArea(what)) => self.show_link_area(ui.ctx(), what),
            Some(Action::Edit(id)) => self.editing = Some(id),
            Some(Action::MarkerDone(id, done)) => self.change_marker(&id, |m| m.done = done),
            Some(Action::Delete(id)) => self.delete_marker(ui.ctx(), &id),
            Some(Action::Done(place, done)) => self.set_done(ui.ctx(), &place, done),
            Some(Action::CopyCoordinates) => self.copy_coordinates(ui.ctx(), [bx, bz]),
            None => {}
        }
    }
}

/// The context menu's contents at block `[bx, bz]`, whose biome is `biome`, for `target` if
/// the right-click was on one (and whether it's done), and `portal` if it was on a portal; what
/// was asked for.
pub(super) fn menu(
    ui: &mut egui::Ui,
    [bx, bz]: [i32; 2],
    biome: Option<&str>,
    target: Option<&(MenuTarget, bool)>,
    portal: Option<&portal_layer::PortalRef>,
    world: &World,
) -> Option<Action> {
    ui.set_min_width(250.0);
    let mut action = None;
    let mut pick = |ui: &mut egui::Ui, button: egui::Response, chosen: Action| {
        if button.clicked() {
            action = Some(chosen);
            ui.close();
        }
    };
    ui.label(style::mono(status_bar::block_position(bx, None, bz)));
    if let Some(biome) = biome {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let [r, g, b] = spyglass::biome_colour(biome);
            let (swatch, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
            ui.painter()
                .rect_filled(swatch, 2.0, Color32::from_rgb(r, g, b));
            ui.label(
                egui::RichText::new(spyglass::display_name(biome))
                    .small()
                    .color(style::MUTED),
            );
        });
    }
    ui.separator();

    // What was clicked on, first: it's what the click was most likely for.
    let mut on_something = false;
    match target {
        Some((MenuTarget::Marker(id), done)) => {
            let done_item = item(
                ui,
                Some(Tool::Check),
                done_name(*done),
                Some(Command::MarkDone),
            );
            pick(ui, done_item, Action::MarkerDone(id.clone(), !done));
            let edit = item(ui, Some(Tool::Places), "Edit marker", None);
            pick(ui, edit, Action::Edit(id.clone()));
            let delete = item(ui, Some(Tool::Close), "Delete marker", None);
            pick(ui, delete, Action::Delete(id.clone()));
            on_something = true;
        }
        Some((MenuTarget::Place(place), done)) => {
            let done_item = item(
                ui,
                Some(Tool::Check),
                done_name(*done),
                Some(Command::MarkDone),
            );
            pick(ui, done_item, Action::Done(place.clone(), !done));
            on_something = true;
        }
        None => {}
    }
    if let Some(portal) = portal
        && world.dimension_kind() != Dimension::End
    {
        let link = item(ui, Some(Tool::Link), "Show its link area", None).on_hover_text(
            "Where in the other dimension a new portal would link to this one, at the view's \
             height",
        );
        pick(ui, link, Action::LinkArea(portal.clone()));
        on_something = true;
    }
    if on_something {
        ui.separator();
    }

    let find = command_item(ui, Tool::Find, Command::FindNearestHere)
        .on_hover_text("Opens the command bar, finding from this block");
    pick(ui, find, Action::FindFrom);
    let marker = command_item(ui, Tool::Places, Command::AddMarker);
    pick(ui, marker, Action::AddMarker);
    let portal = command_item(ui, Tool::Plus, Command::AddPortal)
        .on_hover_text("A Nether portal marker, its lowest block here at the view's height");
    pick(ui, portal, Action::AddPortal);
    ui.separator();
    let centre = command_item(ui, Tool::World, Command::CenterHere);
    pick(ui, centre, Action::Centre);
    let copy = command_item(ui, Tool::Copy, Command::CopyCoordinates)
        .on_hover_text("As x ~ z, ready for /tp");
    pick(ui, copy, Action::CopyCoordinates);
    action
}

/// "Mark done", or "Mark not done" for something done.
fn done_name(done: bool) -> &'static str {
    if done { "Mark not done" } else { "Mark done" }
}

/// A menu item for `command`: its icon, its name, and its keys on the right.
fn command_item(ui: &mut egui::Ui, icon: Tool, command: Command) -> egui::Response {
    item(
        ui,
        Some(icon),
        commands::spec_of(command).name,
        Some(command),
    )
}

/// A menu item: `icon`, `text`, and the keys of the command `keys` on the right, if any.
fn item(
    ui: &mut egui::Ui,
    icon: Option<Tool>,
    text: &str,
    keys: Option<Command>,
) -> egui::Response {
    let mut button = match icon {
        Some(icon) => egui::Button::image_and_text(icons::tool(icon, 15.0, style::MUTED), text),
        None => egui::Button::new(text),
    };
    if let Some(keys) = keys.and_then(commands::keys) {
        button = button.shortcut_text(egui::RichText::new(keys).small().color(style::FAINT));
    }
    ui.add(button)
}

/// What the map's context menu asked for.
pub(in crate::app) enum Action {
    /// Open the command bar, finding from the block clicked.
    FindFrom,
    /// Center the map on the block clicked.
    Centre,
    /// Add a marker at the block clicked.
    AddMarker,
    /// Add a portal marker at the block clicked, at the view's height.
    AddPortal,
    /// Show the link area of this portal.
    LinkArea(portal_layer::PortalRef),
    /// Edit the marker with this id.
    Edit(String),
    /// Mark the marker with this id done or not.
    MarkerDone(String, bool),
    /// Delete the marker with this id.
    Delete(String),
    /// Mark a place done or not.
    Done(Place, bool),
    /// Copy the block clicked's coordinates.
    CopyCoordinates,
}
