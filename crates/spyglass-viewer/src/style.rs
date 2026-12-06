//! The viewer's look: one dark palette with an amber accent, the spacing and corners every
//! widget shares, and the few small pieces (section headings, hints, overlay frames) the
//! screens are built from. Screens use these names, never colours of their own.

use std::collections::BTreeSet;

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText,
    Shadow, Stroke, TextStyle, Theme, Vec2,
};

use crate::icons::{self, Tool};

/// Behind everything: the map's surround and text fields.
pub const GROUND: Color32 = Color32::from_rgb(0x0f, 0x10, 0x12);
/// Panels, the toolbar and the status bar.
pub const PANEL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
/// Buttons and other raised controls.
pub const SURFACE: Color32 = Color32::from_rgb(0x1f, 0x20, 0x24);
/// A control under the pointer, or a selected row.
pub const RAISED: Color32 = Color32::from_rgb(0x28, 0x2a, 0x2f);
/// Rules between groups in a panel: quieter than `BORDER`.
pub const LINE: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x31);
/// Lines between panels and around controls.
pub const BORDER: Color32 = Color32::from_rgb(0x3a, 0x3d, 0x43);
/// Text.
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xec, 0xee);
/// Labels: 7.6:1 on `PANEL`.
pub const MUTED: Color32 = Color32::from_rgb(0xa9, 0xac, 0xb3);
/// Hints and placeholders, the quietest text: still 4.9:1 on `PANEL`.
pub const FAINT: Color32 = Color32::from_rgb(0x86, 0x8a, 0x92);
/// The one accent: the main action and what's selected, never decoration.
pub const ACCENT: Color32 = Color32::from_rgb(0xe8, 0xa9, 0x4c);
/// The accent at 14 %, over the panel: a selected row's tint.
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(0x20, 0x17, 0x0b, 0x24);
/// Certain: an answer that holds whatever is undecided, or something that succeeded.
pub const GOOD: Color32 = Color32::from_rgb(0x7f, 0xd6, 0x9a);
/// Likely: an answer that holds only in the best case.
pub const LIKELY: Color32 = Color32::from_rgb(0xe8, 0xc3, 0x6a);
/// In your world: what the shown Minecraft world has generated.
pub const IN_WORLD: Color32 = Color32::from_rgb(0x7d, 0xb4, 0xf5);
/// Text that warns: something needs the user's attention.
pub const WARN: Color32 = Color32::from_rgb(0xf0, 0xc0, 0x70);
/// Text that says something failed.
pub const ERROR: Color32 = Color32::from_rgb(0xf2, 0x86, 0x7d);
/// Floating frames over the map: `PANEL`, nearly opaque.
pub const OVERLAY: Color32 = Color32::from_rgba_premultiplied(0x15, 0x16, 0x18, 0xeb);
/// The shade over the window behind a dialog, such as Settings.
pub const SCRIM: Color32 = Color32::from_black_alpha(158);

// What the map draws: fixed colors of its layers, kept here with the rest.

/// The map where no tile is drawn yet.
pub const MAP_EMPTY: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
/// The hatching over `MAP_EMPTY`.
pub const MAP_HATCH: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
/// The outline of where features or loot were looked for, past their zoom limit.
pub const MAP_FOUND_OUTLINE: Color32 = Color32::from_rgba_premultiplied(0xd0, 0xd0, 0xd0, 0xc0);
/// The light veil inside the Area rectangle.
pub const MAP_AREA_FILL: Color32 = Color32::from_rgba_premultiplied(0x18, 0x18, 0x18, 0x18);
/// The shade over where features or loot weren't looked for, past their zoom limit.
pub const MAP_NOT_LOOKED: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 0x60);
/// A Nether portal's footprint.
pub const PORTAL: Color32 = Color32::from_rgb(0xb0, 0x60, 0xf0);
/// A portal flagged as mislinked, split or unlinked.
pub const PORTAL_FLAGGED: Color32 = Color32::from_rgb(0xf0, 0x80, 0x40);
/// The area a portal's exits land in.
pub const PORTAL_EXITS: Color32 = Color32::from_rgba_premultiplied(0x58, 0x30, 0x78, 0x78);
/// A portal's exit square.
pub const PORTAL_SQUARE: Color32 = Color32::from_rgba_premultiplied(0x90, 0x60, 0xc0, 0xa0);
/// A loot container.
pub const CONTAINER: Color32 = Color32::from_rgb(0x9c, 0x6a, 0x2c);
/// The ring around a container holding the Loot item.
pub const LOOT_RING: Color32 = Color32::from_rgb(0xff, 0xc8, 0x30);
/// A certain locate pin.
pub const PIN_CERTAIN: Color32 = Color32::from_rgb(0xff, 0xd0, 0x40);
/// Ids in the query editor.
pub const QUERY_ID: Color32 = Color32::from_rgb(0xc7, 0xb0, 0xff);
/// Numbers in the query editor.
pub const QUERY_NUMBER: Color32 = Color32::from_rgb(0x7f, 0xd4, 0xc8);

