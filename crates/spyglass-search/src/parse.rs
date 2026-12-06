//! The query parser: lines into tokens, tokens into constraints (`docs/specs/search.md`).

use spyglass_data::dimension::Dimension;

use crate::query::{
    Anchor, AnyOf, Constraint, Count, DEFAULT_FLOWER_STEP, DEFAULT_STEP, DEFAULT_Y, FLOWER_Y_STEP,
    Find, GROUP_MEMBERS, Heights, Importance, Kind, LootItem, MAX_ANCHORS, MAX_COORDINATE,
    MAX_ENCHANTMENT_LEVEL, MAX_FEATURE_BIOME_SIDE, MAX_FEATURE_SIDE, MAX_FIELD, MAX_FLOWER_SAMPLES,
    MAX_HEIGHT, MAX_HEIGHT_SAMPLES, MAX_LOOT_SIDE, MAX_PLACE_SIDE, MAX_SAMPLES, MAX_SPOT_RADIUS,
    Names, Place, Region, Sampling, StructureAnchor, Target, keyword,
};

/// Why a query's text didn't parse, and where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}, column {column}: {message}")]
pub struct ParseError {
    /// The line, from 1.
    pub line: usize,
    /// The column in characters, from 1.
    pub column: usize,
    /// What's wrong.
    pub message: String,
}

/// The query language's words, which a bare id can't be (`minecraft:end` can).
const KEYWORDS: [&str; 36] = [
    "find",
    "any",
    "flower",
    "field",
    "chance",
    "feature",
    "loot",
    "with",
    "here",
    "apart",
    "point",
    "height",
    "flat",
    "require",
    "prefer",
    "weight",
    "no",
    "cluster",
    "within",
    "of",
    "each",
    "other",
    "one",
    "spot",
    "in",
    "to",
    "spawn",
    "slime",
    "biome",
    "covers",
    "at",
    "y",
    "step",
    "overworld",
    "nether",
    "end",
];

/// A word of a line, and its column.
#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    /// The word.
    text: &'a str,
    /// Its first character's column, from 1.
    column: usize,
}

/// Splits a line into tokens, dropping its comment. A `#` at the start of a word starts a
/// comment when it's a word on its own, or the line's first word outside a group; otherwise
/// it's a tag, as in `#minecraft:village`. Inside a group a member may start with a tag, so
/// there only a `#` on its own starts a comment.
fn tokens(line: &str, in_group: bool) -> Vec<Token<'_>> {
    split(line, in_group).0
}

/// [`tokens`], and whether a comment ended the line early.
fn split(line: &str, in_group: bool) -> (Vec<Token<'_>>, bool) {
    let mut out = Vec::new();
    let mut start: Option<(usize, usize)> = None; // byte offset and column of the current token
    let mut chars = line.char_indices().enumerate().peekable();
    // `index` counts characters, for columns; `at` is the byte offset, for slicing.
    while let Some((index, (at, c))) = chars.next() {
        let blank = c == ' ' || c == '\t';
        if blank {
            if let Some((from, column)) = start.take() {
                out.push(Token {
                    text: &line[from..at],
                    column,
                });
            }
            continue;
        }
        if c == '#' && start.is_none() {
            let next_blank = chars
                .peek()
                .is_none_or(|&(_, (_, n))| n == ' ' || n == '\t');
            if (out.is_empty() && !in_group) || next_blank {
                return (out, true);
            }
        }
        if start.is_none() {
            start = Some((at, index + 1));
        }
    }
    if let Some((from, column)) = start {
        out.push(Token {
            text: &line[from..],
            column,
        });
    }
    (out, false)
}

/// A parsed query: its `find` line, its constraints, each with its line, and its groups.
pub(crate) struct ParsedQuery {
    /// The `find` line's number and what it asks for, if there is one.
    pub find: Option<(usize, Find)>,
    /// Each constraint with its line's number, in order, groups' members included.
    pub constraints: Vec<(usize, Constraint)>,
    /// The any-of groups, in order.
    pub groups: Vec<AnyOf>,
}

/// A group whose `}` hasn't been read yet.
struct OpenGroup {
    /// Whether it's `require any of {`.
    required: bool,
    /// The `{`'s line, from 1.
    line: usize,
    /// The `{`'s column, where an unclosed group's error points.
    column: usize,
    /// Its first member's index among the constraints.
    first: usize,
}

/// Parses a whole query: an optional `find` line before its constraints. A line
/// `require any of {` or `prefer any of {` opens a group, whose members follow one per line
/// until a `}` line (ADR 0082).
pub(crate) fn query(text: &str) -> Result<ParsedQuery, ParseError> {
    let mut out = ParsedQuery {
        find: None,
        constraints: Vec::new(),
        groups: Vec::new(),
    };
    let mut open: Option<OpenGroup> = None;
    for (i, line) in text.lines().enumerate() {
        let tokens = tokens(line, open.is_some());
        if tokens.is_empty() {
            continue;
        }
        let mut parser = Parser {
            line: i + 1,
            tokens: &tokens,
            next: 0,
            end_column: tokens
                .last()
                .map_or(1, |t| t.column + t.text.chars().count()),
            here: out.find.is_some(),
            probe: None,
            offered: Offered::default(),
        };
        if let Some(group) = &open {
            if parser.peek_is("}") {
                let members = group.first..out.constraints.len();
                if members.len() < *GROUP_MEMBERS.start() {
                    return Err(parser.error(format!(
                        "a group has at least {} members",
                        GROUP_MEMBERS.start()
                    )));
                }
                parser.next += 1;
                let importance = parser.group_weight(group.required)?;
                out.groups.push(AnyOf {
                    importance,
                    members,
                    lines: [group.line, i + 1],
                });
                open = None;
                continue;
            }
            if out.constraints.len() - group.first == *GROUP_MEMBERS.end() {
                return Err(parser.error(format!(
                    "a group has at most {} members",
                    GROUP_MEMBERS.end()
                )));
            }
            let member = parser.member(out.groups.len())?;
            out.constraints.push((i + 1, member));
            continue;
        }
        if parser.peek_is("}") {
            return Err(parser.error("`}` closes a group, and none is open"));
        }
        if parser.peek_is("find") {
            if out.find.is_some() {
                return Err(parser.error("a query has at most one `find` line"));
            }
            if !out.constraints.is_empty() {
                return Err(parser.error("the `find` line comes before every constraint"));
            }
            out.find = Some((i + 1, parser.find()?));
        } else if let Some((required, column)) = parser.group_start()? {
            open = Some(OpenGroup {
                required,
                line: i + 1,
                column,
                first: out.constraints.len(),
            });
        } else {
            out.constraints.push((i + 1, parser.constraint()?));
        }
    }
    if let Some(group) = open {
        return Err(ParseError {
            line: group.line,
            column: group.column,
            message: "this group isn't closed: end it with `}` on a line of its own".to_string(),
        });
    }
    if out.find.is_none() && out.constraints.is_empty() {
        return Err(ParseError {
            line: 1,
            column: 1,
            message: "a query needs at least one constraint".to_string(),
        });
    }
    Ok(out)
}

/// What the query could go on with at byte `cursor` of `text`: the byte range of the word the
/// cursor is in (empty between words), and the keywords and kinds of id the parser would take
/// there. The lines before give the context (an open group, a `find` line); the line's own
/// words after the cursor are ignored. Nothing is offered in a comment, after an error earlier
/// on the line, or where only a number or a point fits.
pub(crate) fn offered_at(text: &str, cursor: usize) -> (std::ops::Range<usize>, Offered) {
    let cursor = cursor.min(text.len());
    if !text.is_char_boundary(cursor) {
        return (cursor..cursor, Offered::default());
    }
    let line_start = text[..cursor].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[cursor..].find('\n').map_or(text.len(), |i| cursor + i);
    let line = text[line_start..line_end]
        .strip_suffix('\r')
        .unwrap_or(&text[line_start..line_end]);
    let at = (cursor - line_start).min(line.len());

    // The lines before: whether a group is open, and whether it's required; whether a `find`
    // line or a constraint came first. Lines that don't parse count as what they start like.
    let mut group: Option<bool> = None;
    let (mut find, mut constraints) = (false, false);
    for before in text[..line_start].lines() {
        let tokens = tokens(before, group.is_some());
        let word = |i: usize| tokens.get(i).map(|t| t.text);
        match (word(0), group) {
            (None, _) => {}
            (Some("}"), Some(_)) => group = None,
            (Some(_), Some(_)) => constraints = true,
            (Some("find"), None) => find = true,
            (Some(first @ ("require" | "prefer")), None) if word(1) == Some("any") => {
                group = Some(first == "require");
            }
            (Some(_), None) => constraints = true,
        }
    }

    let word_start = line[..at].rfind([' ', '\t']).map_or(0, |i| i + 1);
    let word_end = line[at..].find([' ', '\t']).map_or(line.len(), |i| at + i);
    let replace = line_start + word_start..line_start + word_end;
    let nothing = (replace.clone(), Offered::default());
    let (mut tokens, comment) = split(&line[..word_start], group.is_some());
    // A `#` starting a line's first word outside a group starts a comment.
    if comment || (tokens.is_empty() && group.is_none() && line[word_start..].starts_with('#')) {
        return nothing;
    }
    let probe = tokens.len();
    // The stand-in for the word at the cursor: empty, it's no keyword, id, number or point.
    tokens.push(Token {
        text: "",
        column: line[..word_start].chars().count() + 1,
    });
    let mut parser = Parser {
        line: 1,
        tokens: &tokens,
        next: 0,
        end_column: 1,
        here: find,
        probe: Some(probe),
        offered: Offered::default(),
    };
    // Errors are expected: the stand-in ends every line. What was offered before it is the
    // answer.
    match group {
        Some(required) => {
            if parser.peek_is("}") {
                parser.next += 1;
                let _ = parser.group_weight(required);
            } else {
                parser.offer(&["}"]);
                let _ = parser.member(0);
            }
        }
        None => {
            if find || constraints {
                parser.offer(&["require", "prefer"]);
            } else {
                parser.offer(&["find", "require", "prefer"]);
            }
            if parser.peek_is("find") {
                if !find && !constraints {
                    let _ = parser.find();
                }
            } else if let Ok(None) = parser.group_start() {
                let _ = parser.constraint();
            }
        }
    }
    let mut offered = parser.offered;
    let mut seen = std::collections::HashSet::new();
    offered.keywords.retain(|k| seen.insert(*k));
    let mut seen = std::collections::HashSet::new();
    offered.ids.retain(|k| seen.insert(*k));
    if offered.keywords.is_empty() && offered.ids.is_empty() {
        return nothing;
    }
    (replace, offered)
}

