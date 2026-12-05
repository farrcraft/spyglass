//! Toasts: the one place an action answers (the viewer design's feedback section). A copy, an
//! export or a failure shows a short line over the map, bottom center, for a few seconds. One
//! at a time: a new one replaces what's shown. Hovering one keeps it. A toast for something
//! removed or undone has Undo, which puts it back; one for a saved file has Show, which opens its
//! folder.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::icons::{self, Tool};
use crate::style;
use crate::userdata::{Marker, Place, WorldData, WorldKey};

/// How long a toast stays, in seconds, unless it's hovered.
const SHOWN_FOR: f64 = 4.0;
/// How long a toast with details or Undo stays: long enough to decide to use them.
const SHOWN_WITH_DETAILS_FOR: f64 = 8.0;

/// What a toast's Undo puts back.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    /// A world removed from the recent list, with everything kept for it.
    Forgotten(Box<WorldData>),
    /// A Minecraft world closed by changing the seed or version: its folder, to open again.
    Reopen(PathBuf),
    /// A marker deleted from a world, as it was.
    Marker(WorldKey, Box<Marker>),
    /// A place in a world's dimension marked not done.
    Done(WorldKey, String, Place),
    /// A world unpinned: its name.
    Unpin(WorldKey, String),
}

/// What a toast's button asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Clicked {
    /// Undo: put this back.
    Undo(Undo),
    /// Show: open the folder holding this file.
    Show(PathBuf),
}

/// What a toast says happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It worked: a copy, a saved file.
    Done,
    /// Something the user should know, that isn't a failure.
    Info,
    /// It didn't work.
    Failure,
}

/// One line of feedback.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// What happened, in a few words.
    pub text: String,
    /// Whether it worked.
    pub kind: Kind,
    /// More about it, shown on request: why something failed, say.
    pub details: Option<String>,
    /// What Undo puts back, for something removed.
    pub undo: Option<Undo>,
    /// The file Show shows, for something saved.
    pub show: Option<PathBuf>,
}

impl Toast {
    /// Something worked.
    pub fn done(text: impl Into<String>) -> Self {
        Toast {
            text: text.into(),
            kind: Kind::Done,
            details: None,
            undo: None,
            show: None,
        }
    }

    /// Something to know.
    pub fn info(text: impl Into<String>) -> Self {
        Toast {
            text: text.into(),
            kind: Kind::Info,
            details: None,
            undo: None,
            show: None,
        }
    }

    /// Something failed.
    pub fn failure(text: impl Into<String>) -> Self {
        Toast {
            text: text.into(),
            kind: Kind::Failure,
            details: None,
            undo: None,
            show: None,
        }
    }

    /// With details to show on request.
    pub fn with_details(self, details: impl Into<String>) -> Self {
        Toast {
            details: Some(details.into()),
            ..self
        }
    }

    /// With Undo, which puts back what `undo` holds.
    pub fn with_undo(self, undo: Undo) -> Self {
        Toast {
            undo: Some(undo),
            ..self
        }
    }

    /// With Show, which opens the folder holding `file`.
    pub fn with_show(self, file: PathBuf) -> Self {
        Toast {
            show: Some(file),
            ..self
        }
    }

    /// A result's toast: `done` with what it gave, or a failure with its error.
    pub fn of<T>(result: Result<T, String>, done: impl FnOnce(T) -> String) -> Self {
        match result {
            Ok(value) => Toast::done(done(value)),
            Err(e) => Toast::failure(e),
        }
    }

    fn shown_for(&self) -> f64 {
        if self.details.is_some() || self.undo.is_some() || self.show.is_some() {
            SHOWN_WITH_DETAILS_FOR
        } else {
            SHOWN_FOR
        }
    }
}

/// The toast shown, if any, and when it goes.
#[derive(Debug, Default)]
pub struct Toasts {
    shown: Option<Shown>,
}

#[derive(Debug)]
struct Shown {
    toast: Toast,
    /// When it goes, in egui's input time.
    until: f64,
    /// Whether its details are open.
    open: bool,
}

impl Toasts {
    /// Shows `toast` from `now`, replacing any shown.
    pub fn push(&mut self, toast: Toast, now: f64) {
        let until = now + toast.shown_for();
        self.shown = Some(Shown {
            toast,
            until,
            open: false,
        });
    }

    /// The toast shown at `now`, if one is.
    #[cfg(test)]
    fn current(&self, now: f64) -> Option<&Toast> {
        self.shown
            .as_ref()
            .filter(|s| now < s.until)
            .map(|s| &s.toast)
    }

    /// Takes the toast shown, whether or not its time is up.
    #[cfg(test)]
    pub fn take(&mut self) -> Option<Toast> {
        self.shown.take().map(|s| s.toast)
    }

