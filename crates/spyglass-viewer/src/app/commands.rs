//! The viewer's commands (`docs/specs/viewer-design.md#command-bar` and `#keyboard`): one table
//! of everything that has a name and maybe a key, which the command bar, the map's right-click
//! menu, the keyboard list and tooltips all read, so a key is defined once and shown wherever it
//! applies. Also what the command bar lists as the user types, and how it ranks it.

use eframe::egui::{self, Key};

use crate::locate::Target;

/// Something the viewer can do that has a fixed name: a key's action, a menu item's, or the
/// command bar's Actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Command {
    /// Put the cursor in the command bar.
    Bar,
    /// Put the cursor in the command bar, to type a position.
    GoTo,
    /// Add a marker at the pointer.
    AddMarker,
    /// Open the command bar aimed from the block under the pointer.
    FindNearestHere,
    /// Mark the structure, feature or marker under the pointer done, or not.
    MarkDone,
    /// Open the next result.
    NextResult,
    /// Open the previous result.
    PreviousResult,
    /// Move the map (the arrow keys; handled with the map's own input).
    MoveMap,
    /// Zoom (handled with the map's own input).
    Zoom,
    /// Draw Area's rectangle (handled with the map's own input).
    CountRectangle,
    /// Open a view link pasted on the map (handled with the map's own input).
    PasteViewLink,
    /// Fold or unfold the panel.
    FoldPanel,
    /// Show the keyboard list.
    ShowKeys,
    /// Add a Nether portal marker at the block.
    AddPortal,
    /// Center the map on the block.
    CenterHere,
    /// Copy the block's position, ready for `/tp`.
    CopyCoordinates,
    /// Copy the seed shown.
    CopySeed,
    /// Copy the view link.
    CopyViewLink,
    /// Open Settings at getting a game version.
    GetVersion,
    /// Choose a Minecraft world's folder and open it.
    OpenWorld,
    /// Open Settings.
    OpenSettings,
}

/// How a command's key is pressed, for those the table handles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    /// The key alone (Shift allowed, for keys such as `?` that need it).
    Key(Key),
    /// The key with Ctrl (Cmd on a Mac).
    Ctrl(Key),
    /// The platform's copy shortcut, which egui reports as a copy rather than a key.
    Copy,
}

/// Where a command's key works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// Anywhere, even in a text field.
    Anywhere,
    /// When no text field has the keyboard.
    NoTextField,
    /// When no text field has the keyboard and the pointer is over the map.
    Pointer,
}

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spec {
    pub command: Command,
    /// What the command bar, the menu and the keyboard list call it.
    pub name: &'static str,
    /// Its keys as the keyboard list shows them, keycaps separated by two spaces; empty for none.
    /// Without the modifier when `modified` is set: see [`Spec::keys`].
    pub key: &'static str,
    /// Whether the key is pressed with Ctrl (Cmd on a Mac), which [`Spec::keys`] names as the
    /// platform does.
    pub modified: bool,
    /// The key this table handles, if any: [`Command::MoveMap`] and the like are handled by the
    /// map's own input and only shown.
    pub press: Option<Press>,
    /// Where the key works.
    pub scope: Scope,
    /// Whether the command bar lists it under Actions.
    pub action: bool,
    /// More words the command bar finds it by.
    pub words: &'static str,
}

