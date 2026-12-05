//! The welcome card, shown until there's a game version: what getting one takes, getting it,
//! and its progress (the viewer design's first run).

use super::*;
use crate::extract::{Phase, Readiness, megabytes};
use crate::icons::Tool;

/// The welcome card's width, where the window has room.
const CARD_WIDTH: f32 = 560.0;
/// The background pattern's spacing.
const DOT_SPACING: f32 = 24.0;

/// The welcome card's own state.
#[derive(Default)]
pub(super) struct FirstRun {
    /// What getting a version takes, by version id, once looked up.
    readiness: Option<(String, Result<Readiness, String>)>,
    /// The version being looked up.
    checking: Option<(String, Pending<Result<Readiness, String>>)>,
    /// Whether the choice of where game data is kept is open.
    choosing_folder: bool,
}

/// Where a step of getting a version is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepState {
    Done,
    Now,
    Later,
}

impl App {
    /// The screen until there's a game version: the welcome card over a quiet pattern. No map is
    /// drawn behind it: there's no game data to draw one from.
    pub(super) fn welcome(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        dot_pattern(ui.painter(), rect);
        self.poll_readiness();
        let width = CARD_WIDTH.min(rect.width() - 32.0).max(280.0);
        egui::Area::new(egui::Id::unique("welcome"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(rect.center())
            .show(ui.ctx(), |ui| {
                style::popover()
                    .inner_margin(egui::Margin::symmetric(36, 28))
                    .show(ui, |ui| {
                        ui.set_width(width - 72.0);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        if self.extracting.is_some() {
                            self.welcome_running(ui);
                        } else {
                            self.welcome_start(ui);
                        }
                    });
            });
    }

    /// Picks up a finished lookup of what getting a version takes.
    fn poll_readiness(&mut self) {
        let Some((version, pending)) = &self.first_run.checking else {
            return;
        };
        let Some(result) = pending.poll() else {
            return;
        };
        let result =
            result.unwrap_or_else(|()| Err("couldn't look up the game version".to_string()));
        self.first_run.readiness = Some((version.clone(), result));
        self.first_run.checking = None;
    }

    /// Looks up what getting `version` takes, unless it's known or being looked up.
    fn check_readiness(&mut self, ctx: &egui::Context, version: &str, again: bool) {
        let known = |v: Option<&String>| v.is_some_and(|v| v == version);
        if known(self.first_run.checking.as_ref().map(|(v, _)| v))
            || (!again && known(self.first_run.readiness.as_ref().map(|(v, _)| v)))
        {
            return;
        }
        let owned = version.to_string();
        self.first_run.checking = Some((
            owned.clone(),
            Pending::spawn(ctx, move || extract::readiness(&owned)),
        ));
    }

    /// The card before a version is fetched: welcome, step 1 and the way in for data already
    /// on this computer.
    fn welcome_start(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            topbar::brand_mark(ui, 36.0);
            ui.label(egui::RichText::new("Welcome to spyglass").text_style(title()));
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Explore any Minecraft seed or your own worlds: biomes, structures, caves and \
                     loot, exactly as the game makes them.",
                )
                .color(style::MUTED),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        style::card()
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 10.0;
                self.get_a_version(ui);
            });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            step_number(ui, 2, false);
            ui.label(egui::RichText::new("Explore a seed").color(style::FAINT));
        });
        ui.add_space(4.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(egui::RichText::new("Already have game data from ").color(style::FAINT));
            ui.label(style::mono("spyglass-extract").color(style::FAINT));
            ui.label(egui::RichText::new("? ").color(style::FAINT));
            if link(ui, "Choose its folder").clicked() {
                self.choose_bundles(ui.ctx());
            }
        });
    }

    /// Step 1: what getting a version takes, the version, Get, Java and where it goes.
    fn get_a_version(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            step_number(ui, 1, true);
            ui.label(style::strong("Get a game version"));
        });
        if self.offers.is_none() && self.offering.is_none() {
            self.offering = Some(Pending::spawn(ui.ctx(), extract::fetch_offers));
        }
        let offers = match &self.offers {
            None => {
                // No Stop: the list is one small file, and its fetch gives up with a reason
                // after `spyglass_extract::manifest`'s timeout.
                style::progress(ui, None, "Getting the list of game versions…", false);
                return;
            }
            Some(Err(e)) => {
                error_line(ui, e);
                if ui
                    .add(style::button("Try again", style::ButtonKind::Secondary))
                    .clicked()
                {
                    self.offers = None;
                }
                return;
            }
            Some(Ok(offers)) => offers.clone(),
        };
        if self
            .extract_version
            .as_ref()
            .is_none_or(|v| !offers.iter().any(|o| o.id == *v))
        {
            self.extract_version = extract::preferred(&offers).map(|o| o.id.clone());
        }
        let Some(chosen) = offers
            .iter()
            .find(|o| Some(&o.id) == self.extract_version.as_ref())
            .cloned()
        else {
            error_line(ui, "Mojang lists no version this build can read.");
            return;
        };
        self.check_readiness(ui.ctx(), &chosen.id, false);
        let readiness = self
            .first_run
            .readiness
            .as_ref()
            .filter(|(v, _)| *v == chosen.id)
            .map(|(_, r)| r.clone());

        let size = match &readiness {
            Some(Ok(r)) => format!(" (about {} MB)", megabytes(r.size)),
            _ => String::new(),
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "spyglass reads each version's world generation data from Minecraft's own \
                     server, downloaded from Mojang{size} and read on your computer with Java. \
                     About a minute."
                ))
                .color(style::MUTED),
            )
            .wrap(),
        );

        let newest_release = offers.iter().find(|o| o.release).map(|o| o.id.clone());
        let describe = |o: &Offer| {
            let kind = if Some(&o.id) == newest_release.as_ref() {
                "latest release"
            } else {
                settings::kind_word(&o.id, o.release)
            };
            if o.checked {
                format!("{} · {kind}", o.id)
            } else {
                format!("{} · {kind}, not checked", o.id)
            }
        };
        let java_missing = matches!(&readiness, Some(Ok(Readiness { java: Err(_), .. })));
        let mut get = false;
        ui.horizontal(|ui| {
            let button_width = 120.0;
            style::combo_box(
                ui,
                egui::ComboBox::from_id_salt("welcome version")
                    .selected_text(describe(&chosen))
                    .width(ui.available_width() - button_width - 8.0)
                    .height(320.0),
                |ui| {
                    for offer in &offers {
                        let text = egui::RichText::new(describe(offer));
                        let text = if offer.release { text } else { text.weak() };
                        ui.selectable_value(
                            &mut self.extract_version,
                            Some(offer.id.clone()),
                            text,
                        );
                    }
                },
            );
            let why = java_missing.then_some("Needs Java first: see below");
            get = style::enabled_or(ui, why, |ui| {
                ui.add(
                    style::button(format!("Get {}", chosen.id), style::ButtonKind::Primary)
                        .min_size(egui::vec2(button_width, style::CONTROL_HEIGHT)),
                )
            })
            .clicked();
        });
        if !chosen.checked {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "This build of spyglass wasn't checked against {}. Its maps will show, \
                         but may differ from the game's.",
                        chosen.id
                    ))
                    .small()
                    .color(style::WARN),
                )
                .wrap(),
            );
        }
        self.java_and_folder(ui, &chosen.id, readiness.as_ref());
        if let Some(e) = &self.extract_note {
            error_line(ui, e);
        }
        if let Err(e) = &self.bundles {
            error_line(ui, e);
        }
        if self.offer_user_folder
            && let Some(user) = spyglass::user_bundles_dir()
            && ui
                .add(style::button(
                    "Use your user folder instead",
                    style::ButtonKind::Secondary,
                ))
                .clicked()
        {
            self.set_bundles(ui.ctx(), user);
        }
        if get {
            self.start_extract(ui.ctx(), chosen.id.clone());
        }
    }

    /// Whether Java was found, with what to do if not, and where the version will be kept.
    fn java_and_folder(
        &mut self,
        ui: &mut egui::Ui,
        version: &str,
        readiness: Option<&Result<Readiness, String>>,
    ) {
        let mut again = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            match readiness {
                None => {
                    ui.add(egui::Spinner::new().size(12.0).color(style::FAINT));
                    small(ui, "Looking for Java…", style::FAINT);
                }
                Some(Ok(Readiness { java: Ok(java), .. })) => {
                    ui.add(icons::tool(Tool::Check, 13.0, style::GOOD));
                    small(ui, &format!("Java {} found", major(java)), style::FAINT)
                        .on_hover_text(format!("Java {java}"));
                }
                Some(Ok(Readiness {
                    java: Err(missing), ..
                })) => {
                    ui.add(icons::tool(Tool::Warning, 13.0, style::WARN));
                    small(
                        ui,
                        &format!("No Java {} found", missing.required),
                        style::WARN,
                    );
                    again = link(ui, "Look again").clicked();
                }
                Some(Err(_)) => {
                    ui.add(icons::tool(Tool::Warning, 13.0, style::WARN));
                    small(ui, "Couldn't look the version up", style::WARN);
                    again = link(ui, "Try again").clicked();
                }
            }
            ui.add_space(10.0);
            small(ui, &format!("Saved {}", self.bundles_place()), style::FAINT)
                .on_hover_text(self.bundles_dir().display().to_string());
            small(ui, "·", style::FAINT);
            let label = if self.first_run.choosing_folder {
                "Done"
            } else {
                "Change"
            };
            if link(ui, label).clicked() {
                self.first_run.choosing_folder = !self.first_run.choosing_folder;
            }
        });
        match readiness {
            Some(Ok(Readiness {
                java: Err(missing), ..
            })) => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&missing.advice)
                            .small()
                            .color(style::MUTED),
                    )
                    .wrap(),
                );
            }
            Some(Err(e)) => {
                ui.add(egui::Label::new(egui::RichText::new(e).small().color(style::MUTED)).wrap());
            }
            _ => {}
        }
        if again {
            self.check_readiness(ui.ctx(), version, true);
        }
        if self.first_run.choosing_folder {
            ui.label(style::label("Where to keep game data"));
            self.bundles_folder_choice(ui);
        }
    }

    /// Where game data is kept, in words: "next to spyglass", "in your user folder", or the
    /// folder's name.
    fn bundles_place(&self) -> String {
        let dir = self.bundles_dir();
        if spyglass::app_bundles_dir().is_some_and(|d| d == dir) {
            "next to spyglass".to_string()
        } else if spyglass::user_bundles_dir().is_some_and(|d| d == dir) {
            "in your user folder".to_string()
        } else {
            let name = dir
                .file_name()
                .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into());
            format!("in {name}")
        }
    }

    /// The card while a version is fetched: its steps, Cancel, and what to try when it's done.
    fn welcome_running(&mut self, ui: &mut egui::Ui) {
        let Some(running) = &self.extracting else {
            return;
        };
        let version = running.version.clone();
        let progress = running.progress();
        let stopping = running.stopping();
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            topbar::brand_mark(ui, 36.0);
            ui.label(egui::RichText::new(format!("Getting {version}")).text_style(title()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let why = stopping.then_some("Stopping…");
                cancel = style::enabled_or(ui, why, |ui| {
                    ui.add(style::button("Cancel", style::ButtonKind::Secondary))
                })
                .on_hover_text("Stop; nothing of it is kept")
                .clicked();
            });
        });
        ui.add_space(4.0);
        ui.add(
            egui::ProgressBar::new(progress.fraction(std::time::Instant::now()))
                .desired_height(6.0)
                .fill(style::ACCENT)
                .corner_radius(style::ROUND),
        );
        ui.add_space(4.0);

        let state = |done: bool, now: bool| match (done, now) {
            (true, _) => StepState::Done,
            (false, true) => StepState::Now,
            _ => StepState::Later,
        };
        let java = match &progress.java {
            Some(java) => format!("Found Java {}", major(java)),
            None => "Finding Java".to_string(),
        };
        step_row(
            ui,
            state(progress.java.is_some(), progress.phase == Phase::Starting),
            &java,
            "",
        );
        let download = progress.phase > Phase::Downloading;
        let (text, detail) = if download {
            (
                format!("Downloaded Minecraft's {version} server"),
                format!("{} MB", megabytes(progress.size)),
            )
        } else if progress.size > 0 {
            (
                format!("Downloading Minecraft's {version} server"),
                format!(
                    "{} of {} MB",
                    megabytes(progress.received),
                    megabytes(progress.size)
                ),
            )
        } else {
            (
                format!("Download Minecraft's {version} server"),
                String::new(),
            )
        };
        step_row(
            ui,
            state(download, progress.phase == Phase::Downloading),
            &text,
            &detail,
        );
        let generating = progress.phase == Phase::Generating;
        step_row(
            ui,
            state(progress.phase > Phase::Generating, generating),
            "Running the game's data generator",
            if generating { "about a minute" } else { "" },
        );
        step_row(
            ui,
            state(false, progress.phase == Phase::Saving),
            &format!("Saving it {}", self.bundles_place()),
            "",
        );

        ui.add_space(8.0);
        ui.separator();
        ui.label(style::label("When it's ready, try"));
        ui.columns(3, |columns| {
            tip(
                &mut columns[0],
                Tool::Layers,
                "Villages near spawn",
                "They're marked when the map opens.",
            );
            tip(
                &mut columns[1],
                Tool::Find,
                "Find the nearest",
                &format!(
                    "Type a name with {}.",
                    commands::command_key("K").replace(' ', "\u{a0}")
                ),
            );
            tip(
                &mut columns[2],
                Tool::World,
                "Your worlds",
                "Open one from the world switcher.",
            );
        });
        if cancel && let Some(running) = &self.extracting {
            running.stop();
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// After the first version arrives: villages are marked, so the map opens with something
    /// on it, and a toast says where structures are chosen (R2).
    pub(super) fn after_first_version(&mut self, ctx: &egui::Context) {
        if self.settings.structures.is_empty() {
            self.settings.structures.push(FIRST_STRUCTURES.to_string());
        }
        self.toast(
            ctx,
            toast::Toast::info("Villages are marked on the map. Choose what's marked in Layers."),
        );
    }
}

