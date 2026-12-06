//! How sure an answer is, in one word and one mark everywhere it shows: the hover card, the
//! locate table, the hit card, the flower key (the viewer design's words and its visual system).
//!
//! The library says it several ways: a structure start is certain or a candidate, a feature or
//! a container certain or not, a save's start is the world's own, a constraint met, possibly met
//! or failed. The viewer says Certain, Likely, No or In your world.

use eframe::egui::{self, Color32, Sense, Stroke, Vec2};
use spyglass::Outcome;

use crate::style;

/// How sure an answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Certainty {
    /// The game gives it, whatever spyglass leaves undecided.
    Certain,
    /// The game gives it in the best case: it depends on terrain, a tied biome, the platform,
    /// or blocks spyglass can't know.
    Likely,
    /// The game doesn't give it.
    No,
    /// The open world has generated it: it's there.
    InYourWorld,
}

impl Certainty {
    /// An answer that's certain or not.
    pub fn of(certain: bool) -> Self {
        if certain {
            Certainty::Certain
        } else {
            Certainty::Likely
        }
    }

    /// A structure start or a locate's hit: the world's own when a save holds it, otherwise
    /// certain or not.
    pub fn found(in_world: bool, certain: bool) -> Self {
        if in_world {
            Certainty::InYourWorld
        } else {
            Certainty::of(certain)
        }
    }

    /// A constraint's outcome for a seed.
    pub fn of_outcome(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Met => Certainty::Certain,
            Outcome::PossiblyMet => Certainty::Likely,
            Outcome::Failed => Certainty::No,
        }
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Certainty::Certain => "Certain",
            Certainty::Likely => "Likely",
            Certainty::No => "No",
            Certainty::InYourWorld => "In your world",
        }
    }

    /// Its color, for its mark and word.
    pub fn color(self) -> Color32 {
        match self {
            Certainty::Certain => style::GOOD,
            Certainty::Likely => style::LIKELY,
            Certainty::No => style::MUTED,
            Certainty::InYourWorld => style::IN_WORLD,
        }
    }

    /// What it means, for a hover.
    pub fn explanation(self) -> &'static str {
        match self {
            Certainty::Certain => "The game gives it, whatever spyglass leaves undecided.",
            Certainty::Likely => {
                "Only in the best case: it depends on terrain, a tied biome, the platform or \
                 blocks spyglass can't know."
            }
            Certainty::No => "The game doesn't give it.",
            Certainty::InYourWorld => "Your world has generated it: it's there.",
        }
    }

    /// Its mark, painted in `rect`: a filled dot for Certain, a ring for Likely (as the map
    /// rings likely markers), a dash for No, and a square for In your world (as the map's blue
    /// corner).
    pub fn paint_mark(self, painter: &egui::Painter, rect: egui::Rect) {
        let centre = rect.center();
        let color = self.color();
        match self {
            Certainty::Certain => {
                painter.circle_filled(centre, 3.5, color);
            }
            Certainty::Likely => {
                painter.circle_stroke(centre, 3.0, Stroke::new(1.5, color));
            }
            Certainty::No => {
                painter.line_segment(
                    [centre - Vec2::new(3.5, 0.0), centre + Vec2::new(3.5, 0.0)],
                    Stroke::new(1.5, color),
                );
            }
            Certainty::InYourWorld => {
                painter.rect_filled(
                    egui::Rect::from_center_size(centre, Vec2::splat(7.0)),
                    1.5,
                    color,
                );
            }
        }
    }

    /// Its mark alone, with its word and explanation on hover.
    pub fn show_mark(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        self.paint_mark(ui.painter(), rect);
        response.on_hover_text(format!("{}: {}", self.word(), self.explanation()))
    }

    /// Its mark and word, with its explanation on hover.
    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        self.show_with(ui, "")
    }

    /// Its mark and word followed by `more` ("Certain, contents included"), with its
    /// explanation on hover.
    pub fn show_with(self, ui: &mut egui::Ui, more: &str) -> egui::Response {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            self.paint_mark(ui.painter(), rect);
            ui.label(style::mark(format!("{}{more}", self.word())).color(self.color()));
        })
        .response
        .on_hover_text(self.explanation())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_library_answer_has_one_word() {
        assert_eq!(Certainty::of(true), Certainty::Certain);
        assert_eq!(Certainty::of(false), Certainty::Likely);
        assert_eq!(Certainty::found(true, false), Certainty::InYourWorld);
        assert_eq!(Certainty::found(true, true), Certainty::InYourWorld);
        assert_eq!(Certainty::found(false, true), Certainty::Certain);
        assert_eq!(Certainty::found(false, false), Certainty::Likely);
        assert_eq!(Certainty::of_outcome(Outcome::Met), Certainty::Certain);
        assert_eq!(
            Certainty::of_outcome(Outcome::PossiblyMet),
            Certainty::Likely
        );
        assert_eq!(Certainty::of_outcome(Outcome::Failed), Certainty::No);
    }

    #[test]
    fn the_words_are_the_design_s() {
        let words: Vec<_> = [
            Certainty::Certain,
            Certainty::Likely,
            Certainty::No,
            Certainty::InYourWorld,
        ]
        .map(Certainty::word)
        .into();
        assert_eq!(words, ["Certain", "Likely", "No", "In your world"]);
    }
}
