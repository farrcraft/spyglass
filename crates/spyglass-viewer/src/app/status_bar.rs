//! The status bar (the viewer design's layout): on the left, what's under the pointer, its
//! position, chunk, biome and flower; on the right, the work going on, an unchecked version,
//! whether terrain checking is on, and Shortcuts. The right side is laid out first, so in a
//! narrow window the left gives way to it rather than running under it.

use super::*;
use crate::icons::{self, Tool};
use crate::style;

/// The status bar's height, in points.
pub(super) const HEIGHT: f32 = 30.0;
/// Below this bar width, the chunk goes and the right side's labels shorten.
const NARROW: f32 = 800.0;
/// Between the groups on each side.
const GROUP_GAP: f32 = 14.0;

impl App {
    /// The bar under the map.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let narrow = rect.width() < NARROW;
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        right.spacing_mut().item_spacing.x = GROUP_GAP;
        self.status_right(&mut right, narrow);
        let left_end = (right.min_rect().left() - GROUP_GAP).max(rect.left());
        let left_rect = Rect::from_min_max(rect.min, egui::pos2(left_end, rect.bottom()));
        let mut left = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        left.set_clip_rect(left_rect.intersect(ui.clip_rect()));
        left.spacing_mut().item_spacing.x = GROUP_GAP;
        self.status_left(&mut left, narrow);
        ui.advance_cursor_after_rect(rect);
    }

    /// The block under the pointer, its chunk, biome and flower; or, with the pointer off the
    /// map, how to move it.
    fn status_left(&self, ui: &mut egui::Ui, narrow: bool) {
        let (Some([x, z]), Some(shown)) = (self.cursor, &self.shown) else {
            let hint = if narrow {
                "Drag to move · scroll to zoom"
            } else {
                "Drag to move · scroll to zoom · right-click for more"
            };
            ui.label(egui::RichText::new(hint).color(style::FAINT));
            return;
        };
        let session = &shown.session;
        let height = session.height_at([x, z], Heightmap::WorldSurfaceWg);
        ui.label(style::mono(block_position(x, Some(height), z)))
            .on_hover_text("The block under the pointer: y is the terrain's height");
        if !narrow {
            ui.label(
                style::mono(format!("chunk {}, {}", signed(x >> 4), signed(z >> 4)))
                    .color(style::MUTED),
            );
        }
        let surface = self.settings.surface && self.terrain_allowed();
        let at = if surface {
            session.surface_biome_at([x, z])
        } else {
            session.biome_at([x, self.settings.view.y, z])
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let [r, g, b] = spyglass::biome_colour(&at.biome);
            let (swatch, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            ui.painter()
                .rect_filled(swatch, 2.0, Color32::from_rgb(r, g, b));
            let name = spyglass::display_name(&at.biome);
            if at.tied.is_empty() {
                ui.label(name).on_hover_text(&at.biome);
            } else {
                let tied: Vec<String> = at.tied.iter().map(|b| spyglass::display_name(b)).collect();
                ui.label(format!("{name} (tied: {})", tied.join(", ")));
            }
        });
        if self.settings.flowers {
            let y = self.settings.view.y;
            if let Ok(answer) = session.flower_at([x, y, z]) {
                ui.label(map::flower_summary(&answer))
                    .on_hover_text(format!("What bone meal grows at y {y}"));
            }
        }
    }

    /// Right to left: Shortcuts, terrain checking, an unchecked version, then the work going
    /// on and a warning when there are too many structures to show.
    fn status_right(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let shortcuts = if narrow { "?" } else { "? Shortcuts" };
        if ui
            .add(egui::Button::new(egui::RichText::new(shortcuts).color(style::MUTED)).frame(false))
            .on_hover_text("The keyboard shortcuts")
            .clicked()
        {
            self.keys_open = !self.keys_open;
        }
        let (text, color) = terrain_label(self.settings.confirm, narrow);
        if ui
            .add(egui::Button::new(egui::RichText::new(text).color(color)).frame(false))
            .on_hover_text(
                "Whether the map checks structures with terrain, so those that can't generate \
                 aren't shown. Click to change it in Layers.",
            )
            .clicked()
        {
            self.open_panel(Panel::Layers);
        }
        if let Some(unchecked) = self.unchecked_version() {
            let label = if narrow {
                "Unchecked"
            } else {
                "Unchecked version"
            };
            ui.add(
                egui::Button::image_and_text(
                    icons::tool(Tool::Warning, 13.0, style::WARN),
                    egui::RichText::new(label).color(style::WARN),
                )
                .frame(false),
            )
            .on_hover_text(unchecked);
        }
        if let Some(running) = &self.extracting {
            // Right to left: Stop, then what's happening.
            if !running.stopping()
                && ui
                    .add(style::button("Stop", style::ButtonKind::Ghost).small())
                    .on_hover_text("Stop getting this version; nothing of it is kept")
                    .clicked()
            {
                running.stop();
            }
            let what = if running.stopping() {
                format!("Stopping getting {}…", running.version)
            } else {
                format!("Getting {}: {}", running.version, running.step())
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spinner();
                ui.label(egui::RichText::new(what).color(style::MUTED));
            });
        }
        let work = self.work_in_progress();
        if !work.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spinner();
                ui.label(egui::RichText::new(work.join(" · ")).color(style::MUTED));
            });
        }
        if self.too_many_markers {
            ui.colored_label(style::WARN, "Too many structures here; zoom in")
                .on_hover_text("The map shows structures only where there are few enough to see");
        }
    }

    /// The work going on that the status bar lists, left to right.
    pub(super) fn work_in_progress(&self) -> Vec<String> {
        let mut work = Vec::new();
        if self.inspecting.is_some() {
            work.push("Reading the world…".to_string());
        }
        if self.exporting.is_some() {
            work.push("Saving the image…".to_string());
        }
        let pending = self.pool.pending();
        if pending > 0 {
            let tiles = if pending == 1 { "tile" } else { "tiles" };
            work.push(format!("Drawing, {pending} {tiles} left"));
        }
        work
    }
}

