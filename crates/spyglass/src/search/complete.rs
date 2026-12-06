//! Completing a query as it's typed: the grammar says what fits at the cursor
//! ([`spyglass_search::expected`]), and the game says which ids those are
//! (`docs/specs/search.md#completion`).

use std::collections::HashMap;
use std::ops::Range;

use spyglass_search::IdKind;

use crate::{Dimension, Game, display_name};

/// The ids a query can name in a game, by kind, for completing queries as they're typed. Built
/// once with [`Game::vocabulary`]; [`Vocabulary::complete`] is then quick enough for every key
/// press.
#[derive(Debug, Clone, Default)]
pub struct Vocabulary {
    /// Each kind's ids, with their namespace, sorted.
    ids: HashMap<IdKind, Vec<String>>,
    /// Each kind's tags, with their namespace and no `#`, sorted.
    tags: HashMap<IdKind, Vec<String>>,
}

/// What a completion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    /// A keyword of the language, or a symbol (`|`, `{`, `}`).
    Keyword,
    /// An id of this kind.
    Id(IdKind),
    /// A tag of this kind, written with its `#`.
    Tag(IdKind),
}

/// One way to complete the word at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    /// The text that replaces the word: a keyword, an id with its namespace, or `#` and a tag.
    pub text: String,
    /// What to show beside it: an id's name ("Swamp hut"), empty for a keyword.
    pub name: String,
    /// What it is.
    pub kind: CompletionKind,
}

/// The completions at a point of a query, best first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Completions {
    /// The byte range of the word at the cursor, which a completion replaces.
    pub replace: Range<usize>,
    /// The completions that fit there and match what's typed, best first.
    pub items: Vec<Completion>,
}

impl Game {
    /// The ids this game's queries can name: structures, biomes, features, items,
    /// enchantments and flowers, and the tags of those that take tags. Features are gathered
    /// from every dimension, so this loads the dimensions' worlds and features, which takes
    /// seconds the first time (about 3 on 26.3): build it off a front end's UI thread. A
    /// dimension that can't be loaded adds no features.
    pub fn vocabulary(&self) -> Vocabulary {
        let bundle = self.bundle();
        let mut ids = HashMap::new();
        let mut tags = HashMap::new();
        for (kind, registry) in [
            (IdKind::Structure, "worldgen/structure"),
            (IdKind::Biome, "worldgen/biome"),
            (IdKind::Enchantment, "enchantment"),
        ] {
            ids.insert(kind, bundle.registry_ids(registry));
        }
        for (kind, registry) in [
            (IdKind::Structure, "tags/worldgen/structure"),
            (IdKind::Biome, "tags/worldgen/biome"),
            (IdKind::Item, "tags/item"),
        ] {
            tags.insert(kind, bundle.registry_ids(registry));
        }
        // Items are the ones the extracted item reports describe, as `World::item_query` reads.
        let mut items: Vec<String> = bundle
            .manifest()
            .files
            .keys()
            .filter_map(|path| {
                let (namespace, rest) = path.strip_prefix("reports/")?.split_once('/')?;
                let item = rest
                    .strip_prefix("components/item/")?
                    .strip_suffix(".json")?;
                Some(format!("{namespace}:{item}"))
            })
            .collect();
        items.sort_unstable();
        ids.insert(IdKind::Item, items);
        let mut features: Vec<String> = Dimension::ALL
            .into_iter()
            .filter_map(|d| self.world(d).ok()?.feature_arguments().ok())
            .flatten()
            .collect();
        features.sort_unstable();
        features.dedup();
        ids.insert(IdKind::Feature, features);
        let flowers = self
            .world(Dimension::Overworld)
            .and_then(|world| world.bone_meal_flowers())
            .unwrap_or_default();
        ids.insert(IdKind::Flower, flowers);
        Vocabulary { ids, tags }
    }
}

impl Vocabulary {
    /// The ids of `kind` it knows, sorted.
    pub fn ids(&self, kind: IdKind) -> &[String] {
        self.ids.get(&kind).map_or(&[], Vec::as_slice)
    }

    /// The tags of `kind` it knows, without their `#`, sorted.
    pub fn tags(&self, kind: IdKind) -> &[String] {
        self.tags.get(&kind).map_or(&[], Vec::as_slice)
    }

