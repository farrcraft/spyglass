# The viewer

Start `spyglass-viewer`. The first time, it shows seed 0 in the newest game version you have. After that, it opens where you left off. If you have no game data yet, it offers to [extract some](game-data.md#from-the-viewer).

![The Layers panel with Structures open, its families checked and counted, and the other groups folded with their summaries, beside a biome map of seed 8675309 in 26.3 at 1:8, with villages, outposts, swamp huts, temples, mansions and monuments marked](images/viewer-overworld.png)

The window has three parts:

- **The top bar**: the world switcher (the seed or Minecraft world on the map, and its game version), the dimension, the command bar, **Share**, and **Settings** (the gear), with its sections down the left: [Game versions](game-data.md#settings--game-versions), Appearance, Your markers and seeds, Keyboard and About. Escape or a click outside closes it.
- **The rail**, on the left, and the panel beside it: what to draw, finding things, your places, counting an area, and the Minecraft world shown.
- **The map**, with the status bar under it.

## Moving around

- **Pan:** drag the map, or use the arrow keys. A drag with Shift held draws Area's rectangle to count instead, from any panel, and opens Area.
- **Zoom:** scroll over the map, or press `+` and `-`. The zoom control at the top right shows the scale between **+** and **−**: **1:4** means one pixel is 4 blocks across. **1:1** is closest.
- **Height:** the **Y** track under the zoom control sets the y the map is drawn at, for biomes, the underground layers and flowers. Drag it, or press Tab to it and use the arrow keys (Page Up and Page Down move sixteen blocks). **SURF** sets it to the ground at the map's center. With **Biomes at the surface** on and no underground or flower layer, nothing is drawn at a height, so the track is hidden. It's hidden in the End too, where biomes are always drawn at the surface, unless an underground or flower layer is on.
- **Go to a place:** press G, or type `x z` or `x y z` in the [command bar](#the-command-bar) and press Enter. With `x y z`, the y also sets the height the map is drawn at.
- **Back to spawn:** the button under the height slider centers the map on the world spawn. It's only in the Overworld.

The legend at the bottom right lists the structures marked, with how many of each the map shows. Click one to hide it from the map; it stays in the legend, faded, so a second click shows it again.

The status bar shows the block under the pointer, with the terrain's height as its y, then its chunk and biome. On its right it shows the work going on (how many tiles are left to draw), whether structures are checked with terrain (click it to change that in Layers), and **? Shortcuts**, the [keyboard list](keyboard.md).

Right-click the map for a menu. It starts with the block's position and biome. On a marker, a structure or a pin, what you can do to it comes next: **Mark done**, **Edit marker**, **Delete marker**, **Show its link area**. Then, at the block: **Find nearest from here…**, **Add a marker**, **Add a Nether portal**, **Center here** and **Copy coordinates**. Items with a key show it on the right; the key does the same with the pointer over the map.

Whenever you copy or export something, a short message at the bottom of the map says what happened. When you remove something, the message has **Undo**, for a few seconds. When you save a file, such as an image of the map or your exported markers, the message has **Show**, which opens its folder. A button or switch that's turned off says why when you hover it.

## The command bar

The command bar, in the middle of the top bar, finds anything the viewer can do. Press Ctrl K or click it, and start typing. As you type, it lists what fits, in groups:

- **Go to**: `x z` or `x y z` moves the map there.
- **Find nearest**: structures, features, biomes, and the item ringed in Layers. Running one finds the nearest from the view's center, in **Find › Nearest**.
- **Layers**: show or hide a structure, highlight a biome, or turn a layer such as **Relief** or **Slime chunks** on or off.
- **Actions**: copy the seed or the view link, get a game version, open a Minecraft world, Settings, and the keyboard list.
- **Seed search examples**: the examples of **Find › In this seed**.

Words can come in any order and can be the start of a word: `ancie cit` finds Ancient city, and ids work too (`village_plains`). Up and Down choose, Enter runs, Esc closes. An empty bar lists what you ran lately first.

To find from somewhere else than the view's center, right-click the map and choose **Find nearest from here…**, or press F with the pointer over it. The bar opens finding from that block, listing everything there is to find.

## Seeds, Minecraft worlds and versions

The world switcher, at the left of the top bar, shows what's on the map: a seed or one of your Minecraft worlds, and its game version. Click it to change any of them.

- **A seed:** type it in **Seed** and press Enter. The button beside it copies it, and **Random** picks a new one.
- **Game version:** **Game version** picks one of the versions you have. **Get another version…** opens **Settings › Game versions** to add one.
- **Pinned and recent seeds:** seeds you've named in **Places** are pinned at the top, with how many markers they have. Under them are the seeds you've shown lately. The × beside one removes it, with its markers and done places, and **Undo** brings it back.
- **Your Minecraft worlds:** the worlds in the Minecraft Launcher and the Modrinth App by their names, most recently played first, with a filter. Each shows its launcher, when you last played it and its version, with "get it" when spyglass checks that version but you don't have its game data yet. **Open a world folder…** opens any other. The map opens on your player, in the player's dimension, with the world's [data packs](data-packs.md) applied. spyglass never changes your world. Changing the seed or version while one is shown closes it, and **Undo** opens it again.
- **Dimension:** **Overworld**, **Nether** and **End** in the top bar. Each keeps its own view. Slime chunks and the world spawn are only in the Overworld. Terrain layers aren't drawn in the Nether, since its "surface" is the roof.

## The rail and its panel

The rail down the left has an item for each job: **Layers**, **Find**, **Places**, **Area** and **World**, with **Keys**, the keyboard list, at the bottom. Click one to open its panel beside the rail. Click the open one again, or press `[`, to fold the panel away and give the map the room; drag the panel's edge to make it wider or narrower. The viewer remembers which panel was open, whether it was folded, and its width. A window narrower than 900 starts with the panel folded.

A small count on an item's icon shows what its panel holds: Find's results, your markers in this dimension, or the shown world's warnings (in amber). A spinner shows there while a search, locate or count is running, and the panel itself shows a thin progress bar with what's happening.

Each panel is divided into sections. Click a section's title to fold it away. A folded section still sums up what's in it, such as **2 on**, **2 on · Zoom to 1:4** or **3 warnings**, so folding never hides a warning. The viewer remembers which sections you folded.

## Layers

**Layers** chooses what the map draws, in six groups. **Structures** is open; the others start folded, each summing up what's on in it. Hover a row's **i** for what it shows. A layer that can't show here says why in its row, such as **Overworld only** or **Open a Minecraft world**.

- **Structures:** a row for each family of structures, with a checkbox, its icon and how many start in view. Families with more than one kind, such as villages, open to choose among them (**2 of 5 kinds**). The first few families show, with any you've chosen; **Show all** lists the rest, and **Filter structures** finds one. **Clear** shows none. Hover a marker on the map to see what it is.
  - **Check with terrain** (on unless you turn it off) checks the ground at each structure, as the game does, so the markers show only structures that really generate. Up close, it also draws the outlines of villages, other structures built from pieces, and mineshafts. **Find** uses the same setting, and a seed search starts from it.
- **Biomes:** **+ Highlight a biome** keeps the biomes you pick bright and dims the rest. **Show tied cells** marks the rare places where two biomes fit exactly as well, so the game's choice can't be predicted. The height the biomes are drawn at is the map's [height slider](#moving-around).
- **Terrain and caves:** **Relief shading**, which shades the map by terrain height; **Ore veins** (copper orange, iron blue), **Noise caves** (darkened), and **Carved caves and ravines** (caves yellow, ravines magenta), all at the slider's height; and **Biomes at the surface**, which draws each column's biome at its own ground level instead. In the End, biomes are always drawn at the surface and the switch isn't there: its biomes are the same at every height, and only the ground's height shows the void between the islands.
- **Features and loot:** **Dungeons**, **Amethyst geodes**, **Desert wells**, **Fossils** and **Lava lakes**, as diamonds: filled when certain, outlined when only likely. An [icon set](icon-sets.md) can give them pictures instead. Then chests and other containers: see [loot](#loot).
- **Flowers:** **Bone meal flowers** shows which flower bone meal grows on grass at each block. See [flower farms](flower-farms.md#in-the-viewer).
- **Overlays:** **World spawn**, **Slime chunks**, and **Done** (see [your places](#your-places)). With a Minecraft world open, **Generated chunks** shows the chunks your world has already generated: magenta, fainter where only partly generated, and amber where an older game version generated them; the legend keys the first two. **By time played** shades them by how long players spent nearby instead.

**Biomes at the surface** and **Relief shading** need every column's terrain height, so they're slow, and slower the further out you zoom: a screen takes a few seconds at 1:4, and up to a minute or so from 1:32 out. The quicker biomes at the slider's height show until they're ready.

### Zoom limits

Some layers take a lot of work, so they're drawn only when you zoom in close enough:

| Layer                                                       | Drawn at       |
| ----------------------------------------------------------- | -------------- |
| Features (dungeons, geodes, wells, …)                       | 1:2 or closer  |
| Loot containers                                             | 1:2 or closer  |
| Ore veins, noise caves, carver caves                        | 1:4 or closer  |
| Outlines of villages and other structures built from pieces | 1:4 or closer  |
| Slime chunks, a world's generated chunks                    | 1:16 or closer |

When you zoom out past a layer's limit, a tag beside its switch says how far to zoom in, such as **Zoom to 1:4**, and its section sums it up as **paused**. The layer stays on, and draws again when you zoom back in.

Features and loot containers you've already found stay visible one step further out, at 1:4. The area that was searched is outlined, and the rest of the map is hatched. So an empty outlined patch has none, and a hatched patch just hasn't been looked at.

Seed 8675309 in 26.3 at 1:4, after finding dungeons at 1:2:

![The viewer at 1:4 with Dungeons paused: the dungeons found closer in are drawn inside an outlined area, the rest of the map is hatched, and in Layers › Features and loot, Dungeons is tagged Zoom to 1:2](images/viewer-zoom.png)

Zooming reuses work already done. Zoom in from 1:2 to 1:1 and the features are all there at once. Zoom out over tiles already drawn and they're reused, not worked out again.

Seed 8675309 in 26.3 at 1:1, centered on a plains village at -320, -320, with **Biomes at the surface** and **Relief shading** on and the village's outline drawn:

![A close-up at 1:1: shaded terrain, a river, and a plains village's outline, with Layers › Terrain and caves open showing Relief shading and Biomes at the surface on](images/viewer-relief.png)

Seed 8675309 in 26.3, the Nether at 1:4 centered on 0, 0, with fortresses and bastions marked:

![The Nether's biomes at 1:4, with fortress and bastion markers, and Layers › Overlays saying World spawn and Slime chunks are Overworld only](images/viewer-nether.png)

## Locating

Open **Find** and choose **Nearest**. Under **Nearest**, choose what to find: a structure (a whole family, such as every kind of village), a feature, a biome, or, with an item to ring in Layers, the containers holding it. **From** is the view's center; **Pick…** and a click on the map finds from that block instead. Then **Find nearest**. While it runs, **Stop** gives up.

The answer is a numbered list, nearest first, each **Certain** or **Likely**, with matching numbered pins on the map: a solid outline for certain, dashed for likely. Click a row to go there; it and its pin turn amber. Likely ones nearer than the nearest certain one come first, since one of them may be the game's answer. The game's `/locate` doesn't always give the nearest structure; when it doesn't, a card under the list says where `/locate` goes ([why](answers.md#search-order-and-the-nearest)). **Clear** removes the list and its pins.

The right-click menu's **Find nearest from here…**, or F over the map, opens the [command bar](#the-command-bar) finding from that block instead; type what to find and press Enter.

Seed 12345 in 26.3 at 1:8, centered on 0, 0, after **Find nearest** with **Village** chosen:

![Find's Nearest with Village chosen, one certain village listed at x -144 z -832, and a card saying Minecraft's /locate from here answers x 160 z 880 instead; on the map, a numbered pin at the nearest and an unnumbered one where /locate goes](images/viewer-nearest.png)

## Counting an area

**Area** counts what's in the part of the map you see, or in a rectangle you drag with Shift held: each biome's share, the structures by type, and the patches of a biome, such as every mushroom island with its size. It can count the pinned seeds or a search's results side by side, and copy the `spyglass stats` command that gives the same numbers. See [What's in an area](area-statistics.md).

## Loot

**Layers › Features and loot** shows what's in chests, at 1:2 or closer:

- **Containers** marks every chest, barrel and other container that structures and dungeons generate with loot.
- **Ring those holding** takes an item, such as `minecraft:diamond`, and rings the containers holding it in gold: a full ring where one certainly does, a thin ring where it might.

Click a container to see its contents slot by slot, as the seed generates them. With an item chosen, **Find › Nearest** and the command bar can also find the nearest container holding it. Containers fill in slowly, since spyglass generates each chunk's contents as the game does.

Seed 12345 in 26.3 at 1:1, centered on 0, 200, with every container marked and those holding a diamond ringed. A mineshaft's chest minecart at -158 44 372 is open:

![Loot containers marked across a biome map, gold rings around those holding a diamond, and a chest minecart's contents listed slot by slot, with one diamond among torches, rails and bread](images/viewer-loot.png)

## Map icons

Structures are drawn from an icon set: **Pixel**, pixel art in each structure's own material, unless you choose another in **Settings › Appearance**. **Classic** is the colored badges of earlier versions, and you can [make your own](icon-sets.md). Whatever the set, a likely structure is muted inside a dashed ring, one your world has generated has a blue corner, and a done one is faded. Zoomed out past 1:64, structures become dots in their set's color.

**Icon size on the map**, also in **Settings › Appearance**, makes icons one size larger. Lists, the legend and hover cards use the same icons.

## Your places

**Places** keeps what you mark in the seed or Minecraft world shown, in the dimension you're viewing.

- **Pin:** at the top of the panel, **Pin** keeps the world in the world switcher, under the name you type, or "Seed 12345" (or a Minecraft world's folder name) if you leave it blank. Once it's pinned, click its name to change it. **Unpin** moves it back to recent and keeps its markers. **Forget…** removes it with its markers and done places, after asking. Every seed and world you open is remembered in the switcher's recent list, with its markers and where you left the map, until you remove it there.
- **Markers:** press M with the pointer over the map, right-click the map and choose **Add a marker**, or press **+ Marker** in the panel's header to add one at the map's center. Its editor opens beside it: a name, a color (hover a swatch for its name), **Delete**, **Copy /tp** (the `/tp` command to go there) and **Done**. Esc, Enter in the name, or a click elsewhere on the map closes it too. Click a marker on the map, or its row in **Places**, to edit it again.
- **Portals:** right-click the map and choose **Add a Nether portal** to mark a Nether portal, with its lowest block at the map's height; or switch a marker's editor from **Pin** to **Nether portal**. Set its height, direction and size in the editor. **Places › Portals** says whether each one links: **Links** (every trip lands at the same portal), **New portal** (the game would build one), **Depends** (where you stand in it decides; hover for which) or **Too low** (no one can stand in it). In the other dimension, the viewer draws where the portal leads and which portal it lands at. **Show its link area**, in the editor or the right-click menu, shows where a portal on the other side would link to it. See [Nether portals](portals.md).
- **Done:** right-click a structure, a locate pin or a search result and choose **Mark done** (or press D with the pointer on it), for places you've visited or looted, or switch on **Done** in a marker's editor. Done things are drawn dimmed, and listed under **Done**; the × on a row marks it not done. To hide them on the map, turn off **Done** in Layers › Overlays. A structure stays done when you switch game versions.

Deleting a marker, marking a place not done, unpinning and removing a world from recent each say so in a message with **Undo**, which puts back exactly what went.

The viewer keeps markers, done places and worlds in `spyglass-data.json`, next to its settings:

| System  | Folder                                    |
| ------- | ----------------------------------------- |
| Windows | `%APPDATA%\spyglass\data\`                |
| macOS   | `~/Library/Application Support/spyglass/` |
| Linux   | `~/.local/share/spyglass/`                |

**Settings › Your markers and seeds** shows the file's location. **Export all…** and **Export this world…** save them to a file, and **Import…** adds a file exported from another copy of spyglass. The format is [documented](https://github.com/farrcraft/spyglass/blob/main/docs/specs/user-data.md), so scripts can read it too.

Seed 12345 in 26.3 at 1:4, with villages, pillager outposts and swamp huts marked, pinned as "Survival seed", with two markers (Base at 528, 268 and Trading hall at -32, -772), a portal marker (Base portal at 440 68 180) and the village at -144, -832 marked done. Base's row was clicked, which centered the map on it and opened its editor:

![Places with the pinned Survival seed, its markers Base and Trading hall, Base portal under Portals saying New portal, and a done village; on the map, Base's editor beside its pin with its name, eight colors, Pin or Nether portal, Done, Delete, Copy /tp and Done](images/viewer-markers.png)

## Your worlds

When a Minecraft world is open, **World** shows [what spyglass read from it](your-worlds.md#what-spyglass-read), the summary first:

- The world's name, its launcher, version and seed, then which dimension the map shows and where. **Go to player** moves the map to where the player was standing, which the map marks **You were here**.
- **How spyglass answers here**: each dimension, how many chunks it has generated, and whether spyglass's answers there are **Exact**, **May differ** or **Not answered**. Hover over the word to see why. Click a dimension to show the middle of its generated chunks.
- The notes: each warning about the world as a short sentence, those that stop spyglass answering first.
- **From the world**: the seed, with **Copy**, the player and the spawn, each with **Go**, and whether structures generate.
- Folded at the end: **Data packs**, with what spyglass did with each and what it changes, and **Where each answer comes from**, with the file and field behind each value, what each dimension's region files hold, and what the map has taken from the world so far (chunks read, structures found in the world, and containers that are unopened, opened or gone).

**Close world**, in the panel's header, shows the world's seed alone, without what the world itself holds; **Undo** in the message that follows opens the world again. With no Minecraft world open, **World** says what it would show and has **Open a world…**, which opens the world switcher.

When spyglass has warnings about the world shown, the top bar says how many beside the world switcher; click it to open **World**. If spyglass can't show a world at all, for example because it can't apply one of its data packs yet, a message says so and **World** opens anyway, so you can see why; **Close** there goes back to what's on the map.

## Sharing and exporting

**Share**, in the top bar:

- **Copy view link** copies a line such as `spyglass:1;s=12345;v=26.3;d=overworld;c=0,0;sc=4;y=64;l=spawn,confirm`. Paste it onto the map, in this spyglass or another, to open the same view. It holds the seed, version, dimension, position, scale and height, the structures, features and flower shown, the highlighted biomes, and which of the map layers are on. It doesn't hold your markers, generated chunks, loot or done things.
- **Save as image…** saves the view as a PNG. Your markers in view are drawn as pins, unless you untick **Include markers**.
- **Copy as a spyglass command** copies the [`spyglass render`](maps.md) command that draws the same image.

## Searching

**Find** has three views, chosen at its top: **Nearest** finds the nearest of something ([locating](#locating)), and **In this seed** and **Seeds** search with a query.

### Seeds

**Seeds** finds the seeds that best fit a query, written in the [search language](seed-search.md):

1. Type the query. The line under it says how many lines it requires and prefers, or what's wrong.
2. The options are one line under the query ("Keep the best 20 · stop after 60 s · all seeds · terrain checked"). **Edit** opens them: how many seeds to keep, when to stop (after a time, a number of seeds, or both), **Skip the first** seeds, **Only seeds from** one to another, **Check with terrain** (which starts as the map has it in Layers, and can be changed for seed searches only), and **Certain only**. **Done** folds them again.
3. Press **Search seeds**. A bar shows how far the search is toward its limit, with the seeds looked at, how many a second, and how many fit, and the best seeds are listed as they're found. **Stop** ends the search early; the best seeds found are then checked in full, and a second **Stop** skips that.

When it ends, a line says what it did ("Looked at 165,648 seeds in 40 s · 1,328 fit · stopped by you"). **Continue** looks at the seeds after those, and **Search again** runs it again. Each seed is listed with its rank and its score, with a bar against the best. A dash for the score is a seed that meets every `require` line and no `prefer` line; a query with no `prefer` lines lists seeds without scores.

Click a seed to open it; then the arrow keys, or N and P, step through the list. The map opens in its first constraint's dimension, centered on that constraint's place, with everything the query matched ringed. A card on the map shows each constraint as **Certain**, **Likely** (met if the uncertain candidates generate) or **No**. **Copy seed** copies the seed, and **Pin** keeps it in the world switcher's pinned seeds, named for the query's first comment (a line starting with `#` and a space), which you can change in Places. The card gives the seed's rank ("#2 of 20"); **Previous** and **Next**, or P and N on the map, open the seeds beside it, and **×** closes the card and its rings.

Seed -5376172055517352960 in 26.3, the best of 200,000 seeds (stopping after 200000 seeds, **Check with terrain** off) for the query shown: two swamp huts within 600 blocks of spawn, and a cherry grove within 500 preferred:

![Find's Seeds with the query, its options on one line, what the search did, and the best seeds with score bars; the best one opened at 1:4, with the swamp huts in range and the cherry grove ringed and the hit card showing Likely and Certain, with Pin](images/viewer-search.png)

### In this seed

**In this seed** finds [places in the seed you're viewing](search-in-seed.md), starting from the middle of the view. Pick a query from **Examples**, or write your own, and press **Find**. Its options line has **Edit** for how many places to find and **Certain only**; it checks with terrain as the map does. A bar shows the places checked while it runs, with **Stop**, and a line says what it did when it ends. The examples are double witch huts, quad witch huts (four that one AFK spot reaches, which most seeds don't have), a monument in deep ocean, a pillager outpost on flat ground, mushroom fields, a dungeon near the surface of a mushroom island, ice spikes, a pale garden, a cherry grove by the sea, and a village by the sea or by a cherry grove or flower forest.

Each place is listed with how far it is from where the find started and, if the query has `prefer` lines, its score: a dash meets every `require` line and no `prefer` line. The nearest match opens on the map. **Previous** and **Next**, P and N on the map, or the arrow keys once you've clicked a place, step through the rest. The hit card's **Pin** keeps the seed, as for Seeds.

Seed 12345 in 26.3 at 1:4, after **Find** from 0, 0 in **In this seed** with the **Cherry grove by the sea** example and **Check with terrain** on:

![In this seed: the example's query, six places found nearest first with how far each is, and the nearest on the map, with the plains, cherry grove and ocean its constraints matched ringed](images/viewer-find.png)

The map is drawn in the background on all but one of your processor's cores, so the viewer stays responsive while tiles fill in.
