# Viewer design

Status: stable. The viewer's design, built in `spyglass-viewer`. Each part ends with what was built, where the viewer does more than the design says or does it another way. Where the viewer should change, change this spec in the same change. Icon sets are [ADR 0084](../adr/0084-map-icon-sets.md); the viewer's user data file is [user-data.md](user-data.md) and doesn't change with this design.

The goal: the viewer looks good, feels polished, and is easy to understand and use.

## Principles

1. **The map is the product.** Chrome recedes. Map controls live on the map's edges, the panel folds to a rail, and color is saved for what's on the map.
2. **One home for each thing.** Every setting has exactly one place, chosen by what it's about: which world, the map's layers, finding, places, an area.
3. **Say it once, plainly.** One word per idea. Labels short enough to scan. The why sits behind an "i" or a hover, never in a paragraph under every control.
4. **Every action answers.** Copies, exports and deletions confirm in one place, a toast, with Undo where something was removed. Long jobs show progress and can be stopped. A control that's off says why, on the control.
5. **Show what's possible.** A command bar finds anything, empty states teach the next step, and shortcuts are one key away.

The design must pass these tests:

- A first-time user gets game data, finds a village near spawn and marks it, without reading a hint.
- Every action answers: a copy, an export, a deletion or a long job shows that it happened.
- A control that's off says why, on the control.
- Each idea has one name and one home.
- The panel folds away, leaving the map the whole window but the top and status bars.
- Nothing needs reading a paragraph to use.

## Vocabulary

| Idea                                                             | Word                                                   | Not                                                 |
| ---------------------------------------------------------------- | ------------------------------------------------------ | --------------------------------------------------- |
| A seed and version the user named to keep                        | **pinned seed** (Pin, Unpin)                           | saved world, Worlds › Saved                         |
| A seed and version shown lately                                  | **recent**                                             |                                                     |
| A Minecraft save folder                                          | **Minecraft world**, or the world's name               | save, Open save…                                    |
| A structure the user's world has generated                       | **In your world**                                      | Saved                                               |
| How sure an answer is                                            | **Certain**, **Likely**, **No**                        | Candidate, Possible, Met, Maybe, \*                 |
| Deciding structures with terrain (map, Find, and search default) | **Check with terrain**                                 | Confirm with terrain                                |
| Places marked done, dimmed on the map                            | **Done**                                               | Done things, Show done things on the map            |
| Locating, finding in a seed, searching seeds                     | **Find** › Nearest, In this seed, Seeds                | Locate tab, Search tab                              |
| A game version's data on disk                                    | **game version**                                       | bundle (the docs keep "bundle" for the CLI and API) |
| The line that opens a view in another spyglass                   | **view link**                                          | view text                                           |
| Biomes, items and structures in text the user types              | **ids** (`minecraft:diamond`), with autocomplete names | display names in typed text                         |
| Biomes, items and structures the viewer shows                    | **names** (Diamond), the id on hover                   | bare ids such as "plains"                           |
| A block position                                                 | `x 352  z −144` (`x y z` with a height), monospace     | `352, -144`, `x ~ z`, `bx bz`                       |
| A position copied for the game                                   | `352 ~ -144`, ready for `/tp`                          |                                                     |
| Spelling                                                         | American: center, color                                | centre, colour                                      |

Typed text uses ids because the user types what they'd type in a game command. Query syntax is unchanged ([search.md](search.md)).

