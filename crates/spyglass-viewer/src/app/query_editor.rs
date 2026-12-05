//! The query editor: a query's text, colored by kind of word, with its error underlined on its
//! line, and a list under the cursor completing the word there (`docs/specs/viewer-design.md`,
//! Find; `docs/specs/search.md#completion`).

use std::fmt;
use std::ops::Range;

use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::{self, Key, Modifiers};
use spyglass::{Completion, CompletionKind, Completions, Game, Vocabulary};

use super::Pending;
use super::search_panel::highlight;
use crate::style;

/// The most completions the list shows at once; the arrows scroll it.
const SHOWN: usize = 8;

/// Why a query can't be used, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct QueryError {
    /// The line, from 1, when the error is on one.
    pub line: Option<usize>,
    /// The column, from 1, where the line stops parsing; `None` when it parses but names
    /// something the game doesn't have.
    pub column: Option<usize>,
    /// What's wrong.
    pub message: String,
}

impl QueryError {
    /// The error a query's resolving gave.
    pub fn of(error: spyglass::Error) -> Self {
        match error {
            spyglass::Error::InvalidQuery {
                line,
                column,
                message,
            } => QueryError {
                line: Some(line),
                column,
                message,
            },
            other => QueryError {
                line: None,
                column: None,
                message: other.to_string(),
            },
        }
    }
}

