# Seed search

Status: stable. Implemented in `spyglass-search` and `spyglass`, and checked by tests (these are spyglass's semantics, not the game's). Covers the query language, how each constraint is evaluated and scored, seed sources and their order, searching within one seed with `find` queries ([below](#searching-within-a-seed), [ADR 0047](../adr/0047-search-within-a-seed.md)), and what makes results deterministic. The language is [ADR 0020](../adr/0020-search-query-language.md), with dimensions from [ADR 0024](../adr/0024-dimensions-in-the-search-language.md) and [ADR 0025](../adr/0025-inferring-dimensions-in-search-queries.md) ([below](#dimensions)) features from [ADR 0057](../adr/0057-features-in-the-search-language.md) and loot from [ADR 0065](../adr/0065-loot-in-the-search-language.md); the engine is [ADR 0021](../adr/0021-search-engine.md).

A query describes a world as a list of constraints. A **required** constraint must be met for a seed to be reported; a **preferred** one adds to the seed's score. A search evaluates seeds from a source in a fixed order and keeps the best ones.

These are spyglass's own semantics, not the game's: the game has no seed search. They're built on answers that are the game's: structure starts and their certainty ([structure-placement.md](structure-placement.md)), `/locate` positions ([locate.md](locate.md)), features and their certainty ([features.md](features.md)), loot containers and their contents ([locate.md](locate.md#loot)), biomes and ties ([biome-lookup.md](biome-lookup.md)), the spawn origin ([spawn.md](spawn.md)) and slime chunks.

## The language

UTF-8 text, one constraint per line, after an optional `find` line ([below](#searching-within-a-seed)), and any-of groups of constraints over several lines ([below](#any-of-groups)). Blank lines are ignored.

### Tokens

- Tokens are separated by spaces or tabs.
- A **comment** runs from a `#` to the end of the line when the `#` is followed by a space, a tab or the end of the line, or, outside a group, is the first non-blank character of the line. Otherwise `#` begins a tag. Inside a group a member may start with a tag (`#minecraft:village within 300 of spawn`), so a comment there needs the space: `# like this`.
- **Keywords** are lowercase: `require`, `prefer`, `weight`, `no`, `cluster`, `within`, `of`, `each`, `other`, `one`, `spot`, `in`, `to`, `spawn`, `slime`, `biome`, `feature`, `loot`, `with`, `covers`, `at`, `y`, `step`, `height`, `flat`, `find`, `here`, `apart`, `point`, `any`, and the dimensions `overworld`, `nether` and `end`. A keyword is never read as an id; write such an id with its namespace (`minecraft:spawn`).
- An **integer** is decimal digits, with a leading `-` where a signed value is allowed (coordinates and `y`).
- A **point** is `X,Z`: two integers and a comma, no spaces.
- A **percentage** is an integer followed by `%`.
- An **id** is a resource location, `namespace:path` or just `path` (namespace `minecraft`). A **structure** is an id or a `#`-prefixed tag, as `/locate structure` takes them. A **biome** is an id or a `#`-prefixed biome tag, as `/locate biome` takes them. A **feature** is an id: a placed feature, or a configured feature naming every placed feature of it, as `spyglass locate feature` takes them ([locate.md](locate.md#features)). An **item** is an item id or a `#`-prefixed item tag, with an optional enchantment id it must have (on it, or stored in a book) and least level, as `spyglass loot find` takes them ([locate.md](locate.md#loot)).
- A **list** is two or more structures, or two or more biomes, separated by `|` tokens, with spaces around each: `minecraft:jungle | minecraft:bamboo_jungle` ([ADR 0082](../adr/0082-groups-lists-and-nested-anchors-in-queries.md)). Wherever the grammar has `STRUCTURE` or `BIOME`, a list may stand. A name may not be listed twice: `minecraft:igloo | igloo` is an error at the second.

### Grammar

```text
query       = [ find ] { statement }
find        = "find" target [ find-place ] [ sampling | [ in-biome ] [ heights ] ] [ "apart" INT ]
target      = STRUCTURE | "biome" BIOME | "feature" FEATURE | "loot" item | "point"
find-place  = "within" INT | place
statement   = "require" [ dimension ] constraint
            | "prefer" [ dimension ] constraint [ "weight" INT ]
            | "require" "any" "of" "{" NEWLINE member { member } "}"
            | "prefer" "any" "of" "{" NEWLINE member { member } "}" [ "weight" INT ]
member      = [ dimension ] constraint NEWLINE
dimension   = "overworld" | "nether" | "end"

constraint  = [ count ] STRUCTURE region
            | [ count ] "feature" FEATURE place [ in-biome ] [ heights ]
            | "cluster" INT STRUCTURE "within" INT "of" "each" "other" place
            | "cluster" INT STRUCTURE "within" INT "of" "one" "spot" place
            | "cluster" INT "feature" FEATURE "within" INT "of" "each" "other" place [ in-biome ] [ heights ]
            | [ count ] "loot" item place
            | [ count ] "slime" region
            | [ "no" ] "biome" BIOME place [ sampling ]
            | "biome" BIOME "covers" PERCENT place [ sampling ]
            | "spawn" point-place
            | "height" INT "to" INT place [ "step" INT ]
            | "flat" INT place [ "step" INT ]
            | "flower" BLOCK "field" INT [ "chance" PERCENT ] place [ heights ] [ "step" INT ]

count       = INT | "no"
item        = ITEM [ "with" ENCHANTMENT [ INT ] ]
region      = place | "within" INT "of" STRUCTURE region
place       = "within" INT "of" ( "spawn" | POINT | "here" ) | "in" POINT "to" POINT
point-place = "within" INT "of" ( POINT | "here" ) | "in" POINT "to" POINT
sampling    = [ "at" "y" INT ] [ "step" INT ]
heights     = "at" "y" INT [ "to" INT ]
in-biome    = "in" "biome" BIOME
```

`STRUCTURE` and `BIOME` are each a single name or a [list](#tokens). A missing count means 1. Structure anchors (`within R of STRUCTURE region`) are allowed only in structure and slime counts, and chain at most three deep: an anchor's region may be another anchor, and the innermost ends in a place ([ADR 0082](../adr/0082-groups-lists-and-nested-anchors-in-queries.md)). A query has at most one `find` line, before every constraint; `here` is allowed only after one, and never in the `find` line itself. Sampling in a `find` line is for biome and point targets only, and a biome and heights for feature targets only. A group's `{` ends its line and its `}` starts one, followed only by a preferred group's `weight`; its members have no `require`, `prefer` or `weight` of their own, and groups don't nest.

### Limits

- Coordinates and cluster distances: magnitude at most 30,000,000 (the world border).
- Places: a box at most 65,536 blocks on a side, a radius at most 32,767 (so a disc's bounding box fits the same limit), including the radius around each structure anchor. Every count a query asks for is then over a bounded area.
- Counts: 1 to 10,000. Cluster sizes: 2 to 64. A group's members: 2 to 16. A spot's radius: 1 to 256 ([ADR 0080](../adr/0080-structures-in-range-of-one-spot.md)). Weights: 1 to 1,000. Percentages: 1 to 100. `step`: 1 to 4,096.
- `y`: within the dimension's build height (−64 to 319 in the 26.3 Overworld), at both ends of a feature's heights.
- A biome constraint's grid, and a `find` line's biome or point grid, counted over its place's bounding box, has at most 1,048,576 points.
- Flower fields: a size of 1 to 16,777,216 blocks, and at most 1,048,576 samples: the grid's points over its place's bounding box, times the heights it tries.
- Terrain conditions: heights at most 4,096 in magnitude, `flat` 0 to 4,096, and a grid of at most 16,384 points (a column's height costs far more than its biome).
- Features: a feature count's, a feature cluster's and a `find` line's feature place is at most 1,024 blocks on a side (a radius at most 511), or 4,096 (a radius at most 2,047) with `in biome`. Placing features takes tens of milliseconds a chunk ([features.md](features.md#ruling-out)), so 4,096 chunks already take minutes. In a biome only the chunks that may hold a feature in it are placed ([below](#feature-cost)). A biome the feature's dimension can't have (none of the biomes it names) is an error.
- Loot: a loot count's and a `find` line's loot place is at most 2,048 blocks on a side (a radius at most 1,023). An item a dungeon can hold places every chunk, at about 15 ms a chunk on 16 threads, so a disc of radius 1,000 (about 12,300 chunks) takes minutes ([ADR 0065](../adr/0065-loot-in-the-search-language.md)). Enchantment levels: 1 to 255.
- `apart`: as a distance, at most 30,000,000.
- A query has at least one constraint, or a `find` line.

Anything else is an error naming the line and column.

### Canonical form

Every query has a canonical text, which parses back to the same query: the `find` line first (`within R` without `of` when it's around the origin, `apart` only when it isn't the target's default), then one constraint per line in the original order, a group as `require any of {` or `prefer any of {`, its members each on a line indented by two spaces, and `}` (followed by `weight N` when N isn't 1), single spaces, no comments, ids with their namespace, a list's names in the order written with `|` between them (a space either side), the count only when it isn't 1, `at y` and `step` only when they aren't the defaults, a feature's `in biome` after its place and before its heights, its heights lower first with `to B` only when B isn't A, `weight` only when it isn't 1, the dimension only when it isn't the [inferred](#dimensions) one, and a newline after each line. Front ends show this text where they echo a query (`--json`, the viewer's results).

### Example

```text
# A witch-hut farm near spawn, with a village not far off.
require 2 minecraft:swamp_hut within 600 of spawn
require cluster 2 minecraft:swamp_hut within 200 of each other within 600 of spawn
require no minecraft:pillager_outpost within 300 of spawn
prefer 3 #minecraft:village within 400 of spawn weight 2
prefer biome minecraft:cherry_grove within 500 of spawn
prefer biome minecraft:jungle covers 25% within 1000 of 0,0 step 32
prefer 6 slime within 64 of spawn
prefer #minecraft:village within 300 of minecraft:ancient_city within 3000 of spawn
prefer spawn within 200 of 0,0
prefer biome minecraft:plains within 0 of spawn
```

The last line asks for the spawn to be in plains: a disc of radius 0 holds only its centre.

Features are counted as structures are ([below](#outcomes), [ADR 0057](../adr/0057-features-in-the-search-language.md)):

```text
# Two dungeons whose spawners are at most 16 blocks apart, near the spawn.
require cluster 2 feature minecraft:monster_room within 16 of each other within 96 of spawn
prefer 3 feature minecraft:monster_room within 96 of spawn
```

`at y A to B` counts only the features whose position's y is from A to B, both included, whichever way round they're written; `at y A` alone is A to A. A dungeon's y is its spawner's:

```text
# A dungeon near the surface of a mushroom island.
find feature minecraft:monster_room within 511 at y 50 to 100
require biome minecraft:mushroom_fields within 0 of here
```

Heights don't make placing cheaper: every chunk the place touches is still placed, and the features outside the heights are then left out.

`in biome B` counts only the features whose block is in biome B, or in tag B: the biome the game's level gives the block (`Session::biome_at_block`, through the seed's zoom), which is the one mob spawning reads ([ADR 0079](../adr/0079-features-in-biomes.md)). Under an island a deep dungeon can be in a cave biome. A biome makes the place's limit larger, since chunks where no block can be in B aren't placed:

```text
# A dungeon near the surface of a mushroom island, in any seed.
require biome minecraft:mushroom_fields within 2000 of spawn
require feature minecraft:monster_room within 2000 of spawn in biome minecraft:mushroom_fields at y 50 to 100
```

The first line is cheap and rules out most seeds before the second places anything.

A flower field is a patch of blocks at one height where bone meal grows a chosen flower ([below](#flower-fields)):

```text
# A cornflower farm of 300 blocks near the spawn, at a height between 64 and 96.
require flower minecraft:cornflower field 300 within 1000 of spawn at y 64 to 96 step 8
prefer flower minecraft:red_tulip field 100 chance 25% within 500 of spawn
```

Loot counts containers that hold an item ([ADR 0065](../adr/0065-loot-in-the-search-language.md)):

```text
# An enchanted golden apple near the spawn, and a mending book if there's one.
require loot minecraft:enchanted_golden_apple within 1000 of spawn
prefer loot minecraft:enchanted_book with minecraft:mending within 500 of spawn
```

### Lists

A list names every structure, or every biome, that any of its names does, as one tag would: a structure count counts the starts of all of them together, so `require 2 minecraft:swamp_hut | minecraft:igloo within 300 of spawn` holds with one hut and one igloo. A list is resolved once, as the union of its names' structures or biomes (`StructureQuery::with`), so a start or a biome cell is judged against the whole list, not against each name:

- A biome sample **certainly matches** a list when every candidate of its cell is one of the list's biomes, so a cell tied between two biomes of a list certainly matches it.
- A list's dimension is [inferred](#dimensions) as a tag's: the first dimension that places any of its names. A dimension written must place some of them.
- A spot's list, like a spot's tag, must name structures of one spawning-space type ([below](#spots)).

```text
# A jungle of either kind near the spawn, and a hut or an igloo near it.
require biome minecraft:jungle | minecraft:bamboo_jungle within 500 of spawn
prefer minecraft:swamp_hut | minecraft:igloo within 300 of spawn
```

### Any-of groups

A group holds when any of its members does ([ADR 0082](../adr/0082-groups-lists-and-nested-anchors-in-queries.md)):

```text
# A village or an outpost near the spawn, and one of two kinds of flower biome if there's one.
require any of {
  #minecraft:village within 300 of spawn
  minecraft:pillager_outpost within 300 of spawn
}
prefer any of {
  biome minecraft:cherry_grove within 500 of spawn
  biome minecraft:flower_forest within 500 of spawn
} weight 3
```

A group is a statement, as a line is: a required group is one required constraint, and a preferred group adds its weight times its satisfaction. Its members are judged as constraints on their own ([Outcomes](#outcomes)), each in its own dimension, but add nothing themselves:

- **Outcome**: its best member's. Met if any member is met, possibly met if none is met and one is possibly met, failed if every member failed.
- **Satisfaction**, in each case: the highest of its members' satisfactions in that case. The best case's and the worst case's may be different members'.

So a group is worth what its best member alone would be, and a second member that holds adds nothing: separate `prefer` lines are for wanting several things. Confirming narrows each member, so it narrows the highest of them too, and [confirmed mode](#confirmed-mode)'s rule holds for groups.

Between a list and a group: a list is one count over every name (`2 a | b` holds with one of each), a group a choice between whole constraints (`2 a` or `2 b`). For a count of one they agree.

## Dimensions

Every constraint is in one dimension: the Overworld, the Nether or the End of the Default preset. `Game::search_query` resolves a query across them; `SearchQuery::dimension` says which each constraint is in.

- **Inferred.** A structure or tag's dimension is the first of the Overworld, the Nether and the End that places any of its structures: some structure it names has biomes in that dimension's biome source ([structure-placement.md](structure-placement.md)). A biome's is the first whose source has it. A feature's is the first where spyglass places it (every target's is the Overworld's). Loot is the Overworld's: every dimension's containers choose from the same items, so the item doesn't say which is meant. A target that no dimension places is the Overworld's, and is never found there. Slime counts and `spawn` constraints are the Overworld's. Inference reads each dimension's data until one places the target, so a Nether target loads the Overworld's too.
- **Explicit.** A dimension written after `require` or `prefer` sets it, and must place some of the target, or it's an error ("minecraft:tower isn't placed in the Nether"). For loot, it must place loot containers: `nether` reaches bastions' and fortresses' chests. That's how the rest of a tag that spans dimensions is reached: the Overworld places some of `#minecraft:ruined_portal`, so it infers the Overworld, and `nether` picks the Nether's portal.
- **Terrain conditions** are the Overworld's unless a dimension is written, and are errors in a dimension with a ceiling (the Nether), whose surface heights are the ceiling's.
- **Overworld only.** Slime chunks and `spawn` constraints in another dimension are errors. Structures on concentric rings (strongholds) aren't placed anywhere else, so naming them in another dimension is the error above.

Points, boxes, `at y` and every position a constraint counts are in its dimension's coordinates. `at y` must be within that dimension's build height.

**Anchors in other dimensions** are converted into the constraint's dimension as the game scales a teleport (`DimensionType.getTeleportationScale`): each coordinate `v` becomes `floor(v · (from / to))` in `double`, where `from` and `to` are the two dimension types' `coordinate_scale` (1 for the Overworld and the End, 8 for the Nether, from the bundle), saturated to `i32` (`Game::convert`). Unlike a teleport, it isn't clamped to the world border, which matters only past 3,749,998 Nether blocks out. So:

- `spawn` in a Nether constraint is the Overworld spawn's position divided by 8, rounded down: the block its portal links to. Rounding down means a radius around it is measured from that one block, not from the eight Overworld blocks that map to it.
- A structure anchor is in the dimension of what it anchors (the constraint's, or the next anchor out's) if that dimension places some of its structures, and otherwise in the anchor's own inferred dimension. The innermost anchor's place is in that anchor's dimension's coordinates, with `spawn` converted there. Each anchor's starts are converted into the dimension of what it anchors. A start is never its own anchor; starts in different dimensions are different starts.
- The End isn't linked to the other dimensions by coordinates. An anchor in the End anchoring something in another dimension, or the other way round, and `spawn` in an End constraint, are errors.

For example:

```text
# A fortress at the spawn's portal, with a bastion near it.
require minecraft:fortress within 100 of spawn
prefer minecraft:bastion_remnant within 200 of minecraft:fortress within 1000 of spawn
# A fortress under a village: the village's position divided by 8.
prefer minecraft:fortress within 50 of #minecraft:village within 800 of spawn
```

The first two lines are in the Nether, which fortresses and bastions infer, and the bastion's anchor is the Nether's fortresses. In the third, the Nether places no villages, so its anchor is the Overworld's villages, converted.

**Canonical text** writes a constraint's dimension only when it isn't the inferred one, so `require nether minecraft:fortress …` prints as `require minecraft:fortress …`. Every query written before dimensions existed infers the Overworld throughout, so it keeps its meaning and canonical text.

**One world.** `World::search_query` resolves every constraint in the world's own dimension, without inference: a dimension written as another, slime chunks or `spawn` outside the Overworld, and a `spawn` anchor in a world other than the Overworld (which needs the Overworld's spawn) are errors. Such a query, and `Session::evaluate` and `World::search` on it, read that dimension only. `GameSession::evaluate` and `Game::search` judge any query, binding a dimension's session for a seed only when one of its constraints is checked.

## Positions and regions

Each feature is a point, in blocks, horizontal only:

- A **structure start**: its `/locate` position, the chunk's minimum block plus the set's locate offset.
- A **feature**: the position the game calls it with ([locate.md](locate.md#features)), which has a height too. It's in the chunk being decorated: every target spreads its tries over the chunk (`in_square`), and the desert well's offset moves only y.
- A **loot container**: its block, or a chest minecart's rail. A dungeon's or a ruined portal's chest can be beside the chunk whose decoration placed it, so a chunk is placed when it or one of its eight neighbours touches the place.
- A **slime chunk**: its centre, `(16x + 8, 16z + 8)`.
- The **spawn**: the spawn origin's climate position, or the origin chunk's centre when the dimension has no spawn targets (`SpawnOrigin::map_block`). The game's final spawn block is somewhere in the 11 × 11 chunks around the origin chunk ([spawn.md](spawn.md)).

**Distance** between points is `d = isqrt(dx² + dz²)`, the integer square root rounded down, with `dx` and `dz` computed in 64-bit integers. Features in a cluster are apart in three dimensions, `dx² + dy² + dz²`: two dungeons 10 blocks apart across but 70 down are no use to a farm. Everything else is horizontal, a feature in a place included: places have no height. A feature's heights and biome, if written, are checked apart from its place.

A **place** is a set of points:

- `within R of A`: the points with `dx² + dz² ≤ R²` from `A` (the spawn, or a point).
- `in X1,Z1 to X2,Z2`: the box between the two corners, both included, whichever way round they're written.

A feature is in a place when its point is. With a **structure anchor**, `within R of S P`, a feature is in the region when it's within R of some start of `S` in place `P`, other than the same start (same set and chunk) as the feature itself.

**Chained anchors**, `within R1 of S1 within R2 of S2 … P`, are judged from the innermost out: the starts of the innermost structure in `P` are its anchors, and each outer structure's anchors are its starts within that anchor's radius of one of the next anchor's, other than the same start. A feature is then in the region when it's within `R1` of one of `S1`'s anchors. A start is only kept from being its own anchor: in `#minecraft:village within 300 of minecraft:pillager_outpost within 500 of #minecraft:village …` the outpost's village may be the one counted. Each level's starts are looked up in the box its radius reaches around the next level's anchors, so every lookup stays bounded.

```text
# A village near an outpost near a witch hut near the spawn.
prefer #minecraft:village within 300 of minecraft:pillager_outpost within 500 of minecraft:swamp_hut within 2000 of spawn
```

## Outcomes

Some answers aren't known: candidate structure starts (most, unless [confirmed](#confirmed-mode)), tied biome cells, a platform-dependent spawn. So each constraint is evaluated twice, in two **cases**:

- **Best case**: everything uncertain goes the constraint's way.
- **Worst case**: everything uncertain goes against it.

Its **outcome** is **met** if it holds in the worst case, **possibly met** if it holds only in the best case, and **failed** if it fails in both.

What's certain:

- A structure start is certain when `StructureStart::certain` is true; otherwise it's a candidate. A pair of a start and a structure anchor is certain when both are; with a chain, an anchor counts in the worst case only when it is certain and near an anchor of the next level that counts in the worst case.
- A feature is certain when `FoundFeature::certain` is: it placed on spyglass's blocks, and nothing in its chunk spyglass can't know could change that, for the chunk decorated before its neighbours ([ADR 0056](../adr/0056-two-certainties-on-its-own-and-whatever-the-neighbours.md)). A likely candidate (one that placed on spyglass's blocks, but something could change it) is uncertain. An unlikely one (one that declined on spyglass's blocks) isn't counted in either case: nearly every try is one (1,531 of 1,541 dungeon answers in two of 26.3's golden squares), so counting them would make nearly every count possibly met, and every chunk would have to be placed ([features.md](features.md#ruling-out)). Confirming doesn't change features: they're always decided with the blocks.
- A feature **in a biome** is in it for certain when every candidate of its block's lookup is B or in tag B, and only possibly when some is. One only possibly in B is uncertain, as a likely candidate is, and one in neither case isn't counted.
- A loot container **certainly holds** an item when it and its contents are certain (`FoundContainer::contents_certain`: the container is certain, its seed is known and nothing could change its fill) and its contents hold the item. It **may hold** it when it isn't certain or its contents aren't, and its contents hold the item, or it has none (its seed isn't known) but a table that could hold it (`Session::containers_holding`). Containers of unlikely dungeons aren't counted, as unlikely features aren't.
- A biome sample **certainly matches** when every candidate of its cell (its biome, or all its tied biomes) is the target, or in the target tag, and **possibly matches** when any is. For a single biome, only an untied cell can certainly match.
- Terrain heights are certain.
- Slime chunks are always certain.
- If the spawn origin is platform-dependent, every constraint that uses the spawn (as an anchor, or `spawn` itself) is possibly met, and scores 0 in the worst case.

Evaluating counts in each case:

| Form                     | Best case counts                        | Worst case counts                                   |
| ------------------------ | --------------------------------------- | --------------------------------------------------- |
| `N S region` (at least)  | every start, certain or candidate       | certain starts                                      |
| `no S region`            | certain starts                          | every start                                         |
| `cluster N S …`          | groups among every start                | groups among certain starts                         |
| `cluster N S … one spot` | groups among every start, horizontally  | groups among certain starts of known heights, in 3D |
| `N feature F place`      | certain and likely features             | certain features                                    |
| `no feature F place`     | certain features                        | certain and likely features                         |
| `cluster N feature F …`  | groups among certain and likely         | groups among certain features                       |
| `N loot I place`         | containers that may or certainly hold I | containers that certainly hold I                    |
| `no loot I place`        | containers that certainly hold I        | containers that may or certainly hold I             |
| `N slime region`         | slime chunks (both cases the same)      | slime chunks                                        |
| `biome B place`          | possibly matching samples               | certainly matching samples                          |
| `no biome B place`       | certainly matching samples              | possibly matching samples                           |
| `biome B covers P% …`    | possibly matching samples               | certainly matching samples                          |
| `spawn place`            | the spawn                               | the spawn (none if platform-dep.)                   |
| `height A to B place`    | the heights (both cases the same)       | the heights                                         |
| `flat D place`           | the heights (both cases the same)       | the heights                                         |
| `flower F field N …`     | samples where some tied biome qualifies | samples where every tied biome does                 |

A constraint **holds** in a case when:

- **At least N**: the count is at least N.
- **`no`**: the count is 0.
- **Cluster**: there are N starts every two of which are at most D apart (by `d` above).
- **Spot**: there are N starts and a spot in the place within R of every block of each one's spawning space ([below](#spots)).
- **Biome presence**: at least one sample matches.
- **Coverage**: `100 × matching ≥ P × samples`.
- **Spawn**: the spawn is in the place.
- **Height**: every sample's height is in `A..=B`.
- **Flat**: the highest and lowest samples differ by at most D.
- **Flower field**: the largest field, at any height tried, has at least N blocks.

### Spots

`cluster N S within R of one spot place` asks for N starts that one AFK spot is in range of, the question a farm asks ([ADR 0080](../adr/0080-structures-in-range-of-one-spot.md)). Pairwise distance is the wrong one: four huts every two within 200 of each other can leave no spot in range of all four.

- A start's **spawning space** is the box its structure's `spawn_overrides.monster.bounding_box` names in the bundle. spyglass knows two: a swamp hut's piece (7 × 7 × 9 before turning, at its chunk's corner, turned by `setLargeFeatureSeed`), and an ocean monument's whole start (58 × 23 × 58 from 29 blocks before its chunk's corner, at y 39). Every structure `S` names must have one, and all must be of one type, or the query is an error.
- A spot is **in range** of a space when every block center in it is: `dx² + dy² + dz² ≤ R²` from the spot's block to the farthest block, in 64 bits. That's `R²` exactly, not `d ≤ R` by the rounded-down `d` above, since the game despawns mobs by squared distance. The spot is a block position in the place.
- A hut's height is settled by the ground under it, when its chunk is decorated ([structure-placement.md](structure-placement.md#swamp-hut-heights)). Without it, a group is judged **horizontally**, in x and z, and only in the best case: the worst case counts only spaces whose height is known, so a hut group is at best possibly met. [Confirmed](#confirmed-mode), each certain hut's height is settled as decorating its chunk settles it, unless something spyglass doesn't place could change a column it reads, and those huts are judged in three dimensions. A monument's height is fixed, so certain monuments are judged in three dimensions.
- The group is the largest with a spot, up to N, the first in the order starts are listed. Satisfaction is the group's share of N, as for clusters.
- The outcome lists the **spot** first, then the group's starts: the worst case's group when it's whole, otherwise the best case's. The spot is the one whose farthest block is closest; ties go to the least y, then z, then x. Without heights it has no y.

### Flower fields

`flower F field N [chance P%] place [at y A [to B]] [step S]` asks for at least N blocks at one height where bone meal on grass grows flower F, a block id, with at least P% chance (100, so certain, by default) ([flowers.md](flowers.md), [ADR 0075](../adr/0075-flower-answers-carry-exact-chances.md)). The heights are the flower's block, one above the grass: `A`, `A + 4`, `A + 8` and so on below `B`, then `B`; `y` 64 if `at y` isn't given.

- **Samples:** at each height, the place's grid of spacing `step` (default 4), as for biomes. A sample is the flower's chance at block `(x, y, z)` in the biome there (`Session::biome_at_block`, the zoomed biome), the flower's states summed. It **qualifies** in a biome when `100 × chance ≥ P`. In the best case it counts when some candidate of a tied cell qualifies, in the worst when every one does.
- **Fields:** qualifying samples at the same height, joined to their neighbours `step` apart along x or z. A field's size is its samples times `step²` blocks.
- **Answer:** the largest field of the case kept, worst first if it holds, as `Feature::FlowerField`: its first sample in grid order, at its height, with its size and whether it holds in the worst case.

The noises behind a flower don't depend on the seed, only the biome does, so a sample in a biome whose bone meal features can't place F costs only its biome lookup. A cornflower field of 300 within 1,000 of the spawn at 9 heights, step 4 (about 1.8 million samples), takes about 1.2 s a seed, and a search about 6 seeds a second on 16 threads (`cargo xtask bench`).

### Terrain sampling

Terrain conditions sample `WORLD_SURFACE_WG` heights (`Session::height_at`, [terrain.md](terrain.md)) on the same grid as biomes, at spacing `step` (default 16). These are the generator's heights before structures, carvers and features, as structures see them: "flat" is flat terrain, and water counts as the surface.

### Biome sampling

Biomes are sampled at height `y` (default 64, as [render.md](render.md)) on a grid of spacing `step` (default 16):

- `within R of A`: the points `A + step·(i, j)` for integers `i`, `j`, inside the disc.
- `in X1,Z1 to X2,Z2`: the points `(min X + step·i, min Z + step·j)` inside the box.

Each sample is the biome of the quart containing block `(x, y, z)`, as `Session::biome_at`. A small biome between grid points can be missed; a smaller `step` costs more samples. Area statistics sample a place on the same grid, from the same code ([area-statistics.md](area-statistics.md#the-grid), [ADR 0083](../adr/0083-area-statistics-on-a-fixed-grid.md)).

## Scores

Each preferred constraint has a **satisfaction** from 0 to 1,000, in the case the search scores: the best case by default, the worst case in **certain** mode. A seed's **score** is the sum of `weight × satisfaction` over its preferred constraints, in unsigned 64-bit integers. Required constraints don't add to the score.

Every division below rounds down.

- **At least N** (structures, features, loot containers, slime chunks, biome presence, the spawn): the matching features in that case, nearest first, earn points each:

  - in `within R of …`: `500 + 500 × (R − d) / R`, with `d` the distance to the anchor (the nearest qualifying anchor start for structure anchors, the nearest matching sample for biomes); 1,000 when R is 0;
  - in a box: 1,000.

  The satisfaction is the sum over the first `min(count, N)` matches, divided by N. So meeting the count with features at the edge earns 500, and more and closer features earn more. Biome presence and the spawn have N = 1.

- **`no`**: 1,000 if it holds in that case, else 0.
- **Cluster**: `1000 × min(G, N) / N`, where G is the size of the largest group whose members are every two at most D apart.
- **Coverage**: `min(1000, 100000 × matching / (P × samples))`.
- **Height**: `1000 × in range / samples`.
- **Flat**: 1,000 if it holds, else `1000 × D / (highest − lowest)`.
- **Flower field**: `min(1000, 1000 × blocks / N)`, for the largest field's blocks in that case.

### Confirmed mode

`confirm` (in `SearchOptions`, and an argument of `Session::evaluate`) decides structure starts with each seed's terrain, as [locate](locate.md#confirmed-mode) does. The query language doesn't change. Confirmed, a start is a candidate only behind a tied biome cell or a platform-dependent ring position; those and a platform-dependent spawn are what keeps a constraint possibly met.

Terrain only removes candidates or makes them certain, so it only narrows each constraint: its confirmed best case is no better than its unconfirmed one, and its confirmed worst case no worse, in what holds and in satisfaction (cluster sizes included, since the largest group of a subset is no larger). The fast path relies on this. Confirmed, it first checks the required statements unconfirmed, in their best case; a seed that fails there fails confirmed, and its terrain is never bound. The rest runs confirmed, and gives the same answer as the plain confirmed evaluation.

### Feature cost

Features are the costliest constraints, so they're checked last, after terrain, smallest place first. A feature count or cluster places every chunk of its place that its features' tries reach and the terrain doesn't rule out (`Session::features_in`, [features.md](features.md#ruling-out)); one evaluation places each chunk once, however many constraints ask for it. The fast path places a required one's chunks only until it's decided in the case the search keeps (z, then x): at least N found, a group of N, or a feature that breaks `no`. A spawn that may differ by platform decides it without placing.

**In a biome**, a chunk is placed only if it may hold a feature in B: some quart the zoom could pick for one of its blocks has B among its lookup's candidates. The zoom picks, on each axis, one of the two quarts around the block's coordinate less 2, so chunk `c` reaches quarts `4c − 1` to `4c + 4` across, and heights A to B reach quart heights `(A − 2) >> 2` to `((B − 2) >> 2) + 1`, clamped to the level, or the whole level without `at y`. Each quart column is scanned once per constraint evaluation, bottom to top, when the first chunk that reaches it is asked about, so the fast path scans only around what it places. The scan (`ColumnScan`, [ADR 0079](../adr/0079-features-in-biomes.md)) answers exactly what looking up every quart would. It keeps a **hint**, a parameter point at the minimum of its last lookup: a quart whose nearest point of B is strictly farther than the hint can't have B among its candidates, so it isn't looked up. On 26.3, around the spawn at a radius of 2,000, that's about 2 thousand lookups in place of 11 million, and the scan takes about 3 s a seed at y 50 to 100 and 12 to 16 s at any height, nearly all of it climate sampling. Placing the chunks kept then takes 40 to 50 ms each on one thread, and how many there are depends on how much of the place is B, which no limit bounds: a common biome in a large place is slow. A feature constraint in a biome is ordered by its place's size, as any other.

Loot counts are checked after features, smallest place first, and decided the same way: every chunk of the place, or beside it, that a container structure's pieces or a container feature's tries reach is placed (`Session::containers_holding`; a dungeon only when its table could hold the item), once per evaluation for each item, and the fast path stops once at least N are found or one breaks `no`.

**Groups** are checked at their costliest member's place, since failing one means judging every member, and their members cheapest first. The fast path keeps a required group as soon as one member is kept in the case the search keeps, and judges a preferred group's members until one reaches 1,000. The placement prefilter rejects a seed for a required group only when every member's own filter would: a group gets a filter only when all its members are in one dimension and each has one, so a biome member, which no lower bits decide, leaves the group unfiltered. A spot inside a group never drives the [walk](#seed-sources), which only the query's own required spots do.

Pairs of tries aren't filtered before placing. After a dungeon's first try that the terrain doesn't rule out, the next tries' positions depend on what it drew, so a chunk that's kept could hold a pair anywhere in it: tries rule out only what ruling out chunks already does.

## Verdict and ranking

A seed's **verdict** is failed if any required statement (a constraint or a group) failed, possibly met if any is possibly met and none failed, and met otherwise (including when there are no required statements). A search reports a seed when its verdict is met, or possibly met outside certain mode.

Reported seeds are ranked by score, highest first, then by their index in the seed source, lowest first. This is a total order. A search keeps the first `top` seeds in it.

## Searching within a seed

A query with a `find` line searches one seed for places, not seeds for a world ([ADR 0047](../adr/0047-search-within-a-seed.md)). `Session::find` and `GameSession::find` run it; `spyglass find` and the viewer's Search tab ("This seed") are its front ends. A `find` query is an error in the seed search and in `Session::evaluate`, and a query without one is an error in `find`.

```text
# Two witch huts close enough to share an AFK spot.
find minecraft:swamp_hut within 4096
require minecraft:swamp_hut within 200 of here
```

**Targets.** The `find` line names what's looked for, in its place:

- **A structure or tag**: each start of it in the place (its `/locate` position), confirmed with terrain if the search is. A candidate start is an uncertain target.
- **`biome B`**: each point of the place's grid (`at y`, `step`, as [biome sampling](#biome-sampling)) whose sample possibly matches. One that only possibly matches is an uncertain target.
- **`feature F`**: each feature of it in the place, and at its heights if they're written, that is certain or likely, as [features are counted](#outcomes). A likely one is an uncertain target.
- **`loot I`**: each container in the place that may or certainly holds the item, as [loot is counted](#outcomes). One that only may hold it is an uncertain target.
- **`point`**: each point of the place's grid. Every point is certain.

Its dimension is the target's, inferred as for constraints ([Dimensions](#dimensions)); a point target is the Overworld's in a game, and the world's own in a world. The place is in that dimension's coordinates. `within R` with no `of` is around the **origin** the search is given (`FindOptions::origin`: `--from` in the command, the view's centre in the viewer); `spawn` is the Overworld spawn, converted. A place has at most 1,048,576 targets.

**`here`.** Each target is judged by evaluating every constraint with `here` set to its position: an anchor like a point, converted into a constraint's dimension as `spawn` is, and an error between the End and another dimension. A structure target's own start (the same dimension, set and chunk) is never counted by a structure count whose region is a place around `here`, as a structure anchor never counts itself; so "another hut within 200 of here" doesn't count the target. Nor is a feature target (the same dimension, placed feature and position) counted by a feature count or cluster whose place is around `here`, nor a loot target (the same dimension and position) by a loot count whose place is around `here`.

**Matches.** A target is a match when its verdict would make a seed search report it: met, or possibly met outside certain mode. An uncertain target's verdict is at most possibly met, and certain mode skips uncertain targets. Its score is the seed search's, in the case the search ranks by. A target within `apart` blocks (`distance ≤ apart`, when `apart` is above 0) of an earlier match is skipped: `apart` defaults to 0 for structures, features and loot, and to 256 for biome and point targets, so one biome patch isn't a match per sample.

**Order.** Targets are judged nearest first: by distance squared from the place's centre (a disc's anchor, or a box's centre rounded down), then by z, then by x. Matches are reported in that order, up to `top`, with their evaluations; scores don't reorder them.

**Running.** Targets are judged in parallel batches whose results are kept in order, so the matches are the same for any thread count. A stop, a time limit or the progress callback's `Break` ends the search between targets; the matches are then those among the targets judged, a prefix of the full answer, and `complete` is false. `SearchThrottle` limits the threads at work, as in the seed search.

## Seed sources

A source is a finite or full sequence of seeds, each with an **index**:

- **All**: every 64-bit seed. Index `i` (0 to 2⁶⁴ − 1) is the seed whose lower 48 bits are `i >> 16` and whose upper 16 are `i & 0xFFFF`. The 65,536 seeds that share their lower 48 bits are consecutive, so a check that depends only on those bits ([structure-placement.md](structure-placement.md#the-lower-48-bits)) settles them together.
- **Range** `A..=B`: the seeds from A to B in order; index `i` is `A + i`.
- **List**: given seeds in the given order; index `i` is the `i`-th. Duplicates are evaluated each time.

A search starts at index `from` and runs until its **budget** is spent:

- **A seed count** `n`: exactly the indices `from` to `from + n − 1`, or to the end of the source.
- **A time limit**: until the time is up.
- Both: whichever comes first.

A search can also be **stopped** from another thread (`SearchStop`): Ctrl-C in the command, Stop in the viewer. And it can be **throttled** (`SearchThrottle`): limited, while it runs, to a number of threads at work at once, taken up before each batch of seeds: up to 16, fewer where checks are slow, so a batch takes about 10 ms (a feature search's take seconds a seed, one to a batch). The viewer limits its search to one thread while the map has tiles to compute ([ADR 0046](../adr/0046-the-viewers-search-yields-to-the-map.md)). The seeds reported don't depend on it.

Work goes in rounds of about half a second, at least a batch for each thread, with progress reported between them. A time limit, a stop, or a round that has run for a second cuts the round short before its next seed, however many seeds it was sized for. So a search stops within one seed's check of being asked. What a cut round keeps is every index below the first one not finished; seeds checked past that point are dropped and checked again by the next round, if there is one.

**Walking.** In All, a required spot constraint ([above](#spots)) on one random-spread set with a known box across, whose bound has a factor of two, lists the groups the prefilter is asked about instead of asking about every one ([ADR 0080](../adr/0080-structures-in-range-of-one-spot.md)). It reaches every window of two by two regions that a spot in its place could use, and lists the lower-48 values whose low bits are a window's pattern ([structure-placement.md](structure-placement.md#the-lower-20-bits)), shifted by the set's salt and the window's place, together with the values where one of a window's draws is redrawn, found by running the LCG back from every state that redraws. Each is tested on its window with the game's draws and turns, and only those with a group go to the prefilter. Every other group is counted as prefiltered without being tried. Indices, `next` and the ranked list are the same as without walking, and a round may then cover far more indices than the usual limit. A walk is built only when fewer than a quarter of the values would be listed: pairs of huts within 128 aren't worth it, quads are (77 windows and 3,388 residues of 2²⁰ for quad huts within 2,000 of 0,0 in 26.3).

The walk decides placement only. Each lower-48 value it passes still has 65,536 seeds whose biomes decide whether the huts are there, so a search over All spends nearly all its time checking those: in 26.3, the quad-hut query above covered about 760,000 lower-48 values a second while reporting about 1,100 seeds a minute. The placement stage alone, the walk and the prefilter over all 2⁴⁸ lower-48 values, takes 36 minutes on 16 threads and passes 45.8 million of them.

Every search reports `next`, the first index it didn't evaluate, or that the source is finished. Every index below `next` has been evaluated. Starting again from `next` continues where it stopped.

**After the search** the ranked seeds are evaluated again in full, in parallel, for the features each matched. A stop ends the search but still evaluates them. A second stop (`SearchStop::stop_now`: a second Ctrl-C, or Skip evaluating in the viewer) skips what's left. The outcome is then **partial**: its hits are the best seeds evaluated, in rank order, up to the first one that wasn't.

## Determinism

The same query, world, source, `from` and seed count give the same ranked list, with the same scores, on every run, platform and thread count. A time-limited search reports `next`; a seed-count search over `from` to `next − 1` reproduces its list. Running a range in two parts, then merging the two lists in the order above, gives the same top list as running it whole.

Nothing in the semantics depends on floating point: positions, distances and scores are integers, and the answers underneath are the game's, which spyglass computes exactly.

## Completion

Front ends complete a query as it's typed. It's in two parts, so that only what would parse is suggested:

- **What fits** (`spyglass_search::expected`): the parser reads the cursor's line up to the word the cursor is in, with a stand-in for that word that matches nothing, and notes every keyword and kind of id it tries there before it fails. The lines before give the context: an open group (whose members have no `require` or `prefer`, and whose line may be its `}`), and whether a `find` line or a constraint came first (`find` is offered only on the first statement, `here` only after a `find` line). The words after the cursor are ignored. Nothing is offered in a comment, after an error earlier on the line, or where only a number or a point fits. The word the cursor is in, whole, is what a completion replaces.
- **Which ids** (`spyglass::Vocabulary`, from `Game::vocabulary`): structures, biomes and enchantments are the bundle's registries; tags of structures, biomes and items its tag registries; items those the item reports describe; features every placed feature spyglass places in any dimension, and each one's configured feature ([locate.md](locate.md#features)); flowers those bone meal can grow. Each resolves as the query would resolve it.

A completion matches when its id, its path or a word of its path (split at `_` and `/`) starts with what's typed before the cursor; a typed `#` matches only tags. Completions come best first: those whose id or path starts with what's typed, then the rest; within each, keywords, then each kind of id in the order the grammar tries them, its tags after its ids, each alphabetical. Each id comes with its display name.

## Testing

- **Language**: every example in this spec parses; canonical text parses back to the same query; malformed input gives an error with a line and column, never a panic.
- **Evaluation**: hand-checked answers for each constraint form on fixture bundles, including candidates, tied cells, a platform-dependent spawn and certain mode. Groups' outcomes and scores against their members', for every mix of outcomes, required and preferred, with the best and worst cases from different members; lists against the union of their names' starts and tied cells; chained anchors against a loop over each level's starts.
- **The fast path**: for every seed in test ranges, the placement prefilter never rejects a seed the plain evaluation reports, and the fast check's verdict and score equal the plain evaluation's, confirmed or not, for queries with groups, lists and chained anchors too, on the fixture and, ignored, on the real 26.3 world and game. Confirming must narrow every result, as above.
- **Dimensions**: on a fixture bundle with an Overworld and a Nether, inference, written dimensions and canonical text, every error above, a world's queries against a game's, and a `spawn` anchor in the Nether counting exactly the starts around the Overworld spawn divided by 8. The fast path and prefilter checks above run over queries that span both dimensions, with anchors converted both ways; an ignored test repeats them on the real 26.3 game, Nether and End queries included, confirmed or not.
- **Determinism**: equal results for 1, 2 and 8 threads, and for a range run whole or in two parts.
- **Features** (ignored, on the real bundle): `crates/spyglass/tests/feature_search.rs` checks a feature count's and a cluster's answers against `features_in`, the fast path against `evaluate` in both modes, a `find` query's feature targets against a plain loop that never counts a target around itself, and counts and targets in a biome against every chunk of the place placed and filtered by `Session::biome_at_block`, around seed 1's mushroom island. `crates/spyglass-biome/tests/search.rs` checks `ColumnScan` against every quart's lookup, on the fixture (ties included) and, ignored, on the real bundle. `crates/spyglass/tests/features.rs` runs the seed search for two dungeons near the spawn, in certain mode, and checks each pair against the game's decoration in the feature golden files ([oracle.md](oracle.md#feature-golden-files)).
- **Loot** (ignored, on the real bundle): `crates/spyglass/tests/loot_search.rs` centres each seed's queries on a filled container near the origin, with an item it holds, and checks a loot count's answers against `containers_holding`, the fast path against `evaluate` in both modes (counts, `no`, tags, enchantments and the spawn), and a `find` query's loot targets against a plain loop that never counts a target around itself. Its last test searches golden seeds for an item one of the game's containers holds, around it, and checks every container counted as certainly holding the item against the container golden files ([oracle.md](oracle.md#container-golden-files)).
- **Within a seed** (`crates/spyglass/tests/find.rs`): on fixture bundles, matches equal a plain loop over the targets worked out by hand (a structure never counted around itself), the same at 1 and 8 threads, a stopped search's matches are a prefix, `apart`, terrain conditions against `Session::height_at`, biome tags (nested, optional, missing and cyclic) in `/locate biome` and the seed search, and every misuse an error. An ignored test runs the viewer's presets on the real bundles, confirmed, and checks each first match against the same constraints anchored at its block, and by hand against `structures_in`, `biome_at` and `height_at`.