/// Every command, in the keyboard list's order, the keyed ones first.
pub(super) const TABLE: &[Spec] = &[
    spec(Command::Bar, "Find or go to", "K").press(Press::Ctrl(Key::K), Scope::Anywhere),
    spec(Command::GoTo, "Go to coordinates", "G").press(Press::Key(Key::G), Scope::NoTextField),
    spec(Command::AddMarker, "Add a marker", "M").press(Press::Key(Key::M), Scope::Pointer),
    spec(Command::FindNearestHere, "Find nearest from here…", "F")
        .press(Press::Key(Key::F), Scope::Pointer),
    spec(Command::MarkDone, "Mark done", "D").press(Press::Key(Key::D), Scope::Pointer),
    spec(Command::CopyCoordinates, "Copy coordinates", "C")
        .with_command()
        .press(Press::Copy, Scope::Pointer),
    spec(Command::NextResult, "Next result", "N").press(Press::Key(Key::N), Scope::NoTextField),
    spec(Command::PreviousResult, "Previous result", "P")
        .press(Press::Key(Key::P), Scope::NoTextField),
    spec(Command::MoveMap, "Move the map", "←  ↑  ↓  →"),
    spec(Command::Zoom, "Zoom", "+  −"),
    spec(Command::CountRectangle, "Count a rectangle", "Shift-drag"),
    spec(Command::PasteViewLink, "Open a view link", "V").with_command(),
    spec(Command::FoldPanel, "Fold the panel", "[")
        .press(Press::Key(Key::OpenBracket), Scope::NoTextField)
        .action("hide show side"),
    spec(Command::ShowKeys, "Keyboard shortcuts", "?")
        .press(Press::Key(Key::Questionmark), Scope::NoTextField)
        .action("keys help list"),
    spec(Command::AddPortal, "Add a Nether portal", ""),
    spec(Command::CenterHere, "Center here", ""),
    spec(Command::CopySeed, "Copy the seed", "").action("clipboard"),
    spec(Command::CopyViewLink, "Copy view link", "").action("share clipboard"),
    spec(Command::GetVersion, "Get a game version", "").action("download extract bundle"),
    spec(Command::OpenWorld, "Open a Minecraft world…", "").action("save folder"),
    spec(Command::OpenSettings, "Settings", "").action("preferences options icons"),
];

/// A row with a name and the keys shown for it, handled elsewhere if at all.
const fn spec(command: Command, name: &'static str, key: &'static str) -> Spec {
    Spec {
        command,
        name,
        key,
        modified: false,
        press: None,
        scope: Scope::NoTextField,
        action: false,
        words: "",
    }
}

impl Spec {
    /// The key the table handles, and where.
    const fn press(mut self, press: Press, scope: Scope) -> Spec {
        if let Press::Ctrl(_) = press {
            self.modified = true;
        }
        self.press = Some(press);
        self.scope = scope;
        self
    }

    /// Its key is pressed with Ctrl (Cmd on a Mac).
    const fn with_command(mut self) -> Spec {
        self.modified = true;
        self
    }

    /// Its keys as shown: "Ctrl K", or "⌘K" on a Mac. Empty for none.
    pub(super) fn keys(&self) -> String {
        self.keys_on(MAC)
    }

    /// Its keys as shown on a Mac, or elsewhere.
    fn keys_on(&self, mac: bool) -> String {
        if self.modified {
            with_command(self.key, mac)
        } else {
            self.key.to_string()
        }
    }

    /// Listed under the command bar's Actions, found by its name and `words` too.
    const fn action(mut self, words: &'static str) -> Spec {
        self.action = true;
        self.words = words;
        self
    }
}

/// Whether the viewer runs on a Mac, where Ctrl shortcuts are Cmd and egui reads them so
/// (`Modifiers::COMMAND`).
const MAC: bool = cfg!(target_os = "macos");

/// `key` pressed with the command modifier, named as the platform names it: "⌘K" on a Mac,
/// "Ctrl K" elsewhere.
pub(super) fn with_command(key: &str, mac: bool) -> String {
    let names = if mac {
        egui::ModifierNames::SYMBOLS
    } else {
        egui::ModifierNames::NAMES
    };
    let modifier = names.format(&egui::Modifiers::COMMAND, mac);
    if mac {
        format!("{modifier}{key}")
    } else {
        format!("{modifier} {key}")
    }
}

/// `key` with the command modifier, named for the platform the viewer runs on.
pub(super) fn command_key(key: &str) -> String {
    with_command(key, MAC)
}

/// `command`'s row.
pub(super) fn spec_of(command: Command) -> &'static Spec {
    TABLE
        .iter()
        .find(|s| s.command == command)
        .expect("every command has a row")
}