/// "Line 2: unknown biome …": the column is shown by the underline.
impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "Line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Completion between frames: the game's ids, built once on a thread of their own, and the
/// list's state. One serves every query editor, since one has the keyboard at a time.
#[derive(Default)]
pub(super) struct Completer {
    /// The ids of the game they were gathered for.
    vocabulary: Option<(&'static Game, Vocabulary)>,
    /// The ids being gathered, and for which game.
    gathering: Option<(&'static Game, Pending<Vocabulary>)>,
    /// The editor whose list is open: typing opens it, as does Ctrl+Space; Esc, accepting,
    /// and leaving the editor close it.
    open: Option<egui::Id>,
    /// The completion the arrows have chosen, in the list.
    chosen: usize,
}

impl Completer {
    /// Starts gathering `game`'s ids the first time, and picks them up once they're ready.
    fn gather(&mut self, ctx: &egui::Context, game: &'static Game) {
        if let Some((for_game, pending)) = &self.gathering
            && let Some(result) = pending.poll()
        {
            // A thread that died leaves completion off rather than trying again every frame.
            self.vocabulary = Some((*for_game, result.unwrap_or_default()));
            self.gathering = None;
        }
        let current = |g: &&'static Game| std::ptr::eq(*g, game);
        if !self.vocabulary.as_ref().is_some_and(|(g, _)| current(g))
            && !self.gathering.as_ref().is_some_and(|(g, _)| current(g))
        {
            self.gathering = Some((game, Pending::spawn(ctx, move || game.vocabulary())));
        }
    }

    /// `game`'s biome tags, without their `#`, once they're gathered; asking starts gathering
    /// them.
    pub fn biome_tags(&mut self, ctx: &egui::Context, game: &'static Game) -> &[String] {
        self.gather(ctx, game);
        self.ready(game)
            .map_or(&[], |v| v.tags(spyglass::IdKind::Biome))
    }

    /// `game`'s ids, if they're gathered.
    fn ready(&self, game: &'static Game) -> Option<&Vocabulary> {
        self.vocabulary
            .as_ref()
            .filter(|(g, _)| std::ptr::eq(*g, game))
            .map(|(_, v)| v)
    }
}

/// The query editor for `text`, named `salt`, with `hint` while it's empty and `error`
/// underlined where it is.
pub(super) fn query_editor(
    ui: &mut egui::Ui,
    completer: &mut Completer,
    game: &'static Game,
    salt: &str,
    text: &mut String,
    hint: &str,
    error: Option<&QueryError>,
) {
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(salt);
    completer.gather(&ctx, game);

    // The list's keys go to it before the text box sees them: the arrows choose, Tab (and
    // Enter, once something's typed) accepts, Esc closes.
    let shown = (completer.open == Some(id))
        .then(|| {
            let state = egui::TextEdit::load_state(&ctx, id)?;
            let at = cursor_byte(text, state.cursor.char_range()?)?;
            completer.ready(game).map(|v| completions(v, text, at))
        })
        .flatten()
        .filter(|c| !c.items.is_empty());
    if let Some(list) = &shown {
        let untyped = nothing_typed(text, list, &ctx, id);
        let key = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if key(Key::ArrowDown) {
            completer.chosen = (completer.chosen + 1) % list.items.len();
        }
        if key(Key::ArrowUp) {
            completer.chosen = (completer.chosen + list.items.len() - 1) % list.items.len();
        }
        if key(Key::Escape) {
            completer.open = None;
        }
        let accept = key(Key::Tab) || (!untyped && key(Key::Enter));
        if accept && let Some(completion) = list.items.get(completer.chosen) {
            accept_completion(&ctx, id, text, list.replace.clone(), completion);
            completer.open = None;
        }
    }

    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, wrap: f32| {
        let mut job = highlight(ui.ctx(), buffer.as_str());
        if let Some(range) = error.and_then(|e| marked(buffer.as_str(), e)) {
            underline(&mut job, range);
        }
        job.wrap.max_width = wrap;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let output = egui::TextEdit::multiline(text)
        .id(id)
        .code_editor()
        .desired_rows(4)
        .desired_width(f32::INFINITY)
        .hint_text(hint)
        .layouter(&mut layouter)
        .show(ui);
    let response = &output.response.response;
    if response.changed() {
        completer.open = Some(id);
        completer.chosen = 0;
    }
    if response.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space)) {
        completer.open = Some(id);
        completer.chosen = 0;
    }
    if completer.open == Some(id) && !response.has_focus() {
        completer.open = None;
    }
    if completer.open != Some(id) {
        return;
    }

    // The list, under the cursor.
    let Some(vocabulary) = completer.ready(game) else {
        return;
    };
    let Some(range) = output.cursor_range else {
        return;
    };
    if range.primary.index != range.secondary.index {
        return;
    }
    let Some(at) = cursor_byte(text, range) else {
        return;
    };
    let list = completions(vocabulary, text, at);
    if list.items.is_empty() {
        return;
    }
    completer.chosen = completer.chosen.min(list.items.len() - 1);
    let cursor_rect = output.galley.pos_from_cursor(range.primary);
    let corner = output.galley_pos + cursor_rect.left_bottom().to_vec2() + egui::vec2(0.0, 2.0);
    let first = completer
        .chosen
        .saturating_sub(SHOWN - 1)
        .min(list.items.len().saturating_sub(SHOWN));
    let mut clicked = None;
    egui::Area::new(id.with("completions"))
        .order(egui::Order::Foreground)
        .fixed_pos(corner)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(220.0);
                for (i, completion) in list.items.iter().enumerate().skip(first).take(SHOWN) {
                    if completion_row(ui, completion, i == completer.chosen).clicked() {
                        clicked = Some(i);
                    }
                }
                if list.items.len() > SHOWN {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} of {} · ↑ ↓ to see more",
                            completer.chosen + 1,
                            list.items.len()
                        ))
                        .small()
                        .color(style::FAINT),
                    );
                }
                ui.label(
                    egui::RichText::new("Tab to accept · Esc to close")
                        .small()
                        .color(style::FAINT),
                );
            });
        });
    if let Some(i) = clicked {
        accept_completion(&ctx, id, text, list.replace.clone(), &list.items[i]);
        completer.open = None;
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

/// The completions at byte `at` of `text`, less one that only repeats the word as typed.
fn completions(vocabulary: &Vocabulary, text: &str, at: usize) -> Completions {
    let mut list = vocabulary.complete(text, at);
    if let [only] = list.items.as_slice()
        && only.text == text[list.replace.clone()]
    {
        list.items.clear();
    }
    list
}

/// Whether nothing of the word at the cursor is typed yet, so Enter starts a line rather than
/// accepting.
fn nothing_typed(text: &str, list: &Completions, ctx: &egui::Context, id: egui::Id) -> bool {
    let at = egui::TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .and_then(|r| cursor_byte(text, r))
        .unwrap_or(list.replace.end);
    at <= list.replace.start
}

/// The byte offset of `range`'s primary cursor in `text`, if it's in it.
fn cursor_byte(text: &str, range: CCursorRange) -> Option<usize> {
    let chars = range.primary.index.0;
    match text.char_indices().nth(chars) {
        Some((at, _)) => Some(at),
        None => (text.chars().count() == chars).then_some(text.len()),
    }
}

/// One completion: its text, and its name at the right, the chosen one highlighted.
fn completion_row(ui: &mut egui::Ui, completion: &Completion, chosen: bool) -> egui::Response {
    let color = match completion.kind {
        CompletionKind::Keyword => style::MUTED,
        CompletionKind::Id(_) | CompletionKind::Tag(_) => style::QUERY_ID,
    };
    let row = ui
        .horizontal(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new(&completion.text)
                    .monospace()
                    .color(color),
            );
            ui.add_space(16.0);
            // The name fits in what's left, cut short when the id is long.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&completion.name)
                            .small()
                            .color(style::FAINT),
                    )
                    .truncate(),
                );
            });
        })
        .response;
    if chosen {
        ui.painter().rect_filled(
            row.rect.expand(2.0),
            3.0,
            style::ACCENT.gamma_multiply(0.15),
        );
    }
    row.interact(egui::Sense::click())
}

