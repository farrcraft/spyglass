//! The zoom rule: the layers that are drawn only up to a scale, and how their controls behave
//! past it. Past its limit a layer's control is greyed, its hover text says how far to zoom in,
//! and a layer that's on stays on, paused: nothing in the settings changes, so it draws again
//! on zooming back in. The map, the jobs and the side panel all ask here, so they can't
//! disagree. The limits are the library's, except structure bounds', which are the viewer's.

use eframe::egui;

use crate::style;

/// The largest scale, in blocks per pixel, a layer is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit(pub u32);

/// Ore veins, noise caves and carver caves: the library draws them up to 1:4.
pub const UNDERGROUND: Limit = Limit(spyglass::MAX_UNDERGROUND_SCALE);
/// Features: each chunk they could be in is placed, so only up close.
pub const FEATURES: Limit = Limit(spyglass::MAX_FEATURE_SCALE);
/// Loot containers, which place chunks as features do.
pub const LOOT: Limit = Limit(spyglass::MAX_FEATURE_SCALE);
/// Slime chunks: a square per chunk.
pub const SLIME_CHUNKS: Limit = Limit(spyglass::MAX_SLIME_SCALE);
/// A save's generated chunks, and their time played, drawn as slime chunks are.
pub const GENERATED: Limit = Limit(spyglass::MAX_SLIME_SCALE);
/// Jigsaw and mineshaft bounds, when confirmed: the viewer's own limit, since the library lays
/// a structure out at any scale, but each one shown is a job and their outlines crowd the map.
pub const BOUNDS: Limit = Limit(4);

/// Whether features and loot containers found earlier are drawn past their limit, from the
/// regions already cached, up to [`FOUND_REACH`] times it. Each region drawn is outlined where
/// it meets one not looked at, and those are hatched, so an empty region reads as "nothing
/// here" and a hatched one as "not looked at". Nothing new is computed past the limit
/// (`docs/specs/render.md#reuse-across-scales`).
pub const DRAW_FOUND: bool = true;

/// How many times its limit's scale a layer's points found earlier are drawn out to: 1:4 for
/// features and loot, one step out. At 1:8 dungeons, as dense as features get, pile into one
/// blob, and the hatch covers most of the map.
pub const FOUND_REACH: u32 = 2;

impl Limit {
    /// Whether the layer is drawn at `scale`.
    pub fn shows(self, scale: u32) -> bool {
        scale <= self.0
    }

    /// Whether points found earlier are drawn at `scale`, past the limit: for the layers whose
    /// points are kept by region, features and loot.
    pub fn draws_found(self, scale: u32) -> bool {
        DRAW_FOUND && !self.shows(scale) && scale <= self.0.saturating_mul(FOUND_REACH)
    }

    /// How far to zoom in: "Zoom to 1:4 or closer".
    pub fn hint(self) -> String {
        format!("Zoom to 1:{} or closer", self.0)
    }

    /// The pill on a paused layer's row: "Zoom to 1:4".
    pub fn pill(self) -> String {
        format!("Zoom to 1:{}", self.0)
    }
}

/// One row of the Layers panel: what a layer switch needs to draw itself.
pub struct Row<'a> {
    /// The layer's name.
    pub label: &'a str,
    /// What it shows, behind the row's "i".
    pub info: &'a str,
    /// The scale it's drawn to, if it has one.
    pub limit: Option<Limit>,
    /// Why it can't show here at all ("Overworld only"), said in the row where the switch
    /// would be.
    pub unavailable: Option<&'a str>,
}

impl<'a> Row<'a> {
    /// A row for a layer drawn at any scale, everywhere.
    pub fn new(label: &'a str, info: &'a str) -> Self {
        Row {
            label,
            info,
            limit: None,
            unavailable: None,
        }
    }

    /// Drawn only up to `limit`.
    pub fn limit(self, limit: Limit) -> Self {
        Row {
            limit: Some(limit),
            ..self
        }
    }

    /// Unable to show here, for `why`, if there's a reason.
    pub fn unavailable(self, why: Option<&'a str>) -> Self {
        Row {
            unavailable: why,
            ..self
        }
    }
}