/// A control's height: a button, a text box (the viewer design's visual system).
pub const CONTROL_HEIGHT: f32 = 32.0;
/// A small control's height: a button in a row or a toast, a checkbox's row, a list row.
pub const SMALL_HEIGHT: f32 = 26.0;
/// A field's height where it's the panel's main choice: Find › Nearest's target.
pub const FIELD_HEIGHT: f32 = 36.0;
/// A compact select's height, beside its label in a row.
pub const COMPACT_HEIGHT: f32 = 28.0;
/// A control's corners: buttons, text boxes, the command bar.
pub const CONTROL_CORNER: CornerRadius = CornerRadius::same(8);
/// A card's corners: floating over the map, or set in a panel or dialog.
pub const CARD_CORNER: CornerRadius = CornerRadius::same(10);
/// A popover's or a dialog's corners, and a menu's.
pub const POPOVER_CORNER: CornerRadius = CornerRadius::same(12);
/// The corners of something set inside a control or card: a segment, a chip, a strip.
pub const INNER_CORNER: CornerRadius = CornerRadius::same(6);
/// The corners of something small: a keycap, a pill's count.
pub const SMALL_CORNER: CornerRadius = CornerRadius::same(4);
/// Round ends: a switch's track, a pill, a progress bar. egui draws a corner no larger than
/// half the shape's shorter side, so this is always half its height.
pub const ROUND: CornerRadius = CornerRadius::same(u8::MAX);

/// The space around a text box's text, and around a button's that isn't one of ours.
const BUTTON_PADDING: Vec2 = Vec2::new(8.0, 4.0);
/// The space around a button's text (the viewer design's visual system): 12 on each side.
const STYLED_PADDING: Vec2 = Vec2::new(12.0, 6.0);
/// The space beside a small button's text: 9 on each side.
const SMALL_PADDING: Vec2 = Vec2::new(9.0, 0.0);

/// Sets the viewer's look on `ctx`: dark whatever the system prefers.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        style.text_styles = text_styles();
        let spacing = &mut style.spacing;
        // Spacing on a 4-pixel grid.
        spacing.item_spacing = Vec2::new(8.0, 4.0);
        spacing.button_padding = BUTTON_PADDING;
        // egui's own controls (checkboxes, plain buttons, combo boxes) are small; the viewer's
        // buttons and text boxes set their own height.
        spacing.interact_size.y = SMALL_HEIGHT;
        spacing.menu_margin = Margin::same(8);
        spacing.window_margin = Margin::same(12);

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.window_corner_radius = POPOVER_CORNER;
        visuals.menu_corner_radius = POPOVER_CORNER;
        visuals.window_shadow = Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(110),
        };
        visuals.popup_shadow = visuals.window_shadow;
        visuals.extreme_bg_color = GROUND;
        visuals.text_edit_bg_color = Some(GROUND);
        visuals.faint_bg_color = SURFACE;
        visuals.code_bg_color = GROUND;
        visuals.hyperlink_color = ACCENT;
        visuals.warn_fg_color = WARN;
        visuals.error_fg_color = ERROR;
        visuals.selection.bg_fill = Color32::from_rgb(0x5a, 0x43, 0x1e);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.slider_trailing_fill = true;

        let radius = CONTROL_CORNER;
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = PANEL;
        widgets.noninteractive.weak_bg_fill = PANEL;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.noninteractive.corner_radius = radius;
        for (state, fill, stroke) in [
            (&mut widgets.inactive, SURFACE, BORDER),
            (
                &mut widgets.hovered,
                RAISED,
                Color32::from_rgb(0x4a, 0x4c, 0x52),
            ),
            (
                &mut widgets.active,
                Color32::from_rgb(0x3e, 0x40, 0x47),
                ACCENT,
            ),
            (&mut widgets.open, RAISED, BORDER),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, stroke);
            state.fg_stroke = Stroke::new(1.0, TEXT);
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
    });
}

/// The interface's typeface, Inter, and its SemiBold, and the monospace one for numbers,
/// JetBrains Mono (ADR 0085). egui's own fonts stay behind each as fallbacks, for glyphs ours
/// don't have.
const INTER: &str = "Inter";
const INTER_SEMIBOLD: &str = "Inter SemiBold";
const MONO: &str = "JetBrains Mono";

/// The font family for SemiBold text: headings, titles, labels and `strong`. egui reads no
/// weight axis, so each weight is a family of its own.
pub fn semibold() -> FontFamily {
    FontFamily::Name(INTER_SEMIBOLD.into())
}

/// egui's fonts with ours in front.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (INTER, &include_bytes!("../fonts/Inter-Regular.ttf")[..]),
        (
            INTER_SEMIBOLD,
            &include_bytes!("../fonts/Inter-SemiBold.ttf")[..],
        ),
        (
            MONO,
            &include_bytes!("../fonts/JetBrainsMono-Regular.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let in_front = |first: &str, rest: &[String]| {
        std::iter::once(first.to_owned())
            .chain(rest.iter().cloned())
            .collect::<Vec<_>>()
    };
    fonts
        .families
        .insert(FontFamily::Proportional, in_front(INTER, &proportional));
    fonts
        .families
        .insert(semibold(), in_front(INTER_SEMIBOLD, &proportional));
    let monospace = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .insert(FontFamily::Monospace, in_front(MONO, &monospace));
    fonts
}

/// A title: a dialog's or the first-run card's.
pub const TITLE: &str = "title";
/// A label over a group of controls: small, SemiBold capitals.
pub const LABEL: &str = "label";
/// A caption in a narrow control, such as the map column's HEIGHT: smaller than a label.
pub const CAPTION: &str = "caption";