/// Puts `completion` in place of `replace` in `text`, then a space unless one follows (or it
/// opens or closes a group), and the cursor after it.
fn accept_completion(
    ctx: &egui::Context,
    id: egui::Id,
    text: &mut String,
    replace: Range<usize>,
    completion: &Completion,
) {
    let mut insert = completion.text.clone();
    let spaced = text[replace.end..].starts_with([' ', '\t']);
    if !spaced && !matches!(insert.as_str(), "{" | "}") {
        insert.push(' ');
    }
    let end = replace.start + insert.len();
    text.replace_range(replace, &insert);
    let after = if spaced {
        text[..end].chars().count() + 1
    } else {
        text[..end].chars().count()
    };
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(after))));
        egui::TextEdit::store_state(ctx, id, state);
    }
}

/// The byte range `error` underlines in `text`: from its column to the end of the word
/// there, or the last word of the line when the column is past it (the line ended too soon),
/// or the whole line when it parses but names something the game doesn't have.
fn marked(text: &str, error: &QueryError) -> Option<Range<usize>> {
    let line = error.line?;
    let start = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum::<usize>();
    let content = text[start..].split('\n').next()?.trim_end_matches('\r');
    let blank = |c: char| c == ' ' || c == '\t';
    let range = match error.column {
        None => {
            let trimmed = content.trim_start_matches(blank);
            let from = content.len() - trimmed.len();
            from..from + trimmed.trim_end_matches(blank).len()
        }
        Some(column) => match content.char_indices().nth(column - 1) {
            Some((from, c)) if !blank(c) => {
                from..content[from..]
                    .find(blank)
                    .map_or(content.len(), |i| from + i)
            }
            _ => {
                let words = content.trim_end_matches(blank);
                words.rfind(blank).map_or(0, |i| i + 1)..words.len()
            }
        },
    };
    (!range.is_empty()).then(|| start + range.start..start + range.end)
}

/// Underlines `range` of `job` in the error color, splitting the sections it cuts.
fn underline(job: &mut LayoutJob, range: Range<usize>) {
    let mut sections = Vec::with_capacity(job.sections.len() + 2);
    for section in job.sections.drain(..) {
        let r = section.byte_range.start.0..section.byte_range.end.0;
        let cuts = [
            r.start,
            range.start.clamp(r.start, r.end),
            range.end.clamp(r.start, r.end),
            r.end,
        ];
        for part in cuts.windows(2) {
            if part[0] == part[1] {
                continue;
            }
            let mut piece = section.clone();
            piece.byte_range = part[0].into()..part[1].into();
            if part[0] >= range.start && part[1] <= range.end {
                piece.format.underline = egui::Stroke::new(1.5, style::ERROR);
                piece.format.background = style::ERROR.gamma_multiply(0.12);
            }
            sections.push(piece);
        }
    }
    job.sections = sections;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(line: usize, column: Option<usize>) -> QueryError {
        QueryError {
            line: Some(line),
            column,
            message: String::new(),
        }
    }

    #[test]
    fn errors_mark_their_word_or_line() {
        let text = "require igloo within 100 of spawn\nrequire biome cherry_grov within 9 of spawn";
        let at = |e: QueryError| marked(text, &e).map(|r| &text[r]);
        assert_eq!(at(error(1, Some(9))), Some("igloo"));
        assert_eq!(at(error(2, Some(15))), Some("cherry_grov"));
        // Past the line's end: its last word.
        assert_eq!(at(error(1, Some(34))), Some("spawn"));
        // Past it after a trailing space too.
        assert_eq!(
            marked("find igloo ", &error(1, Some(11))).map(|r| r.start),
            Some(5)
        );
        // A name the game doesn't have: the whole line.
        assert_eq!(at(error(2, None)), Some(&text[34..]));
        assert_eq!(
            marked(
                text,
                &QueryError {
                    line: None,
                    ..error(1, None)
                }
            ),
            None
        );
        assert_eq!(marked(text, &error(9, Some(1))), None);
    }

    #[test]
    fn an_underline_splits_only_what_it_cuts() {
        let ctx = egui::Context::default();
        let text = "require igloo within";
        let mut job = highlight(&ctx, text);
        let before = job.sections.len();
        underline(&mut job, 9..13);
        let marked: Vec<&str> = job
            .sections
            .iter()
            .filter(|s| s.format.underline.width > 0.0)
            .map(|s| &text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(marked.concat(), "gloo");
        assert_eq!(job.sections.len(), before + 1);
        let all: String = job
            .sections
            .iter()
            .map(|s| &text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(all, text);
    }

    #[test]
    fn cursors_count_characters() {
        let range = |i: usize| CCursorRange::one(CCursor::new(i));
        assert_eq!(cursor_byte("aé b", range(2)), Some(3));
        assert_eq!(cursor_byte("aé b", range(4)), Some(5));
        assert_eq!(cursor_byte("aé b", range(5)), None);
    }
}
