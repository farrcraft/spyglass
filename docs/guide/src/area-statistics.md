# What's in an area

How much of an area is each biome, how many villages are in it, and how big is that mushroom island? `spyglass stats` counts everything in an area at once, for one seed or side by side for many. The viewer's **Area** panel does the same for what's on the map.

## One seed

Give the area as two corners, or as a center and a radius:

```sh
spyglass stats --seed 12345 --min -1000,-1000 --max 1000,1000
spyglass stats --seed 12345 --centre 0,0 --radius 1500
```

The answer lists each biome's share of the area, then each structure with how many start there and where. A structure counts when the position `/locate` would report for it is in the area.

spyglass doesn't look at every block. It looks up the biome on a grid of points `--step` blocks apart, 16 by default, and counts the points. A biome smaller than the step can fall between points, so use a smaller step to catch small biomes, at the cost of more points. A large area gets a coarser step automatically, so the same command always gives the same numbers, and the answer says which step it used.

Biomes are counted at y 64, as the map draws them by default. `--y` picks another height, and `--surface` counts the biome at the ground of each point, as the map's surface biomes do. The surface is slower, because each point needs its column's height, so it allows fewer points.

### What else to count

- `--structures` counts only some structures: ids or tags, separated by commas, such as `--structures '#minecraft:village,minecraft:pillager_outpost'`. Put a tag in quotes, since `#` starts a comment in most shells.
- `--confirm` works out each structure start with the seed's terrain, as the game does, so fewer are only candidates.
- `--features` counts features too, such as `--features minecraft:monster_room` for dungeons. This places every chunk a dungeon could be in, which takes a while for a large area.
- `--slime` counts slime chunks, in the Overworld.
- `--patches` finds each patch of a biome: `--patches minecraft:mushroom_fields` lists every mushroom island in the area with its size and its center, largest first. A patch that reaches the area's edge may go on outside it, and the answer says so.

```sh
spyglass stats --seed 12345 --centre 0,0 --radius 3000 --patches minecraft:mushroom_fields --slime
```

### Tied biomes

At a few points, about 1 in 1,200 in 26.3, two biomes are equally close to the climate there, and which one the game uses depends on what it looked up before ([certain and candidate](answers.md#certain-and-candidate)). spyglass counts such a point for the biome the map draws, and says how many of each biome's points are tied: in the text answer as "certain" and "possible" counts, and in the viewer as a **Likely** mark beside the share.

## Many seeds

Give `--seed` more than once, or a file of seeds with `--seeds`, one per line. Each seed gets a line: its three largest biomes, its structures, and its largest patch of each `--patches` biome.

```sh
spyglass stats --seed 1 --seed 2 --seed 3 --min -1000,-1000 --max 1000,1000 --patches minecraft:mushroom_fields
```

To compare the best seeds of a search, have the search print just its seeds:

```sh
spyglass search -q 'require biome minecraft:mushroom_fields within 1000 of spawn' --count 100000 --seeds-only > best.txt
spyglass stats --seeds best.txt --centre 0,0 --radius 1000 --patches minecraft:mushroom_fields --csv > best.csv
```

Seeds are counted on every core at once: 100 seeds over 2,000 × 2,000 blocks take about a second and a half.

## For spreadsheets and scripts

- `--csv` prints a row per seed, with a column for each biome (how many points), each structure (how many starts) and each `--patches` biome (how many patches, and the largest one's points). Divide a biome's column by `samples` for its share.
- `--csv --csv-positions` prints a row per structure start instead: the seed, the structure, x, z, and whether it's certain.
- `--json` gives everything, including each patch's bounds and each start's chunk ([the format](https://github.com/farrcraft/spyglass/blob/main/docs/specs/cli-json.md#stats)).

## In the viewer

The **Area** panel counts at the height the map draws.

- **Count in**: **Visible map** counts the part of the map you see. **Rectangle** counts one you draw: hold Shift and drag across the map, with any panel open, and Area opens to count it. The panel shows its corners and size, and you can switch back and forth without losing it. The rectangle stays on the map while you use the other panels.
- **For**: **This seed**, **Pinned** (the seeds pinned in **Places**) or **Results** (a seed search's). For many seeds, the panel lists a row for each: click a seed to open it.
- **What to count**: **Biomes**, **Structures on the map** (the ones turned on in **Layers**), **Features on the map** when the map shows some (slow: each chunk they could be in is placed), **Slime chunks** in the Overworld, and **Largest patches of** the biomes you add with **+ Biome**. Type a name, an id or a `#tag` to narrow its list; Enter takes the first, or what you typed. Adding a biome ticks **Largest patches of**.
- **Detail**: how far apart the points counted are. **Automatic** chooses as `spyglass stats` does: every 16 blocks, coarser for a large area. Finer is slower.

Press **Count**. A large area takes a while: **Stop** under it ends the count. For the seed shown, the panel lists the biomes as bars in their map colors, the largest ten first (**Show all** lists the rest), then the structures with their counts and how many are certain, and each patch: click a structure to go to its first start, or a patch to go to its center. **Command**, in the panel's header, copies the `spyglass stats` command that gives the same numbers, which can also print the CSV.

Seed 12345 in 26.3 at 1:4, centered on 528, 268, with villages, pillager outposts and swamp huts on the map: a rectangle from -784, -712 to 1324, 1336 drawn with Shift held, then counted with **Slime chunks** on and **Detail** Automatic:

![Area counting a rectangle drawn on the map: Count in Rectangle with its corners and size, For This seed, What to count with Biomes, Structures on the map and Slime chunks on, and the biomes as bars in their map colors, Forest first at 10.9%](images/viewer-area.png)