    /// Keeps the toast shown for its full time from `now`: it's being read.
    fn hold(&mut self, now: f64) {
        if let Some(shown) = &mut self.shown {
            shown.until = shown.until.max(now + shown.toast.shown_for());
        }
    }

    /// Draws the toast shown, bottom center of `over`. Returns what its Undo or Show asked for,
    /// if one was clicked.
    pub fn show(&mut self, ctx: &egui::Context, over: egui::Rect) -> Option<Clicked> {
        let now = ctx.input(|i| i.time);
        let shown = self.shown.as_ref()?;
        if now >= shown.until {
            self.shown = None;
            return None;
        }
        let remaining = shown.until - now;
        let mut dismiss = false;
        let mut toggle = false;
        let mut undo = false;
        let mut show = false;
        let response = egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(over.center_bottom() - egui::vec2(0.0, 18.0))
            .show(ctx, |ui| {
                style::overlay().show(ui, |ui| {
                    ui.set_max_width(over.width().min(520.0) - 40.0);
                    ui.horizontal(|ui| {
                        let (mark, color) = match shown.toast.kind {
                            Kind::Done => (Tool::Check, style::GOOD),
                            Kind::Info => (Tool::Info, style::MUTED),
                            Kind::Failure => (Tool::Warning, style::ERROR),
                        };
                        ui.add(icons::tool(mark, 16.0, color));
                        ui.add(egui::Label::new(&shown.toast.text).wrap());
                        if shown.toast.undo.is_some() {
                            // Amber text, as the toast's one way back.
                            undo = ui
                                .scope(|ui| {
                                    ui.visuals_mut().override_text_color = Some(style::ACCENT);
                                    ui.add(style::small_button(
                                        "Undo",
                                        style::ButtonKind::Secondary,
                                    ))
                                })
                                .inner
                                .clicked();
                        }
                        if shown.toast.show.is_some() {
                            show = ui
                                .add(style::small_button("Show", style::ButtonKind::Secondary))
                                .on_hover_text("Open the folder it was saved to")
                                .clicked();
                        }
                        if shown.toast.details.is_some() {
                            let label = if shown.open { "Hide" } else { "Details" };
                            toggle = ui
                                .add(style::small_button(label, style::ButtonKind::Ghost))
                                .clicked();
                        }
                        dismiss = ui
                            .add(
                                egui::Button::image(icons::tool(Tool::Close, 12.0, style::MUTED))
                                    .frame(false),
                            )
                            .on_hover_text("Close")
                            .clicked();
                    });
                    if shown.open
                        && let Some(details) = &shown.toast.details
                    {
                        ui.add(
                            egui::Label::new(RichText::new(details).small().color(style::MUTED))
                                .wrap(),
                        );
                    }
                });
            })
            .response;
        if undo {
            return self
                .shown
                .take()
                .and_then(|s| s.toast.undo)
                .map(Clicked::Undo);
        }
        if show {
            return self
                .shown
                .take()
                .and_then(|s| s.toast.show)
                .map(Clicked::Show);
        }
        if dismiss {
            self.shown = None;
            return None;
        }
        if toggle && let Some(shown) = &mut self.shown {
            shown.open = !shown.open;
        }
        if response.contains_pointer() || self.shown.as_ref().is_some_and(|s| s.open) {
            self.hold(now);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining.max(0.05)));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toast_shows_for_its_time_then_goes() {
        let mut toasts = Toasts::default();
        toasts.push(Toast::done("Copied seed 12345"), 10.0);
        assert_eq!(
            toasts.current(13.9).map(|t| t.text.as_str()),
            Some("Copied seed 12345")
        );
        assert_eq!(toasts.current(14.0), None);
    }

    #[test]
    fn the_newest_toast_wins() {
        let mut toasts = Toasts::default();
        toasts.push(Toast::done("first"), 0.0);
        toasts.push(Toast::failure("second"), 1.0);
        let shown = toasts.current(1.5).expect("one shown");
        assert_eq!(shown.text, "second");
        assert_eq!(shown.kind, Kind::Failure);
    }

    #[test]
    fn details_keep_a_toast_longer_and_holding_extends_it() {
        let mut toasts = Toasts::default();
        toasts.push(Toast::failure("failed").with_details("why"), 0.0);
        assert!(toasts.current(7.9).is_some());
        toasts.hold(7.9);
        assert!(toasts.current(15.0).is_some());
        assert!(toasts.current(16.0).is_none());
    }

    #[test]
    fn a_result_becomes_done_or_failure() {
        let ok = Toast::of(Ok::<_, String>(3), |n| format!("Imported {n}"));
        assert_eq!((ok.kind, ok.text.as_str()), (Kind::Done, "Imported 3"));
        let err = Toast::of(Err::<u8, _>("no".to_string()), |_| String::new());
        assert_eq!((err.kind, err.text.as_str()), (Kind::Failure, "no"));
    }
}