/// The type scale (the viewer design's visual system): screens ask for one of these styles,
/// never a size.
#[expect(
    clippy::disallowed_methods,
    reason = "the type scale is where the sizes are set"
)]
fn text_styles() -> std::collections::BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Name(TITLE.into()), FontId::new(20.0, semibold())),
        (TextStyle::Heading, FontId::new(15.0, semibold())),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (TextStyle::Name(LABEL.into()), FontId::new(11.0, semibold())),
        (
            TextStyle::Name(CAPTION.into()),
            FontId::new(10.0, semibold()),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        ),
    ]
    .into()
}

/// The font of one of the type scale's styles, for text a painter draws or a layout measures.
pub fn font(ctx: &egui::Context, style: TextStyle) -> FontId {
    style.resolve(&ctx.global_style())
}

/// The label style, by name.
pub fn label_style() -> TextStyle {
    TextStyle::Name(LABEL.into())
}

/// A label over a group of controls or a table's column: small, spaced SemiBold capitals in the
/// muted color.
pub fn label(text: &str) -> RichText {
    RichText::new(text.to_uppercase())
        .text_style(label_style())
        .extra_letter_spacing(0.8)
        .color(MUTED)
}

/// A caption in a narrow control: 10-pixel spaced capitals in the faint color.
pub fn caption(text: &str) -> RichText {
    RichText::new(text.to_uppercase())
        .text_style(TextStyle::Name(CAPTION.into()))
        .extra_letter_spacing(0.2)
        .color(FAINT)
}

/// A short mark in the label style, as written: Yes, Likely, No.
pub fn mark(text: impl Into<String>) -> RichText {
    RichText::new(text).text_style(label_style())
}

/// Text in SemiBold, in the text color: what egui's `strong` should be. egui's own only
/// brightens the color.
pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold()).color(TEXT)
}

/// Space between a panel's sections, split around the rule above each.
pub const SECTION_GAP: f32 = 12.0;
/// A section header's height.
const SECTION_HEAD_HEIGHT: f32 = 28.0;

/// What a section's header says after its title while it's folded: a count, what's on, or
/// its warnings, which are drawn in the warning colour so a fold never hides one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// The text; nothing is drawn if it's empty.
    pub text: String,
    /// Whether it's a warning.
    pub warns: bool,
}

impl Summary {
    /// A plain summary.
    pub fn new(text: impl Into<String>) -> Self {
        Summary {
            text: text.into(),
            warns: false,
        }
    }

    /// A summary that warns.
    pub fn warning(text: impl Into<String>) -> Self {
        Summary {
            text: text.into(),
            warns: true,
        }
    }
}

/// A section of a panel, by its stable id (`layers.underground`), which its fold is kept under.
pub struct Section<'a> {
    /// The id the fold is kept under in the settings.
    pub id: &'a str,
    /// The title.
    pub title: &'a str,
    /// What the header says while folded.
    pub summary: Summary,
    /// Folded until the user opens it.
    pub folded_by_default: bool,
}

impl<'a> Section<'a> {
    /// An open section with nothing to say when folded.
    pub fn new(id: &'a str, title: &'a str) -> Self {
        Section {
            id,
            title,
            summary: Summary::default(),
            folded_by_default: false,
        }
    }

    /// With `summary` shown while it's folded.
    pub fn summary(self, summary: Summary) -> Self {
        Section { summary, ..self }
    }

    /// Folded until the user opens it.
    pub fn folded_by_default(self) -> Self {
        Section {
            folded_by_default: true,
            ..self
        }
    }
}

/// Whether section `id` is folded, by `folded`, the ids whose fold isn't their default.
pub fn is_folded(folded: &BTreeSet<String>, id: &str, by_default: bool) -> bool {
    folded.contains(id) != by_default
}

/// Opens or folds section `id`, keeping in `folded` only the ids not in their default state.
pub fn set_folded(folded: &mut BTreeSet<String>, id: &str, by_default: bool, fold: bool) {
    if fold == by_default {
        folded.remove(id);
    } else {
        folded.insert(id.to_string());
    }
}

/// A section's header: a rule above it, a chevron and the title, which fold and open it,
/// the summary while folded, and `right`'s controls at the right. Returns whether it's open;
/// draw its body with [`section_body`] if it is.
pub fn section(
    ui: &mut egui::Ui,
    folded: &mut BTreeSet<String>,
    section: Section<'_>,
    right: impl FnOnce(&mut egui::Ui),
) -> bool {
    let was_folded = is_folded(folded, section.id, section.folded_by_default);
    // The first section in a panel has the panel's own line above it.
    let first = ui.cursor().top() - ui.min_rect().top() < SECTION_GAP;
    if first {
        ui.add_space(SECTION_GAP / 2.0 - ui.spacing().item_spacing.y);
    } else {
        ui.add_space(SECTION_GAP / 2.0);
        let (rule, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(rule, 0.0, LINE);
        ui.add_space(SECTION_GAP / 2.0 - ui.spacing().item_spacing.y);
    }
    let toggled = ui
        .horizontal(|ui| {
            ui.set_min_height(SECTION_HEAD_HEIGHT);
            let title = ui.add(
                egui::Label::new(label(section.title))
                    .sense(egui::Sense::click())
                    .selectable(false),
            );
            // Right to left: the chevron at the edge, `right`'s controls, then the summary.
            let chevron = ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (icon, chevron) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                    let hovered = chevron.hovered() || title.hovered();
                    paint_chevron(
                        ui.painter(),
                        icon,
                        was_folded,
                        if hovered { TEXT } else { FAINT },
                    );
                    right(ui);
                    if was_folded && !section.summary.text.is_empty() {
                        let colour = if section.summary.warns { WARN } else { FAINT };
                        ui.add(
                            egui::Label::new(
                                RichText::new(&section.summary.text).small().color(colour),
                            )
                            .truncate(),
                        );
                    }
                    chevron
                })
                .inner;
            let hover = if was_folded { "Show" } else { "Fold" };
            let chevron = chevron.on_hover_text(hover);
            let title = title.on_hover_text(hover);
            chevron.clicked() || title.clicked()
        })
        .inner;
    if toggled {
        set_folded(folded, section.id, section.folded_by_default, !was_folded);
    }
    !is_folded(folded, section.id, section.folded_by_default)
}