/// A layer's row, by the zoom rule: its label and "i", then its switch, greyed past its limit at
/// `scale` with hover text saying how far to zoom in, and a "Zoom to 1:N" pill while it's on
/// there. A layer that can't show here says why in place of the switch.
pub fn layer(ui: &mut egui::Ui, on: &mut bool, row: Row<'_>, scale: u32) -> egui::Response {
    if let Some(why) = row.unavailable {
        return ui
            .horizontal(|ui| {
                ui.set_min_height(style::SMALL_HEIGHT);
                ui.add(
                    egui::Label::new(egui::RichText::new(row.label).color(style::FAINT))
                        .selectable(false),
                );
                style::info(ui, row.info);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(why).small().color(style::FAINT))
                            .truncate(),
                    )
                })
                .inner
            })
            .inner;
    }
    let past = row.limit.filter(|limit| !limit.shows(scale));
    let why = past.map(|limit| match found_note(limit, scale) {
        Some(note) => format!("{} to see it. {note}", limit.hint()),
        None => format!("{} to see it.", limit.hint()),
    });
    let paused = past.is_some() && *on;
    style::enabled_or(ui, why.as_deref(), |ui| {
        style::toggle(ui, on, row.label, |ui| {
            style::info(ui, row.info);
            if let (true, Some(limit)) = (paused, past) {
                style::paused_pill(ui, limit.pill());
            }
        })
    })
}

/// What a folded group of layers says: "Off", how many are on, and how far to zoom in when
/// any that's on is past `limit` ("2 on · Zoom to 1:4").
pub fn summary(on: usize, paused: usize, limit: Limit) -> String {
    match (on, paused) {
        (0, _) => "Off".to_string(),
        (on, 0) => format!("{on} on"),
        (on, _) => format!("{on} on · {}", limit.pill()),
    }
}

/// What's drawn of a layer paused by `limit` at `scale`, when points found earlier are: for
/// the hover text.
pub fn found_note(limit: Limit, scale: u32) -> Option<&'static str> {
    limit.draws_found(scale).then_some(
        "What's drawn was found earlier, closer in: outlined where it was looked for, \
         hatched where it wasn't.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_is_shown_to_its_scale_and_not_past_it() {
        for limit in [UNDERGROUND, FEATURES, LOOT, SLIME_CHUNKS, GENERATED, BOUNDS] {
            let at = limit.0;
            assert!(limit.shows(at));
            assert!(limit.shows(at / 2));
            assert!(!limit.shows(at * 2));
        }
    }

    #[test]
    fn points_found_earlier_are_drawn_to_twice_the_limit() {
        assert!(!FEATURES.draws_found(1));
        assert!(!FEATURES.draws_found(2), "drawn as usual");
        assert_eq!(FEATURES.draws_found(4), DRAW_FOUND);
        assert_eq!(LOOT.draws_found(4), DRAW_FOUND);
        assert!(!LOOT.draws_found(8));
        assert_eq!(found_note(FEATURES, 4).is_some(), DRAW_FOUND);
        assert!(found_note(FEATURES, 2).is_none());
    }

    #[test]
    fn a_folded_section_says_what_s_on_and_paused() {
        assert_eq!(summary(0, 0, UNDERGROUND), "Off");
        assert_eq!(summary(2, 0, UNDERGROUND), "2 on");
        assert_eq!(summary(2, 2, UNDERGROUND), "2 on · Zoom to 1:4");
        assert_eq!(summary(3, 1, SLIME_CHUNKS), "3 on · Zoom to 1:16");
    }

    #[test]
    fn the_hints_are_the_library_s_limits() {
        assert_eq!(UNDERGROUND.hint(), "Zoom to 1:4 or closer");
        assert_eq!(FEATURES.hint(), "Zoom to 1:2 or closer");
        assert_eq!(SLIME_CHUNKS.hint(), "Zoom to 1:16 or closer");
        assert_eq!(
            [
                UNDERGROUND.0,
                FEATURES.0,
                LOOT.0,
                SLIME_CHUNKS.0,
                GENERATED.0
            ],
            [
                spyglass::MAX_UNDERGROUND_SCALE,
                spyglass::MAX_FEATURE_SCALE,
                spyglass::MAX_FEATURE_SCALE,
                spyglass::MAX_SLIME_SCALE,
                spyglass::MAX_SLIME_SCALE,
            ]
        );
    }

    /// A paused layer keeps its setting: the checkbox, greyed, doesn't change it.
    #[test]
    fn a_paused_checkbox_keeps_its_setting() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let mut on = true;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let row = Row::new("Dungeons", "Dungeons").limit(FEATURES);
            let response = layer(ui, &mut on, row, 16);
            assert!(!response.enabled());
        });
        output.textures_delta.clear();
        assert!(on);
    }
}