/// `command`'s keys as shown, if it has any.
pub(super) fn keys(command: Command) -> Option<String> {
    let keys = spec_of(command).keys();
    (!keys.is_empty()).then_some(keys)
}

/// `command`'s name, with its keys after it, for a tooltip: "Fold the panel  [".
pub(super) fn hint(command: Command) -> String {
    let spec = spec_of(command);
    match keys(command) {
        Some(keys) => format!("{}  {keys}", spec.name),
        None => spec.name.to_string(),
    }
}

/// The commands whose keys were pressed this frame. `text_field` is whether a text field has
/// the keyboard, `pointer` whether the pointer is over the map.
pub(super) fn pressed(
    input: &mut egui::InputState,
    text_field: bool,
    pointer: bool,
) -> Vec<Command> {
    let mut commands = Vec::new();
    for spec in TABLE {
        let Some(press) = spec.press else {
            continue;
        };
        let allowed = match spec.scope {
            Scope::Anywhere => true,
            Scope::NoTextField => !text_field,
            Scope::Pointer => !text_field && pointer,
        };
        if !allowed {
            continue;
        }
        let hit = match press {
            Press::Key(key) => {
                input.key_pressed(key) && !input.modifiers.command && !input.modifiers.alt
            }
            Press::Ctrl(key) => {
                input.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key))
            }
            Press::Copy => input.events.iter().any(|e| matches!(e, egui::Event::Copy)),
        };
        if hit {
            commands.push(spec.command);
        }
    }
    commands
}

/// The command bar's groups, in the order they're listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Group {
    /// The commands run lately, on an empty bar.
    Recent,
    /// Going to a typed position.
    GoTo,
    /// Finding the nearest structure, feature, biome or Loot item.
    FindNearest,
    /// Showing structures, highlighting biomes, turning layers on and off.
    Layers,
    /// The table's Actions.
    Actions,
    /// The presets of Find › In this seed.
    Examples,
}

impl Group {
    /// The group's heading in the list.
    pub(super) fn heading(self) -> &'static str {
        match self {
            Group::Recent => "Recent",
            Group::GoTo => "Go to",
            Group::FindNearest => "Find nearest",
            Group::Layers => "Layers",
            Group::Actions => "Actions",
            Group::Examples => "Seed search examples",
        }
    }
}

/// A layer the command bar turns on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Layer {
    Relief,
    Surface,
    Veins,
    NoiseCaves,
    Carvers,
    Flowers,
    SlimeChunks,
    Spawn,
    Generated,
    Done,
    Ties,
    CheckWithTerrain,
}

impl Layer {
    /// Every layer, as Layers lists them.
    pub(super) const ALL: [Layer; 12] = [
        Layer::CheckWithTerrain,
        Layer::Ties,
        Layer::Relief,
        Layer::Surface,
        Layer::Veins,
        Layer::NoiseCaves,
        Layer::Carvers,
        Layer::Flowers,
        Layer::Spawn,
        Layer::SlimeChunks,
        Layer::Generated,
        Layer::Done,
    ];

    /// Its name, as Layers calls it.
    pub(super) fn name(self) -> &'static str {
        match self {
            Layer::Relief => "Relief",
            Layer::Surface => "Biomes at the surface",
            Layer::Veins => "Ore veins",
            Layer::NoiseCaves => "Noise caves",
            Layer::Carvers => "Carved caves and ravines",
            Layer::Flowers => "Flowers",
            Layer::SlimeChunks => "Slime chunks",
            Layer::Spawn => "World spawn",
            Layer::Generated => "Generated chunks",
            Layer::Done => "Done places",
            Layer::Ties => "Tied cells",
            Layer::CheckWithTerrain => "Check with terrain",
        }
    }
}

/// What a command bar entry does when run.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Run {
    /// Move the map to `x z`, at height `y` if given.
    GoTo(i32, Option<i32>, i32),
    /// Find the nearest of this, in Find › Nearest.
    Nearest(Target),
    /// Show a family's structures (`true`) or hide them.
    Structures(Vec<String>, bool),
    /// Highlight a biome (`true`) or stop.
    Highlight(String, bool),
    /// Turn a layer on (`true`) or off.
    Layer(Layer, bool),
    /// One of the table's commands.
    Command(Command),
    /// Open Find › In this seed with this preset, by its index.
    Example(usize),
}