## Layout

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ spyglass │ [World switcher ▾] [notes] [Overworld|Nether|End]  [ Command bar ] Share ⚙ │  top bar, 52
├────┬────────────────┬────────────────────────────────────────────────────────┤
│rail│ panel          │ map                                      zoom ▢ ┐      │
│ 68 │ 328, folds     │                                          height │      │
│    │ away           │                                          spawn  ┘      │
│    │                │                                                         │
│    │                │ scale                                         legend    │
├────┴────────────────┴────────────────────────────────────────────────────────┤
│ x 176  y 64  z −176 · chunk 11, −11 · ■ Lush caves      drawing · terrain checked · ? │  status, 30
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Top bar**, left to right: the app name; the **world switcher**; a **notes** chip when the shown Minecraft world has warnings, which opens the World panel; the **dimension** switch; the **command bar**, centered; **Share**; **Settings** (a gear). Nothing else. Errors and receipts never add a row under it.
- **Rail**: Layers, Find, Places, Area, World, and Keys at the bottom. Icons with a label under each. Always the same five panels in the same places. The selected one has an accent bar; Find shows its result count, Places its marker count, World its notes count. Clicking the selected panel folds it away ( `[` does too).
- **Panel**: 328 wide by default, resizable from 280 to 460. A header with the panel's name and its one or two actions. Groups inside, each with a small uppercase title, a summary when folded, and its folds kept in the settings.
- **Map**: fills the rest. Its controls float on its edges (below).
- **Status bar**: what's under the pointer (position, chunk, biome, and a flower when flowers are on); then, on the right, work in progress ("Drawing, 31 tiles left"), whether terrain checking is on, and **? Shortcuts**.

At 640 × 400, the smallest window, the command bar shrinks to an icon and the panel starts folded. Below 800 wide the status bar drops the chunk and shortens its labels ("Terrain on", "?"), and its right side always wins over the left.