/// A section's body, under its header, at the panel's left edge as its title is.
pub fn section_body<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.vertical(body).inner
}

/// A fold's chevron in `rect`: pointing right while folded, down while open, drawn as a line.
fn paint_chevron(painter: &egui::Painter, rect: egui::Rect, folded: bool, color: Color32) {
    let c = rect.center();
    let points = if folded {
        [
            c + egui::vec2(-1.75, -3.5),
            c + egui::vec2(1.75, 0.0),
            c + egui::vec2(-1.75, 3.5),
        ]
    } else {
        [
            c + egui::vec2(-3.5, -1.75),
            c + egui::vec2(0.0, 1.75),
            c + egui::vec2(3.5, -1.75),
        ]
    };
    painter.add(egui::Shape::line(points.to_vec(), Stroke::new(1.6, color)));
}

/// A heading within a section, such as a list's: small, spaced capitals in the muted colour.
pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(label(text));
}

/// A line under a control saying what it does, or why it's off.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
        help(ui, text);
    });
}

/// A field's box in `rect`, as a text box draws one: for a field that's a button (a select
/// with an icon in it, a place to start from). Brighter when `hovered`.
pub fn paint_field(ui: &egui::Ui, rect: egui::Rect, hovered: bool) {
    let visuals = ui.visuals();
    let stroke = if hovered {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    ui.painter().rect(
        rect,
        CONTROL_CORNER,
        visuals.extreme_bg_color,
        stroke,
        egui::StrokeKind::Inside,
    );
}

/// A line of help under a control that isn't a checkbox, on the control's own left edge.
pub fn help(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(FAINT)).wrap());
}

/// A single-line text box, padded as it is in a panel wherever it is. egui takes a text box's
/// padding from the buttons', which a menu shrinks to almost nothing (`menu_style`), so in a
/// menu the text would sit in the box's top-left corner.
pub fn text_box(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .margin(Margin::symmetric(
            BUTTON_PADDING.x as i8,
            BUTTON_PADDING.y as i8,
        ))
        .min_size(Vec2::new(0.0, CONTROL_HEIGHT))
        .align(egui::Align2::LEFT_CENTER)
}

/// A single-line text box the small height, for one among egui's own controls or in a list's
/// row, where a control's height would stand out.
pub fn small_text_box(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    text_box(text).min_size(Vec2::new(0.0, SMALL_HEIGHT))
}

/// A checkbox in a menu, its box drawn as in a panel. A menu takes away its widgets' resting
/// fill and outline (`menu_style`), so its rows don't read as buttons, which leaves an
/// unchecked box almost invisible.
pub fn menu_checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let panel = ui.ctx().global_style();
    ui.scope(|ui| {
        framed_as(ui.style_mut(), &panel);
        ui.checkbox(checked, text)
    })
    .inner
}

/// `style`'s widgets with `panel`'s fills and outlines, as they are outside a menu.
fn framed_as(style: &mut egui::Style, panel: &egui::Style) {
    let (widgets, panel) = (&mut style.visuals.widgets, &panel.visuals.widgets);
    for (widget, panel) in [
        (&mut widgets.inactive, &panel.inactive),
        (&mut widgets.hovered, &panel.hovered),
        (&mut widgets.active, &panel.active),
        (&mut widgets.open, &panel.open),
    ] {
        widget.bg_fill = panel.bg_fill;
        widget.weak_bg_fill = panel.weak_bg_fill;
        widget.bg_stroke = panel.bg_stroke;
    }
}

/// What a button is for (the viewer design's visual system): one primary action per panel or
/// dialog, secondary for the rest, ghost for quiet ones, danger for removing things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The main action: amber, with dark SemiBold text.
    Primary,
    /// An outlined button.
    Secondary,
    /// Text only, until the pointer is over it.
    Ghost,
    /// Removes something: red text.
    Danger,
}

/// A button of `kind`, a control's height.
pub fn button(text: impl Into<String>, kind: ButtonKind) -> StyledButton {
    sized(styled_button(None, text.into(), kind), false)
}

/// A small button of `kind`, with small text: in a row of a list, a toast, a progress line.
pub fn small_button(text: impl Into<String>, kind: ButtonKind) -> StyledButton {
    sized(styled_button(None, text.into(), kind), true)
}

/// A button of `kind` with a line icon before its text.
pub fn icon_text_button(icon: Tool, text: impl Into<String>, kind: ButtonKind) -> StyledButton {
    sized(styled_button(Some((icon, 15.0)), text.into(), kind), false)
}