/// What the status bar says of terrain checking, and in what color: on is plain, off is faint.
fn terrain_label(on: bool, narrow: bool) -> (&'static str, Color32) {
    match (on, narrow) {
        (true, false) => ("Terrain checked", style::MUTED),
        (true, true) => ("Terrain on", style::MUTED),
        (false, false) => ("Terrain not checked", style::FAINT),
        (false, true) => ("Terrain off", style::FAINT),
    }
}

/// A block position as the viewer shows it: `x 352  y 64  z −144`, two spaces between the
/// parts and a true minus sign, for monospace.
pub(super) fn block_position(x: i32, y: Option<i32>, z: i32) -> String {
    match y {
        Some(y) => format!("x {}  y {}  z {}", signed(x), signed(y), signed(z)),
        None => format!("x {}  z {}", signed(x), signed(z)),
    }
}

/// A number with a true minus sign (U+2212) when it's negative, as the viewer shows numbers.
fn signed(n: i32) -> String {
    if n < 0 {
        format!("\u{2212}{}", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_use_the_spec_s_format() {
        assert_eq!(block_position(352, None, -144), "x 352  z \u{2212}144");
        assert_eq!(
            block_position(176, Some(64), -176),
            "x 176  y 64  z \u{2212}176"
        );
        assert_eq!(
            block_position(i32::MIN, Some(-64), 0),
            "x \u{2212}2147483648  y \u{2212}64  z 0"
        );
    }

    #[test]
    fn terrain_checking_says_on_or_off() {
        assert_eq!(terrain_label(true, false).0, "Terrain checked");
        assert_eq!(terrain_label(false, false).0, "Terrain not checked");
        assert_eq!(terrain_label(true, true).0, "Terrain on");
    }
}
