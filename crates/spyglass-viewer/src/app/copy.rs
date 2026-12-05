//! Copies, exports and imports: each answers with a toast, whether it worked or not (the
//! viewer design's feedback section). The menus and buttons that start them only call these.

use super::*;
use crate::stats::StatsJob;

impl App {
    /// Copies `seed`.
    pub(super) fn copy_seed(&mut self, ctx: &egui::Context, seed: i64) {
        ctx.copy_text(seed.to_string());
        self.toast(ctx, toast::Toast::done(format!("Copied seed {seed}")));
    }

    /// Copies a block's position, as `x ~ z` for a game command.
    pub(super) fn copy_coordinates(&mut self, ctx: &egui::Context, [x, z]: [i32; 2]) {
        ctx.copy_text(format!("{x} ~ {z}"));
        self.toast(ctx, toast::Toast::done(format!("Copied {x} ~ {z}")));
    }

    /// Copies a position for `/tp`: `x y z`, or `x ~ z` without a height.
    pub(super) fn copy_position(&mut self, ctx: &egui::Context, x: i32, y: Option<i32>, z: i32) {
        let text = match y {
            Some(y) => format!("{x} {y} {z}"),
            None => format!("{x} ~ {z}"),
        };
        ctx.copy_text(text.clone());
        self.toast(ctx, toast::Toast::done(format!("Copied {text}")));
    }

    /// Copies the view link of the view shown.
    pub(super) fn copy_view(&mut self, ctx: &egui::Context) {
        let toast = match self.shared_view() {
            Some(view) => {
                ctx.copy_text(view.encode());
                toast::Toast::done(
                    "Copied the view link: paste it into another spyglass to open this view",
                )
            }
            None => toast::Toast::failure("Nothing is on the map yet"),
        };
        self.toast(ctx, toast);
    }

    /// Copies the `spyglass render` command that draws `export`.
    pub(super) fn copy_render_command(&mut self, ctx: &egui::Context, export: &Export) {
        ctx.copy_text(export.command("map.png"));
        self.toast(
            ctx,
            toast::Toast::done("Copied the command that draws this view"),
        );
    }

    /// Copies the `spyglass stats` command that gives `job`'s numbers.
    pub(super) fn copy_stats_command(&mut self, ctx: &egui::Context, job: &StatsJob) {
        ctx.copy_text(job.command());
        self.toast(
            ctx,
            toast::Toast::done("Copied the command that gives these numbers"),
        );
    }

    /// Answers a finished image export: where it was saved, or why it wasn't.
    pub(super) fn exported(&mut self, ctx: &egui::Context, result: Result<PathBuf, String>) {
        let toast = match result {
            Ok(path) => toast::Toast::done(format!("Saved {}", path.display())).with_show(path),
            Err(e) => toast::Toast::failure(e),
        };
        self.toast(ctx, toast);
    }

    /// Writes the user data to `path`: everything, or only `world`'s.
    pub(super) fn export_data(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        world: Option<&WorldKey>,
    ) {
        let toast = match self.store.export(path, world) {
            Ok(()) => toast::Toast::done(format!("Exported to {}", path.display()))
                .with_show(path.to_path_buf()),
            Err(e) => toast::Toast::failure(e),
        };
        self.toast(ctx, toast);
    }

    /// Merges the user data exported to `path` into this.
    pub(super) fn import_data(&mut self, ctx: &egui::Context, path: &Path) {
        let result = self.store.import(path);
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
        self.toast(ctx, toast);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toast::{Kind, Toast};

    fn answer(app: &mut App) -> Toast {
        app.answer().expect("the action answered with no toast")
    }

    #[test]
    fn every_copy_and_export_answers_with_a_toast() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::for_tests(&ctx, dir.path());

        app.copy_seed(&ctx, -42);
        assert_eq!(answer(&mut app), Toast::done("Copied seed -42"));
        app.copy_coordinates(&ctx, [10, -3]);
        assert_eq!(answer(&mut app), Toast::done("Copied 10 ~ -3"));
        // Nothing's on the map without a bundle; the link still answers.
        app.copy_view(&ctx);
        assert_eq!(answer(&mut app).kind, Kind::Failure);
        app.copy_render_command(&ctx, &crate::export::example());
        assert_eq!(answer(&mut app).kind, Kind::Done);
        app.copy_stats_command(&ctx, &crate::stats::example());
        assert_eq!(answer(&mut app).kind, Kind::Done);

        let image = dir.path().join("map.png");
        app.exported(&ctx, Ok(image.clone()));
        assert_eq!(
            answer(&mut app),
            Toast::done(format!("Saved {}", image.display())).with_show(image.clone())
        );
        app.exported(&ctx, Err("the disk is full".to_string()));
        assert_eq!(answer(&mut app), Toast::failure("the disk is full"));

        let data = dir.path().join("exported.json");
        app.export_data(&ctx, &data, None);
        let exported = answer(&mut app);
        assert_eq!(exported.kind, Kind::Done);
        assert_eq!(exported.show, Some(data.clone()));
        app.import_data(&ctx, &data);
        assert_eq!(answer(&mut app).kind, Kind::Done);
        app.export_data(&ctx, &dir.path().join("no folder").join("x.json"), None);
        assert_eq!(answer(&mut app).kind, Kind::Failure);
        app.import_data(&ctx, &dir.path().join("missing.json"));
        assert_eq!(answer(&mut app).kind, Kind::Failure);
    }
}