/// One thing the command bar can list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Entry {
    pub group: Group,
    /// What it's called: "Ancient city", "Highlight Cherry grove", "Copy the seed".
    pub name: String,
    /// A muted line after the name: "biome", "on", "Find in this seed".
    pub detail: String,
    /// Its keys, if a command with keys.
    pub keys: Option<String>,
    /// More words it's found by, such as its id.
    pub words: String,
    pub run: Run,
}

impl Entry {
    pub(super) fn new(group: Group, name: impl Into<String>, run: Run) -> Entry {
        Entry {
            group,
            name: name.into(),
            detail: String::new(),
            keys: None,
            words: String::new(),
            run,
        }
    }

    pub(super) fn detail(mut self, detail: impl Into<String>) -> Entry {
        self.detail = detail.into();
        self
    }

    pub(super) fn words(mut self, words: impl Into<String>) -> Entry {
        self.words = words.into();
        self
    }

    /// What identifies it among recent commands: its group's and its name.
    pub(super) fn recent_key(&self) -> String {
        format!("{:?}:{}", self.group, self.name)
    }
}

/// The table's Actions as entries, those with keys last: their keys are quicker than the bar.
pub(super) fn actions() -> Vec<Entry> {
    let mut actions: Vec<Entry> = TABLE
        .iter()
        .filter(|s| s.action)
        .map(|s| Entry {
            keys: keys(s.command),
            ..Entry::new(Group::Actions, s.name, Run::Command(s.command)).words(s.words)
        })
        .collect();
    actions.sort_by_key(|e| e.keys.is_some());
    actions
}

/// How well `typed` fits `entry`, if it does: every typed word must be in its name or other
/// words, and a word's start counts more than its middle, the name's first word most. Higher is
/// better.
pub(super) fn score(typed: &str, entry: &Entry) -> Option<u32> {
    let name = entry.name.to_lowercase();
    let more = entry.words.to_lowercase();
    let name_words: Vec<&str> = name.split(is_separator).filter(|w| !w.is_empty()).collect();
    let more_words: Vec<&str> = more.split(is_separator).filter(|w| !w.is_empty()).collect();
    let mut total = 0;
    for typed_word in typed
        .to_lowercase()
        .split(is_separator)
        .filter(|w| !w.is_empty())
    {
        let in_name = name_words.iter().enumerate().map(|(i, word)| {
            let first = u32::from(i == 0);
            word_score(typed_word, word).map(|s| s * 2 + first)
        });
        let in_more = more_words.iter().map(|word| word_score(typed_word, word));
        total += in_name.chain(in_more).flatten().max()?;
    }
    Some(total)
}

/// How `typed` fits one word: 3 the whole word, 2 its start, 1 inside it.
fn word_score(typed: &str, word: &str) -> Option<u32> {
    if word == typed {
        Some(3)
    } else if word.starts_with(typed) {
        Some(2)
    } else if word.contains(typed) {
        Some(1)
    } else {
        None
    }
}

/// Words are split at spaces and at an id's punctuation, so `ancient_city` and
/// `minecraft:village` are words to match.
fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '_' | ':' | '/' | '#' | '-' | ',' | '.' | '…')
}

/// The most entries a group lists while typing.
pub(super) const PER_GROUP: usize = 6;