/// One line's tokens, read left to right.
struct Parser<'t, 'a> {
    /// The line's number, from 1, for errors.
    line: usize,
    /// The line's tokens.
    tokens: &'t [Token<'a>],
    /// The index of the next token to read.
    next: usize,
    /// The column just past the last token, where "end of line" errors point.
    end_column: usize,
    /// Whether `here` may be an anchor: a `find` line came first.
    here: bool,
    /// When completing, the index of the token the cursor is at: a stand-in that matches
    /// nothing, so the parser tries every way the line could go on there and notes each in
    /// `offered`.
    probe: Option<usize>,
    /// The keywords and kinds of id the parser tried at `probe`.
    offered: Offered,
}

/// What a line could go on with at a point: the keywords, and the kinds of id.
#[derive(Debug, Default)]
pub(crate) struct Offered {
    /// Keywords and symbols (`|`, `{`, `}`), in the order the parser tried them.
    pub keywords: Vec<&'static str>,
    /// Kinds of id, in the order the parser tried them.
    pub ids: Vec<IdKind>,
}

/// A kind of id the query language takes: what completes it, and what its errors call it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdKind {
    /// A structure id, or `#` and a structure tag.
    Structure,
    /// A biome id, or `#` and a biome tag.
    Biome,
    /// A placed feature's id, or a configured feature's.
    Feature,
    /// An item id, or `#` and an item tag.
    Item,
    /// An enchantment's id.
    Enchantment,
    /// A flower's block id.
    Flower,
}

impl IdKind {
    /// Whether a `#` and a tag may stand for an id of this kind.
    pub fn takes_tags(self) -> bool {
        matches!(self, IdKind::Structure | IdKind::Biome | IdKind::Item)
    }

    /// Its name in errors: "a structure".
    fn what(self) -> &'static str {
        match self {
            IdKind::Structure => "a structure",
            IdKind::Biome => "a biome",
            IdKind::Feature => "a feature",
            IdKind::Item => "an item",
            IdKind::Enchantment => "an enchantment",
            IdKind::Flower => "a flower",
        }
    }
}

type Parsed<T> = Result<T, ParseError>;