/// A small button of `kind` with a line icon before its text: Command, + Marker.
pub fn small_icon_text_button(
    icon: Tool,
    text: impl Into<String>,
    kind: ButtonKind,
) -> StyledButton {
    sized(styled_button(Some((icon, 13.0)), text.into(), kind), true)
}

/// `button` at a control's height, or the small one's.
fn sized(button: egui::Button<'static>, small: bool) -> StyledButton {
    if small {
        StyledButton {
            button: button.small().min_size(Vec2::new(0.0, SMALL_HEIGHT)),
            padding: SMALL_PADDING,
            height: SMALL_HEIGHT,
            full_width: false,
            keycap: None,
        }
    } else {
        StyledButton {
            button: button.min_size(Vec2::new(0.0, CONTROL_HEIGHT)),
            padding: STYLED_PADDING,
            height: CONTROL_HEIGHT,
            full_width: false,
            keycap: None,
        }
    }
}

/// One of the viewer's buttons: egui's, with the design's room around its text. egui pads every
/// button alike, from the style's spacing, so the padding is set around this one alone.
#[must_use = "add it with `ui.add`"]
pub struct StyledButton {
    button: egui::Button<'static>,
    padding: Vec2,
    /// Its height: a control's or a small one's.
    height: f32,
    /// Whether it spans the space it's in, its text centered.
    full_width: bool,
    /// A keycap after its text, for the key that does the same: + Marker's M.
    keycap: Option<&'static str>,
}

impl StyledButton {
    /// At least `size`: a width to fill, or a taller height.
    pub fn min_size(self, size: Vec2) -> Self {
        StyledButton {
            button: self.button.min_size(size),
            ..self
        }
    }

    /// With a keycap after its text, for the key that does the same.
    pub fn keycap(self, keys: &'static str) -> Self {
        StyledButton {
            keycap: Some(keys),
            ..self
        }
    }

    /// As wide as the space it's in, its text centered: a panel's main action.
    pub fn full_width(self) -> Self {
        StyledButton {
            full_width: true,
            ..self
        }
    }
}

impl egui::Widget for StyledButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let saved = ui.spacing().button_padding;
        ui.spacing_mut().button_padding = self.padding;
        let response = if let Some(keys) = self.keycap {
            // A slot after the text, the keycap's size, painted once the button is laid out.
            let galley = kbd_galley(ui, keys);
            let slot = egui::IdSalt::new("keycap");
            let button = self
                .button
                .right_text(egui::Atom::custom(slot, kbd_size(galley.size())));
            let response = button.atom_ui(ui);
            if let Some(rect) = response.rect(slot) {
                paint_kbd(ui.painter(), rect, galley);
            }
            response.response
        } else if self.full_width {
            // egui puts a wide button's text where the layout aligns, at the left in a panel;
            // `add_sized` lays it out centered.
            ui.add_sized(Vec2::new(ui.available_width(), self.height), self.button)
        } else {
            ui.add(self.button)
        };
        ui.spacing_mut().button_padding = saved;
        response
    }
}

/// A button of `kind` saying `text`, after `icon` at a size if it has one.
/// `button`, opening a menu of what `add_contents` draws: egui's `menu_button` with one of ours.
pub fn menu_button<R>(
    ui: &mut egui::Ui,
    button: StyledButton,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let saved = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = button.padding;
    let (response, inner) =
        egui::containers::menu::MenuButton::from_button(button.button).ui(ui, |ui| {
            // The menu's own items are padded as menus pad them.
            ui.spacing_mut().button_padding = saved;
            add_contents(ui)
        });
    ui.spacing_mut().button_padding = saved;
    egui::InnerResponse::new(inner.map(|inner| inner.inner), response)
}

fn styled_button(
    icon: Option<(Tool, f32)>,
    text: String,
    kind: ButtonKind,
) -> egui::Button<'static> {
    let (text, icon_color) = match kind {
        ButtonKind::Primary => (RichText::new(text).family(semibold()).color(GROUND), GROUND),
        ButtonKind::Secondary => (RichText::new(text), MUTED),
        ButtonKind::Ghost => (RichText::new(text).color(MUTED), MUTED),
        ButtonKind::Danger => (RichText::new(text).color(ERROR), ERROR),
    };
    let button = match icon {
        Some((icon, size)) => {
            egui::Button::image_and_text(icons::tool(icon, size, icon_color), text)
        }
        None => egui::Button::new(text),
    };
    match kind {
        ButtonKind::Primary => button.fill(ACCENT),
        ButtonKind::Ghost => button.frame_when_inactive(false),
        ButtonKind::Secondary | ButtonKind::Danger => button,
    }
}

/// A select as tall as a compact row's (`COMPACT_HEIGHT`), for a setting beside its label.
pub fn compact_combo_box<R>(
    ui: &mut egui::Ui,
    combo: egui::ComboBox,
    menu: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = COMPACT_HEIGHT;
        combo.show_ui(ui, menu)
    })
    .inner
}

/// Shows `combo` a control's height, with `menu` in its list. egui sizes a combo box by its
/// own controls' height, which is the small one.
pub fn combo_box<R>(
    ui: &mut egui::Ui,
    combo: egui::ComboBox,
    menu: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;
        combo.show_ui(ui, menu)
    })
    .inner
}

