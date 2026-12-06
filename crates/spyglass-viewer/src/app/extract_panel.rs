//! Getting game data from the viewer (ADR 0042, ADR 0043): where bundles go, the game version
//! picker and the extraction's progress.

use super::*;

impl App {
    /// Choosing where bundles are: beside spyglass, the per-user folder, or another one. Not
    /// while an extraction is writing to one.
    pub(super) fn bundles_folder_choice(&mut self, ui: &mut egui::Ui) {
        let current = self.bundles_dir();
        let places = [
            (spyglass::app_bundles_dir(), "Next to spyglass"),
            (spyglass::user_bundles_dir(), "In your user folder"),
        ];
        let path = |ui: &mut egui::Ui, dir: &Path| {
            ui.indent(dir, |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(dir.display().to_string()).weak())
                        .truncate(),
                );
            });
        };
        let mut chosen = None;
        let mut elsewhere = false;
        let why = self
            .extracting
            .is_some()
            .then_some("Not while a game version is being extracted into it");
        style::enabled_or(ui, why, |ui| {
            ui.scope(|ui| {
                let mut known = false;
                for (dir, label) in places {
                    let Some(dir) = dir else {
                        continue;
                    };
                    known |= dir == current;
                    if ui.radio(dir == current, label).clicked() && dir != current {
                        chosen = Some(dir.clone());
                    }
                    path(ui, &dir);
                }
                elsewhere = ui.radio(!known, "Somewhere else…").clicked();
                if !known {
                    path(ui, &current);
                }
            })
            .response
        });
        if let Some(dir) = chosen {
            self.set_bundles(ui.ctx(), dir);
        } else if elsewhere {
            self.choose_bundles(ui.ctx());
        }
    }

    /// Uses the bundles in `dir` from now on.
    pub(super) fn set_bundles(&mut self, ctx: &egui::Context, dir: PathBuf) {
        self.settings.bundles = dir;
        self.extract_note = None;
        self.offer_user_folder = false;
        self.scan(ctx);
    }

    /// Settings' Get another version: the game version picker and Get it. A version being
    /// fetched shows in the versions list below, with its progress and Stop.
    pub(super) fn extract_section(&mut self, ui: &mut egui::Ui) {
        if self.offers.is_none() && self.offering.is_none() {
            self.offering = Some(Pending::spawn(ui.ctx(), extract::fetch_offers));
        }
        match &self.offers {
            None => {
                // No Stop: the list is one small file, and its fetch gives up with a reason
                // after `spyglass_extract::manifest`'s timeout.
                style::progress(ui, None, "Getting the list of game versions…", false);
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                if ui
                    .add(style::button("Try again", style::ButtonKind::Secondary))
                    .clicked()
                {
                    self.offers = None;
                }
            }
            Some(Ok(offers)) => self.version_picker(ui, &offers.clone()),
        }
        // A version got says so in a toast; only a failure stays here.
        if let Some(e) = &self.extract_note {
            ui.colored_label(ui.visuals().error_fg_color, e);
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
    }

    fn version_picker(&mut self, ui: &mut egui::Ui, offers: &[Offer]) {
        let have: Vec<String> = self
            .bundles
            .as_ref()
            .map(|found| found.iter().map(|b| b.version.clone()).collect())
            .unwrap_or_default();
        let label = |o: &Offer| {
            let kind = settings::kind_word(&o.id, o.release);
            if have.contains(&o.id) {
                format!("{} · on this computer", o.id)
            } else if o.checked {
                format!("{} · {kind}", o.id)
            } else {
                format!("{} · {kind}, not checked", o.id)
            }
        };
        if self
            .extract_version
            .as_ref()
            .is_none_or(|v| !offers.iter().any(|o| o.id == *v))
        {
            // The versions not here yet come first: there's no getting one twice.
            let missing: Vec<Offer> = offers
                .iter()
                .filter(|o| !have.contains(&o.id))
                .cloned()
                .collect();
            self.extract_version = extract::preferred(&missing)
                .or_else(|| extract::preferred(offers))
                .map(|o| o.id.clone());
        }
        let chosen = offers
            .iter()
            .find(|o| Some(&o.id) == self.extract_version.as_ref());
        ui.horizontal(|ui| {
            style::combo_box(
                ui,
                egui::ComboBox::from_id_salt("extract version")
                    .selected_text(chosen.map_or_else(String::new, label))
                    .width((ui.available_width() - 80.0).clamp(180.0, 360.0)),
                |ui| {
                    for offer in offers {
                        let text = egui::RichText::new(label(offer));
                        let text = if offer.release { text } else { text.weak() };
                        ui.selectable_value(
                            &mut self.extract_version,
                            Some(offer.id.clone()),
                            text,
                        );
                    }
                },
            );
            let fetching = self
                .extracting
                .as_ref()
                .map(|running| format!("Wait for {} to finish", running.version));
            let why = match chosen {
                _ if fetching.is_some() => fetching.as_deref(),
                None => Some("Pick a game version first"),
                Some(o) if have.contains(&o.id) => Some("You have this version already"),
                Some(_) => None,
            };
            if style::enabled_or(ui, why, |ui| {
                ui.add(style::button("Get it", style::ButtonKind::Primary))
            })
            .clicked()
                && let Some(offer) = chosen
            {
                self.start_extract(ui.ctx(), offer.id.clone());
            }
            // The option says "not checked"; what that means is on hover, so the card stays calm.
            if let Some(offer) = chosen
                && !offer.checked
            {
                style::info(
                    ui,
                    &format!(
                        "This build of spyglass wasn't checked against {}. Its maps will show, \
                         but may differ from the game's.",
                        offer.id
                    ),
                );
            }
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Downloads Minecraft's server from Mojang and reads its world generation data \
                     with Java. About a minute.",
                )
                .small()
                .color(style::FAINT),
            )
            .wrap(),
        );
    }

    /// Extracts `version` into the bundles folder, creating it first.
    pub(super) fn start_extract(&mut self, ctx: &egui::Context, version: String) {
        let out = self.bundles_dir();
        self.extract_note = None;
        self.offer_user_folder = false;
        if let Err(e) = std::fs::create_dir_all(&out) {
            self.extract_note = Some(format!("Can't create {}: {e}", out.display()));
            // ADR 0043: the folder beside spyglass may not be writable, as in Program Files.
            self.offer_user_folder = spyglass::user_bundles_dir().is_some_and(|user| user != out);
            return;
        }
        let ctx = ctx.clone();
        self.extracting = Some(extract::Running::start(version, out, move || {
            ctx.request_repaint();
        }));
    }

    /// Picks up the version list and a finished extraction, opening the new bundle.
    pub(super) fn poll_extract(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.offering.as_ref().and_then(Pending::poll) {
            self.offering = None;
            self.offers = Some(
                result.unwrap_or_else(|()| Err("getting the list of game versions failed".into())),
            );
        }
        let Some(running) = &self.extracting else {
            return;
        };
        let Some(ended) = running.poll() else {
            return;
        };
        let version = running.version.clone();
        self.extracting = None;
        match ended {
            extract::Ended::Done => {
                let first = !self.has_bundles();
                self.settings.version = Some(version.clone());
                // Settings' picker chooses afresh, rather than offering what just arrived.
                self.extract_version = None;
                self.scan(ctx);
                if first {
                    self.after_first_version(ctx);
                } else {
                    self.toast(ctx, toast::Toast::done(format!("Got {version}")));
                }
            }
            extract::Ended::Stopped => {
                self.toast(
                    ctx,
                    toast::Toast::info(format!("Stopped getting {version}")),
                );
            }
            extract::Ended::Failed(e) => self.extract_note = Some(e),
        }
    }
}