Built: the top bar, with the notes chip; the rail, with its counts, a spinner for work running, and Keys opening the keyboard list; the panel, which folds and keeps its width while it's within 280 to 460, and starts folded in a window narrower than 900; the map's edges ([Map](#map)); and the status bar. Terrain checking there opens Layers, and **? Shortcuts** opens the keyboard list. An unchecked version and "Too many structures here; zoom in" are on its right too. A window over the map, such as a container's contents, first opens inside the map's top left, clear of the top bar and the panel. Each panel's header holds its actions: **+ Marker** in Places, **Command** in Area, **Close world** in World.

## Top bar

### World switcher

A button showing what's on the map: a seed icon and the seed in monospace, or a world icon and a Minecraft world's name, then the game version. It opens a popover:

- **Seed** (a number or any text, applied on Enter), with **Copy** and **Random**, and **Game version**, a list of the versions on this computer plus "Get another version…", which opens Settings › Game versions.
- **Pinned seeds**: name, seed, version and marker count. Pinning happens in Places.
- **Recent**: seed, version and when; each can be removed.
- **Your Minecraft worlds**: a filter, then each world's name (its folder name too when two in one launcher match), launcher, when it was last played, and its version, marked when there's no game version for it yet ("26.1 · get it"). **Open a world folder…** at the end.

Changing the seed or version while a Minecraft world is shown closes it, and a toast says so with **Undo**.

Built: all of it. The worlds are listed in the background, at start and each time the popover opens, since reading every `level.dat` can take a second.

### Command bar

`Ctrl K`, or a click, focuses it. As the user types it lists, in groups:

- **Go to**: `x z` or `x y z` moves the map there (`G` focuses the bar with this hint).
- **Find nearest**: structures, features, biomes, and the Loot item, from the view's center. Enter runs it in Find › Nearest.
- **Layers**: show or hide a structure, highlight a biome, turn a layer on.
- **Actions**: copy the seed, copy the view link, get a game version, open a Minecraft world, open Settings.
- **Seed search examples**: the presets of Find › In this seed.

Arrow keys choose, Enter runs, Esc closes. The right-click menu's **Find nearest from here…** opens the bar aimed from that block.

Built: all of it, with an icon below the narrowest width that opens the field in a popover. One table of commands holds each command's name, keys and where they work; the bar, the right-click menu, the keyboard list and tooltips read it. Matching takes words in any order, each the start of a word or inside one (the start counts more, the name's first word most), against names and ids; each group lists its best six, and groups are ordered by their best match, ties in the order above. An empty bar lists the commands run lately (**Recent**, kept in the settings), then Actions and the examples; aimed from a block, it lists everything to find. Layers' rows are **Show** or **Hide** a structure family, **Highlight** or **Stop highlighting** a biome, and each layer that can be on here, with **Turn on** or **Turn off**. The map dims behind the list.

### Share

One menu for sharing and exporting: **Copy view link**, a line saying a view link pasted on the map opens it, **Save as image…** with **Include markers**, and **Copy as a spyglass command**. An item that can't run yet says why ("Nothing to save until the map draws"). Each answers with a toast.

Built.

## Panels

### Layers

Groups, in this order. A group's summary says what in it is on when folded ("3 on · 19 in view", "Relief", "Off", "Zoom to 1:4").

1. **Structures**, open by default: a filter; one row per family with a checkbox (mixed when some kinds are on), its icon, its name, a kinds disclosure ("2 of 5 kinds") and the count in view; the first rows, then "Show all 19". Then **Check with terrain**, a switch with an "i".
2. **Biomes**: highlighted biomes as chips, "+ Highlight a biome", **Show tied cells**.
3. **Terrain and caves**: relief shading, ore veins, noise caves, carvers and ravines, surface biomes (not in the End, which always draws biomes at the surface).
4. **Features and loot**: the five feature kinds, **Containers**, and **Ring those holding** an item id.
5. **Flowers**: bone meal flowers and the flower key, as today.
6. **Overlays**: world spawn, slime chunks, generated chunks (and by time played), **Done**.

Rows are switches for layers and checkboxes for picking structures. A layer past its zoom limit keeps its state and shows a "Zoom to 1:N" pill ([zoom limits](render.md)). A layer that can't show here says why in its row ("Open a Minecraft world"). Explanations live behind each row's "i", not under it.

The height the map is drawn at is no longer in Layers: it's the map's height slider.

Built: all of it. Structures lists its first 8 families and any with something chosen before **Show all**; the other groups start folded.

### Find

A three-way switch at the top: **Nearest**, **In this seed**, **Seeds**. The Find rail item shows the active mode's result count.

- **Nearest**: **Nearest** (a full-width 36-px field with the chosen target's icon and name, opening a list as wide as it of structures, features, biomes and the Loot item, with their icons and a filter), **From** (a field with a crosshair saying View center or Picked block and its coordinates, with **Pick…** beside it at its height, and **Center** once picked), and **Find nearest**. Results are rows in four columns: a numbered badge, `x z`, the distance right-aligned, and Certain or Likely. Clicking a row chooses it, tinting it with the accent at 14 % and its badge amber, and goes there. On the map each row is a pin: a dark numbered circle on a short white stem, its outline solid if Certain and dashed if Likely, amber for the chosen row. When Minecraft's `/locate` would answer differently from the nearest, a small card with a terminal icon says where it goes; clicking it goes there. **Clear**. A running find can be stopped.
- **In this seed**: the query editor (ids, with autocomplete), **Examples**, options, and **Find**. Results: number, `x z`, distance and score, with Previous and Next (`P`, `N`). Scores read as Seeds' do: 0 is a dash, and with no score above 0 there's no score column.
- **Seeds**: the query editor; options as one summary line ("Keep the best 20 · stop after 60 s · all seeds · terrain checked") with **Edit**; **Search seeds**. While it runs: a progress bar, the seeds looked at and the rate, and **Stop**. After: what it did ("Looked at 189,431 seeds in 45 s · 1,588 fit · stopped by you"), **Search again** and **Continue**. Results: rank, seed, and the score with a bar. Up and down move through them.

The **query editor** completes ids as the user types (Tab accepts), shows each completion's name, and marks errors on their line. A button that's off says why beside it ("Line 2: `minecraft:cherry_grov` isn't a biome").

The **hit card** on the map, for a seed or a match: rank ("#1 of 20"), the seed, Previous, Next and close; one row per condition with Certain, Likely or No; **Copy seed**, **Pin**.

Built: **Nearest**: its list of structures by family, features, the Loot item and biomes, with icons and a filter; **From** and **Pick…**; numbered rows and pins; the `/locate` line; **Clear** and **Stop**. A new find, or changing dimension, stops the one running. **In this seed** and **Seeds**: the query with a line saying what it holds or what's wrong, **Examples**, the options as one line with **Edit**, the primary button with why it's off on hover, one progress look with **Stop** (for Seeds, a second **Stop** skips checking the best seeds in full), the line saying what the run did, **Search again** and **Continue**, and score bars. The hit card, with **Pin**, which names the seed for the query's first comment. N and P step through the list the card is from, and with no card open through the last find's matches; once a row is clicked, the arrow keys step through its list too. The query editor completes keywords and ids under the cursor ([search.md](search.md#completion)), with each id's name; the arrows choose, Tab accepts, Esc closes and Ctrl+Space reopens. It underlines the word where a query goes wrong, or the whole line when it names something the game doesn't have. Search seeds and Find say why they're off in a line under them.

Search options **Check with terrain** follows the map's setting unless the user changes it for this search.

### Places

- **This seed**: **Pin** (with a name), or, when pinned, its name and **Unpin**. Pinned seeds wait in the world switcher.
- **Markers**, with **+ Marker** (`M`): color, name (or "Unnamed"), `x z`. Clicking goes there; the editor opens on the map.
- **Portals**: the Nether portal markers, with whether each links.
- **Done**: what's marked done, with its icon, faded.

The **marker editor** opens beside the marker: name, eight colors (named on hover), Pin or Nether portal (with its height, axis and size), Done, **Delete**, **Copy /tp**. Deleting answers with a toast and **Undo**.

Built: all of it. At the top, the world shown as a card: unpinned, **Pin** and a name box whose hint is the name Pin gives when it's left blank ("Seed 12345", or a Minecraft world's folder name); pinned, its name, changed in place, with **Unpin** and **Forget…** on its row, the seed and version in mono under it, and a line saying pinned seeds wait in the world switcher. **Forget…** asks first when markers or done places would go with it, and has no Undo. Rows are whole-row buttons: a click goes there and, for a marker, opens its editor. Each portal's pill says **Links**, **New portal**, **Depends** or **Too low**, with why on hover. A Done row's × marks it not done. Each list has an empty state with the way to begin. The editor stays inside the map and follows its marker as the map moves; Done, Enter in the name, Esc or a click elsewhere on the map closes it, and it has **Show its link area** for a portal. Deleting a marker, marking a place not done and unpinning each answer with **Undo**, which puts back exactly what went, even after the world shown changes.

Empty states invite the next step: "No markers in this seed yet", **Add at the center**, "or press M over the map".

### Area

**Count in**: Visible map or Rectangle (Shift-drag on the map, from any panel; the rectangle shows whichever panel is open). **For**: This seed, Pinned, or Results. **What to count**: biomes (at the map's height), the structures on the map, slime chunks, and the largest patches of biomes, chosen as chips. **Detail**: how fine the grid is ("Fine · every 16 blocks"). **Count** is the panel's main action; **Copy command** is in its header. Biome results are bars in each biome's color, with names.

Built: the panel's sections in this order, **Copy command** as the header's **Command**, and the results: biome bars (the largest ten, then **Show all**), structures by name with how many are certain, slime chunks and patches. **What to count** also has **Features on the map** when the map shows features. Turning off **Biomes** only hides them, since the samples are the biomes; turning off structures counts none, though the copied command, which can't ask for none, counts every one. **+ Biome** is a list of the dimension's biomes and the game's biome tags, narrowed by a name, an id or a `#tag` typed in it. A Shift-drag from any panel draws the rectangle and opens Area when it ends; the rectangle stays on the map over every panel while it's what Area counts.

### World

Always in the rail. With no Minecraft world shown, it invites opening one. With one shown:

1. The world's name, launcher and seed on one line (the version left out when the launcher's name has it, and cut short rather than wrapped: the seed has its own row with Copy); where the map is and **Go to player**.
2. **How spyglass answers here**: each dimension, its chunks generated, and **Exact** or why not.
3. **Notes**: each warning as a short sentence, the serious ones first.
4. **From the world**: seed (Copy), player (Go), spawn (Go), structures.
5. Folded: **Data packs**, and **Where each answer comes from** (the file and field behind each value, today's detail).

Built: all of it, with **Close world** in the header (**Close** for a world spyglass can't show), which shows the world's seed alone and answers with **Undo**. Each dimension says **Exact**, **May differ** (a warning about it or the whole world that isn't only a note) or **Not answered** (one that stops spyglass answering there), with the sentences why on hover; a click shows the middle of its generated chunks. The sentences are the viewer's own words for each warning, and one pack error in several dimensions is one sentence naming them. The rail's badge and the top bar's chip count the same warnings the panel lists, notes left out. Where each answer comes from also holds what each dimension's region files hold and what the map has taken from the save so far.

## Map

- **Top right**: a column 40 wide. Zoom: + and − in 36-high cells, the scale in a 22-high cell between two rules. Then the **height** card, shown only while something on the map is drawn at a height (biomes off the surface, never in the End, whose biomes are always drawn at the surface so the void between its islands shows; an underground or flower layer): a Y caption, a 4-wide track up to 150 long, amber below a white knob in an amber ring, the value (`64`) under it and a 32 × 22 **SURF** button (Surface on hover). The track drags, and with focus the arrow keys move it a block, Page Up and Down sixteen. Then **center on the world spawn**, 40 × 40 (Overworld only).
- **Bottom right**: the **legend**, each structure family with its icon and count in view; clicking a row hides or shows it. With a world's generated chunks drawn (not by time played), **Generated** and **Generated partway** follow, in the layer's own colors (`spyglass::generated_colours`). Under the structures, past a rule, the certainty key: Certain as a filled dot, Likely as a dashed ring, each in its color; it shows only when the legend lists structures.
- **The player**: with a world open, where its player stood, in that dimension, is a white dot ringed in amber with **You were here** beside it.
- **Bottom left**: the scale bar.
- **Hover card**: what's under the pointer, with its icon, Certain or Likely, `x z`, its distance from the view's center, and "Right-click to mark it done, add a marker or copy it". The hovered icon is drawn ×3 with a halo; the card names it, so the icon has no label of its own. A marker whose editor is open has no card.
- **Loading**: the map keeps its controls, shows "Loading 26.3 for seed 12345…" in a card, and fills in as tiles arrive. It's never blank.
- **Toasts**: bottom center over the map, one at a time, newest wins. Never move the layout.
- **Right-click menu**: the block (`x z` and its biome); **Find nearest from here…** (`F`), **Add a marker** (`M`), **Add a Nether portal**; then **Center here**, **Copy coordinates** (`Ctrl C`). On something: **Mark done** (`D`), **Edit marker**, **Delete marker**, **Show its link area**. Keys are shown beside items.

Up close (1:4 or closer, with terrain checked), structures built from pieces and mineshafts have their footprint drawn round their icon: a thin line in their set's color, partly see-through, so it reads as an outline rather than a box.

Markers on the map keep their meaning in every icon set ([ADR 0084](../adr/0084-map-icon-sets.md)): **Certain** as drawn, **Likely** muted in a dashed ring, **In your world** with a blue corner, **Done** faded.

Icons are 12 points at ×1: ×2 on the map up close and ×1 from 1:16 (one step more at **Large**), ×3 when hovered, and ×2 in the legend, the Layers list, Places and the hover card. Pixel art is drawn at the nearest whole multiple of its size in physical pixels (×2.5 rounds down), with no smoothing, its corner on a physical pixel. Past 1:64, structures are dots in their set's color, as before.

Built: icons from the chosen set on the map, in the legend, the Layers list, the Done list and the hover card, with the four marks. Find › Nearest's target list has them too.

Built: the right-click menu, with the block's biome under its position and what the click was on before what can be done at the block; Copy view link left it for Share.

Built: the right edge's column (zoom, the height track with **SURF**, spawn in the Overworld only), whose track shortens in a small window, where the legend moves left of it; the legend's counts and its rows that hide and show their structures. A hidden family stays in the legend, faded, until the structures chosen change some other way. The loading card, with the controls kept while a world loads; it shows only once the map has waited a quarter of a second, so a quick load doesn't flash it.

## Feedback

Built: toasts for copies, exports and imports; **Undo** in toasts, for removing a recent seed, closing a Minecraft world, deleting a marker, marking a place not done and unpinning; a confirmation for forgetting a pinned world and for removing a game version; a reason on every control that's off; the one progress look for each long job, with **Stop** on each but the list of game versions, a small file whose fetch gives up after 30 seconds; **Show** in the toasts for a saved image and for exported markers and seeds, which opens the folder with the file selected (on Linux, the folder); the map's error and loading cards.

- **Toasts**: copies ("Copied seed 12345"), exports ("Saved map.png", with **Show**), deletions (with **Undo** for 8 seconds), and failures (with **Details**). Errors that block the map (a load or seed error) stay on the map in a card until fixed, not in a toast.
- **Off controls say why**, beside or on hover, every time.
- **Progress** has one look: a thin bar, what's happening, and **Stop**. Seed search, find in a seed, nearest, area counts, best flower height, getting a game version.
- **Confirmation** only for what Undo can't bring back: forgetting a pinned seed's markers, removing a game version.

## Keyboard

| Keys       | Does                                  |
| ---------- | ------------------------------------- |
| `Ctrl K`   | Focus the command bar                 |
| `G`        | Go to coordinates                     |
| `M`        | Add a marker at the pointer           |
| `F`        | Find nearest from the pointer         |
| `D`        | Mark the thing under the pointer done |
| `Ctrl C`   | Copy the pointer's coordinates        |
| `N`, `P`   | Next, previous result                 |
| Arrows     | Move the map                          |
| `+`, `−`   | Zoom                                  |
| Shift-drag | Count a rectangle                     |
| `Ctrl V`   | Open a pasted view link               |
| `[`        | Fold or unfold the panel              |
| `?`        | Show this list                        |

Map keys work when no text field has focus. The **Keys** rail item and `?` open the list. On macOS, Ctrl is Cmd, and every shortcut shown says so (`⌘K`, `⌘C`, `⌘V`): the table holds each key apart from its modifier, and the label is built for the platform. The query editor's Ctrl+Space is Cmd+Space there too.

Built: all of it, from the table of commands, so the list shows each key once and only keys that work. `M`, `F`, `D` and `Ctrl C` need the pointer over the map.

## First run and Settings

**First run**, before any game version: a welcome card over a blurred map. "Welcome to spyglass", one line on what it does, and step 1, **Get a game version**: what happens (Minecraft's server from Mojang, about 60 MB, read on this computer with Java, about a minute), the version (latest release first), **Get 26.3**, whether Java was found, where it's saved (**Change**), and "Already have game data? Choose its folder". While it runs: a progress bar, each step with a check as it finishes (Java, the download, the data generator, saving), **Cancel**, and three things to try when it's ready. Cancel stops it wherever it is and keeps nothing ([data-sources.md](data-sources.md#an-extractions-order-and-stopping-it)). When the first version arrives, the map opens with villages marked and a toast says where structures are chosen. Built, over a quiet grid of dots rather than a blurred map: with no game data there's no map to draw, and spyglass ships no image made from the game.

**Settings** is a dialog with sections down the left:

- **Game versions**: get another version (with whether this build was checked against it), and the versions on this computer, each with Release, Pre-release or Snapshot, Checked or Not checked, and **Remove**; one being fetched shows its progress and **Stop**. The game data folder and **Change…**.
- **Appearance**: **Map icons** (Pixel, Classic, and sets from the icon sets folder, [ADR 0084](../adr/0084-map-icon-sets.md)), **Icon size on the map** (Normal, Large). A **Make your own icon set** link opens the guide's page. Each set is a card: a strip of six families' icons over a slice of the map tile at the view's center (a dark bar before any is drawn), a radio and its name (Pixel marked Default), and a line: built in, or from the icon sets folder, by its author, its license, and how many of the version's families it covers ("2 of 22 · 20 use Pixel's"). A set's problems fold under its card; a folder that isn't a set shows why. Last, a dashed **Add an icon set** card says how, with **Open icon sets folder** (made if it's missing) and **Reload**. Built.
- **Your markers and seeds**: where they're kept, Export, Import.
- **Keyboard**: the list above.
- **About**.

Built: the dialog, over a shaded window and closed by Escape, a click outside or its close button; its sections, the one shown kept while the viewer runs. Getting a version from the world switcher or the command bar opens it at Game versions. Each version's row says whether it's the one showing now. **Remove** asks first, then deletes only that version's folder, which must still hold a bundle (`spyglass::remove_bundle`); the map moves to another version, and with none left the welcome card is back. **Change…** beside the folder picks another and looks there again. The picker preselects the newest checked version not on this computer. The map's keys wait while Settings is open. About has the version, links to the guide and the source, and Mojang's "not an official Minecraft product" line.

## Visual system

Built: the color tokens, the typefaces and type scale, primary, secondary, ghost and danger buttons, switches and checkboxes, the tool line icons (drawn as screens adopt them), and the contrast test. Pixel icons come from the chosen icon set (see [Map](#map)). The control heights, corners and spacing, as tokens in `style.rs`: buttons and text boxes 32 high, egui's own controls and list rows 26, as is a text box among them; round ends for pills, switches and progress bars.

The viewer's charcoal and amber stay; what changes is a type scale, one control height and color held back for meaning. All colors are named in `style.rs` and nowhere else.

| Token         | Value     | Use                                          |
| ------------- | --------- | -------------------------------------------- |
| Ground        | `#0f1012` | behind the map, text fields                  |
| Panel         | `#17181b` | top bar, rail, panel, status bar, dialogs    |
| Surface       | `#1f2024` | controls, cards                              |
| Raised        | `#282a2f` | hover, selected                              |
| Line          | `#2a2c31` | rules between groups                         |
| Line strong   | `#3a3d43` | control outlines                             |
| Text          | `#ececee` |                                              |
| Text 2        | `#a9acb3` | labels                                       |
| Text 3        | `#868a92` | hints (4.9:1 on Panel)                       |
| Amber         | `#e8a94c` | the main action, selection; never decoration |
| Certain       | `#7fd69a` |                                              |
| Likely        | `#e8c36a` |                                              |
| In your world | `#7db4f5` |                                              |
| Warning       | `#f0c070` |                                              |
| Error         | `#f2867d` |                                              |

- **Type**: Inter for the interface, JetBrains Mono for numbers (seeds, coordinates, scores). Title 20/650, heading 15/650, body 13/400, small 12/400, label 11/650 uppercase with 0.07em tracking, caption 10/650 uppercase (in a narrow control), mono 12.5.
- **Controls**: 32 high, 26 small; corners 8 (controls), 10 (floating cards), 12 (popovers, dialogs). Spacing on a 4-pixel grid.
- **Buttons**: one **primary** per panel or dialog (amber, dark text): Search seeds, Find, Find nearest, Count, Get. Others are secondary (outlined), ghost (text, framed under the pointer) or danger (red text). 12 pixels each side of a button's text, 9 for a small one. A full-width button centers its text.
- **Sections** of a panel: a header 28 high, its title in the label style, a summary while folded, and the chevron at the right; the body under it at the same left edge. A list's chosen row is raised gray; amber stays for selection that acts on the map.
- **Keycaps**: 11-pixel text, 5 pixels each side and 1 above and below, a 1-pixel line with a 2-pixel bottom edge, as tall as their text wherever they sit.
- **Segmented switches** in a panel (Find's modes, Area's choices) share the panel's width; the top bar's dimension switch hugs its labels.
- **Switches** turn things on; **checkboxes** pick things.
- **Icons**: pixel art for Minecraft things (structures, seeds, worlds), from the chosen icon set; line icons for tools and actions (search, share, settings, rail items). The two never mix in one control.
- **Contrast**: text at least 4.5:1 on its background; things told apart by color also differ in lightness or shape.