/// An on/off switch: for turning something on, where a checkbox picks things.
pub fn switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = egui::vec2(30.0, 18.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let track = if *on { ACCENT } else { BORDER };
        let track = if response.hovered() && !*on {
            Color32::from_rgb(0x4a, 0x4d, 0x54)
        } else {
            track
        };
        let painter = ui.painter();
        painter.rect_filled(rect, ROUND, track);
        let knob_x = egui::lerp((rect.left() + 9.0)..=(rect.right() - 9.0), how_on);
        let knob = if *on {
            GROUND
        } else {
            Color32::from_rgb(0xc9, 0xcc, 0xd2)
        };
        painter.circle_filled(egui::pos2(knob_x, rect.center().y), 7.0, knob);
    }
    response
}

/// Adds what `add` draws, turned off when there's a reason it can't be used, and that reason
/// shown on hover (the viewer design's feedback: a control that's off says why). The one place
/// the viewer turns a control off: `clippy.toml` disallows egui's `add_enabled` elsewhere.
pub fn enabled_or(
    ui: &mut egui::Ui,
    why: Option<&str>,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    debug_assert!(
        why.is_none_or(|w| !w.trim().is_empty()),
        "a reason can't be empty"
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place a control is turned off, always with a reason"
    )]
    let response = ui.add_enabled_ui(why.is_none(), add).inner;
    match why {
        Some(why) => response.on_disabled_hover_text(why),
        None => response,
    }
}

/// Why the control above is off, as a small line under it, so it's seen without hovering
/// (the viewer design's feedback). Nothing when it's on.
pub fn reason(ui: &mut egui::Ui, why: Option<&str>) {
    if let Some(why) = why {
        ui.add(egui::Label::new(RichText::new(why).small().color(MUTED)).wrap());
    }
}

/// Adds `widget`, turned off with `why` on hover when there's a reason: [`enabled_or`] for one
/// widget.
pub fn add_or(ui: &mut egui::Ui, why: Option<&str>, widget: impl egui::Widget) -> egui::Response {
    enabled_or(ui, why, |ui| ui.add(widget))
}

/// A row that turns something on: its label, then anything `extra` adds (a pill, an "i"), then
/// a switch at the right. Clicking the label flips it too.
pub fn toggle(
    ui: &mut egui::Ui,
    on: &mut bool,
    label: &str,
    extra: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.set_min_height(SMALL_HEIGHT);
        let color = if ui.is_enabled() { TEXT } else { FAINT };
        let mut text = ui.add(
            egui::Label::new(RichText::new(label).color(color))
                .selectable(false)
                .sense(egui::Sense::click()),
        );
        extra(ui);
        let switch = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                switch(ui, on)
            })
            .inner;
        if text.clicked() {
            *on = !*on;
            text.mark_changed();
        }
        text | switch
    })
    .inner
}

/// One of a few choices side by side, the chosen one raised, each as wide as its label.
/// Returns the choice clicked, if it's a new one.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: T,
    choices: &[(T, &str)],
) -> Option<T> {
    segments(ui, current, &without_dots(choices), false)
}

/// [`segmented`] across the panel, the choices sharing its width: Find's modes, Area's
/// choices.
pub fn segmented_full<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: T,
    choices: &[(T, &str)],
) -> Option<T> {
    segments(ui, current, &without_dots(choices), true)
}

fn without_dots<'a, T: Copy>(choices: &[(T, &'a str)]) -> Vec<(T, &'a str, Option<Color32>)> {
    choices
        .iter()
        .map(|&(value, label)| (value, label, None))
        .collect()
}

/// [`segmented`], each choice with a colored dot before its label where it has a color: the
/// dimensions'.
pub fn segmented_with_dots<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: T,
    choices: &[(T, &str, Option<Color32>)],
) -> Option<T> {
    segments(ui, current, choices, false)
}

/// The choices, each as wide as its label, or sharing the width when `full_width`.
fn segments<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: T,
    choices: &[(T, &str, Option<Color32>)],
    full_width: bool,
) -> Option<T> {
    let mut picked = None;
    egui::Frame::new()
        .fill(GROUND)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CONTROL_CORNER)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let gaps = 2.0 * choices.len().saturating_sub(1) as f32;
            let each = (ui.available_width() - gaps) / choices.len().max(1) as f32;
            ui.horizontal(|ui| {
                for &(value, label, dot) in choices {
                    let on = value == current;
                    // Room on the left for a dot, which is painted over the button.
                    let label = match dot {
                        Some(_) => format!("    {label}"),
                        None => label.to_string(),
                    };
                    let text = RichText::new(label).color(if on { TEXT } else { MUTED });
                    let button = egui::Button::new(text)
                        .fill(if on { RAISED } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(INNER_CORNER)
                        .min_size(egui::vec2(0.0, SMALL_HEIGHT));
                    let response = if full_width {
                        ui.add_sized(egui::vec2(each, SMALL_HEIGHT), button)
                    } else {
                        ui.add(button)
                    };
                    if let Some(color) = dot {
                        let at = egui::pos2(
                            response.rect.left() + BUTTON_PADDING.x + 4.0,
                            response.rect.center().y,
                        );
                        ui.painter().circle_filled(at, 4.0, color);
                    }
                    if response.clicked() && !on {
                        picked = Some(value);
                    }
                }
            });
        });
    picked
}