/// `entries` that fit `typed`, the best first in each group, at most [`PER_GROUP`] of each.
/// Groups are ordered by their best entry's score, ties in the bar's order; so a strong match
/// leads whichever group it's in.
pub(super) fn ranked(typed: &str, entries: Vec<Entry>) -> Vec<Entry> {
    let mut scored: Vec<(u32, usize, Entry)> = entries
        .into_iter()
        .enumerate()
        .filter_map(|(i, e)| score(typed, &e).map(|s| (s, i, e)))
        .collect();
    // Within a group, best first, then shorter names (the closer fit), then as given.
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.2.name.len().cmp(&b.2.name.len()))
            .then(a.1.cmp(&b.1))
    });
    let mut groups: Vec<(Group, u32, Vec<Entry>)> = Vec::new();
    for (score, _, entry) in scored {
        match groups.iter_mut().find(|g| g.0 == entry.group) {
            Some(group) if group.2.len() >= PER_GROUP => {}
            Some(group) => group.2.push(entry),
            None => groups.push((entry.group, score, vec![entry])),
        }
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    groups.into_iter().flat_map(|g| g.2).collect()
}

/// The most recent commands kept.
pub(super) const RECENT: usize = 5;

/// Puts `key` first among `recent`, keeping at most [`RECENT`].
pub(super) fn remember(recent: &mut Vec<String>, key: String) {
    recent.retain(|k| *k != key);
    recent.insert(0, key);
    recent.truncate(RECENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command bar's worth of entries: some targets, layers, and the actions.
    fn entries() -> Vec<Entry> {
        let mut entries = vec![
            Entry::new(
                Group::FindNearest,
                "Ancient city",
                Run::Nearest(Target::structure("minecraft:ancient_city")),
            )
            .words("minecraft:ancient_city"),
            Entry::new(
                Group::FindNearest,
                "Village",
                Run::Nearest(Target::structure("minecraft:village_plains")),
            )
            .words("minecraft:village_plains"),
            Entry::new(
                Group::FindNearest,
                "Cherry grove",
                Run::Nearest(Target::Biome("minecraft:cherry_grove".into())),
            )
            .words("minecraft:cherry_grove"),
            Entry::new(
                Group::FindNearest,
                "Desert",
                Run::Nearest(Target::Biome("minecraft:desert".into())),
            ),
            Entry::new(
                Group::Layers,
                "Show Ancient city",
                Run::Structures(vec!["minecraft:ancient_city".into()], true),
            ),
            Entry::new(
                Group::Layers,
                "Highlight Cherry grove",
                Run::Highlight("minecraft:cherry_grove".into(), true),
            ),
            Entry::new(
                Group::Layers,
                "Slime chunks",
                Run::Layer(Layer::SlimeChunks, true),
            ),
            Entry::new(
                Group::Examples,
                "Pillager outpost on flat ground",
                Run::Example(3),
            ),
        ];
        entries.extend(actions());
        entries
    }

    fn first(typed: &str) -> String {
        ranked(typed, entries())
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default()
    }

    /// Typing a few letters ranks the command meant first.
    #[test]
    fn the_command_meant_comes_first() {
        for (typed, expected) in [
            ("ancient", "Ancient city"),
            ("ancie cit", "Ancient city"),
            ("city ancient", "Ancient city"),
            ("cherry", "Cherry grove"),
            ("highlight cherry", "Highlight Cherry grove"),
            ("slime", "Slime chunks"),
            ("copy seed", "Copy the seed"),
            ("seed copy", "Copy the seed"),
            ("settings", "Settings"),
            ("version", "Get a game version"),
            ("open world", "Open a Minecraft world…"),
            ("outpost", "Pillager outpost on flat ground"),
            ("village_plains", "Village"),
            ("keys", "Keyboard shortcuts"),
            ("villa", "Village"),
        ] {
            assert_eq!(first(typed), expected, "typed {typed:?}");
        }
    }

    /// A word's start counts more than its middle, and a word that isn't there anywhere fails.
    #[test]
    fn a_words_start_counts_more_than_its_middle() {
        let start = Entry::new(Group::Actions, "Grove", Run::Command(Command::CopySeed));
        let middle = Entry::new(Group::Actions, "Ungrove", Run::Command(Command::CopySeed));
        assert!(score("gro", &start) > score("gro", &middle));
        assert_eq!(score("xyz", &start), None);
    }

    /// Every typed word must fit.
    #[test]
    fn every_word_must_fit() {
        assert!(ranked("ancient desert", entries()).is_empty());
    }

    /// A group lists at most its share.
    #[test]
    fn a_group_lists_at_most_its_share() {
        let many: Vec<Entry> = (0..20)
            .map(|i| {
                Entry::new(
                    Group::FindNearest,
                    format!("Biome {i}"),
                    Run::Command(Command::CopySeed),
                )
            })
            .collect();
        assert_eq!(ranked("biome", many).len(), PER_GROUP);
    }

    /// Recent commands keep the latest first, once each, and only a few.
    #[test]
    fn recent_keeps_the_latest_first() {
        let mut recent = Vec::new();
        for key in ["a", "b", "c", "a", "d", "e", "f"] {
            remember(&mut recent, key.to_string());
        }
        assert_eq!(recent, ["f", "e", "d", "a", "c"]);
    }

    /// No two commands share a key where both could fire.
    #[test]
    fn no_two_commands_share_a_key() {
        let keyed: Vec<&Spec> = TABLE.iter().filter(|s| s.press.is_some()).collect();
        for (i, a) in keyed.iter().enumerate() {
            for b in &keyed[i + 1..] {
                assert_ne!(a.press, b.press, "{:?} and {:?}", a.command, b.command);
            }
        }
        let shown: Vec<String> = TABLE
            .iter()
            .map(Spec::keys)
            .filter(|k| !k.is_empty())
            .collect();
        let mut unique = shown.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), shown.len(), "keys shown twice: {shown:?}");
    }

    /// Every command has exactly one row, and every key the table handles is shown.
    #[test]
    fn every_command_has_one_row() {
        for spec in TABLE {
            let rows = TABLE.iter().filter(|s| s.command == spec.command).count();
            assert_eq!(rows, 1, "{:?}", spec.command);
            if spec.press.is_some() {
                assert!(
                    !spec.key.is_empty(),
                    "{:?} has a key not shown",
                    spec.command
                );
            }
        }
    }

    /// Shortcuts with Ctrl are named as the platform names them, from the table: "⌘K" on a
    /// Mac, "Ctrl K" elsewhere. No row spells the modifier out itself.
    #[test]
    fn shortcut_labels_follow_the_platform() {
        let bar = spec_of(Command::Bar);
        assert_eq!(bar.keys_on(true), "⌘K");
        assert_eq!(bar.keys_on(false), "Ctrl K");
        assert_eq!(spec_of(Command::CopyCoordinates).keys_on(true), "⌘C");
        assert_eq!(spec_of(Command::PasteViewLink).keys_on(false), "Ctrl V");
        assert_eq!(spec_of(Command::GoTo).keys_on(true), "G");
        for spec in TABLE {
            assert!(
                !spec.key.contains("Ctrl") && !spec.key.contains("Cmd") && !spec.key.contains('⌘'),
                "{:?} names its modifier: {:?}",
                spec.command,
                spec.key
            );
            if matches!(spec.press, Some(Press::Ctrl(_) | Press::Copy)) {
                assert!(spec.modified, "{:?} is pressed with Ctrl", spec.command);
            }
        }
    }

    /// A key fires only where its scope allows: M not in a text field or off the map, Ctrl K
    /// anywhere.
    #[test]
    fn keys_fire_only_in_their_scope() {
        let press = |key: Key, modifiers: egui::Modifiers, text_field: bool, pointer: bool| {
            let mut input = egui::InputState::default();
            input = input.begin_pass(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                },
                false,
                1.0,
                egui::InputOptions::default(),
            );
            pressed(&mut input, text_field, pointer)
        };
        let none = egui::Modifiers::NONE;
        assert_eq!(press(Key::M, none, false, true), [Command::AddMarker]);
        assert!(press(Key::M, none, false, false).is_empty());
        assert!(press(Key::M, none, true, true).is_empty());
        assert_eq!(press(Key::G, none, false, false), [Command::GoTo]);
        assert_eq!(
            press(Key::K, egui::Modifiers::COMMAND, true, false),
            [Command::Bar]
        );
        assert_eq!(
            press(Key::Questionmark, egui::Modifiers::SHIFT, false, false),
            [Command::ShowKeys]
        );
    }
}