/// What the map marks once the first version arrives: every village.
pub(super) const FIRST_STRUCTURES: &str = "#minecraft:village";

/// The title style.
fn title() -> egui::TextStyle {
    egui::TextStyle::Name(style::TITLE.into())
}

/// The major version of a Java version: 25 of `25.0.3`.
fn major(java: &str) -> &str {
    java.split(['.', '+', '-']).next().unwrap_or(java)
}

/// Small text in `color`.
fn small(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.label(egui::RichText::new(text).small().color(color))
}

/// A link-like button: amber text, no frame.
fn link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).small().color(style::ACCENT))
            .frame(false)
            .small(),
    )
}

/// A line saying what went wrong.
fn error_line(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(style::ERROR)).wrap());
}

/// A step's number in a circle: amber when it's the step to take.
fn step_number(ui: &mut egui::Ui, number: u32, current: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
    let painter = ui.painter();
    let ink = if current {
        painter.circle_filled(rect.center(), 11.0, style::ACCENT);
        style::GROUND
    } else {
        painter.circle_stroke(rect.center(), 10.25, egui::Stroke::new(1.5, style::BORDER));
        style::FAINT
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        number.to_string(),
        style::font(ui.ctx(), style::label_style()),
        ink,
    );
}

/// One step of getting a version: a check, a spinner or an empty circle, what it is, and a
/// detail on the right.
fn step_row(ui: &mut egui::Ui, state: StepState, text: &str, detail: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(style::SMALL_HEIGHT);
        ui.spacing_mut().item_spacing.x = 12.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
        let color = match state {
            StepState::Done => {
                icons::tool(Tool::Check, 16.0, style::GOOD).paint_at(ui, rect);
                style::TEXT
            }
            StepState::Now => {
                egui::Spinner::new()
                    .size(14.0)
                    .color(style::ACCENT)
                    .paint_at(ui, rect);
                style::TEXT
            }
            StepState::Later => {
                ui.painter().circle_stroke(
                    rect.center(),
                    5.0,
                    egui::Stroke::new(1.5, style::BORDER),
                );
                style::FAINT
            }
        };
        let text = egui::RichText::new(text).color(color);
        ui.label(if state == StepState::Now {
            text.family(style::semibold())
        } else {
            text
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            small(ui, detail, style::FAINT);
        });
    });
}

/// One of the things to try once a version is here.
fn tip(ui: &mut egui::Ui, icon: Tool, title: &str, text: &str) {
    style::card()
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Columns lay out justified, which would spread the wrapped text's words apart.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(icons::tool(icon, 18.0, style::ACCENT));
                ui.label(style::strong(title));
                ui.add(
                    egui::Label::new(egui::RichText::new(text).small().color(style::FAINT)).wrap(),
                );
            });
        });
}

/// A quiet grid of dots over `rect`, behind the welcome card.
fn dot_pattern(painter: &egui::Painter, rect: Rect) {
    let columns = (rect.width() / DOT_SPACING) as usize + 1;
    let rows = (rect.height() / DOT_SPACING) as usize + 1;
    for row in 0..rows {
        for column in 0..columns {
            let at = rect.min
                + egui::vec2(
                    (column as f32 + 0.5) * DOT_SPACING,
                    (row as f32 + 0.5) * DOT_SPACING,
                );
            painter.circle_filled(at, 1.0, style::LINE);
        }
    }
}