/// A small rounded label for something waiting on the user: "Zoom to 1:4".
pub fn paused_pill(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let fill = Color32::from_rgba_unmultiplied(0xe8, 0xc3, 0x6a, 0x20);
    let color = LIKELY;
    egui::Frame::new()
        .fill(fill)
        .corner_radius(ROUND)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).small().color(color)).selectable(false))
        })
        .inner
}

/// A small "i" whose hover holds an explanation: where a hint line went before.
pub fn info(ui: &mut egui::Ui, explanation: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    let color = if response.hovered() { TEXT } else { FAINT };
    let painter = ui.painter();
    painter.circle_stroke(rect.center(), 7.0, Stroke::new(1.0, color));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "i",
        font(ui.ctx(), label_style()),
        color,
    );
    response.on_hover_text(explanation)
}

/// A long job's progress: a thin bar (filled to `done`, or moving when how far isn't known),
/// a line saying what's happening, and Stop. Returns whether Stop was clicked.
pub fn progress(ui: &mut egui::Ui, done: Option<f32>, what: &str, can_stop: bool) -> bool {
    let bar = match done {
        Some(done) => egui::ProgressBar::new(done.clamp(0.0, 1.0)),
        None => egui::ProgressBar::new(0.0).animate(true),
    };
    ui.add(bar.desired_height(4.0).fill(ACCENT).corner_radius(ROUND));
    let mut stop = false;
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Label::new(RichText::new(what).small().color(MUTED)).wrap());
        if can_stop {
            stop = ui
                .add(small_button("Stop", ButtonKind::Secondary))
                .clicked();
        }
    });
    stop
}

/// A key to press, drawn as a keycap: `Ctrl K`, `?`. It's its text's size, whatever its row:
/// 11-pixel text with 5 pixels each side and 1 above and below, a line round it and a thicker
/// one under it, centered on the row.
pub fn kbd(ui: &mut egui::Ui, keys: &str) -> egui::Response {
    let galley = kbd_galley(ui, keys);
    let size = kbd_size(galley.size());
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_kbd(ui.painter(), rect, galley);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, keys));
    response
}

/// A keycap's text, laid out.
fn kbd_galley(ui: &egui::Ui, keys: &str) -> Arc<egui::Galley> {
    ui.painter()
        .layout_no_wrap(keys.to_owned(), font(ui.ctx(), label_style()), MUTED)
}

/// A keycap filling `rect`, with `galley` centered on it.
fn paint_kbd(painter: &egui::Painter, rect: egui::Rect, galley: Arc<egui::Galley>) {
    // The bottom edge: the line, 2 pixels deep under the cap.
    painter.rect_filled(rect, SMALL_CORNER, BORDER);
    let top = egui::Rect::from_min_max(rect.min, rect.max - egui::vec2(0.0, KBD_EDGE - 1.0));
    painter.rect(
        top,
        SMALL_CORNER,
        SURFACE,
        Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
    let at = top.center() - galley.size() / 2.0;
    painter.galley(at, galley, MUTED);
}

/// How much deeper a keycap's bottom edge is than its other sides.
const KBD_EDGE: f32 = 2.0;

/// A keycap's size around text of `text` size.
fn kbd_size(text: Vec2) -> Vec2 {
    egui::vec2(
        text.x + 2.0 * 5.0 + 2.0,
        text.y + 2.0 * 1.0 + 1.0 + KBD_EDGE,
    )
}

/// A small rounded label: a game version, a count.
pub fn pill(ui: &mut egui::Ui, text: impl Into<String>, color: Color32) -> egui::Response {
    egui::Frame::new()
        .fill(RAISED)
        .corner_radius(ROUND)
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).small().color(color)).selectable(false))
        })
        .inner
}

/// A [`pill`] that does something when clicked: a family's kinds, which opens them. Raised
/// further under the pointer.
pub fn pill_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let saved = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
    let response = ui.add(
        egui::Button::new(RichText::new(text).small().color(MUTED))
            .small()
            .fill(RAISED)
            .stroke(Stroke::NONE)
            .corner_radius(ROUND),
    );
    ui.spacing_mut().button_padding = saved;
    response
}

/// A ghost button that's only a line icon, `size` points square, its meaning on hover.
pub fn icon_button(ui: &mut egui::Ui, icon: Tool, size: f32, hint: &str) -> egui::Response {
    ui.add(
        egui::Button::image(icons::tool(icon, size * 0.55, MUTED))
            .frame_when_inactive(false)
            .min_size(egui::vec2(size, size)),
    )
    .on_hover_text(hint)
}

/// The frame of a popover: the world switcher, Share.
pub fn popover() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(POPOVER_CORNER)
        .inner_margin(Margin::same(16))
        .shadow(Shadow {
            offset: [0, 16],
            blur: 48,
            spread: 0,
            color: Color32::from_black_alpha(140),
        })
}

/// Numbers: coordinates, seeds, scores.
pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).monospace()
}

/// `n` with commas between thousands: 189,431.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A card set in a panel or dialog: the surface color, a line round it.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CARD_CORNER)
}

