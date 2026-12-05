//! A check on the viewer's sources: buttons are the design's (the viewer design's visual
//! system), made with `style::button`, `style::small_button` and their icon forms, which set
//! the height and the room around the text. egui's own buttons are 26 pixels tall with 8 pixels
//! each side, and stand out beside ours. This fails on one made anywhere else, unless it's
//! listed below with why it isn't one of ours. Buttons that are only an icon
//! (`egui::Button::image`) are sized where they're made, and aren't looked for.

use std::path::Path;

use crate::off_controls::sources;

/// egui's ways of making a button with text.
const PLAIN: [&str; 5] = [
    "egui::Button::new(",
    "egui::Button::image_and_text(",
    "egui::Button::selectable(",
    "ui.button(",
    "ui.menu_button(",
];

/// Where a plain button is allowed: the file, text on its line, and why.
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "style.rs",
        "",
        "where the viewer's buttons are made from egui's",
    ),
    (
        "app/map/menu.rs",
        "egui::Button::",
        "the right-click menu's rows, padded as menus pad them",
    ),
    (
        "app/topbar.rs",
        "let chip = egui::Button::image_and_text(",
        "the warnings chip: a pill that opens World",
    ),
    (
        "app/topbar.rs",
        "egui::Button::image_and_text(icons::tool(icon, 15.0, style::MUTED), text)",
        "Share's menu rows",
    ),
    (
        "app/status_bar.rs",
        "egui::Button::",
        "the status bar's text, which opens what it names",
    ),
    (
        "app/first_run.rs",
        "egui::Button::new(egui::RichText::new(text).small().color(style::ACCENT))",
        "a link in a line of text",
    ),
    (
        "app/layers_panel.rs",
        "egui::Button::new(\"×\").frame(false)",
        "a highlighted biome's ×: an icon in a list's row",
    ),
    (
        "app/search_panel.rs",
        "if ui.button(*name).clicked()",
        "the Examples menu's rows",
    ),
    (
        "app/search_panel.rs",
        "egui::Button::selectable(shown, style::mono(seed.to_string()))",
        "a result's seed, a row of the results table",
    ),
    (
        "app/world_switcher.rs",
        "ui.button(\"Get another version…\")",
        "a row at the end of the version list",
    ),
    (
        "app/nearest_panel.rs",
        "ui.menu_button(label",
        "the target picker",
    ),
    (
        "app/map/controls.rs",
        "egui::Button::new(",
        "the zoom and height controls",
    ),
];

#[test]
fn buttons_are_the_design_s() {
    let mut plain = Vec::new();
    let mut used = vec![false; ALLOWED.len()];
    for (name, text) in sources() {
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if !PLAIN.iter().any(|call| code.contains(call)) {
                continue;
            }
            let allowed = ALLOWED
                .iter()
                .position(|(file, on_line, _)| name == Path::new(file) && code.contains(on_line));
            match allowed {
                Some(at) => used[at] = true,
                None => plain.push(format!("{}:{}  {}", name.display(), i + 1, line.trim())),
            }
        }
    }
    assert!(
        plain.is_empty(),
        "egui's own buttons, where the viewer's belong (style::button and its kin): \
         {plain:#?}"
    );
    let stale: Vec<_> = ALLOWED
        .iter()
        .zip(&used)
        .filter(|&(&(file, ..), &used)| !used && file != "style.rs")
        .map(|(allowed, _)| allowed)
        .collect();
    assert!(
        stale.is_empty(),
        "exceptions that no longer match a button: {stale:#?}"
    );
}
