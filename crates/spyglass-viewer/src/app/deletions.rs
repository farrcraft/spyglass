//! Tests: each deletion answers with a toast whose Undo brings back what went, and what Undo
//! can't bring back is asked first (the viewer design's feedback section). Copies and exports
//! are covered beside them, in `copy.rs`.

use super::*;
use crate::userdata::{Kind as PlaceKind, Place};
use spyglass_data::nbt::{self, Compound, Tag};
use spyglass_oracle::fixtures::{self, TestBundle};
use toast::Undo;

/// A viewer showing seed 1 of the fixture bundle's world, its user data in `dir`.
fn showing_a_world(ctx: &egui::Context, dir: &Path) -> (App, TestBundle) {
    let fixture = fixtures::overworld(&[], false);
    let world: &'static World = Box::leak(Box::new(World::open(fixture.path()).unwrap()));
    let mut app = App::for_tests(ctx, dir);
    app.world = Some(world);
    app.world_key = Some(seed_1());
    (app, fixture)
}

fn seed_1() -> WorldKey {
    WorldKey {
        seed: 1,
        save: None,
    }
}

/// Takes the toast the last action answered with, and clicks its Undo.
fn undo(app: &mut App, ctx: &egui::Context) {
    let toast = app.answer().expect("the deletion answered with no toast");
    let undo = toast.undo.expect("the deletion's toast has no Undo");
    app.undo(ctx, undo);
}

#[test]
fn a_deleted_marker_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    let id =
        app.here_mut()
            .unwrap()
            .add_marker("minecraft:overworld", [10, -20], "Base".to_string());
    let before = app.here().unwrap().clone();

    app.delete_marker(&ctx, &id);
    assert_eq!(app.here().unwrap().live_markers().count(), 0);
    undo(&mut app, &ctx);
    // As it was, but for when it last changed: the restore is a change of its own.
    let without_time = |m: &Marker| {
        let mut m = m.clone();
        m.modified = 0;
        m
    };
    let markers: Vec<_> = app
        .here()
        .unwrap()
        .live_markers()
        .map(without_time)
        .collect();
    let kept: Vec<_> = before.live_markers().map(without_time).collect();
    assert_eq!(markers, kept);
}

#[test]
fn a_place_marked_not_done_is_done_again() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    let place = Place {
        kind: PlaceKind::Structure,
        id: "minecraft:villages".to_string(),
        at: [160, 320],
    };
    let dimension = app.world.unwrap().dimension_kind().id();

    app.set_done(&ctx, &place, true);
    assert!(app.answer().is_none(), "marking done needs no toast");
    app.set_done(&ctx, &place, false);
    assert!(!app.here().unwrap().is_done(dimension, &place));
    undo(&mut app, &ctx);
    assert!(app.here().unwrap().is_done(dimension, &place));
}

#[test]
fn an_unpinned_world_is_pinned_again() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    app.pin(&ctx, "Mushroom run");
    let _pinned = app.answer();

    app.unpin(&ctx);
    assert_eq!(app.here().unwrap().name, None);
    undo(&mut app, &ctx);
    assert_eq!(app.here().unwrap().name.as_deref(), Some("Mushroom run"));
}

#[test]
fn a_recent_seed_removed_comes_back_with_its_markers() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    let other = WorldKey {
        seed: 99,
        save: None,
    };
    app.store.data.world_entry(&other).add_marker(
        "minecraft:overworld",
        [0, 0],
        "Spawn".to_string(),
    );
    let before = app.store.data.world(&other).cloned();

    app.remove_recent(&ctx, &other);
    assert!(app.store.data.world(&other).is_none());
    undo(&mut app, &ctx);
    assert_eq!(app.store.data.world(&other).cloned(), before);
}