/// The frame of something floating over the map.
pub fn overlay() -> egui::Frame {
    egui::Frame::new()
        .fill(OVERLAY)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CARD_CORNER)
        .inner_margin(Margin::symmetric(10, 8))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(90),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_are_comma_separated() {
        assert_eq!(thousands(200_000), "200,000");
        assert_eq!(thousands(5), "5");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(
            thousands(18_446_744_073_709_551_615),
            "18,446,744,073,709,551,615"
        );
    }

    /// WCAG 2's contrast ratio between two opaque colors, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f64 {
        #[expect(
            clippy::disallowed_methods,
            reason = "WCAG's luminance formula for a test, not game math"
        )]
        fn channel(c: u8) -> f64 {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        let luminance = |c: Color32| {
            0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
        };
        let (l1, l2) = (luminance(a), luminance(b));
        (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
    }

    #[test]
    fn text_meets_contrast_on_every_background() {
        let backgrounds = [GROUND, PANEL, SURFACE, RAISED];
        for (name, text) in [
            ("TEXT", TEXT),
            ("MUTED", MUTED),
            ("GOOD", GOOD),
            ("LIKELY", LIKELY),
            ("IN_WORLD", IN_WORLD),
            ("WARN", WARN),
            ("ERROR", ERROR),
            ("ACCENT", ACCENT),
        ] {
            for background in backgrounds {
                let ratio = contrast(text, background);
                assert!(ratio >= 4.5, "{name} on {background:?}: {ratio:.2}");
            }
        }
        // Hints and placeholders sit on panels and text fields, not on raised controls.
        for background in [GROUND, PANEL, SURFACE] {
            let ratio = contrast(FAINT, background);
            assert!(ratio >= 4.5, "FAINT on {background:?}: {ratio:.2}");
        }
        // The main button's dark text on amber.
        assert!(contrast(GROUND, ACCENT) >= 4.5);
    }

    /// Where a text box's text sits in it, `[left, above, below]`, in a menu or not.
    fn padding(in_menu: bool, text_box: impl Fn(&mut String) -> egui::TextEdit<'_>) -> [f32; 3] {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut padding = [0.0; 3];
        let mut text = "Filter saves".to_string();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            if in_menu {
                egui::containers::menu::menu_style(ui.style_mut());
            }
            let output = text_box(&mut text).show(ui);
            let rect = output.response.rect;
            let text_rect = egui::Rect::from_min_size(output.galley_pos, output.galley.size());
            padding = [
                text_rect.left() - rect.left(),
                text_rect.top() - rect.top(),
                rect.bottom() - text_rect.bottom(),
            ];
        });
        // The font atlas made on the first frame, which nothing here uploads.
        output.textures_delta.clear();
        padding
    }

    #[test]
    fn a_text_box_in_a_menu_is_padded_as_in_a_panel() {
        // Ours is a control's height, taller than egui's: the same on the left, and centered.
        let [panel_left, ..] = padding(false, |t| egui::TextEdit::singleline(t));
        for (in_menu, small) in [(false, false), (true, false), (false, true), (true, true)] {
            let [left, above, below] = if small {
                padding(in_menu, |t| small_text_box(t))
            } else {
                padding(in_menu, |t| text_box(t))
            };
            assert!(
                (left - panel_left).abs() <= 1.0,
                "{left} against {panel_left}"
            );
            assert!((above - below).abs() <= 1.0, "{above} above, {below} below");
            assert!(above >= BUTTON_PADDING.y, "{above} above");
        }
    }

    #[test]
    fn a_keycap_is_its_text_s_size_whatever_its_row() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let (mut cap, mut row) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            row = ui
                .horizontal(|ui| {
                    ui.set_min_height(40.0);
                    cap = kbd(ui, "Ctrl K").rect;
                })
                .response
                .rect;
        });
        output.textures_delta.clear();
        // 11-pixel text: about 13 high, so 18 with the padding and the edges, as the mockup's.
        assert!((16.0..=20.0).contains(&cap.height()), "{cap:?}");
        assert!(cap.width() > cap.height(), "{cap:?}");
        assert!(
            (cap.center().y - row.center().y).abs() <= 0.5,
            "{cap:?} in {row:?}"
        );
    }

    #[test]
    fn a_menu_s_checkbox_is_framed_as_in_a_panel() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let panel = ctx.global_style();
        let mut menu = (*panel).clone();
        egui::containers::menu::menu_style(&mut menu);
        assert_eq!(menu.visuals.widgets.inactive.bg_stroke, Stroke::NONE);
        framed_as(&mut menu, &panel);
        assert_eq!(menu.visuals.widgets, panel.visuals.widgets);
    }

    #[test]
    fn only_folds_away_from_the_default_are_kept() {
        let mut folded = BTreeSet::new();
        assert!(!is_folded(&folded, "layers.biomes", false));
        assert!(is_folded(&folded, "search.range", true));
        set_folded(&mut folded, "layers.biomes", false, true);
        set_folded(&mut folded, "search.range", true, false);
        assert!(is_folded(&folded, "layers.biomes", false));
        assert!(!is_folded(&folded, "search.range", true));
        set_folded(&mut folded, "layers.biomes", false, false);
        set_folded(&mut folded, "search.range", true, true);
        assert!(folded.is_empty());
    }

    #[test]
    fn egui_s_text_box_in_a_menu_is_not() {
        // What `text_box` is for: if this starts failing, egui pads a menu's text box itself.
        let [left, above, _] = padding(true, |t| egui::TextEdit::singleline(t));
        let [panel_left, panel_above, _] = padding(false, |t| egui::TextEdit::singleline(t));
        assert!(left < panel_left - 1.0 && above < panel_above - 1.0);
    }
}
