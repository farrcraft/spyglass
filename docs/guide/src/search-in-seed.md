# Searching within a seed

`spyglass find` searches one seed, or one of your worlds with `--world`, for places that fit a query, and lists them nearest first. The viewer's **Find** panel does the same in **In this seed**, with examples to start from. Its query box completes as you type, as in [Seeds](seed-search.md#queries).

The query's first line starts with `find` and names what to look for. The lines after it are [constraints](seed-search.md#queries), checked around each place found. In them, `here` means the place being checked:

```sh
spyglass find --seed 12345 -q 'find minecraft:pillager_outpost within 4096
require flat 4 within 48 of here step 4'
spyglass find --world "My World" --from player -q 'find biome minecraft:mushroom_fields within 4096 step 32'
```

The first finds pillager outposts within 4,096 blocks that have flat ground around them. The second finds mushroom fields near your player, checking every 32 blocks.

Features take `in biome B` after the place, to find only those in a biome, and `at y A to B` to find only those at those heights. This finds dungeons near the surface of mushroom islands, where hostile mobs don't spawn, within 2,047 blocks of a spot on seed 1:

```sh
spyglass find --seed 1 --from -640,1824 -q 'find feature minecraft:monster_room within 2047 in biome minecraft:mushroom_fields at y 50 to 100'
```

Each feature found is listed with its height (a dungeon's is its spawner's). A feature is in a biome when its own block is, so a deep dungeon under an island can be in a cave biome instead. Without `in biome`, a feature search reaches at most 511 blocks, since every chunk in it is generated. With it, only the chunks where the biome is are generated, so it can reach 2,047.

## What to find

| After `find`             | Each place is                                        |
| ------------------------ | ---------------------------------------------------- |
| a structure id or `#tag` | a structure                                          |
| `feature F`              | a feature, such as a dungeon, `at y A to B` if given |
| `loot I`                 | a container holding an item, or an item in a `#tag`  |
| `biome B`                | a spot in the biome, checked on a grid               |
| `point`                  | every spot on a grid, judged by what's around it     |

`within R` on the `find` line searches around `--from` (`0,0` by default), and `step` sets how far apart the grid's spots are.

Groups (`require any of {`) and lists (`a | b`) work here as in [seed searches](seed-search.md#queries), and the `find` line's target can be a list too: `find minecraft:swamp_hut | minecraft:igloo within 2000`. Biome tags such as `#minecraft:is_ocean`, and the terrain conditions `height A to B` and `flat D`, work here as in [seed searches](seed-search.md). Terrain conditions look at the ground as the game first shapes it, before structures and features change it.

## Options

Matches are listed nearest first, up to `--top` (20 by default). `--confirm`, `--certain`, `--threads`, `--time` and `--json` work as for [`search`](seed-search.md#options), and the seed, world, pack and bundle options as for [`locate`](command.md#locate). With `--from player`, your player's position is converted into the dimension of what you're finding.