    /// The completions at byte `cursor` of a query's `text`: the keywords, ids and tags that
    /// fit there ([`spyglass_search::expected`]) and match what's typed of the word before
    /// the cursor. An id matches when it, its path or a word of its path starts with what's
    /// typed; those that start with it come first. A word starting with `#` matches only tags.
    pub fn complete(&self, text: &str, cursor: usize) -> Completions {
        let expected = spyglass_search::expected(text, cursor);
        let cursor = cursor.clamp(expected.replace.start, expected.replace.end);
        let typed = text[expected.replace.start..cursor].to_lowercase();
        let tag_typed = typed.strip_prefix('#');
        // Each completion with its rank: how well it matches, then its group, in the order the
        // grammar offered them, keywords first.
        let mut ranked: Vec<((u8, usize), Completion)> = Vec::new();
        if tag_typed.is_none() {
            for keyword in &expected.keywords {
                if keyword.starts_with(typed.as_str()) {
                    ranked.push((
                        (0, 0),
                        Completion {
                            text: (*keyword).to_string(),
                            name: String::new(),
                            kind: CompletionKind::Keyword,
                        },
                    ));
                }
            }
        }
        for (i, &kind) in expected.ids.iter().enumerate() {
            if tag_typed.is_none() {
                for id in self.ids(kind) {
                    if let Some(rank) = matches(id, &typed) {
                        ranked.push((
                            (rank, 1 + 2 * i),
                            Completion {
                                text: id.clone(),
                                name: display_name(id),
                                kind: CompletionKind::Id(kind),
                            },
                        ));
                    }
                }
            }
            if kind.takes_tags() {
                let typed = tag_typed.unwrap_or(&typed);
                for tag in self.tags(kind) {
                    if let Some(rank) = matches(tag, typed) {
                        ranked.push((
                            (rank, 2 + 2 * i),
                            Completion {
                                text: format!("#{tag}"),
                                name: display_name(tag),
                                kind: CompletionKind::Tag(kind),
                            },
                        ));
                    }
                }
            }
        }
        // Stable: within a group, in the vocabulary's sorted order.
        ranked.sort_by_key(|&(rank, _)| rank);
        Completions {
            replace: expected.replace,
            items: ranked.into_iter().map(|(_, c)| c).collect(),
        }
    }
}