/// Writes a save of seed 42 in `dir` that the fixture bundle can show: its `level.dat` and
/// world generation settings, as the game writes them.
fn write_save(dir: &Path) {
    let c = |entries: Vec<(&str, Tag)>| {
        Tag::Compound(Compound::from_iter(
            entries.into_iter().map(|(k, v)| (k.to_string(), v)),
        ))
    };
    let s = |text: &str| Tag::String(text.into());
    let level = c(vec![(
        "Data",
        c(vec![
            ("LevelName", s("Fixture")),
            ("DataVersion", Tag::Int(5023)),
            ("Version", c(vec![("Name", s("test")), ("Id", Tag::Int(1))])),
        ]),
    )]);
    let generator = c(vec![
        ("type", s("minecraft:noise")),
        ("settings", s("minecraft:overworld")),
        (
            "biome_source",
            c(vec![
                ("type", s("minecraft:multi_noise")),
                ("preset", s("minecraft:overworld")),
            ]),
        ),
    ]);
    let settings = c(vec![
        (
            "data",
            c(vec![
                ("seed", Tag::Long(42)),
                ("generate_structures", Tag::Byte(1)),
                (
                    "dimensions",
                    c(vec![(
                        "minecraft:overworld",
                        c(vec![
                            ("type", s("minecraft:overworld")),
                            ("generator", generator),
                        ]),
                    )]),
                ),
            ]),
        ),
        ("DataVersion", Tag::Int(5023)),
    ]);
    let settings_file = dir.join("data/minecraft/world_gen_settings.dat");
    std::fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    std::fs::write(dir.join("level.dat"), nbt::write_compressed("", &level)).unwrap();
    std::fs::write(settings_file, nbt::write_compressed("", &settings)).unwrap();
}

#[test]
fn a_minecraft_world_closed_opens_again() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, fixture) = showing_a_world(&ctx, dir.path());
    let save_dir = dir.path().join("saves").join("Fixture");
    write_save(&save_dir);
    let report = spyglass::inspect_save(&save_dir, fixture.bundles(), Scan::Quick).unwrap();
    app.save = Some(report);

    // Changing the seed or version closes the world; its toast's Undo reads it again.
    let closed = app.closing_world().expect("a world is shown");
    assert_eq!(closed.undo, Some(Undo::Reopen(save_dir.clone())));
    app.save = None;
    app.toast(&ctx, closed);
    undo(&mut app, &ctx);
    assert!(app.inspecting.is_some(), "Undo didn't read the world again");
}

/// Draws one frame of the viewer's own dialogs with nothing clicked.
fn one_frame(ctx: &egui::Context, draw: impl FnMut(&egui::Context)) {
    let mut draw = draw;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui.ctx()));
    // The font atlas made on the first frame, which nothing here uploads.
    output.textures_delta.clear();
}

#[test]
fn forgetting_a_world_with_markers_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    app.here_mut()
        .unwrap()
        .add_marker("minecraft:overworld", [0, 0], "Spawn".to_string());
    let here = app.here().unwrap().clone();

    app.ask_to_forget(&here);
    assert!(app.confirm_forget, "it didn't ask");
    one_frame(&ctx, |ctx| app.confirm_forget_modal(ctx, &here));
    assert!(app.confirm_forget, "the question went without an answer");
    assert!(app.store.data.world(&seed_1()).is_some(), "forgot unasked");

    // Forget, in the question, does this.
    app.forget_world();
    assert!(app.store.data.world(&seed_1()).is_none());
}

#[test]
fn forgetting_a_world_with_nothing_in_it_needs_no_question() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let (mut app, _fixture) = showing_a_world(&ctx, dir.path());
    let here = app.store.data.world_entry(&seed_1()).clone();
    app.ask_to_forget(&here);
    assert!(!app.confirm_forget);
    assert!(app.store.data.world(&seed_1()).is_none());
}

#[test]
fn removing_a_game_version_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::for_tests(&ctx, dir.path());
    let fixture = fixtures::overworld(&[], false);
    let bundle = BundleInfo {
        version: "test".to_string(),
        data_version: 5023,
        kind: spyglass::Kind::Release,
        dir: fixture.path(),
    };

    // Remove only asks.
    app.removing_version = Some(bundle.clone());
    one_frame(&ctx, |ctx| app.confirm_remove(ctx));
    assert_eq!(app.removing_version.as_ref(), Some(&bundle));
    assert!(fixture.path().exists(), "removed unasked");

    // Remove, in the question, does this.
    app.remove_version(&ctx, &bundle);
    assert!(!fixture.path().exists());
    let toast = app.answer().expect("removing answered with no toast");
    assert_eq!(toast, toast::Toast::done("Removed test"));
}
