//! What fits at a point in a query's text, for completing it as it's typed
//! (`docs/specs/search.md#completion`).

use std::ops::Range;

pub use crate::parse::IdKind;

/// What a query could go on with at a point: the keywords and the kinds of id the parser would
/// take there. Ids themselves come from the game (`spyglass::Vocabulary`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    /// The byte range of the word the point is in, which a completion replaces: empty between
    /// words. What's typed so far is the part before the point.
    pub replace: Range<usize>,
    /// Keywords and symbols (`|`, `{`, `}`) that fit, in the order the grammar tries them.
    pub keywords: Vec<&'static str>,
    /// The kinds of id that fit, in the order the grammar tries them.
    pub ids: Vec<IdKind>,
}

/// What fits at byte `cursor` of `text`, as the parser reads it: only what the line could go on
/// with and still parse to there. The lines before give the context (an open group, a `find`
/// line); the words after the cursor are ignored. Nothing fits in a comment, after an error
/// earlier on the line, or where only a number or a point does.
pub fn expected(text: &str, cursor: usize) -> Expected {
    let (replace, offered) = crate::parse::offered_at(text, cursor);
    Expected {
        replace,
        keywords: offered.keywords,
        ids: offered.ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What fits at the end of `text`.
    fn at_end(text: &str) -> Expected {
        expected(text, text.len())
    }

    #[test]
    fn a_line_starts_with_a_statement() {
        let e = at_end("");
        assert_eq!(e.keywords, ["find", "require", "prefer"]);
        assert!(e.ids.is_empty());
        assert_eq!(e.replace, 0..0);
        // After a constraint there's no `find`.
        let e = at_end("require igloo within 100 of spawn\npre");
        assert_eq!(e.keywords, ["require", "prefer"]);
        assert_eq!(e.replace, 34..37);
    }

    #[test]
    fn after_require_come_dimensions_kinds_and_structures() {
        let e = at_end("require ");
        for word in [
            "any",
            "overworld",
            "nether",
            "end",
            "cluster",
            "biome",
            "no",
            "slime",
        ] {
            assert!(e.keywords.contains(&word), "{word} in {:?}", e.keywords);
        }
        assert!(!e.keywords.contains(&"weight"));
        assert_eq!(e.ids, [IdKind::Structure]);
        // After a dimension, no `any` and no second dimension.
        let e = at_end("require nether ");
        assert!(!e.keywords.contains(&"any") && !e.keywords.contains(&"end"));
        assert_eq!(e.ids, [IdKind::Structure]);
    }

    #[test]
    fn each_kind_of_id_where_it_goes() {
        let cases = [
            ("require biome ", IdKind::Biome),
            ("require no biome ", IdKind::Biome),
            ("require 2 feature ", IdKind::Feature),
            ("require loot ", IdKind::Item),
            (
                "require loot minecraft:enchanted_book with ",
                IdKind::Enchantment,
            ),
            ("require flower ", IdKind::Flower),
            ("require igloo within 300 of ", IdKind::Structure),
            (
                "require feature monster_room within 100 of spawn in biome ",
                IdKind::Biome,
            ),
            ("find ", IdKind::Structure),
            ("find biome ", IdKind::Biome),
            ("require igloo | ", IdKind::Structure),
        ];
        for (text, kind) in cases {
            assert_eq!(at_end(text).ids, [kind], "{text}");
        }
        assert!(IdKind::Item.takes_tags() && !IdKind::Feature.takes_tags());
    }

    #[test]
    fn places_and_anchors() {
        let e = at_end("require igloo ");
        assert_eq!(e.keywords, ["|", "within", "in"]);
        let e = at_end("require igloo within 300 of ");
        assert_eq!(e.keywords, ["spawn"]);
        assert_eq!(e.ids, [IdKind::Structure]);
        // `here` only after a `find` line, and never in it; the spawn isn't its own anchor.
        let e = at_end("find igloo within 1000\nrequire swamp_hut within 300 of ");
        assert_eq!(e.keywords, ["spawn", "here"]);
        assert_eq!(at_end("find igloo within 100 of ").keywords, ["spawn"]);
        assert!(at_end("require spawn within 100 of ").keywords.is_empty());
    }

    #[test]
    fn what_ends_a_line() {
        let e = at_end("prefer igloo within 100 of spawn ");
        assert_eq!(e.keywords, ["weight"]);
        assert!(
            at_end("require igloo within 100 of spawn ")
                .keywords
                .is_empty()
        );
        let e = at_end("prefer biome swamp within 100 of spawn ");
        assert_eq!(e.keywords, ["at", "step", "weight"]);
        let e = at_end("require cluster 2 swamp_hut within 200 of ");
        assert_eq!(e.keywords, ["one", "each"]);
    }

    #[test]
    fn groups() {
        assert_eq!(at_end("require any ").keywords, ["of"]);
        assert_eq!(at_end("require any of ").keywords, ["{"]);
        let e = at_end("prefer any of {\n  ");
        assert_eq!(e.keywords[0], "}");
        assert!(!e.keywords.contains(&"require") && e.ids == [IdKind::Structure]);
        // A member may start with a tag.
        let e = at_end("prefer any of {\n  #minecraft:vil");
        assert_eq!(e.ids, [IdKind::Structure]);
        assert_eq!(e.replace, 18..32);
        assert_eq!(
            at_end("prefer any of {\n  igloo within 9 of spawn\n} ").keywords,
            ["weight"]
        );
        assert!(
            at_end("require any of {\n  igloo within 9 of spawn\n} ")
                .keywords
                .is_empty()
        );
        // Closed, the next line is a statement again.
        let text =
            "require any of {\n  igloo within 9 of spawn\n  swamp_hut within 9 of spawn\n}\n";
        assert_eq!(at_end(text).keywords, ["require", "prefer"]);
    }

    #[test]
    fn the_word_at_the_cursor_is_replaced_whole() {
        let text = "require biome cherry_gr within 100 of spawn";
        let e = expected(text, 20);
        assert_eq!(e.ids, [IdKind::Biome]);
        assert_eq!(&text[e.replace], "cherry_gr");
    }

    #[test]
    fn nothing_fits_in_comments_numbers_or_after_errors() {
        for text in [
            "# a comment ",
            "#",
            "require igloo # note ",
            "require igloo within ",
            "require igloo within 100 of spawn weight ",
            "require igloo within x of ",
            "require igloo within 100 of spawn in ",
        ] {
            let e = at_end(text);
            assert!(e.keywords.is_empty() && e.ids.is_empty(), "{text}: {e:?}");
        }
        // Not on a character's boundary, or past the end, is no panic.
        assert!(expected("require é", 9).ids.is_empty());
        assert_eq!(expected("require ", 99).ids, [IdKind::Structure]);
    }

    /// Accepting any keyword offered leaves a line that parses to past it.
    #[test]
    fn every_keyword_offered_parses() {
        let starts = [
            "",
            "require ",
            "prefer ",
            "require no ",
            "require 2 ",
            "require cluster 2 ",
            "require cluster 2 swamp_hut within 200 of ",
            "require cluster 2 swamp_hut within 200 of each ",
            "require igloo ",
            "require igloo within 300 of ",
            "prefer igloo within 300 of spawn ",
            "prefer biome swamp within 100 of spawn ",
            "require feature monster_room within 100 of spawn ",
            "require feature monster_room within 100 of spawn in ",
            "require loot minecraft:enchanted_book ",
            "require flower minecraft:cornflower ",
            "find ",
            "find igloo ",
            "find igloo within 1000\nrequire swamp_hut within 300 of ",
            "require any ",
            "require any of ",
            "prefer any of {\n  igloo within 9 of spawn\n  swamp_hut within 9 of spawn\n  ",
            "prefer any of {\n  igloo within 9 of spawn\n} ",
        ];
        for start in starts {
            let line = start.split('\n').count();
            let column = start.split('\n').next_back().unwrap_or("").chars().count() + 1;
            for keyword in at_end(start).keywords {
                let text = format!("{start}{keyword}");
                // An open group's error is at its `{` until its `}`.
                if let Err(e) = crate::Query::parse(&text)
                    && !e.message.contains("isn't closed")
                {
                    assert!(
                        (e.line, e.column) != (line, column),
                        "{text:?} fails at the word offered: {e}"
                    );
                }
            }
        }
    }
}