impl<'a> Parser<'_, 'a> {
    fn peek(&self) -> Option<Token<'a>> {
        self.tokens.get(self.next).copied()
    }

    fn peek_is(&self, word: &str) -> bool {
        self.peek().is_some_and(|t| t.text == word)
    }

    /// An error at the next token, or at the end of the line.
    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            line: self.line,
            column: self.peek().map_or(self.end_column, |t| t.column),
            message: message.into(),
        }
    }

    /// An error at `token`.
    fn error_at(&self, token: Token<'_>, message: impl Into<String>) -> ParseError {
        ParseError {
            line: self.line,
            column: token.column,
            message: message.into(),
        }
    }

    /// "expected X, found Y" at the next token.
    fn expected(&self, what: &str) -> ParseError {
        match self.peek() {
            Some(t) => self.error(format!("expected {what}, found `{}`", t.text)),
            None => self.error(format!("expected {what} at the end of the line")),
        }
    }

    fn take(&mut self, what: &str) -> Parsed<Token<'a>> {
        let token = self.peek().ok_or_else(|| self.expected(what))?;
        self.next += 1;
        Ok(token)
    }

    /// Notes `words` as what the line could go on with, if the next token is the probe.
    fn offer(&mut self, words: &[&'static str]) {
        self.offer_at(self.next, words);
    }

    /// Notes `words` as what the line could go on with, if token `index` is the probe.
    fn offer_at(&mut self, index: usize, words: &[&'static str]) {
        if self.probe == Some(index) {
            self.offered.keywords.extend_from_slice(words);
        }
    }

    /// Notes an id of `kind` as what the line could go on with, if the next token is the probe.
    fn want(&mut self, kind: IdKind) {
        if self.probe == Some(self.next) {
            self.offered.ids.push(kind);
        }
    }

    fn keyword(&mut self, word: &'static str) -> Parsed<()> {
        self.offer(&[word]);
        if self.peek_is(word) {
            self.next += 1;
            Ok(())
        } else {
            Err(self.expected(&format!("`{word}`")))
        }
    }

    /// Takes `word` if it's next.
    fn eat(&mut self, word: &'static str) -> bool {
        self.offer(&[word]);
        let found = self.peek_is(word);
        if found {
            self.next += 1;
        }
        found
    }

    /// `find TARGET [place] [sampling | [in biome B] heights] [apart D]`: sampling for a biome
    /// or point, a biome and heights for a feature.
    fn find(&mut self) -> Parsed<Find> {
        self.keyword("find")?;
        let mut target = if self.eat("biome") {
            Target::Biome(self.biome()?)
        } else if self.eat("feature") {
            Target::Feature {
                feature: self.id(IdKind::Feature)?,
                biome: None,
                heights: None,
            }
        } else if self.eat("loot") {
            Target::Loot(self.loot_item()?)
        } else if self.eat("point") {
            Target::Point
        } else {
            Target::Structure(self.structure()?)
        };
        // `within R` alone is around the origin the search is given.
        let origin = self.peek_is("within")
            && !self
                .tokens
                .get(self.next + 2)
                .is_some_and(|t| t.text == "of");
        let start = self.peek();
        let place = if origin {
            self.next += 1;
            Place::Within {
                radius: self.radius()?,
                anchor: Anchor::Origin,
            }
        } else {
            // The target isn't its own anchor.
            let here = std::mem::replace(&mut self.here, false);
            let place = self.place(true);
            self.here = here;
            place?
        };
        if let Target::Feature { biome, heights, .. } = &mut target {
            *biome = self.feature_biome(start, &place)?;
            *heights = self.heights()?;
        }
        if matches!(target, Target::Loot(_)) && !place.fits_loot() {
            return Err(self.too_wide(start, Limited::Loot));
        }
        let sampling = match target {
            Target::Structure(_) | Target::Feature { .. } | Target::Loot(_) => Sampling::default(),
            Target::Biome(_) | Target::Point => self.sampling(&place)?,
        };
        let apart = if self.eat("apart") {
            self.distance()?
        } else {
            target.default_apart()
        };
        if self.peek().is_some() {
            return Err(self.expected("the end of the line"));
        }
        Ok(Find {
            target,
            place,
            sampling,
            apart,
        })
    }

    /// `require any of {` or `prefer any of {`, the whole line: whether it's required, and the
    /// `{`'s column. `None`, reading nothing, for any other line.
    fn group_start(&mut self) -> Parsed<Option<(bool, usize)>> {
        let required = match self.peek().map(|t| t.text) {
            Some("require") => true,
            Some("prefer") => false,
            _ => return Ok(None),
        };
        self.offer_at(self.next + 1, &["any"]);
        if self
            .tokens
            .get(self.next + 1)
            .is_none_or(|t| t.text != "any")
        {
            return Ok(None);
        }
        self.next += 1;
        self.offer_at(self.next + 1, &["of"]);
        match self.tokens.get(self.next + 1) {
            Some(t) if t.text == "of" => {}
            Some(_) => {
                return Err(
                    self.error("`any` starts a group, `any of {`; write `minecraft:any` for an id")
                );
            }
            None => {
                self.next += 1;
                return Err(self.expected("`of`"));
            }
        }
        self.next += 2;
        self.offer(&["{"]);
        let brace = self.take("`{`")?;
        if brace.text != "{" {
            return Err(self.error_at(brace, format!("expected `{{`, found `{}`", brace.text)));
        }
        if self.peek().is_some() {
            return Err(self.error("a group's members go on the lines after its `{`"));
        }
        Ok(Some((required, brace.column)))
    }

    /// What follows a group's `}`: `weight N` on a preferred group, then the end of the line.
    fn group_weight(&mut self, required: bool) -> Parsed<Importance> {
        let importance = if required {
            if self.peek_is("weight") {
                return Err(self.error("only preferred groups have a weight"));
            }
            Importance::Required
        } else if self.eat("weight") {
            Importance::Preferred {
                weight: self.number("a weight", 1, 1000)?,
            }
        } else {
            Importance::Preferred { weight: 1 }
        };
        if self.peek().is_some() {
            return Err(self.expected("the end of the line"));
        }
        Ok(importance)
    }

    /// A group's member: `[dimension] constraint`, with no `require`, `prefer` or `weight`.
    fn member(&mut self, group: usize) -> Parsed<Constraint> {
        match self.peek().map(|t| t.text) {
            Some("require" | "prefer") => {
                return Err(self
                    .error("a group's members have no `require` or `prefer`: the group has one"));
            }
            Some("find") => {
                return Err(self.error("the `find` line comes before every constraint"));
            }
            Some("any") => return Err(self.error("groups don't nest")),
            _ => {}
        }
        let dimension = self.dimension();
        let kind = self.kind()?;
        if self.peek_is("weight") {
            return Err(self.error("a group's members have no weight: write it after the `}`"));
        }
        if self.peek().is_some() {
            return Err(self.expected("the end of the line"));
        }
        Ok(Constraint {
            importance: Importance::Member { group },
            dimension,
            kind,
        })
    }

    /// An optional dimension, `overworld`, `nether` or `end`.
    fn dimension(&mut self) -> Option<Dimension> {
        Dimension::ALL.into_iter().find(|&d| self.eat(keyword(d)))
    }

    fn constraint(&mut self) -> Parsed<Constraint> {
        let required = match self.peek().map(|t| t.text) {
            Some("require") => true,
            Some("prefer") => false,
            _ => return Err(self.expected("`require` or `prefer`")),
        };
        self.next += 1;
        let dimension = self.dimension();
        let kind = self.kind()?;
        let importance = if required {
            if self.peek_is("weight") {
                return Err(self.error("only preferred constraints have a weight"));
            }
            Importance::Required
        } else if self.eat("weight") {
            Importance::Preferred {
                weight: self.number("a weight", 1, 1000)?,
            }
        } else {
            Importance::Preferred { weight: 1 }
        };
        if self.peek().is_some() {
            return Err(self.expected("the end of the line"));
        }
        Ok(Constraint {
            importance,
            dimension,
            kind,
        })
    }

    fn kind(&mut self) -> Parsed<Kind> {
        self.offer(&["cluster", "biome", "spawn", "height", "flat", "flower"]);
        let first = self.peek().ok_or_else(|| self.expected("a constraint"))?;
        match first.text {
            "cluster" => {
                self.next += 1;
                let size = self.number("a cluster size", 2, 64)?;
                let feature = if self.eat("feature") {
                    Some(self.id(IdKind::Feature)?)
                } else {
                    None
                };
                let structure = match feature {
                    Some(_) => None,
                    None => Some(self.structure()?),
                };
                self.keyword("within")?;
                let distance_token = self.peek();
                let apart = self.distance()?;
                self.keyword("of")?;
                if let Some(structure) = &structure
                    && self.eat("one")
                {
                    self.keyword("spot")?;
                    if !(1..=MAX_SPOT_RADIUS).contains(&apart) {
                        let token = distance_token.expect("a distance was read");
                        return Err(self.error_at(
                            token,
                            format!("a spot's radius must be 1 to {MAX_SPOT_RADIUS}"),
                        ));
                    }
                    return Ok(Kind::Spot {
                        size,
                        structure: structure.clone(),
                        radius: apart,
                        place: self.place(true)?,
                    });
                }
                for word in ["each", "other"] {
                    self.keyword(word)?;
                }
                if let Some(feature) = feature {
                    let (place, biome) = self.feature_place()?;
                    return Ok(Kind::FeatureCluster {
                        size,
                        feature,
                        apart,
                        place,
                        biome,
                        heights: self.heights()?,
                    });
                }
                let place = self.place(true)?;
                let structure = structure.expect("a structure when not a feature");
                Ok(Kind::Cluster {
                    size,
                    structure,
                    apart,
                    place,
                })
            }
            "biome" => {
                self.next += 1;
                let biome = self.biome()?;
                if self.eat("covers") {
                    let percent = self.percentage()?;
                    let place = self.place(true)?;
                    let sampling = self.sampling(&place)?;
                    Ok(Kind::Coverage {
                        biome,
                        percent,
                        place,
                        sampling,
                    })
                } else {
                    self.biome_presence(true, biome)
                }
            }
            "spawn" => {
                self.next += 1;
                Ok(Kind::Spawn {
                    place: self.place(false)?,
                })
            }
            "height" => {
                self.next += 1;
                let one = self.signed("a height", MAX_HEIGHT)?;
                self.keyword("to")?;
                let other = self.signed("a height", MAX_HEIGHT)?;
                let place = self.place(true)?;
                let step = self.height_step(&place)?;
                Ok(Kind::Height {
                    min: one.min(other),
                    max: one.max(other),
                    place,
                    step,
                })
            }
            "flat" => {
                self.next += 1;
                let range = self.number("a height difference", 0, MAX_HEIGHT.unsigned_abs())?;
                let place = self.place(true)?;
                let step = self.height_step(&place)?;
                Ok(Kind::Flat { range, place, step })
            }
            "flower" => {
                self.next += 1;
                let flower = self.id(IdKind::Flower)?;
                self.keyword("field")?;
                let size = self.number("a field size in blocks", 1, MAX_FIELD)?;
                let chance = if self.eat("chance") {
                    self.percentage()?
                } else {
                    100
                };
                let place = self.place(true)?;
                let start = self.peek();
                let heights = self.heights()?.map_or([DEFAULT_Y; 2], |h| [h.min, h.max]);
                let step = if self.eat("step") {
                    self.number("a step", 1, 4096)?
                } else {
                    DEFAULT_FLOWER_STEP
                };
                let levels =
                    (i64::from(heights[1]) - i64::from(heights[0])) / i64::from(FLOWER_Y_STEP) + 2;
                if place.grid_bound(step).saturating_mul(levels.unsigned_abs()) > MAX_FLOWER_SAMPLES
                {
                    let message = format!(
                        "this flower field has over {MAX_FLOWER_SAMPLES} samples: use a larger \
                         `step`, fewer heights or a smaller place"
                    );
                    return Err(match start {
                        Some(t) => self.error_at(t, message),
                        None => self.error(message),
                    });
                }
                Ok(Kind::FlowerField {
                    flower,
                    size,
                    chance,
                    heights,
                    place,
                    step,
                })
            }
            _ => {
                let count = self.count()?;
                if count == Count::No && self.eat("biome") {
                    let biome = self.biome()?;
                    return self.biome_presence(false, biome);
                }
                if self.eat("slime") {
                    let region = self.region()?;
                    return Ok(Kind::Slime { count, region });
                }
                if self.eat("feature") {
                    let feature = self.id(IdKind::Feature)?;
                    let (place, biome) = self.feature_place()?;
                    return Ok(Kind::Features {
                        count,
                        feature,
                        place,
                        biome,
                        heights: self.heights()?,
                    });
                }
                if self.eat("loot") {
                    let item = self.loot_item()?;
                    let place = self.loot_place()?;
                    return Ok(Kind::Loot { count, item, place });
                }
                let structure = self.structure()?;
                let region = self.region()?;
                Ok(Kind::Structures {
                    count,
                    structure,
                    region,
                })
            }
        }
    }

    fn biome_presence(&mut self, present: bool, biome: Names) -> Parsed<Kind> {
        let place = self.place(true)?;
        let sampling = self.sampling(&place)?;
        Ok(Kind::Biome {
            present,
            biome,
            place,
            sampling,
        })
    }

    /// An optional count: `no`, a number, or nothing for 1.
    fn count(&mut self) -> Parsed<Count> {
        if self.eat("no") {
            return Ok(Count::No);
        }
        match self.peek() {
            Some(t) if t.text.starts_with(|c: char| c.is_ascii_digit()) => {
                if t.text == "0" {
                    return Err(self.error("a count of 0: write `no` instead"));
                }
                Ok(Count::AtLeast(self.number("a count", 1, 10_000)?))
            }
            _ => Ok(Count::AtLeast(1)),
        }
    }

    /// `place`, or `within R of STRUCTURE place`.
    fn region(&mut self) -> Parsed<Region> {
        // `within R of` starts both forms: the word after `of` tells them apart, and for a
        // place the parser goes back to read it whole. Anchors chain until a place.
        let mut anchors = Vec::new();
        loop {
            let start = self.next;
            let within = self.peek();
            if self.eat("within") {
                let radius = self.radius()?;
                self.keyword("of")?;
                self.offer_anchors(true);
                let anchor = self.peek().ok_or_else(|| self.expected("an anchor"))?;
                if !matches!(anchor.text, "spawn" | "here") && point(anchor.text).is_none() {
                    if anchors.len() == MAX_ANCHORS {
                        let message = format!("anchors chain at most {MAX_ANCHORS} deep");
                        return Err(match within {
                            Some(t) => self.error_at(t, message),
                            None => self.error(message),
                        });
                    }
                    let structure = self.structure()?;
                    anchors.push(StructureAnchor { radius, structure });
                    continue;
                }
                self.next = start;
            }
            let place = self.place(true)?;
            return Ok(if anchors.is_empty() {
                Region::Place(place)
            } else {
                Region::NearStructure { anchors, place }
            });
        }
    }

    /// Offers the anchors a place may have after `of`: `spawn` if `spawn_anchor`, and `here`
    /// if a `find` line came first.
    fn offer_anchors(&mut self, spawn_anchor: bool) {
        if spawn_anchor {
            self.offer(&["spawn"]);
        }
        if self.here {
            self.offer(&["here"]);
        }
    }

    /// `within R of spawn|POINT` (spawn only if `spawn_anchor`) or `in POINT to POINT`.
    fn place(&mut self, spawn_anchor: bool) -> Parsed<Place> {
        self.offer(&["within", "in"]);
        match self.peek().map(|t| t.text) {
            Some("within") => {
                self.next += 1;
                let radius = self.radius()?;
                self.keyword("of")?;
                self.offer_anchors(spawn_anchor);
                let anchor = if self.peek_is("spawn") {
                    if !spawn_anchor {
                        return Err(self.error("the spawn can't be its own anchor"));
                    }
                    self.next += 1;
                    Anchor::Spawn
                } else if self.peek_is("here") {
                    if !self.here {
                        return Err(self.error(
                            "`here` is the target of a `find` line, which this query doesn't have \
                             before this line",
                        ));
                    }
                    self.next += 1;
                    Anchor::Here
                } else {
                    let what = if spawn_anchor {
                        "`spawn` or a point `x,z`"
                    } else {
                        "a point `x,z`"
                    };
                    Anchor::Point(self.point(what)?)
                };
                Ok(Place::Within { radius, anchor })
            }
            Some("in") => {
                self.next += 1;
                let first = self.peek();
                let corner = self.point("a point `x,z`")?;
                self.keyword("to")?;
                let other = self.point("a point `x,z`")?;
                if (0..2).any(|i| corner[i].abs_diff(other[i]) >= MAX_PLACE_SIDE) {
                    let message = format!("a box may be at most {MAX_PLACE_SIDE} blocks on a side");
                    return Err(match first {
                        Some(t) => self.error_at(t, message),
                        None => self.error(message),
                    });
                }
                Ok(Place::Box {
                    min: [corner[0].min(other[0]), corner[1].min(other[1])],
                    max: [corner[0].max(other[0]), corner[1].max(other[1])],
                })
            }
            _ => Err(self.expected("`within` or `in`")),
        }
    }

    /// `[at y Y] [step S]`, checking the grid's size.
    fn sampling(&mut self, place: &Place) -> Parsed<Sampling> {
        let mut sampling = Sampling::default();
        let start = self.peek();
        if self.eat("at") {
            self.keyword("y")?;
            sampling.y = self.signed("a height", MAX_COORDINATE)?;
        }
        if self.eat("step") {
            sampling.step = self.number("a step", 1, 4096)?;
        }
        if place.grid_bound(sampling.step) > MAX_SAMPLES {
            let message = format!(
                "this biome grid has over {MAX_SAMPLES} points: use a larger `step` or a smaller place"
            );
            return Err(match start {
                Some(t) => self.error_at(t, message),
                None => self.error(message),
            });
        }
        Ok(sampling)
    }

    /// An optional `at y A [to B]`, the lower first whichever is written first. Whether the
    /// heights are within the build height depends on the dimension, so it's checked later.
    fn heights(&mut self) -> Parsed<Option<Heights>> {
        if !self.eat("at") {
            return Ok(None);
        }
        self.keyword("y")?;
        let low = self.signed("a height", MAX_COORDINATE)?;
        let high = if self.eat("to") {
            self.signed("a height", MAX_COORDINATE)?
        } else {
            low
        };
        Ok(Some(Heights {
            min: low.min(high),
            max: low.max(high),
        }))
    }

    /// The place of a feature count or cluster and its `in biome B`, if written: at most
    /// [`MAX_FEATURE_SIDE`] blocks on a side, or [`MAX_FEATURE_BIOME_SIDE`] in a biome.
    fn feature_place(&mut self) -> Parsed<(Place, Option<Names>)> {
        let start = self.peek();
        let place = self.place(true)?;
        let biome = self.feature_biome(start, &place)?;
        Ok((place, biome))
    }

    /// A feature place's optional `in biome B`, then the place's size checked against the
    /// limit with or without it. The error is at the place, which starts at `start`. After a
    /// place, `in` can only start a biome: a box's `in` comes first.
    fn feature_biome(&mut self, start: Option<Token<'a>>, place: &Place) -> Parsed<Option<Names>> {
        let biome = if self.eat("in") {
            self.keyword("biome")?;
            Some(self.biome()?)
        } else {
            None
        };
        if place.fits_features(biome.is_some()) {
            Ok(biome)
        } else {
            let limited = if biome.is_some() {
                Limited::FeaturesInBiome
            } else {
                Limited::Features
            };
            Err(self.too_wide(start, limited))
        }
    }

    /// The place of a loot count, which is at most [`MAX_LOOT_SIDE`] blocks on a side.
    fn loot_place(&mut self) -> Parsed<Place> {
        let start = self.peek();
        let place = self.place(true)?;
        if place.fits_loot() {
            Ok(place)
        } else {
            Err(self.too_wide(start, Limited::Loot))
        }
    }

    /// A feature or loot place too wide to place, starting at `start`.
    fn too_wide(&self, start: Option<Token<'_>>, limited: Limited) -> ParseError {
        let message = match limited {
            Limited::Features => format!(
                "features are placed over at most {MAX_FEATURE_SIDE} blocks on a side: use a \
                 smaller place, or `in biome` for up to {MAX_FEATURE_BIOME_SIDE}"
            ),
            Limited::FeaturesInBiome => format!(
                "features in a biome are placed over at most {MAX_FEATURE_BIOME_SIDE} blocks on \
                 a side: use a smaller place"
            ),
            Limited::Loot => format!(
                "containers are placed over at most {MAX_LOOT_SIDE} blocks on a side: use a \
                 smaller place"
            ),
        };
        match start {
            Some(t) => self.error_at(t, message),
            None => self.error(message),
        }
    }

    /// `[step S]` for a terrain condition, checking the grid's size.
    fn height_step(&mut self, place: &Place) -> Parsed<u32> {
        let start = self.peek();
        let step = if self.eat("step") {
            self.number("a step", 1, 4096)?
        } else {
            DEFAULT_STEP
        };
        if place.grid_bound(step) > MAX_HEIGHT_SAMPLES {
            let message = format!(
                "this height grid has over {MAX_HEIGHT_SAMPLES} points: use a larger `step` or a \
                 smaller place"
            );
            return Err(match start {
                Some(t) => self.error_at(t, message),
                None => self.error(message),
            });
        }
        Ok(step)
    }

    /// Biome ids or `#` and biome tags, joined by `|`.
    fn biome(&mut self) -> Parsed<Names> {
        self.names(IdKind::Biome)
    }

    /// Structure ids or `#` and structure tags, joined by `|`.
    fn structure(&mut self) -> Parsed<Names> {
        self.names(IdKind::Structure)
    }

    /// A list of ids or tags, `a | b | c`, one at least, none twice (ADR 0082).
    fn names(&mut self, kind: IdKind) -> Parsed<Names> {
        let mut names = vec![self.id_or_tag(kind)?];
        while self.eat("|") {
            let token = self.peek();
            let name = self.id_or_tag(kind)?;
            if names.contains(&name) {
                let message = format!("{name} is in the list twice");
                return Err(match token {
                    Some(t) => self.error_at(t, message),
                    None => self.error(message),
                });
            }
            names.push(name);
        }
        Ok(Names::new(names).expect("one name at least, none twice"))
    }

    /// `ITEM [with ENCHANTMENT [LEVEL]]`: an item id or `#` and an item tag.
    fn loot_item(&mut self) -> Parsed<LootItem> {
        let item = self.id_or_tag(IdKind::Item)?;
        let enchantment = if self.eat("with") {
            let enchantment = self.id(IdKind::Enchantment)?;
            let level = match self.peek() {
                Some(t) if t.text.starts_with(|c: char| c.is_ascii_digit()) => {
                    Some(self.number("an enchantment level", 1, MAX_ENCHANTMENT_LEVEL)?)
                }
                _ => None,
            };
            Some((enchantment, level))
        } else {
            None
        };
        Ok(LootItem { item, enchantment })
    }

    /// An id of `kind`, or `#` and a tag id.
    fn id_or_tag(&mut self, kind: IdKind) -> Parsed<String> {
        self.want(kind);
        let token = self.peek().ok_or_else(|| self.expected(kind.what()))?;
        match token.text.strip_prefix('#') {
            Some(tag) => {
                self.next += 1;
                let id = full_id(tag)
                    .ok_or_else(|| self.error_at(token, format!("`{}` isn't a tag", token.text)))?;
                Ok(format!("#{id}"))
            }
            None => self.id(kind),
        }
    }

    /// An id of `kind`.
    fn id(&mut self, kind: IdKind) -> Parsed<String> {
        self.want(kind);
        let what = kind.what();
        let token = self.peek().ok_or_else(|| self.expected(what))?;
        if KEYWORDS.contains(&token.text) {
            return Err(self.error(format!(
                "expected {what}, found the keyword `{0}` (write `minecraft:{0}` for an id)",
                token.text
            )));
        }
        let id = full_id(token.text).ok_or_else(|| self.expected(what))?;
        self.next += 1;
        Ok(id)
    }

    fn number(&mut self, what: &str, min: u32, max: u32) -> Parsed<u32> {
        let token = self.take(what)?;
        let value = token
            .text
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| token.text.parse::<u32>().ok())
            .flatten()
            .ok_or_else(|| {
                self.error_at(token, format!("expected {what}, found `{}`", token.text))
            })?;
        if !(min..=max).contains(&value) {
            return Err(self.error_at(token, format!("{what} must be {min} to {max}")));
        }
        Ok(value)
    }

    /// A disc's radius: its bounding box is at most [`MAX_PLACE_SIDE`] on a side.
    fn radius(&mut self) -> Parsed<u32> {
        self.number("a radius", 0, (MAX_PLACE_SIDE - 1) / 2)
    }

    fn distance(&mut self) -> Parsed<u32> {
        self.number("a distance", 0, MAX_COORDINATE.unsigned_abs())
    }

    fn signed(&mut self, what: &str, limit: i32) -> Parsed<i32> {
        let token = self.take(what)?;
        let value = integer(token.text).ok_or_else(|| {
            self.error_at(token, format!("expected {what}, found `{}`", token.text))
        })?;
        if value.unsigned_abs() > limit.unsigned_abs() {
            return Err(self.error_at(token, format!("{what} must be -{limit} to {limit}")));
        }
        Ok(value)
    }

    fn percentage(&mut self) -> Parsed<u32> {
        let token = self.take("a percentage")?;
        let value = token
            .text
            .strip_suffix('%')
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or_else(|| {
                self.error_at(
                    token,
                    format!("expected a percentage like `25%`, found `{}`", token.text),
                )
            })?;
        if !(1..=100).contains(&value) {
            return Err(self.error_at(token, "a percentage must be 1% to 100%"));
        }
        Ok(value)
    }

    fn point(&mut self, what: &str) -> Parsed<[i32; 2]> {
        let token = self.take(what)?;
        let xz = point(token.text).ok_or_else(|| {
            self.error_at(token, format!("expected {what}, found `{}`", token.text))
        })?;
        if xz
            .iter()
            .any(|c| c.unsigned_abs() > MAX_COORDINATE.unsigned_abs())
        {
            return Err(self.error_at(
                token,
                format!("coordinates must be -{MAX_COORDINATE} to {MAX_COORDINATE}"),
            ));
        }
        Ok(xz)
    }
}