/// How well `id` matches what's `typed`: 0 if it or its path starts with it, 1 if a word of
/// its path does (`cherry` in `minecraft:cherry_grove`, `grove` too), `None` if neither.
fn matches(id: &str, typed: &str) -> Option<u8> {
    let path = id.split_once(':').map_or(id, |(_, path)| path);
    if id.starts_with(typed) || path.starts_with(typed) {
        Some(0)
    } else if path.split(['_', '/']).any(|word| word.starts_with(typed)) {
        Some(1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vocabulary of a few ids of each kind, without a game.
    fn vocabulary() -> Vocabulary {
        let list = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Vocabulary {
            ids: HashMap::from([
                (
                    IdKind::Structure,
                    list(&[
                        "minecraft:igloo",
                        "minecraft:swamp_hut",
                        "minecraft:village_plains",
                    ]),
                ),
                (
                    IdKind::Biome,
                    list(&[
                        "minecraft:bamboo_jungle",
                        "minecraft:cherry_grove",
                        "minecraft:jungle",
                    ]),
                ),
                (IdKind::Feature, list(&["minecraft:monster_room"])),
                (IdKind::Item, list(&["minecraft:enchanted_book"])),
                (IdKind::Enchantment, list(&["minecraft:mending"])),
                (IdKind::Flower, list(&["minecraft:cornflower"])),
            ]),
            tags: HashMap::from([
                (IdKind::Structure, list(&["minecraft:village"])),
                (IdKind::Biome, list(&["minecraft:is_jungle"])),
            ]),
        }
    }

    fn texts(completions: &Completions) -> Vec<&str> {
        completions.items.iter().map(|c| c.text.as_str()).collect()
    }

    #[test]
    fn completes_what_fits_and_is_typed() {
        let v = vocabulary();
        let c = v.complete("require biome ju", 16);
        assert_eq!(c.replace, 14..16);
        assert_eq!(
            texts(&c),
            [
                "minecraft:jungle",
                "minecraft:bamboo_jungle",
                "#minecraft:is_jungle"
            ]
        );
        assert_eq!(c.items[0].name, "Jungle");
        assert_eq!(c.items[2].kind, CompletionKind::Tag(IdKind::Biome));
        // Keywords first, then ids, then tags.
        let c = v.complete("require v", 9);
        assert_eq!(
            texts(&c),
            ["minecraft:village_plains", "#minecraft:village"]
        );
        let c = v.complete("require s", 9);
        assert_eq!(texts(&c), ["spawn", "slime", "minecraft:swamp_hut"]);
        // A `#` asks for tags only.
        let c = v.complete("require #", 9);
        assert_eq!(texts(&c), ["#minecraft:village"]);
        // The full id matches too.
        let c = v.complete("require loot minecraft:ench", 27);
        assert_eq!(texts(&c), ["minecraft:enchanted_book"]);
    }

    #[test]
    fn each_kind_completes_from_its_own_ids() {
        let v = vocabulary();
        for (text, id) in [
            ("require 2 feature mon", "minecraft:monster_room"),
            (
                "require loot minecraft:enchanted_book with men",
                "minecraft:mending",
            ),
            ("require flower corn", "minecraft:cornflower"),
            ("require igloo within 300 of sw", "minecraft:swamp_hut"),
        ] {
            assert_eq!(texts(&v.complete(text, text.len())), [id], "{text}");
        }
    }

    #[test]
    fn every_completion_accepted_parses() {
        let v = vocabulary();
        let rests = [
            ("require ", " within 100 of spawn"),
            ("require biome ", " within 100 of spawn"),
            ("require igloo within 300 of ", " within 100 of spawn"),
            ("require feature ", " within 100 of spawn"),
            ("require loot ", " within 100 of spawn"),
            (
                "require loot minecraft:enchanted_book with ",
                " within 100 of spawn",
            ),
            ("require flower ", " field 10 within 100 of spawn"),
        ];
        for (start, rest) in rests {
            let completions = v.complete(start, start.len());
            assert!(!completions.items.is_empty(), "{start}");
            for completion in completions.items {
                if completion.kind == CompletionKind::Keyword {
                    continue;
                }
                let text = format!("{start}{}{rest}", completion.text);
                spyglass_search::Query::parse(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            }
        }
    }

    /// The real game's vocabulary has each kind, and every id it completes resolves.
    #[test]
    #[ignore = "needs bundles/<version> (SPYGLASS_ORACLE_VERSION, else the newest release)"]
    fn the_real_vocabulary_resolves() {
        let game = Game::open_with_packs(spyglass_oracle::bundle_dir(), &spyglass_oracle::packs())
            .unwrap();
        let start = std::time::Instant::now();
        let v = game.vocabulary();
        eprintln!("vocabulary in {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let c = v.complete("require loot ", 13);
        eprintln!(
            "{} item completions in {:?}",
            c.items.len(),
            start.elapsed()
        );
        for kind in [
            IdKind::Structure,
            IdKind::Biome,
            IdKind::Feature,
            IdKind::Item,
            IdKind::Enchantment,
            IdKind::Flower,
        ] {
            assert!(!v.ids(kind).is_empty(), "{kind:?}");
        }
        let world = game.world(Dimension::Overworld).unwrap();
        for id in v.ids(IdKind::Biome) {
            world.biome_query(id).unwrap();
        }
        for tag in v.tags(IdKind::Biome) {
            world.biome_query(&format!("#{tag}")).unwrap();
        }
        for id in v.ids(IdKind::Structure) {
            world.structure_query(id).unwrap();
        }
        for tag in v.tags(IdKind::Structure) {
            world.structure_query(&format!("#{tag}")).unwrap();
        }
        for id in v.ids(IdKind::Item) {
            world.item_query(id, None).unwrap();
        }
        for id in v.ids(IdKind::Enchantment) {
            world
                .item_query("minecraft:enchanted_book", Some((id, None)))
                .unwrap();
        }
        for id in v.ids(IdKind::Flower) {
            game.search_query(&format!("require flower {id} field 10 within 100 of spawn"))
                .unwrap();
        }
        // A feature resolves in a dimension that places it.
        for id in v.ids(IdKind::Feature) {
            let placed = Dimension::ALL
                .into_iter()
                .any(|d| game.world(d).is_ok_and(|w| w.feature_query(id).is_ok()));
            assert!(placed, "{id}");
        }
    }
}