/// What a place is limited for: features or loot, each placing chunks.
#[derive(Clone, Copy)]
enum Limited {
    Features,
    FeaturesInBiome,
    Loot,
}

/// A decimal integer with an optional leading `-`.
fn integer(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `X,Z`.
fn point(text: &str) -> Option<[i32; 2]> {
    let (x, z) = text.split_once(',')?;
    Some([integer(x)?, integer(z)?])
}

/// A resource location with its namespace, `minecraft` if none is written; `None` if it isn't
/// one.
fn full_id(text: &str) -> Option<String> {
    let (namespace, path) = text.split_once(':').unwrap_or(("minecraft", text));
    let valid = |part: &str, extra: &[u8]| {
        !part.is_empty()
            && part.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_.-".contains(&b)
                    || extra.contains(&b)
            })
    };
    (valid(namespace, b"") && valid(path, b"/")).then(|| format!("{namespace}:{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Query;

    fn parse(text: &str) -> Vec<Constraint> {
        Query::parse(text)
            .unwrap_or_else(|e| panic!("{text:?}: {e}"))
            .constraints()
            .to_vec()
    }

    fn error(text: &str) -> ParseError {
        Query::parse(text).expect_err(text)
    }

    #[test]
    fn comments_and_tags() {
        let t: Vec<_> = tokens(
            "require #minecraft:village within 1 of spawn # a comment",
            false,
        )
        .iter()
        .map(|t| (t.text, t.column))
        .collect();
        assert_eq!(
            t,
            [
                ("require", 1),
                ("#minecraft:village", 9),
                ("within", 28),
                ("1", 35),
                ("of", 37),
                ("spawn", 40)
            ]
        );
        assert!(tokens("  #comment", false).is_empty());
        assert!(tokens("#", false).is_empty());
        assert_eq!(tokens("a #", false).len(), 1);
        assert_eq!(tokens("a\t#\tb", false).len(), 1);
        // Columns count characters, not bytes.
        assert_eq!(tokens("é b", false)[1].column, 3);
    }

    #[test]
    fn structures() {
        let c = parse("require 2 swamp_hut within 600 of spawn");
        assert_eq!(
            c,
            [Constraint {
                importance: Importance::Required,
                dimension: None,
                kind: Kind::Structures {
                    count: Count::AtLeast(2),
                    structure: Names::one("minecraft:swamp_hut"),
                    region: Region::Place(Place::Within {
                        radius: 600,
                        anchor: Anchor::Spawn
                    }),
                },
            }]
        );
        let c = parse("prefer no #minecraft:village in 10,-5 to -10,5 weight 7");
        assert_eq!(
            c[0],
            Constraint {
                importance: Importance::Preferred { weight: 7 },
                dimension: None,
                kind: Kind::Structures {
                    count: Count::No,
                    structure: Names::one("#minecraft:village"),
                    region: Region::Place(Place::Box {
                        min: [-10, -5],
                        max: [10, 5]
                    }),
                },
            }
        );
    }

    #[test]
    fn structure_anchors() {
        let c = parse("prefer village within 300 of ancient_city within 3000 of 5,6");
        assert_eq!(
            c[0].kind,
            Kind::Structures {
                count: Count::AtLeast(1),
                structure: Names::one("minecraft:village"),
                region: Region::NearStructure {
                    anchors: vec![StructureAnchor {
                        radius: 300,
                        structure: Names::one("minecraft:ancient_city"),
                    }],
                    place: Place::Within {
                        radius: 3000,
                        anchor: Anchor::Point([5, 6])
                    },
                },
            }
        );
        let c = parse("require 4 slime within 64 of #a:b in 0,0 to 1,1");
        assert!(matches!(
            c[0].kind,
            Kind::Slime {
                count: Count::AtLeast(4),
                region: Region::NearStructure { .. }
            }
        ));
        // Anchors chain, up to three.
        let c = parse("require village within 1 of mansion within 2 of igloo within 3 of spawn");
        let Kind::Structures {
            region: Region::NearStructure { anchors, place },
            ..
        } = &c[0].kind
        else {
            panic!("{:?}", c[0].kind)
        };
        let chain: Vec<(u32, &str)> = anchors
            .iter()
            .map(|a| (a.radius, a.structure.single().unwrap()))
            .collect();
        assert_eq!(chain, [(1, "minecraft:mansion"), (2, "minecraft:igloo")]);
        assert_eq!(
            *place,
            Place::Within {
                radius: 3,
                anchor: Anchor::Spawn
            }
        );
        let text =
            "prefer 2 slime within 64 of a within 100 of b | #c:d within 200 of e in 0,0 to 9,9\n";
        let query = Query::parse(text).unwrap();
        assert_eq!(
            query.to_string(),
            "prefer 2 slime within 64 of minecraft:a within 100 of minecraft:b | #c:d within 200 \
             of minecraft:e in 0,0 to 9,9\n"
        );
        assert_eq!(
            Query::parse(&query.to_string()).unwrap().constraints(),
            query.constraints()
        );
        let e = error(
            "require a within 1 of b within 2 of c within 3 of d within 4 of e within 5 of spawn",
        );
        assert_eq!((e.line, e.column), (1, 53));
        assert_eq!(e.message, "anchors chain at most 3 deep");
        // A radius past the limit is an error at any level.
        let e = error("require a within 1 of b within 32768 of c within 3 of spawn");
        assert_eq!((e.line, e.column), (1, 32));
    }

    #[test]
    fn biomes_and_spawn() {
        let c = parse(
            "prefer biome jungle covers 25% within 1000 of 0,0 at y -10 step 32\n\
             require no biome minecraft:desert within 0 of spawn\n\
             prefer spawn in 1,2 to 3,4",
        );
        assert_eq!(
            c[0].kind,
            Kind::Coverage {
                biome: Names::one("minecraft:jungle"),
                percent: 25,
                place: Place::Within {
                    radius: 1000,
                    anchor: Anchor::Point([0, 0])
                },
                sampling: Sampling { y: -10, step: 32 },
            }
        );
        assert!(matches!(c[1].kind, Kind::Biome { present: false, .. }));
        assert!(matches!(c[2].kind, Kind::Spawn { .. }));
    }

    #[test]
    fn dimensions() {
        let c = parse(
            "require nether fortress within 100 of spawn\nprefer end end_city in 0,0 to 9,9 weight 3",
        );
        assert_eq!(c[0].dimension, Some(Dimension::Nether));
        assert_eq!(c[1].dimension, Some(Dimension::End));
        assert_eq!(
            c[1].to_string(),
            "prefer end minecraft:end_city in 0,0 to 9,9 weight 3"
        );
        assert_eq!(parse("prefer igloo within 5 of spawn")[0].dimension, None);
        let mut query = Query::parse("require overworld igloo within 5 of spawn").unwrap();
        assert_eq!(
            query.to_string(),
            "require overworld minecraft:igloo within 5 of spawn\n"
        );
        assert!(query.forget_dimension(0));
        assert!(!query.forget_dimension(1));
        assert_eq!(
            query.to_string(),
            "require minecraft:igloo within 5 of spawn\n"
        );
        // The dimension comes first, once, and is never an id.
        for (text, column) in [
            ("require igloo nether within 5 of spawn", 15),
            ("require nether nether igloo within 5 of spawn", 16),
            ("require nether end within 5 of spawn", 16),
        ] {
            assert_eq!(error(text).column, column, "{text}");
        }
        assert_eq!(
            parse("require minecraft:end within 5 of spawn")[0].kind,
            Kind::Structures {
                count: Count::AtLeast(1),
                structure: Names::one("minecraft:end"),
                region: Region::Place(Place::Within {
                    radius: 5,
                    anchor: Anchor::Spawn
                }),
            }
        );
    }

    #[test]
    fn find_lines() {
        let q = Query::parse(
            "# Two huts close enough to share an AFK spot.\n\
             find swamp_hut within 4096\n\
             require swamp_hut within 200 of here",
        )
        .unwrap();
        assert_eq!(
            q.find(),
            Some(&Find {
                target: Target::Structure(Names::one("minecraft:swamp_hut")),
                place: Place::Within {
                    radius: 4096,
                    anchor: Anchor::Origin
                },
                sampling: Sampling::default(),
                apart: 0,
            })
        );
        assert_eq!(q.find_line(), Some(2));
        assert_eq!(q.lines(), [3]);
        assert_eq!(
            q.to_string(),
            "find minecraft:swamp_hut within 4096\n\
             require minecraft:swamp_hut within 200 of here\n"
        );
        // A grid target, its sampling and `apart`; an explicit place.
        let q = Query::parse("find biome #is_ocean within 500 of spawn at y 40 step 8 apart 64")
            .unwrap();
        let find = q.find().unwrap();
        assert_eq!(
            find.target,
            Target::Biome(Names::one("#minecraft:is_ocean"))
        );
        assert_eq!(find.sampling, Sampling { y: 40, step: 8 });
        assert_eq!(find.apart, 64);
        assert!(q.constraints().is_empty());
        assert_eq!(
            q.to_string(),
            "find biome #minecraft:is_ocean within 500 of spawn at y 40 step 8 apart 64\n"
        );
        // `apart` is printed only when it isn't the target's default.
        assert_eq!(
            Query::parse("find point in 0,0 to 99,99 apart 256")
                .unwrap()
                .to_string(),
            "find point in 0,0 to 99,99\n"
        );
        assert_eq!(
            Query::parse("find village within 9 of 1,2 apart 0")
                .unwrap()
                .to_string(),
            "find minecraft:village within 9 of 1,2\n"
        );
        // `here` anchors anything that takes a place.
        let c = parse(
            "find point within 100\n\
             require spawn within 50 of here\n\
             prefer igloo within 10 of village within 64 of here\n\
             require no biome desert within 0 of here",
        );
        assert!(matches!(
            c[0].kind,
            Kind::Spawn {
                place: Place::Within {
                    anchor: Anchor::Here,
                    ..
                }
            }
        ));
        assert!(matches!(
            &c[1].kind,
            Kind::Structures {
                region: Region::NearStructure {
                    place: Place::Within {
                        anchor: Anchor::Here,
                        ..
                    },
                    ..
                },
                ..
            }
        ));
    }

    #[test]
    fn spots() {
        let q = Query::parse(
            "require cluster 4 swamp_hut within 128 of one spot within 2000 of 0,0\n\
             prefer cluster 2 #minecraft:village within 1 of one spot in 0,0 to 9,9",
        )
        .unwrap();
        assert_eq!(
            q.constraints()[0].kind,
            Kind::Spot {
                size: 4,
                structure: Names::one("minecraft:swamp_hut"),
                radius: 128,
                place: Place::Within {
                    radius: 2000,
                    anchor: Anchor::Point([0, 0]),
                },
            }
        );
        assert_eq!(
            q.to_string(),
            "require cluster 4 minecraft:swamp_hut within 128 of one spot within 2000 of 0,0\n\
             prefer cluster 2 #minecraft:village within 1 of one spot in 0,0 to 9,9\n"
        );
        let cases = [
            // The radius is 1 to 256.
            (
                "require cluster 4 swamp_hut within 0 of one spot within 9 of spawn",
                (1, 36),
                "a spot's radius must be 1 to 256",
            ),
            (
                "require cluster 4 swamp_hut within 257 of one spot within 9 of spawn",
                (1, 36),
                "a spot's radius must be 1 to 256",
            ),
            (
                "require cluster 1 swamp_hut within 9 of one spot within 9 of spawn",
                (1, 17),
                "a cluster size must be 2 to 64",
            ),
            (
                "require cluster 4 swamp_hut within 9 of one within 9 of spawn",
                (1, 45),
                "expected `spot`, found `within`",
            ),
            // Features have no spot form.
            (
                "require cluster 2 feature monster_room within 9 of one spot within 9 of spawn",
                (1, 52),
                "expected `each`, found `one`",
            ),
            (
                "require cluster 4 swamp_hut within 9 of one spot",
                (1, 49),
                "expected `within` or `in` at the end of the line",
            ),
        ];
        for (text, at, message) in cases {
            let e = error(text);
            assert_eq!(
                ((e.line, e.column), e.message.as_str()),
                (at, message),
                "{text:?}"
            );
        }
        // `one` and `spot` are keywords.
        assert_eq!(error("require spot within 9 of spawn").column, 9);
        assert!(Query::parse("require minecraft:spot within 9 of spawn").is_ok());
    }

    #[test]
    fn features() {
        let q = Query::parse(
            "find feature monster_room within 256\n\
             require cluster 2 feature minecraft:monster_room within 16 of each other within 100 of spawn\n\
             prefer no feature desert_well in 0,0 to 1023,1023 weight 3\n\
             require 2 feature monster_room_deep within 32 of here",
        )
        .unwrap();
        assert_eq!(
            q.find().unwrap().target,
            Target::Feature {
                feature: "minecraft:monster_room".to_string(),
                biome: None,
                heights: None,
            }
        );
        assert_eq!(
            q.constraints()[0].kind,
            Kind::FeatureCluster {
                size: 2,
                feature: "minecraft:monster_room".to_string(),
                apart: 16,
                place: Place::Within {
                    radius: 100,
                    anchor: Anchor::Spawn
                },
                biome: None,
                heights: None,
            }
        );
        assert_eq!(
            q.constraints()[1].kind,
            Kind::Features {
                count: Count::No,
                feature: "minecraft:desert_well".to_string(),
                place: Place::Box {
                    min: [0, 0],
                    max: [1023, 1023]
                },
                biome: None,
                heights: None,
            }
        );
        assert_eq!(
            q.to_string(),
            "find feature minecraft:monster_room within 256\n\
             require cluster 2 feature minecraft:monster_room within 16 of each other within 100 of spawn\n\
             prefer no feature minecraft:desert_well in 0,0 to 1023,1023 weight 3\n\
             require 2 feature minecraft:monster_room_deep within 32 of here\n"
        );
        // Places are at most 1,024 blocks on a side, and features have no structure anchors.
        assert!(Query::parse("require feature monster_room within 511 of 0,0").is_ok());
        for (text, column) in [
            ("require feature monster_room within 512 of 0,0", 30),
            ("require feature monster_room in 0,0 to 1024,5", 30),
            ("find feature lake_lava_surface within 600", 32),
            (
                "require cluster 2 feature monster_room within 9 of each other within 600 of spawn",
                63,
            ),
        ] {
            let e = error(text);
            assert_eq!(e.column, column, "{text}: {e}");
            assert!(e.message.contains("1024"), "{text}: {e}");
        }
        assert_eq!(
            error("require feature monster_room within 9 of village within 9 of spawn").column,
            42
        );
        assert_eq!(error("require feature within 9 of spawn").column, 17);
    }

    #[test]
    fn feature_heights() {
        let q = Query::parse(
            "find feature monster_room within 511 at y 80 to 50 apart 32\n\
             require cluster 2 feature monster_room within 16 of each other within 96 of spawn at y -20\n\
             prefer no feature monster_room within 32 of here at y 0 to 0\n\
             require biome mushroom_fields within 8 of here",
        )
        .unwrap();
        let surface = Heights { min: 50, max: 80 };
        assert_eq!(
            q.find().unwrap().target,
            Target::Feature {
                feature: "minecraft:monster_room".to_string(),
                biome: None,
                heights: Some(surface),
            }
        );
        assert_eq!(q.find().unwrap().apart, 32);
        assert!(matches!(
            q.constraints()[0].kind,
            Kind::FeatureCluster {
                heights: Some(Heights { min: -20, max: -20 }),
                ..
            }
        ));
        assert!(matches!(
            q.constraints()[1].kind,
            Kind::Features {
                count: Count::No,
                heights: Some(Heights { min: 0, max: 0 }),
                ..
            }
        ));
        assert!(surface.contains(50) && surface.contains(80));
        assert!(!surface.contains(49) && !surface.contains(81));
        // The lower height first, and ` to B` only when it differs.
        assert_eq!(
            q.to_string(),
            "find feature minecraft:monster_room within 511 at y 50 to 80 apart 32\n\
             require cluster 2 feature minecraft:monster_room within 16 of each other within 96 of spawn at y -20\n\
             prefer no feature minecraft:monster_room within 32 of here at y 0\n\
             require biome minecraft:mushroom_fields within 8 of here\n"
        );
        assert_eq!(
            Query::parse(&q.to_string()).unwrap().to_string(),
            q.to_string()
        );
        // `at` needs `y`, and the range ends the place; a step is for grids.
        assert_eq!(
            error("require feature monster_room within 9 of spawn at 5").column,
            51
        );
        assert_eq!(
            error("require feature monster_room within 9 of spawn at y 5 step 4").column,
            55
        );
    }

    #[test]
    fn feature_biomes() {
        let q = Query::parse(
            "find feature monster_room within 2047 in biome mushroom_fields at y 100 to 50\n\
             require cluster 2 feature monster_room within 16 of each other in -2048,-2048 to 2047,2047 in biome #is_ocean\n\
             prefer 2 feature monster_room within 32 of here in biome minecraft:mushroom_fields at y 60",
        )
        .unwrap();
        assert_eq!(
            q.find().unwrap().target,
            Target::Feature {
                feature: "minecraft:monster_room".to_string(),
                biome: Some(Names::one("minecraft:mushroom_fields")),
                heights: Some(Heights { min: 50, max: 100 }),
            }
        );
        assert!(matches!(
            &q.constraints()[0].kind,
            Kind::FeatureCluster { biome: Some(b), heights: None, .. } if b.single() == Some("#minecraft:is_ocean")
        ));
        assert!(matches!(
            &q.constraints()[1].kind,
            Kind::Features { count: Count::AtLeast(2), biome: Some(b), heights: Some(_), .. }
                if b.single() == Some("minecraft:mushroom_fields")
        ));
        // The biome after the place, before the heights, with its namespace.
        assert_eq!(
            q.to_string(),
            "find feature minecraft:monster_room within 2047 in biome minecraft:mushroom_fields at y 50 to 100\n\
             require cluster 2 feature minecraft:monster_room within 16 of each other in -2048,-2048 to 2047,2047 in biome #minecraft:is_ocean\n\
             prefer 2 feature minecraft:monster_room within 32 of here in biome minecraft:mushroom_fields at y 60\n"
        );
        assert_eq!(
            Query::parse(&q.to_string()).unwrap().to_string(),
            q.to_string()
        );
        // A place in a biome is at most 4,096 blocks on a side; without one, the error says
        // a biome allows more.
        assert!(
            Query::parse(
                "require feature monster_room in 0,0 to 4095,4095 in biome #minecraft:is_ocean"
            )
            .is_ok()
        );
        for (text, column, limit) in [
            (
                "require feature monster_room within 2048 of 0,0 in biome mushroom_fields",
                30,
                "4096",
            ),
            (
                "require feature monster_room in 0,0 to 4096,5 in biome mushroom_fields",
                30,
                "4096",
            ),
            (
                "find feature monster_room within 2048 in biome mushroom_fields",
                27,
                "4096",
            ),
            (
                "require feature monster_room within 600 of spawn",
                30,
                "`in biome`",
            ),
        ] {
            let e = error(text);
            assert_eq!(e.column, column, "{text}: {e}");
            assert!(e.message.contains(limit), "{text}: {e}");
        }
        // `in` needs `biome`, the biome comes before the heights, and one is needed.
        assert_eq!(
            error("require feature monster_room within 9 of spawn in 0,0").column,
            51
        );
        assert_eq!(
            error("require feature monster_room within 9 of spawn at y 5 in biome plains").column,
            55
        );
        assert!(Query::parse("require feature monster_room within 9 of spawn in biome").is_err());
        assert!(Query::parse("find biome plains within 9 in biome plains").is_err());
    }

    #[test]
    fn loot() {
        let q = Query::parse(
            "find loot #minecraft:planks within 1000\n\
             require loot enchanted_golden_apple within 1000 of spawn\n\
             prefer 2 loot minecraft:enchanted_book with mending in 0,0 to 2047,9 weight 4\n\
             require no loot enchanted_book with minecraft:sharpness 5 within 64 of here",
        )
        .unwrap();
        let planks = LootItem {
            item: "#minecraft:planks".to_string(),
            enchantment: None,
        };
        assert_eq!(q.find().unwrap().target, Target::Loot(planks));
        assert_eq!(q.find().unwrap().apart, 0);
        assert_eq!(
            q.constraints()[0].kind,
            Kind::Loot {
                count: Count::AtLeast(1),
                item: LootItem {
                    item: "minecraft:enchanted_golden_apple".to_string(),
                    enchantment: None,
                },
                place: Place::Within {
                    radius: 1000,
                    anchor: Anchor::Spawn
                },
            }
        );
        assert_eq!(
            q.constraints()[2].kind,
            Kind::Loot {
                count: Count::No,
                item: LootItem {
                    item: "minecraft:enchanted_book".to_string(),
                    enchantment: Some(("minecraft:sharpness".to_string(), Some(5))),
                },
                place: Place::Within {
                    radius: 64,
                    anchor: Anchor::Here
                },
            }
        );
        assert_eq!(
            q.to_string(),
            "find loot #minecraft:planks within 1000\n\
             require loot minecraft:enchanted_golden_apple within 1000 of spawn\n\
             prefer 2 loot minecraft:enchanted_book with minecraft:mending in 0,0 to 2047,9 weight 4\n\
             require no loot minecraft:enchanted_book with minecraft:sharpness 5 within 64 of here\n"
        );
        // Places are at most 2,048 blocks on a side.
        assert!(Query::parse("require loot apple within 1023 of 0,0").is_ok());
        for (text, column) in [
            ("require loot apple within 1024 of 0,0", 20),
            ("require loot apple in 0,0 to 2048,5", 20),
            ("find loot apple within 1024", 17),
        ] {
            let e = error(text);
            assert_eq!(e.column, column, "{text}: {e}");
            assert!(e.message.contains("2048"), "{text}: {e}");
        }
        for (text, column) in [
            // No structure anchors, no clusters, and levels from 1 to 255.
            (
                "require loot apple within 9 of village within 9 of spawn",
                32,
            ),
            (
                "require cluster 2 loot apple within 9 of each other within 9 of spawn",
                19,
            ),
            ("require loot within 9 of spawn", 14),
            ("require loot book with within 9 of spawn", 24),
            ("require loot book with mending 0 within 9 of spawn", 32),
            ("require loot book with mending 256 within 9 of spawn", 32),
            ("require loot #Bad within 9 of spawn", 14),
        ] {
            let e = error(text);
            assert_eq!(e.column, column, "{text}: {e}");
        }
    }

    #[test]
    fn biome_tags_and_terrain() {
        let c = parse(
            "require biome #required_ocean_monument_surrounding covers 100% within 128 of 0,0\n\
             prefer no biome #c:is_dry within 5 of spawn\n\
             require height 80 to 62 within 48 of spawn step 4\n\
             prefer flat 3 in 0,0 to 31,31",
        );
        assert!(matches!(
            &c[0].kind,
            Kind::Coverage { biome, .. } if biome.single() == Some("#minecraft:required_ocean_monument_surrounding")
        ));
        assert!(
            matches!(&c[1].kind, Kind::Biome { biome, .. } if biome.single() == Some("#c:is_dry"))
        );
        assert_eq!(
            c[2].kind,
            Kind::Height {
                min: 62,
                max: 80,
                place: Place::Within {
                    radius: 48,
                    anchor: Anchor::Spawn
                },
                step: 4,
            }
        );
        assert_eq!(
            c[2].to_string(),
            "require height 62 to 80 within 48 of spawn step 4"
        );
        assert_eq!(c[3].to_string(), "prefer flat 3 in 0,0 to 31,31");
    }

    #[test]
    fn find_errors_have_positions() {
        let cases = [
            // `here` needs a `find` line before it.
            ("require igloo within 5 of here", (1, 27)),
            (
                "require igloo within 5 of spawn\nfind igloo within 5",
                (2, 1),
            ),
            ("find igloo within 5\nfind igloo within 5", (2, 1)),
            // The target isn't its own anchor.
            ("find igloo within 5 of here", (1, 24)),
            ("find igloo within 5 step 4", (1, 21)),
            ("find biome within 5", (1, 12)),
            ("find biome #Bad within 5", (1, 12)),
            ("find point within 4096 step 4", (1, 24)),
            ("find point within 5 apart -1", (1, 27)),
            ("find", (1, 5)),
            ("find point", (1, 11)),
            ("require height 5 within 5 of spawn", (1, 18)),
            ("require height 1 to 5000 within 5 of spawn", (1, 21)),
            ("require flat -1 within 5 of spawn", (1, 14)),
            ("require flat 3 within 4096 of spawn step 8", (1, 37)),
            ("require flat 3 within 64 of spawn at y 3", (1, 35)),
            ("require flower a field 0 within 5 of spawn", (1, 24)),
            ("require flower a within 5 of spawn", (1, 18)),
            (
                "require flower a field 5 chance 0% within 5 of spawn",
                (1, 33),
            ),
            (
                "require flower a field 5 within 30000 of spawn at y 0 to 300 step 1",
                (1, 48),
            ),
        ];
        for (text, at) in cases {
            let e = error(text);
            assert_eq!((e.line, e.column), at, "{text:?}: {e}");
        }
    }

    #[test]
    fn flower_fields_parse_and_print_canonically() {
        let query = Query::parse(
            "require flower cornflower field 200 chance 50% within 1000 of spawn at y 100 to 64 step 8",
        )
        .unwrap();
        assert_eq!(
            query.to_string().trim(),
            "require flower minecraft:cornflower field 200 chance 50% within 1000 of spawn at y 64 to 100 step 8"
        );
        let plain =
            Query::parse("require flower minecraft:poppy field 10 within 100 of spawn").unwrap();
        assert_eq!(
            plain.to_string().trim(),
            "require flower minecraft:poppy field 10 within 100 of spawn"
        );
        let one = Query::parse("prefer flower poppy field 10 within 100 of spawn at y 70").unwrap();
        assert_eq!(
            one.to_string().trim(),
            "prefer flower minecraft:poppy field 10 within 100 of spawn at y 70"
        );
    }

    /// The spec's query examples: its `text` blocks that start like a query.
    fn spec_examples() -> Vec<String> {
        let spec = include_str!("../../../docs/specs/search.md");
        spec.split("```text\n")
            .skip(1)
            .filter_map(|block| block.split_once("```").map(|(body, _)| body.to_string()))
            .filter(|body| {
                let first = body.trim_start();
                ["#", "require", "prefer", "find"]
                    .iter()
                    .any(|p| first.starts_with(p))
            })
            .collect()
    }

    #[test]
    fn spec_examples_parse_and_round_trip() {
        let examples = spec_examples();
        assert!(!examples.is_empty());
        for text in &examples {
            let query = Query::parse(text).unwrap_or_else(|e| panic!("{text}\n{e}"));
            let canonical = query.to_string();
            let again = Query::parse(&canonical).unwrap();
            assert_eq!(again.constraints(), query.constraints());
            assert_eq!(again.to_string(), canonical);
        }
        let query = Query::parse(&examples[0]).unwrap();
        assert_eq!(query.constraints().len(), 10);
        assert_eq!(query.lines()[0], 2);
        let canonical = query.to_string();
        assert!(canonical.contains("prefer 3 #minecraft:village within 400 of spawn weight 2\n"));
        assert!(
            canonical
                .contains("prefer biome minecraft:jungle covers 25% within 1000 of 0,0 step 32\n")
        );
    }

    #[test]
    fn errors_have_positions() {
        let cases = [
            ("", (1, 1)),
            ("  # only a comment", (1, 1)),
            ("need 2 igloo within 5 of spawn", (1, 1)),
            ("require 0 igloo within 5 of spawn", (1, 9)),
            ("require igloo within 5", (1, 23)),
            ("require igloo within 5 of", (1, 26)),
            ("require igloo near spawn", (1, 15)),
            ("require spawn within 5 of spawn", (1, 27)),
            ("require igloo within 5 of spawn weight 2", (1, 33)),
            ("prefer igloo within 5 of spawn weight 0", (1, 39)),
            ("prefer igloo within 5 of spawn extra", (1, 32)),
            ("require Igloo within 5 of spawn", (1, 9)),
            ("require # within 5 of spawn", (1, 8)),
            ("require #Bad within 5 of spawn", (1, 9)),
            ("require biome slime within 5 of spawn", (1, 15)),
            ("require biome a covers 0% within 5 of spawn", (1, 24)),
            ("require biome a covers 25 within 5 of spawn", (1, 24)),
            ("require biome a within 32767 of spawn", (1, 38)),
            ("require biome a within 4096 of spawn step 4", (1, 38)),
            ("require igloo within 32768 of spawn", (1, 22)),
            (
                "require igloo within 1 of mansion within 32768 of spawn",
                (1, 42),
            ),
            (
                "require igloo within 32768 of mansion in 0,0 to 1,1",
                (1, 22),
            ),
            ("require igloo in 0,0 to 65536,0", (1, 18)),
            ("require biome a within 5 of spawn step 0", (1, 40)),
            ("require igloo in 1,2 to 3", (1, 25)),
            ("require igloo in 1,2 to 30000001,0", (1, 25)),
            (
                "require cluster 1 igloo within 5 of each other within 5 of spawn",
                (1, 17),
            ),
            (
                "require cluster 2 igloo within 5 of other within 5 of spawn",
                (1, 37),
            ),
            ("\n\nrequire 99999999999 igloo within 5 of spawn", (3, 9)),
        ];
        for (text, at) in cases {
            let e = error(text);
            assert_eq!((e.line, e.column), at, "{text:?}: {e}");
        }
        assert_eq!(
            error("require igloo within 5").to_string(),
            "line 1, column 23: expected `of` at the end of the line"
        );
    }

    #[test]
    fn lists_of_targets() {
        let c = parse(
            "require 2 swamp_hut | #minecraft:village within 300 of spawn\n\
             prefer biome jungle | bamboo_jungle within 500 of spawn\n\
             require igloo within 100 of mansion | stronghold within 2000 of spawn\n\
             require cluster 2 swamp_hut | igloo within 50 of one spot within 500 of 0,0\n\
             prefer feature monster_room within 96 of spawn in biome desert | #minecraft:is_badlands",
        );
        let names = |n: &[&str]| Names::new(n.iter().map(|s| s.to_string()).collect()).unwrap();
        assert_eq!(
            c[0].kind,
            Kind::Structures {
                count: Count::AtLeast(2),
                structure: names(&["minecraft:swamp_hut", "#minecraft:village"]),
                region: Region::Place(Place::Within {
                    radius: 300,
                    anchor: Anchor::Spawn
                }),
            }
        );
        assert!(matches!(&c[1].kind, Kind::Biome { biome, .. }
            if *biome == names(&["minecraft:jungle", "minecraft:bamboo_jungle"])));
        assert!(matches!(&c[2].kind, Kind::Structures {
            region: Region::NearStructure { anchors, .. }, ..
        } if anchors[0].structure == names(&["minecraft:mansion", "minecraft:stronghold"])));
        assert!(matches!(&c[3].kind, Kind::Spot { structure, .. }
            if structure.as_slice().len() == 2));
        assert!(matches!(&c[4].kind, Kind::Features { biome: Some(b), .. }
            if *b == names(&["minecraft:desert", "#minecraft:is_badlands"])));
        let text = "find swamp_hut | igloo within 2000\nrequire biome swamp | mangrove_swamp within 0 of here";
        let query = Query::parse(text).unwrap();
        assert_eq!(
            query.to_string(),
            "find minecraft:swamp_hut | minecraft:igloo within 2000\n\
             require biome minecraft:swamp | minecraft:mangrove_swamp within 0 of here\n"
        );
        let canonical = Query::parse(&query.to_string()).unwrap();
        assert_eq!(canonical.to_string(), query.to_string());
        assert_eq!(canonical.constraints(), query.constraints());
    }

    #[test]
    fn list_errors_have_positions() {
        let cases = [
            ("require igloo | within 5 of spawn", (1, 17)),
            ("require igloo | igloo within 5 of spawn", (1, 17)),
            ("require igloo | minecraft:igloo within 5 of spawn", (1, 17)),
            ("require biome a | b | a within 5 of spawn", (1, 23)),
            ("require igloo |", (1, 16)),
            ("require igloo|mansion within 5 of spawn", (1, 9)),
            ("require feature a | b within 5 of spawn", (1, 19)),
        ];
        for (text, at) in cases {
            let e = error(text);
            assert_eq!((e.line, e.column), at, "{text:?}: {e}");
        }
        assert_eq!(
            error("require igloo | igloo within 5 of spawn").to_string(),
            "line 1, column 17: minecraft:igloo is in the list twice"
        );
    }

    #[test]
    fn any_of_groups() {
        let text = "require 2 igloo within 50 of spawn\n\
                    require any of {\n\
                    \x20 # either is fine\n\
                    \x20 #minecraft:village within 300 of spawn\n\
                    \n\
                    \x20 nether minecraft:fortress within 100 of spawn\n\
                    }\n\
                    prefer any of {\n\
                    biome cherry_grove within 500 of spawn\n\
                    biome flower_forest within 500 of spawn\n\
                    biome meadow within 500 of spawn\n\
                    } weight 3\n\
                    prefer any of {\n\
                    \x20 igloo within 1 of 0,0\n\
                    \x20 igloo within 2 of 0,0\n\
                    }\n";
        let query = Query::parse(text).unwrap();
        let importances: Vec<Importance> =
            query.constraints().iter().map(|c| c.importance).collect();
        assert_eq!(
            importances,
            [
                Importance::Required,
                Importance::Member { group: 0 },
                Importance::Member { group: 0 },
                Importance::Member { group: 1 },
                Importance::Member { group: 1 },
                Importance::Member { group: 1 },
                Importance::Member { group: 2 },
                Importance::Member { group: 2 },
            ]
        );
        assert_eq!(query.lines(), [1, 4, 6, 9, 10, 11, 14, 15]);
        assert_eq!(
            query.groups(),
            [
                AnyOf {
                    importance: Importance::Required,
                    members: 1..3,
                    lines: [2, 7],
                },
                AnyOf {
                    importance: Importance::Preferred { weight: 3 },
                    members: 3..6,
                    lines: [8, 12],
                },
                AnyOf {
                    importance: Importance::Preferred { weight: 1 },
                    members: 6..8,
                    lines: [13, 16],
                },
            ]
        );
        assert_eq!(query.constraints()[2].dimension, Some(Dimension::Nether));
        let canonical = "require 2 minecraft:igloo within 50 of spawn\n\
                         require any of {\n\
                         \x20 #minecraft:village within 300 of spawn\n\
                         \x20 nether minecraft:fortress within 100 of spawn\n\
                         }\n\
                         prefer any of {\n\
                         \x20 biome minecraft:cherry_grove within 500 of spawn\n\
                         \x20 biome minecraft:flower_forest within 500 of spawn\n\
                         \x20 biome minecraft:meadow within 500 of spawn\n\
                         } weight 3\n\
                         prefer any of {\n\
                         \x20 minecraft:igloo within 1 of 0,0\n\
                         \x20 minecraft:igloo within 2 of 0,0\n\
                         }\n";
        assert_eq!(query.to_string(), canonical);
        let again = Query::parse(canonical).unwrap();
        assert_eq!(again.to_string(), canonical);
        assert_eq!(again.constraints(), query.constraints());
        assert_eq!(again.groups().len(), 3);

        // A `find` query's members can be around `here`.
        let query = Query::parse(
            "find igloo within 500\nrequire any of {\nigloo within 50 of here\nbiome snowy_plains within 0 of here\n}",
        )
        .unwrap();
        assert_eq!(query.groups()[0].members, 0..2);
    }

    #[test]
    fn group_errors_have_positions() {
        let members = "igloo within 1 of 0,0\nigloo within 2 of 0,0\n";
        let cases = [
            (
                "require any of {\nigloo within 1 of 0,0\n}".to_string(),
                (3, 1),
            ),
            ("require any of {".to_string(), (1, 16)),
            (format!("require any of {{\n{members}"), (1, 16)),
            ("require any {".to_string(), (1, 9)),
            ("require any of [".to_string(), (1, 16)),
            (
                "require any of { igloo within 1 of 0,0".to_string(),
                (1, 18),
            ),
            ("require nether any of {".to_string(), (1, 16)),
            (format!("require any of {{\n{members}}} weight 2"), (4, 3)),
            (format!("prefer any of {{\n{members}}} weight 0"), (4, 10)),
            (format!("prefer any of {{\n{members}}} extra"), (4, 3)),
            (format!("require any of {{\nrequire {members}}}"), (2, 1)),
            (
                format!("require any of {{\n{members}prefer igloo within 3 of 0,0\n}}"),
                (4, 1),
            ),
            (
                format!("require any of {{\nigloo within 1 of 0,0 weight 2\n{members}}}"),
                (2, 23),
            ),
            (
                format!("require any of {{\nrequire any of {{\n{members}}}\n}}"),
                (2, 1),
            ),
            (format!("require any of {{\nany of {{\n{members}}}"), (2, 1)),
            (
                format!("require any of {{\n{members}find igloo within 9\n}}"),
                (4, 1),
            ),
            ("}".to_string(), (1, 1)),
            ("require igloo within 1 of 0,0\n}".to_string(), (2, 1)),
            (
                format!(
                    "require any of {{\n{}}}",
                    "igloo within 1 of 0,0\n".repeat(17)
                ),
                (18, 1),
            ),
        ];
        for (text, at) in cases {
            let e = error(&text);
            assert_eq!((e.line, e.column), at, "{text:?}: {e}");
        }
        let message = |text: &str| error(text).message;
        assert_eq!(
            message("require any of {\nigloo within 1 of 0,0\n}"),
            "a group has at least 2 members"
        );
        assert_eq!(
            message("require any of {\nigloo within 1 of 0,0\n"),
            "this group isn't closed: end it with `}` on a line of its own"
        );
        assert_eq!(
            message(&format!("require any of {{\n{members}}} weight 2")),
            "only preferred groups have a weight"
        );
        assert_eq!(
            message(&format!("require any of {{\nprefer {members}}}")),
            "a group's members have no `require` or `prefer`: the group has one"
        );
        assert_eq!(
            message(&format!("require any of {{\n{members}any of {{\n}}")),
            "groups don't nest"
        );
        assert_eq!(message("}"), "`}` closes a group, and none is open");
        // `any` is a keyword now: an id spelled so needs its namespace.
        assert_eq!(error("require any within 5 of spawn").column, 9);
        parse("require minecraft:any within 5 of spawn");
        // Every group is its members and its own two lines; the mutation test covers the rest.
        let ok = format!("require any of {{\n{members}}}\nprefer any of {{\n{members}}} weight 9");
        assert_eq!(Query::parse(&ok).unwrap().groups().len(), 2);
    }

    #[test]
    fn mutated_queries_never_panic() {
        // Valid lines with tokens deleted, repeated or replaced, by a fixed xorshift sequence.
        let lines: Vec<String> = spec_examples()
            .iter()
            .flat_map(|q| q.lines().map(str::to_string).collect::<Vec<_>>())
            .filter(|l| !l.trim().is_empty())
            .collect();
        let words = [
            "require",
            "prefer",
            "weight",
            "no",
            "cluster",
            "within",
            "of",
            "each",
            "other",
            "one",
            "spot",
            "in",
            "to",
            "spawn",
            "slime",
            "biome",
            "covers",
            "at",
            "y",
            "step",
            "overworld",
            "nether",
            "end",
            "0",
            "-5",
            "2,3",
            "25%",
            "#",
            "#a:b",
            "igloo",
            "a:b:c",
            ",",
            "%",
            "é",
            "99999999999",
            "-",
            "find",
            "|",
            "any",
            "{",
            "}",
            "here",
            "apart",
            "point",
            "height",
            "flat",
            "flower",
            "field",
            "chance",
            "#is_ocean",
            "feature",
            "monster_room",
            "loot",
            "with",
            "mending",
        ];
        let mut state = 0x2545_f491_u32;
        let mut next = |n: usize| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize % n
        };
        let (mut parsed, mut failed) = (0, 0);
        for _ in 0..20_000 {
            let mut tokens: Vec<&str> = lines[next(lines.len())].split(' ').collect();
            for _ in 0..=next(3) {
                let at = next(tokens.len() + 1);
                match next(3) {
                    0 if at < tokens.len() => {
                        tokens.remove(at);
                    }
                    1 if at < tokens.len() => tokens.insert(at, tokens[at]),
                    _ => tokens.insert(at, words[next(words.len())]),
                }
            }
            match Query::parse(&tokens.join(" ")) {
                Ok(q) => {
                    parsed += 1;
                    let again = Query::parse(&q.to_string()).unwrap();
                    assert_eq!(again.constraints(), q.constraints(), "{tokens:?}");
                    assert_eq!(again.find(), q.find(), "{tokens:?}");
                }
                Err(_) => failed += 1,
            }
        }
        assert!(
            parsed > 100 && failed > 100,
            "{parsed} parsed, {failed} failed"
        );
    }
}
