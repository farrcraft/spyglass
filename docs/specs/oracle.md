# Differential oracle

Status: stable. Biome grids, structure placement and bounds, the spawn origin, the generator's heights and the blocks of whole chunks before features are specified.

Correctness is tested against the real game, not assumed.

## Design

A standalone Java harness in `oracle/`, compiled against the user's own server jar, calls the game's own functions directly, following the same code paths the server uses. This is much faster than `/locate`. The approach is decided in [ADR 0004](../adr/0004-oracle-standalone-harness.md). It dumps golden files:

- biome grids (below);
- structure placement: placement chunks, what the game tries in each, ring positions and slime chunks ([below](#structure-golden-files));
- the spawn origin and the climate search behind it ([below](#spawn-golden-files));
- the generator's heights and block columns ([below](#height-golden-files));
- the blocks of whole chunks before features, with and without carvers ([below](#block-golden-files));
- decoration's calls to target features ([below](#feature-golden-files)), and the containers structures and features place ([below](#container-golden-files));
- `/locate` answers, from the real dedicated server ([below](#locate-answers)).

CI runs the Rust crates against these for a fixed set of seeds per supported version. Golden files are generated locally into `/oracle-out` (gitignored), since they are derived from the game. No game-derived values are committed, not even small test sets ([ADR 0008](../adr/0008-game-derived-test-values-stay-local.md)).

## Running it

`cargo xtask oracle` builds and runs the harness. Every subcommand takes `--game-version` (default `latest`), `--cache-dir` and `--java`, and `--pack <folder|zip>` (repeatable, lowest first) with `--name <label>`, which load data packs over the vanilla one ([below](#packs)).

| Command                                                                                | Does                                                                                                                                                       |
| -------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `build`                                                                                | Fetch and verify the server jar, unpack its libraries, compile the harness.                                                                                |
| `biomes <seed> [--dimension] [--x] [--z] [--size] --out <file>`                        | Write one golden biome file. Block coordinates; x, z and size must be multiples of 16.                                                                     |
| `check-save <world> [--dimension]`                                                     | Compare the harness with the biomes stored in a real save. Fails on any unexplained cell.                                                                  |
| `probe`                                                                                | Write the [probe files](#probe-files) into `oracle-out/<version>/probe/`.                                                                                  |
| `structures`                                                                           | Write the [structure golden files](#structure-golden-files) for the golden seeds and dimensions.                                                           |
| `spawn`                                                                                | Write the [spawn golden files](#spawn-golden-files) for the golden seeds and dimensions.                                                                   |
| `heights [--threads N]`                                                                | Write the [height golden files](#height-golden-files) for the golden seeds and dimensions.                                                                 |
| `blocks [--threads N] [--seed S]…`                                                     | Write the [block golden files](#block-golden-files), with and without carvers, for the golden seeds (or those given).                                      |
| `features [--threads N] [--seed S]…`                                                   | Write the [feature golden files](#feature-golden-files) for the golden seeds and seed 56 (or those given).                                                 |
| `containers [--threads N] [--seed S]…`                                                 | Write the [container golden files](#container-golden-files) for the golden seeds (or those given).                                                         |
| `flowers [--threads N] [--seed S]…`                                                    | Write the [flower files](#flower-files) for the golden seeds (or those given).                                                                             |
| `column <seed> <x> <z> [--dimension]`                                                  | Print a generated chunk's column beside `getBaseColumn`'s, marking where they differ. For debugging.                                                       |
| `locate`                                                                               | Ask a real dedicated server `/locate` questions ([below](#locate-answers)). Not part of `golden`.                                                          |
| `order [--seed S]… [--random N] [--runs N] [--cpus N] [--no-join] [--view-distance N]` | Record the order the game decorates chunks in around a new world's spawn, with a player joined ([below](#order-files)). Not part of `golden`.              |
| `replay [--threads N] [--seed S]…`                                                     | Replay the recorded orders' decoration, each chunk on its own and in the recorded order ([below](#replayed-orders)). Not part of `golden`.                 |
| `test-pack`                                                                            | Write probe and structure files with the [test pack](#the-test-pack) loaded, into `oracle-out/<version>+testpack/`.                                        |
| `fixture-pack [--only-pack]`                                                           | Write [the fixture pack](#the-fixture-pack), then the golden set with it loaded, into `oracle-out/<version>+overrides/`.                                   |
| `golden`                                                                               | Regenerate the whole golden set below, probe, structure, spawn, height, block, feature, container and flower files included, into `oracle-out/<version>/`. |

`build` runs automatically before the others, and does nothing when nothing changed:

1. The server jar comes from the per-user jar cache shared with the extractor ([data-sources.md](data-sources.md#jar-cache)), verified by SHA-1.
2. The bundler is unpacked into `target/oracle/<version>/classpath/`, once per jar SHA-1.
3. A JDK of the version JSON's `javaVersion.majorVersion` is found with the usual [Java discovery](data-sources.md#java-runtime), filtered to JDKs.
4. The adapter is chosen ([ADR 0027](../adr/0027-oracle-harness-across-versions.md)): the game jar's `version.json` gives its data version, and exactly one directory in `oracle/adapters/` must list a range holding it in its `data-versions` file (one `from..` or `from..until` per line, `until` exclusive). None, or more than one, is an error.
5. The core, `oracle/src/**/*.java`, and that adapter's Java files are compiled together with `javac --release <major> -Xlint:all -Werror` into `target/oracle/<version>/classes/`, unless the sources, jar and JDK are unchanged.

The core calls the game only through `GameApi` and through game types every supported version has. Each adapter implements `GameApi` as `Adapter` for its versions: loading the registries, a seed's `RandomState`, a chunk's biomes and climate targets, heights and block columns, the spawn search, structure tries, `fitness`, and the probe's noise, density and terrain cases. The core keeps everything else: arguments, seeds and case lists, the file formats, tie search, and the checks.

The harness runs with `target/oracle/<version>/run/` as its working directory, where the game writes `logs/`, and with `oracle/log4j2.xml` so only the game's warnings reach the console.

### Running the comparisons

The Rust tests that compare spyglass with these files are `#[ignore]`d, since the files are local ([ADR 0008](../adr/0008-game-derived-test-values-stay-local.md)), so neither the git hooks nor `cargo xtask check` run them. `cargo xtask oracle-test` does: for each game version with a bundle in `bundles/`, oldest first (or only `--game-version <id>`), it runs, in a release build, every comparison whose inputs for that version (its bundle, and its probe, biome, structure, spawn, locate or height outputs) exist, names each one it skips and the command that would make its inputs, and ends with a pass, fail or skip line per version. Each test checks one version, which it reads from `SPYGLASS_ORACLE_VERSION` (the newest release bundle when unset; `spyglass_oracle::version`). A few tests expect one version's values exactly, and run only for it. Running it is part of completing any plan that touches worldgen ([development-process.md](../development-process.md#lifecycle)). A new ignored comparison test goes in its list in `xtask/src/oracle_test.rs`.

### One version's CI job

`cargo xtask ci --game-version <id>` is the job CI runs for each supported version ([ADR 0028](../adr/0028-supported-versions-and-ci.md)), and runs the same locally. Its `oracle locate` and `oracle portals` steps need the EULA accepted ([below](#locate-answers)), so it checks for `--accept-eula` or `SPYGLASS_ACCEPT_EULA=1` first. CI sets the variable. In order, it:

1. extracts the bundle into `bundles/<id>/`, replacing any there, which downloads the server jar into the jar cache if it isn't already there;
2. runs `oracle golden`, then `oracle locate`, then `oracle portals` (40 random layouts);
3. runs `oracle test-pack` if [the test pack](#the-test-pack) loads in the version;
4. runs `oracle-test` for `<id>`, then for `<id>+testpack` if step 3 ran.

CI divides a version's work between jobs with `--units`, a comma-separated list of what to make: `probe`, `biomes`, `structures`, `spawn`, `locate`, `portals`, `loot`, `feature-search`, `loot-search`, `bundle`, or `heights`, `blocks` or `features` for one seed (`features:56`). `feature-search`, `loot-search` and `bundle` stand for the tests that read only the bundle: the first two for those of searches, which are long enough in 26.2 to need jobs of their own, and `bundle` for the rest. Each runs its tests on the test pack too, where it loads. A job runs the comparisons whose oracle inputs it made all of; one that reads a per-seed output compares the seeds the job made. A bundle-only test runs in the job with its unit. Without `--units`, the job does everything. `cargo xtask ci-plan` picks each job's units from estimated minutes per unit, so each job fits its hour, and prints them as the workflow's matrix ([ADR 0058](../adr/0058-oracle-ci-planned-by-cost.md)). Its `--mode` says which versions a run checks: `pr` and `main` the newest release and snapshot in full, older releases in part and older snapshots not at all; `full`, for the weekly run and the release, every version in full ([ADR 0067](../adr/0067-older-snapshots-checked-weekly.md)). Each unit's actual time is printed as a `ci: ... took` line, to compare with the estimates.

Unlike a plain `oracle-test`, a comparison that can't run because an input the job just made is missing is an error, not a skip, and so is a version with no comparison at all. A skip would hide a broken step. The tests pinned to another version are still left out. The workflow, `.github/workflows/ci.yml`, calls only this command, `cargo xtask ci-plan`, `cargo xtask ci-scope` and `cargo xtask check`.

### What the harness does

As the 26.3 adapter (`oracle/adapters/26.3/`) does it; other versions' adapters follow their own game's code paths to the same outputs, and their differences are noted here as they're added.

- **Game state.** `SharedConstants.tryDetectVersion`, `Bootstrap.bootStrap`, then the `WorldLoader` sequence with the vanilla pack and any `--pack` packs after it ([below](#packs)): static registries, tags, then the worldgen registries into the `WORLD` layer. The static registries' tags (blocks, items) are then bound, as `ReloadableServerResources.updateStaticRegistryTags` does, because structure pieces read them. Dimensions come from `WorldPresets.createNormalWorldDimensions`, which is what a new Default world gets. A seed becomes a `RandomState` as `ChunkMap` makes it: `RandomState.create`, or from 26.4-snapshot-6 `createForGenerator` with the dimension type's height, whose [anchors](density-functions.md#gradient-anchors) depend on it (the 26.3 adapter's `RandomStates.java`, which the snapshot-6 adapter replaces). The probe's single functions use `createForTesting`, from the noise settings alone. Text seeds are converted by `WorldOptions.parseSeed`, as the world-creation screen does.
- **Biomes.** Per chunk, as `ChunkGenerator.doCreateBiomes` does: a cached `SamplerContext` on a pooled buffer arena, `createClimateSampler`, then `BiomeSource.createResolverForChunk` over the full height of the dimension type.
- **Structures.** For each seed:
  - `ChunkGenerator.createState` builds the placements, and `ensureStructuresGenerated` computes the rings.
  - For each applicable set and each placement chunk, the harness replays `ChunkGenerator.createStructures`' choice among the set's structures.
  - Each try calls `Structure.findGenerationPoint` (by reflection: it's protected) on a fresh `GenerationContext`, which gives the stub. It reads the biome there through the context's resolver, and `isValidBiome`.
  - Then `Structure.generate` gives the start, whose validity decides the choice, as in `tryGenerateStructure`.
  - Templates come from a `StructureTemplateManager` on the vanilla pack, with a throwaway level directory under the run directory.
- **Spawn.** For each seed, `getOrigin` on the dimension's generator, then the climate search's phases on the sampler set `getOrigin` uses (`samplersWithContext` with caches enabled), as [below](#spawn-golden-files).
- **Errors.** The game routes `System.out` and `System.err` through its logger, so the harness prints a failure's stack trace to the process's own stdout.
- **Ties.** For a multi-noise biome source, the harness also runs a copy of `MultiNoiseBiomeSource.createResolverForChunk` that keeps each cell's climate target, and an exact search for every parameter point at the minimum fitness. Every cell is checked: the game's resolver and the game's `getNoiseBiome(target)` must both return a member of that set. Every tied cell, and one cell in 1,000, is also checked against a brute-force search using the game's own `Climate.ParameterPoint.fitness`. Any failure stops the run. It means the copy or the search has drifted from the game.

The 26.2 adapter (`oracle/adapters/26.2/`) stands alone: 26.2 is the 1.21-family API, with density functions computed one point at a time in `f64` (`DensityFunction.compute`) and caching and interpolation only inside a `NoiseChunk`. Where it differs:

- **Game state.** 26.2's `WorldLoader` sequence: the worldgen registries go into the `WORLDGEN` layer (`RegistryDataLoader.WORLDGEN_REGISTRIES`), and the vanilla pack is `ServerPacksSource.createVanillaPackSource()` itself. A seed's random state is `RandomState.create(settings, noises, seed)`.
- **Biomes.** Per chunk, as `NoiseBasedChunkGenerator.doCreateBiomes` does: the chunk's `NoiseChunk` (`NoiseChunk.forChunk`'s arguments, with no structures and nothing blending), its `cachedClimateSampler(router, spawnTarget)`, and the source's `getNoiseBiome(qx, qy, qz, sampler)` for each quart, as `ChunkAccess.fillBiomesFromNoise` asks it. A cell's climate target is that sampler's `sample(qx, qy, qz)`, which is what `MultiNoiseBiomeSource` looks up.
- **Structures.** `GenerationContext` has no sampler. The biome at the stub is `getNoiseBiome(…, randomState.sampler())`, as the private static `Structure.isValidBiome` reads it, and `isValidBiome` is called by reflection.
- **Spawn.** `Climate$SpawnFinder`, replayed on `randomState.sampler()` ([below](#spawn-golden-files)).
- **Ties.** `Climate.ParameterPoint.fitness` is private, so the brute-force check calls it by reflection. 26.2's `Climate.RTree` has 6 children per node (19 from 26.3), so the game's answer for a tied cell can differ from 26.3's. The check is the same.

## Comparing biomes: exact, except ties

The game picks a biome by finding the parameter point with the minimum `Climate.ParameterPoint.fitness`, an integer distance. When two or more points tie at the minimum, the answer depends on lookup history: `Climate.RTree` starts from each thread's previous result and only replaces it with something strictly closer. Chunks generate on worker threads in no fixed order, so **the game can give a tied cell different biomes in different runs.** Measured in 26.3, about 1 cell in 1,000 is tied.

So for biomes:

- Golden data records, for each cell, the biome when the minimum is unique, or **the full set of tied biomes** when it isn't. Points that tie but map to the same biome aren't a tie.
- spyglass passes a cell if it matches exactly where the minimum is unique, or returns any member of the tied set where it isn't.
- spyglass should be able to report a cell as tied, so users can see where the game itself is unpredictable.

### Rust-side comparison

`spyglass-biome/tests/golden.rs` checks every cell of every overworld golden file against `BiomeSource::with_seed(seed).biomes_in(min, size)` by this rule. It also requires spyglass's tie set to equal the file's exactly, and its tied-cell count to match the header. It runs one thread per seed and reports the first mismatches per file, with the cell, its climate target and both answers. Run it with the probe and region tests:

```sh
cargo test --release -p spyglass-biome -- --ignored
```

It needs the golden set and a bundle for the same version (`bundles/<version>/`). For 26.3 it checks 63.9 million cells, 52,297 of them tied, in about 15 seconds (one thread per seed, on a 16-core machine). What spyglass answers for a tied cell is in [biome-lookup.md](biome-lookup.md#ties).

## Golden biome files

One file per (seed, dimension, region). All integers are little-endian.

| Part      | Contents                                                                                                             |
| --------- | -------------------------------------------------------------------------------------------------------------------- |
| Magic     | 8 bytes: ASCII `SPYBIOME`.                                                                                           |
| Header    | `u32` length, then that many bytes of UTF-8 JSON, below.                                                             |
| Cells     | `size[0] × size[1] × size[2]` `u16` palette indices. x varies fastest, then z, then y.                               |
| Tie table | `ties` entries, by ascending cell index: `u32` cell index, `u16` count _n_ ≥ 2, _n_ ascending `u16` palette indices. |

The file ends exactly after the tie table. A tied cell's entry in the cells array is its tie set's lowest palette index, so the file doesn't depend on which tied biome the game happened to pick, and is byte-identical across runs.

The header is compact JSON with these keys, in this order:

| Key           | Meaning                                                                       |
| ------------- | ----------------------------------------------------------------------------- |
| `format`      | Format version, currently `1`. Readers reject other values.                   |
| `harness`     | Harness version. Bumped when the harness's output for a game version changes. |
| `version`     | Game version id, e.g. `"26.3"`.                                               |
| `dataVersion` | The game's data version, e.g. `5023`.                                         |
| `seed`        | The world seed as a signed 64-bit integer (after text-seed hashing).          |
| `dimension`   | e.g. `"minecraft:overworld"`.                                                 |
| `min`         | Minimum quart x, y, z.                                                        |
| `size`        | Size in quarts along x, y, z.                                                 |
| `palette`     | Biome ids present in the file, sorted, unique.                                |
| `ties`        | Number of tie-table entries.                                                  |

Regions are chunk-aligned and full height: `min[1]` and `size[1]` are the dimension type's `minY` and `height` in quarts (−16 and 96 for the overworld).

Files are laid out as `oracle-out/<version>/biomes/<dimension path>/<seed>/<region>.bin`, for example `oracle-out/26.3/biomes/overworld/-1/origin.bin`. The seed folder is the seed as given to the harness, so `spyglass` for the text seed. The `spyglass-oracle` crate reads them; it's test support, used only as a dev-dependency.

### Golden set

The Overworld, the Nether and the End, for these seeds:

| Seed                                           | Why                                                           |
| ---------------------------------------------- | ------------------------------------------------------------- |
| `0`, `1`, `-1`                                 | Trivial and negative seeds.                                   |
| `-9223372036854775808`, `9223372036854775807`  | `i64` extremes.                                               |
| `spyglass`                                     | A text seed, hashed by the game (`String.hashCode`, widened). |
| `-4893098694207956070`, `2514887864703934023`  | The two real 26.3 worlds the harness was validated against.   |
| `-8228862705229265597`, `-1918002950002395028` | Fixed random seeds.                                           |

And these regions per seed, all full height:

| Region       | Blocks (x and z)           | Why                                                   |
| ------------ | -------------------------- | ----------------------------------------------------- |
| `origin`     | −512 to 511                | Bulk coverage, both signs of x and z.                 |
| `far-pos`    | 1,000,000 to 1,000,063     | Large coordinates.                                    |
| `far-neg`    | −1,000,064 to −1,000,001   | Large negative coordinates.                           |
| `border-pos` | 29,999,920 to 29,999,983   | Just inside the world border: overflow and precision. |
| `border-neg` | −29,999,984 to −29,999,921 | The same, negative.                                   |

That's about 6.4 million cells per seed. The origin region is 1,024 blocks square, not larger, to keep the Rust side's full comparison quick.

## Structure golden files

One UTF-8 JSON file per seed and dimension: `oracle-out/<version>/structures/<dimension path>/<seed>.json` (e.g. `structures/the_nether/0.json`), named by the seed as given, like the biome folders. Placement depends on the seed, not on the region asked for, so one file holds every region.

```json
{
  "format": 3,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "regions": [{ "name": "origin", "min": [-64, -64], "max": [63, 63] }],
  "rings": [{ "set": "minecraft:strongholds", "chunks": [[12, -34]] }],
  "sets": [
    {
      "set": "minecraft:villages",
      "chunks": [
        {
          "chunk": [5, 9],
          "tries": [
            {
              "structure": "minecraft:village_plains",
              "stub": [87, 70, 152],
              "biome": "minecraft:plains",
              "valid_biome": true,
              "start": true,
              "bounds": [40, 51, 120, 141, 104, 199],
              "pieces": [[70, 63, 140, 85, 75, 155]]
            }
          ]
        }
      ]
    }
  ],
  "slime": [{ "region": "origin", "chunks": [[-64, -60]] }]
}
```

- `regions` are chunk rectangles, inclusive: `origin` (chunks −64 to 63), `far-pos` and `far-neg` (32 × 32 chunks from block ±1,000,000), and `border-pos` and `border-neg` (the 32 × 32 chunks inside the world border).
- `rings` gives each concentric-ring set's positions, in the game's order.
- `sets` lists every set the dimension generates (`possibleStructureSets`), with every placement chunk in the regions (`isStructureChunk`), and for a concentric-ring set each ring position outside them, in ring order. For a set with no start in the regions (mansions are rare), placement chunks outside them are tried in squares outward from the origin, up to 1,024 chunks, until one starts, and that one is kept. Format 2 files had neither.
- `tries` is each structure the game's choice tried there, in order, ending at the first `start`. For each try:
  - `stub` is the check position `findGenerationPoint` returned. It's absent when there was none, e.g. a failed climate-only condition.
  - `biome` is the biome there, and `valid_biome` is `isValidBiome`.
  - `start` is whether `generate` made a valid start.
  - `bounds` and `pieces`, only on a valid start, as `[minX, minY, minZ, maxX, maxY, maxZ]` (inclusive): `StructureStart.getBoundingBox` (the pieces' union, grown by 12 on every side for a structure with terrain adaptation), and each piece's box in the start's order. Both are taken straight after `generate`, before placement moves any piece. Format 1 files had neither.
- `slime` gives each region's slime chunks.

### Rust-side structure comparison

`spyglass-structure/tests/golden.rs` checks every file by the rules in [structure-placement.md](structure-placement.md#testing). It needs a bundle for the same version, with templates. Run it with:

```sh
cargo test --release -p spyglass-structure -- --ignored
```

For 26.3 it covers 6,056 placement chunks, 9,898 tries and 2,427 check positions in about 40 seconds.

## Spawn golden files

One UTF-8 JSON file per seed and dimension: `oracle-out/<version>/spawn/<dimension path>/<seed>.json`, named like the structure files.

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "origin": [-2, 0],
  "phases": [
    { "position": [0, 0], "fitness": 9299279478784 },
    { "position": [-490, 145], "fitness": 261125 },
    { "position": [-31, 6], "fitness": 997 }
  ],
  "samples": [{ "position": [-517, 1203], "fitness": 1714498 }]
}
```

- `origin` is `ChunkGenerator.getOrigin`, the chunk the spawn search starts from. In 26.2 it's `ChunkPos.containing(randomState.sampler().findSpawnPosition())`, as `MinecraftServer.setInitialSpawn` does.
- `phases` are `NoiseSpawnFinder`'s best result (block x and z, y is always 0; fitness as a `long`) after each step: the start at (0, 0), `radialSearch(2048, 512)` and `radialSearch(512, 32)` (in 26.2, `Climate$SpawnFinder`'s same steps on the random state's sampler). The harness replays them through the class's private methods by reflection, and fails unless the last one is `findSpawnPosition`'s answer and lies in `origin`. Both are absent when the dimension has no spawn targets.
- `samples` is `getSpawnPositionAndFitness` at fixed positions: negatives, quart boundaries and the world border.

The final spawn block isn't written: it needs a live level (`PlayerSpawnFinder`), which the harness doesn't build. [spawn.md](spawn.md) has the algorithm, and `spyglass-biome/tests/spawn.rs` compares the files (`cargo test --release -p spyglass-biome --test spawn -- --ignored`).

## Height golden files

Structures ask the generator about terrain before any chunk exists ([terrain.md](terrain.md)). These files record its answers. One UTF-8 JSON file per seed and dimension: `oracle-out/<version>/heights/<dimension path>/<seed>.json`, named like the structure files.

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "min_y": -64,
  "height": 384,
  "regions": [
    {
      "name": "origin",
      "min": [-128, -128],
      "size": 256,
      "WORLD_SURFACE_WG": [71, 71, 72],
      "OCEAN_FLOOR_WG": [71, 71, 72]
    }
  ],
  "columns": [
    {
      "pos": [-128, -128],
      "blocks": [
        ["minecraft:stone", 70],
        ["minecraft:air", 11]
      ]
    }
  ]
}
```

- `regions` are square block regions: `origin` (−128 to 127), and 64 × 64 at `far-pos`, `far-neg`, `border-pos` and `border-neg`, as for biomes. For each heightmap, keyed by its serialization key, every column's `ChunkGenerator.getBaseHeight(x, z, heightmap, level, randomState)`, z outer and x inner. 26.4 has no `getBaseHeight`; its adapter writes `getFirstFreeHeight`, which in 26.3 returns `getBaseHeight`'s value.
- `columns` are `getBaseColumn(x, z, level, randomState)` at 64 positions on a grid over the origin region and two corners of each other region. Each is a list of runs of one block, from `min_y` up, covering the full `height`. From 26.4 a column leaves solid blocks undecided (`NoiseColumn.SOLID`, which the material rule fills later); those runs are `"solid"`, not a block id. In 26.2 a column can hold ore-vein blocks, since its `NoiseChunk`'s material rule runs the ore veinifier after the aquifer ([terrain.md](terrain.md#262-terrain)).

The level is the dimension type's height, as for structures. `cargo xtask oracle heights` takes about 90 seconds for the golden set on 16 cores: each `getBaseHeight` costs the game about half a millisecond.

## Block golden files

The blocks of whole chunks as generation leaves them before features, with no structures: what the material rule, ore veins and carvers make. One UTF-8 JSON file per seed and dimension, `oracle-out/<version>/blocks/<dimension path>/<seed>.json`, and the same without carvers in `oracle-out/<version>+no-carvers/blocks/`.

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "min_y": -64,
  "height": 384,
  "chunks": [
    {
      "chunk": [-2, -2],
      "columns": [
        [
          ["minecraft:bedrock", 4],
          ["minecraft:deepslate", 47],
          ["minecraft:air", 5]
        ]
      ]
    }
  ]
}
```

- **`chunks`:** each square of chunks in turn, z outer and x inner:
  - a 4 × 4 square around the origin (chunks −2 to 1);
  - 2 × 2 at `far-pos` (chunk 62,500), `far-neg` (−62,504), `border-pos` (1,874,995) and `border-neg` (−1,874,999), the chunks at the corners of the [biome regions](#golden-set).
- **`columns`:** each chunk's 256, x fastest within z. A column is runs of one block state from `min_y` up, covering the full `height`.
- **A state** is its block id, then its non-default properties in brackets, by name: `minecraft:grass_block[snowy=true]`.

**How the harness makes them** ([ADR 0049](../adr/0049-the-oracle-generates-chunks-with-stand-ins.md)):

- **The steps:** the generator's own chunk steps, on fresh proto chunks:
  - 26.2: `fillFromNoise`, `buildSurface` and `applyCarvers`;
  - 26.3: `buildTerrain`;
  - 26.4: noise biomes, upscaled biomes, then `buildTerrain`.
- **The glue:** each adapter's `Chunks.java` repeats what the server's status tasks do around each step: the biome steps of the chunk and its neighbours, the set of possible biomes, and the biome manager's seed.
- **The stand-ins:** the region and the structure manager are stand-ins that hand out the neighbouring chunks and no structures. There's no blending.
- **Without carvers:** the second run loads a data pack, generated from the bundle into `target/oracle/<version>/no-carvers/` (for a variant, `target/oracle/<version>/<label>/no-carvers/`, so two variants' runs don't replace each other's), that empties every biome's `carvers` list. With `--pack`, it's generated from the bundle with the packs applied and goes over them, so it has every biome as the packs give it, their own and their overrides of vanilla's, and changes only the carvers.

**Checks:**

- **Air and fluids:** an ignored test (`spyglass-terrain`'s `blocks`) compares every chunk without carvers with spyglass's [columns](terrain.md#the-column): air, water and lava must be where the column has them, and solid blocks where it's solid. The material rule mostly chooses only which solid block, and the test allows what else it does:
  - icebergs and eroded badlands pillars put solid blocks over the column's air and water;
  - the Nether's floor holes below y 32 are lava where the column is solid.
- **Carving:** in every version, the runs with carvers differ from those without only at solid blocks. Carving opens them (26.2's Nether carver to `cave_air`), and fixes the surface next to what it opens, where dirt becomes grass.
- **Determinism:** a second run writes the same bytes.

`cargo xtask oracle blocks` takes about 50 seconds per version for the golden set on 16 cores, both runs included. Each run's files take about 45 MB.

## Feature golden files

Each chunk decorated on its own, and every call decoration makes to a target feature: where, and whether it placed. One UTF-8 JSON file per seed and dimension, `oracle-out/<version>/features/<dimension path>/<seed>.json`, for the golden seeds and seed 56: a seed search for two dungeons near the spawn finds seed 56's in every supported version, and a test checks them against these files ([search.md](search.md#testing)).

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "order": [
    [],
    ["minecraft:lake_lava_underground", "minecraft:lake_lava_surface"]
  ],
  "chunks": [
    {
      "chunk": [6, -7],
      "tries": [
        {
          "feature": "minecraft:monster_room_deep",
          "pos": [109, -25, -104],
          "placed": false
        },
        {
          "feature": "minecraft:monster_room_deep",
          "pos": [111, -42, -101],
          "placed": true,
          "containers": [
            {
              "pos": [112, -42, -104],
              "table": "minecraft:chests/simple_dungeon",
              "seed": -4202396320530732365
            }
          ]
        }
      ],
      "after_neighbours": [
        {
          "feature": "minecraft:monster_room_deep",
          "pos": [109, -25, -104],
          "placed": false
        }
      ]
    }
  ]
}
```

- **`order`:** the generator's own `featuresPerStep`: each step's placed features in decoration order, by id, `null` for one written inline in a biome.
- **The targets** are the placed features `monster_room`, `monster_room_deep`, `amethyst_geode`, `desert_well`, `fossil_upper`, `fossil_lower`, `lake_lava_underground` and `lake_lava_surface`. Every call to their configured features is recorded, under the placed feature running then.
- **`chunks`:** none in a dimension where no target runs (the Nether and the End). In the Overworld, a 16 × 16 square around the origin (chunks −8 to 7), then, for the rare targets, chunks near the origin (rings outwards, up to 256 chunks away) where the feature's rarity filter passes, by the game's own `WorldgenRandom`, and the biome at the chunk's quart (2, 16, 2) lists it: 8 for the desert well, 4 for each fossil. The rarity and biome only pick chunks; their decoration is the game's.
- **`tries`:** in the order they happened: `feature` (the placed feature's id), `pos` (the origin the feature was called with), `placed`, and `containers` where the call made any: each container with a loot table (a `RandomizableContainer` block entity) within 8 blocks of the origin on each axis that the call made or changed, by position (y, then z, then x), with its `pos`, `table` and loot `seed`. Files from before the harness recorded containers have none.
- **`after_neighbours`:** the same, from a second run with the chunk's 8 neighbours decorated in full first. Files from before the second run have none.

**How the harness makes them** ([ADR 0053](../adr/0053-the-oracle-decorates-chunks-on-their-own.md)):

- **The neighbourhood:** the chunk and its 8 neighbours generated as for [block golden files](#block-golden-files), each with what the version's status tasks do after terrain (26.3 and 26.4 prime the heightmaps features read), and set to the statuses the `FEATURES` step needs. None is decorated, and there are no structures.
- **The step:** `ChunkStatusTasks.generateFeatures` repeated: 26.2 first primes the chunk's heightmaps, 26.4 drops its noise biomes; then a real `WorldGenRegion`, built by its own constructor over stand-ins for the server level, its chunk cache, the chunk holders and the server (for fossils' templates), and the generator's own `applyBiomeDecoration`.
- **The recording:** each target's configured feature in the registry is swapped for one that reports `place` and delegates: a proxy of the `Feature` interface from 26.3, a `Feature` subclass in a new `ConfiguredFeature` in 26.2. The region reports the placed feature it's generating.
- **Stopping:** at the first feature past `surface_structures`, the last step with a target, since later steps can't change what earlier ones did in the chunk.
- **The second run:** the 5 × 5 chunks around the chunk generated, then each of its 8 neighbours decorated in full (all steps, z then x ascending, each over its own 3 × 3), recording nothing, then the chunk as in the first run. No chunk is lit during features, so the stand-in light engine answers what the game's does for a column it has no light for: sky light 15 (where the dimension has it), block light 0.

**Checks:** spyglass's order, and its tries in sequence for each placed feature until one isn't exact ([features.md](features.md#tries)). A dungeon's declined calls are replayed, so its tries are compared up to the first that placed. Then placing: every call's position, result and containers on the carved chunks, compared with `tries` ([features.md](features.md#placing), [loot.md](loot.md#containers)). **Determinism:** a second run writes the same bytes.

`cargo xtask oracle features` takes 25 to 55 seconds per seed on 16 cores, most of it the second run. In 26.3's golden area, `after_neighbours` differs from `tries` in 4 of 2,684 chunks.

## Container golden files

The nearest start of each structure to the origin, and every chunk it reaches decorated on its own with structures, recording each container with a loot table that decoration made, what made it, and what the game's table fills it with ([loot.md](loot.md#containers)). One UTF-8 JSON file per golden seed and dimension, `oracle-out/<version>/containers/<dimension path>/<seed>.json`. Seed 0's Overworld in 26.3, cut to one start, one piece, one container and two of its stacks, and with no settled pieces:

```json
{
  "format": 4,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 0,
  "dimension": "minecraft:overworld",
  "starts": [
    {
      "structure": "minecraft:village_plains",
      "chunk": [17, 59],
      "bounds": [188, 50, 857, 354, 98, 1025],
      "pieces": [[262, 67, 934, 272, 75, 944]]
    }
  ],
  "chunks": [
    {
      "chunk": [17, 59],
      "containers": [
        {
          "by": "minecraft:village_plains",
          "pos": [283, 69, 944],
          "block": "minecraft:chest",
          "table": "minecraft:chests/village/village_cartographer",
          "seed": 839954437439742537,
          "slots": 27,
          "items": [
            { "id": "minecraft:paper", "count": 1, "slot": 0 },
            { "id": "minecraft:compass", "count": 1, "slot": 16 }
          ]
        }
      ],
      "settled": []
    }
  ]
}
```

- **`starts`:** for each structure with a start whose start chunk is within 64 chunks of the origin on each axis, and whose box stays within that square, the nearest (by squared chunk distance, the first of equals in z then x order): its start chunk, its box (`StructureStart.getBoundingBox`, least corner then greatest) and its pieces' boxes, before any is placed. Then, for each concentric-ring set, the starts at its ring position nearest the origin (by squared chunk distance, the first in ring order), wherever it is, for structures without one yet: there's never a stronghold within 64 chunks. And for any other set without a start there, its first start in placement chunks in squares outward beyond that, up to 1,024 chunks. Sorted by structure id. Format 2 files had neither.
- **`chunks`:** every chunk a start's box meets, in z then x order, each decorated on its own in full (every step), with every container made: a block entity that's a `RandomizableContainer` with a loot table, in the chunk or its 8 neighbours, new or with a new table or seed since the last label; or an entity in the chunk with `LootTable` in its NBT (a chest minecart). `by` is what the region was generating when it appeared (`setCurrentlyGenerating`): a structure's id or a placed feature's. Block containers under one label are by position (y, then z, then x); `pos` of an entity is the block it's in. From format 2, `slots` is the container's `getContainerSize()`, and `items` what the game's own `LootTable.fill` puts in it from its table and seed, each non-empty slot's stack as `ItemStack.CODEC` encodes it with its `slot`, as in [loot golden files](#loot-golden-files). `items` is left out where the fill asks for a biome outside the decorated region. From format 4, `settled` lists the pieces whose boxes the chunk's decoration moved, as a swamp hut's settles on the ground under it ([structure-placement.md](structure-placement.md#swamp-hut-heights)): each start decorating made, in z then x order of its start `chunk` and then by `structure` id, and each moved `piece` by index in the start's order with its `box` after decorating. A chunk whose decoration reads a chunk outside its 3 × 3 is left out, with a note on stderr: the game's `FEATURES` step has its neighbours at `CARVERS` only out to 1, and at `STRUCTURE_STARTS` out to 8, so what such a read gets depends on the order the game generated chunks in (a sculk patch spreading two chunks out, under the fixture pack for 26.2).

**How the harness makes them** ([ADR 0062](../adr/0062-the-oracle-places-structures-for-containers.md)):

- **Starts:** a fresh proto chunk for every chunk within 72 of the origin on each axis, each given its starts by the generator's own `createStructures` (`ChunkGeneratorStructureState` as the server makes it), through a real `StructureManager` built without its constructor, whose `level` is a stand-in handing out those chunks, the registries and the heights, and failing on anything else. Where a fortress, a stronghold or an end city can generate (a set among `possibleStructureSets` has one), starts are made one at a time: their piece generators keep state in static fields (a fortress's and a stronghold's piece weights, an end city's ship), which starts made at once on several threads race over. Then `createReferences` for each chunk decorated.
- **Decorating:** as the first run of [feature golden files](#feature-golden-files), with a manager in place of one without structures: the 3 × 3 chunks generated without structures, the region and `applyBiomeDecoration`. Each chunk's manager reads the references made above, and starts made again for that chunk alone: some pieces settle their state in the first chunk that places them (an ocean ruin its height), so each chunk sees its starts as made, as if it were the first decorated. The stand-in level also answers what structures' mobs ask (a structure manager, its dimension, a fresh world's difficulty: the mob's own draws, not the chunk's) and hears no sounds, and each thread has its own structure templates, whose palettes cache in plain maps.
- **Filling:** each container as it's recorded, as `RandomizableContainer.unpackLootTable` fills it when opened (a chest minecart's `unpackChestVehicleLootTable` likewise): into a `SimpleContainer` of its slots, `ORIGIN` the block's centre (the entity's position), in a stand-in level as for loot golden files, but whose biome at a block is the decoration region's (`getBiome`, the zoomed lookup). An exploration map finds no structure there; its target is the [map cases'](#locate-answers). A minecart's slots are asked of one made by its type on the region's level.
- **Determinism:** a second run writes the same bytes.
- **Not the game's:** the terrain is generated without structures, so without their terrain adaptation (`Beardifier`), as [block golden files](#block-golden-files) are. Containers placed after something that reads the blocks a structure would have changed (a village's trees, a mineshaft corridor near one) may differ from a real world's.

## Loot golden files

Every container loot table of the version filled by the game's own `LootTable.fill`, slot by slot ([loot.md](loot.md)). One UTF-8 JSON file per table, `oracle-out/<version>/loot/<table path>.json` (`chests/simple_dungeon.json`), its header on one line and then one fill a line:

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "table": "minecraft:chests/simple_dungeon",
  "slots": 27,
  "at": [0, 64, 0],
  "fills": [
    {
      "seed": -1,
      "biome": "minecraft:bamboo_jungle",
      "slots": [
        {
          "id": "minecraft:enchanted_book",
          "count": 1,
          "components": {
            "minecraft:stored_enchantments": {
              "minecraft:projectile_protection": 3
            }
          },
          "slot": 9
        }
      ]
    }
  ]
}
```

- **The tables:** every `minecraft:` table under `chests/`, `barrels/` and `dispensers/`, and `pots/`, filling a container of 27, 27, 9 and 1 slots.
- **`fills`:** 500 a table, with the seeds 1, −1, 2, `i64::MIN`, `i64::MAX`, 12,345 and −6,789,012,345, then 493 from `java.util.Random(20261104).nextLong()`, skipping 0. Each fill's `biome` is the next of the biome registry's ids in sorted order, cycling, so `location_check` meets every biome.
- **`slots`:** the filled ones, each as `ItemStack.CODEC` writes it: `id`, `count`, and `components`, only those that differ from the item's defaults, plus the `slot`.

**How the harness makes them:** the server's resources loaded as `WorldLoader` loads a dedicated server's (`ReloadableServerResources.loadResources`, then `updateComponentsAndStaticRegistryTags`, which binds the items' default components), and each table filled into a `SimpleContainer` with `LootParams` holding only `ORIGIN`, the centre of block (0, 64, 0), as `RandomizableContainer.unpackLootTable` gives it. The level is a stand-in: its server gives the loot registries, every chunk is loaded, every biome is the fill's, and an exploration map finds no structure. So 26.2's maps stay plain maps, and 26.3's are discarded.

**Checks:** `spyglass-loot`'s `every_fill_matches_the_game`, every fill slot for slot. A component equal to the item's default, which the game's patch leaves out (a goat horn's `ponder_goat_horn`, an ominous bottle's amplifier 0), compares as left out. In every supported version all 30,000 (26.2) or 31,500 fills match. **Determinism:** repeated runs of one harness build write the same bytes.

`cargo xtask oracle loot` takes about 15 seconds, most of it loading the game; the files are 17 to 18 MB a version.

## Flower files

What bone meal grows on grass ([flowers.md](flowers.md)), in two parts, in `oracle-out/<version>/flowers/`. Both have a header of `format` (1), `harness`, `version`, `data_version` and `dimension` (the Overworld).

**`providers.json`:** every bone meal feature any Overworld biome can pick, each drawn at 400 fixed positions with 8 fixed random seeds (`random_seeds`):

```json
{
  "random_seeds": [0, 1, 2, 3, 42, -7, 123456789, -9223372036854775808],
  "features": [
    {
      "feature": "minecraft:flower_plain",
      "cases": [
        {
          "pos": [40, -60, -13],
          "states": ["minecraft:dandelion", "..."],
          "next": [-1155484576, "..."]
        }
      ]
    }
  ]
}
```

- **Positions:** from `java.util.Random(0x5eedf10e7)`, a quarter each within 64 blocks of the origin, within 4,096, and within 3,000,000, at heights from −60 to 300 in turn.
- **`states`:** the provider's `getState(null, new LegacyRandomSource(seed), pos)` for each random seed, named as block files name them. **`next`:** that source's `nextInt()` afterwards, which shows whether spyglass drew as many times as the game.

**`<seed>.json`:** for each golden seed (`seed`), the biome `BiomeManager.getBiome` gives at every block of a set of patches, with each biome's bone meal features:

- **Patches:** chunk (0, 0) at each of the providers' heights, then up to 4 per biome that has bone meal features, found by scanning the chunk column at every 24th chunk out to 480: each at the first height of the scanned column the biome is at.
- **`patches`:** each a `chunk` and a `y`, and its 256 blocks' `biomes`, x fastest, as indexes into `biome_palette`.
- **`bone_meal_features`:** by biome in the palette, `getBoneMealFeatures`' ids in order, repeats kept.

**How the harness makes them:** quart biomes come from the adapter's chunk biome windows, as golden biome files' do, with each quart's y clamped to the level as a level's chunks clamp it. The zoom is the game's own `BiomeManager`, seeded with `BiomeManager.obfuscateSeed(seed)`.

**Checks:** `spyglass-feature`'s `flower_providers_match_the_game`: every state and next draw, each biome's bone meal features, and every patch block's biome, which must be among spyglass's candidates there. In 26.2, 26.3 and 26.4-snapshot-8 all 25,600 draws and about 435,000 block biomes match. `cargo xtask oracle flowers` takes about 20 seconds, most of it loading the game; the files are about 130 KB a seed, and 1.2 MB for the providers.

## Locate answers

`/locate` decides whether a structure is generated by generating chunks in a live level, which the standalone harness doesn't build. So `cargo xtask oracle locate` asks the real game ([ADR 0015](../adr/0015-locate-checks-on-a-real-server.md)).

Running Mojang's dedicated server means accepting the [Minecraft EULA](https://aka.ms/MinecraftEULA). The command writes `eula=true` into each throwaway server folder only when whoever runs it has accepted: with `--accept-eula`, or `SPYGLASS_ACCEPT_EULA=1` in the environment. Without either it stops before doing anything ([ADR 0033](../adr/0033-the-oracle-accepts-the-eula-only-when-asked.md)). The rest of the oracle starts no server and needs neither.

- For each seed in a short list (`0`, `spyglass` and the two real worlds), it starts the dedicated server (`net.minecraft.server.Main --nogui`) from the unpacked jar in `target/oracle/<version>/locate-server/<seed>/`, a throwaway directory. `server.properties` sets `level-seed`, binds port 0 on 127.0.0.1 and turns off pausing when empty.
- After the server logs `Done (`, it sends `say spyglass-case-<n>` and `execute in <dimension> positioned <x> <y> <z> run locate <structure|biome> <target>` for each case on the console, then `stop`.
- Each case's answer is the one `System chat` message between its marker and the next. The "Locating element ... took" timing line is ignored.

The cases, per dimension, from 3 positions in it:

- **Overworld:** 18 structure arguments (ids and tags for every Overworld structure kind) and 7 biomes (common, rare and underground).
- **Nether:** the fortress, the bastion, the nether fossil and the Nether's ruined portal, and its 5 biomes. The positions are roughly the Overworld's divided by 8, at heights inside the Nether.
- **End:** the end city, and its 5 biomes, from the main island and the outer islands.

- **Map cases**, on a seed's server after its locate cases: each of the version's exploration maps, every chest table entry with an `exploration_map` function ([loot.md](loot.md#maps)), filled from the Overworld's 3 positions, then from up to 2 of the seed's [golden containers](#container-golden-files) of each table that gives one, where the seed's container file exists. The server's world has a data pack, `spyglass_maps`, with a table per entry, `spyglass:map/<i>`, giving that entry alone, copied from the bundle's table without its conditions and weight, in the version's own form; its `pack.mcmeta` takes the jar's `version.json` `data_major`. A chest at (0, 100, 0) in a force-loaded chunk takes each map: `item replace` empties its first slot, `execute positioned <from> run loot replace block` fills it from the case's position, the fill's origin, and `data get block … Items[0].components."minecraft:map_decorations"` reads the target, whose `x` and `z` are the answer. The cases run in order on one world, so a map that skips known structures claims what it finds for the cases after it.

It takes under a minute per seed, and isn't part of `golden`.

**With packs**, `cargo xtask oracle locate --pack <folder|zip> --name <label>` copies the packs into each new world's `datapacks/` and enables them with `initial-enabled-packs=vanilla,file/<name>,…`, in the order given, since a pack found there but not listed is enabled in order of its id. The answers go to `oracle-out/<version>+<label>/locate/`, and the map cases' containers come from that variant's container files. The map entries come from the plain bundle's chest tables. A save enables its own packs, so `--world` can't be given with `--pack`.

**On a world save**, `cargo xtask oracle locate --world <save>` (repeatable) does the same on a **copy** of the save, made in the throwaway directory without its `session.lock`; the server never opens the save itself. `server.properties` leaves out `level-seed`, and the cases add the single player's position as a fourth origin in the player's dimension. The answers go to `oracle-out/<version>/locate/world-<folder>.json`, which also records `world_dir`, and the comparison opens the save through `inspect_save` ([world-saves.md](world-saves.md#testing)).

One UTF-8 JSON file per seed, `oracle-out/<version>/locate/<seed>.json`:

```json
{
  "format": 3,
  "version": "26.3",
  "seed": "0",
  "cases": [
    {
      "dimension": "minecraft:overworld",
      "kind": "structure",
      "target": "#minecraft:village",
      "from": [0, 64, 0],
      "answer": [272, null, 944],
      "found": "minecraft:village_plains",
      "message": "The nearest #minecraft:village (minecraft:village_plains) is at [272, ~, 944] (982 blocks away)"
    }
  ],
  "maps": [
    {
      "table": "minecraft:chests/shipwreck_map",
      "function": {
        "type": "minecraft:exploration_map",
        "decoration": "minecraft:red_x",
        "destination": "#minecraft:on_treasure_maps",
        "skip_existing_chunks": false,
        "zoom": 1
      },
      "from": [0, 64, 0],
      "target": [9, -343],
      "message": "… 0, 100, 0 has the following block data: {+: {rotation: 180.0f, x: 9.0d, z: -343.0d, type: \"minecraft:red_x\"}}"
    }
  ]
}
```

`maps`, from format 3, are the map cases in the order they ran: the entry's table and its function as the table writes it, the position it was filled from, and the target's block x and z, or null where the map marks nothing. A save's file has none.

`seed` is the text given to the server, or the save's seed as text. `dimension` is the case's dimension, which `from` and `answer` are in. Format 1 files have one `dimension` for the whole file, always the Overworld. `answer` is null when the game found nothing; its y is null where the game prints `~`. `found` is the structure or biome named in the message. [locate.md](locate.md#testing) has the Rust-side comparison.

## Order files

Whether the order chunks are decorated in can be known around the spawn depends on what the game does there, so `cargo xtask oracle order` records it ([ADR 0073](../adr/0073-the-oracle-joins-a-stand-in-player.md); background in [decoration-order.md](../research/decoration-order.md)). It runs the dedicated server, so it needs the EULA accepted as [`locate`](#locate-answers) does.

For each seed (the golden seeds, those given with `--seed`, and `--random N` more from a fixed SplitMix64 sequence) and each of `--runs` runs (default 2):

- A throwaway folder, `target/oracle/<version>/order-server/<seed>/<run>/`, gets `eula.txt` and `server.properties` as for `locate`, with `level-seed` and `view-distance` (`--view-distance`, default 10). It's deleted once the run's file is written, and kept with its `join.log` if the run fails.
- The harness's `spyglass.oracle.Join` runs there, in a JVM with `--add-opens java.base/java.lang=ALL-UNNAMED` and, with `--cpus N`, `-XX:ActiveProcessorCount=N`. It starts `net.minecraft.server.Main --nogui --jfrProfile` in the same JVM, finds the server through the server thread's task, and waits until it's ready.
- Unless `--no-join`, it joins one player, `spyglass` with its offline UUID: `PrepareSpawnTask` is started and ticked until it's ready, then `spawnPlayer` places the player on a `Connection` over Netty's `EmbeddedChannel`. Everything the server sends it is dropped, except that each `ClientboundKeepAlivePacket` is answered with a `ServerboundKeepAlivePacket`. It waits until every chunk within the view distance of the player's chunk is loaded in full, then 2 seconds more. The run fails if the player is removed first, or any stage takes over 5 minutes.
- It stops the server, then the profiler (`JvmProfiler.stop`, as `/jfr stop` does), and reads the recording's `minecraft.ChunkGeneration` events.

One UTF-8 JSON file per run, `oracle-out/<version>/order/<seed>/<run>.json`, where `<run>` is `run<n>`, then `-cpus<N>` with `--cpus`, then `-startup` with `--no-join`:

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "seed": 1,
  "processors": 16,
  "player": { "chunk": [9, 9], "pos": [153, 71, 153] },
  "view_distance": 10,
  "features": [
    {
      "chunk": [11, 9],
      "start_ns": 0,
      "duration_ns": 80577000,
      "thread": "Worker-Main-2",
      "startup": true
    }
  ]
}
```

`features` holds every Overworld event whose `status` is `minecraft:features`, by start time. `start_ns` is from the first one's start, `thread` the event's Java thread, and `startup` whether it started before the server was ready. `processors` is what the JVM saw. `player` and `view_distance` are left out with `--no-join`.

### Replayed orders

`cargo xtask oracle replay` decorates each recorded order again in the standalone harness, to see which answers the order changes. Startup-only files are skipped. For each order file it writes `oracle-out/<version>/order-features/<seed>/<run>.json`, in the [feature golden files](#feature-golden-files)' header form, with `order_file`, and `chunks` in the recorded order:

- **`tries`:** the chunk's target features' calls decorated on its own, as in the feature golden files.
- **`replayed`:** the same calls, from decorating every chunk of the order in turn over one shared set of chunks: every chunk of the order and its 8 neighbours generated through the step before features, with no structures, as [feature golden files](#feature-golden-files) are, and each chunk decorated in full when its turn comes (`GameApi.decorateInOrder`).

`cargo xtask order-report` prints how often two runs of a seed agree on the order and on the spawn chunk, and how many chunks' replayed calls differ from those on their own and between runs, by distance from the spawn chunk and by feature.

## Portal files

Which portal a trip lands at is gameplay code, so `cargo xtask oracle portals` plays cases through the game's own portal code on its running server ([ADR 0076](../adr/0076-the-oracle-drives-the-game-s-portal-code.md); the behaviour is [portals.md](portals.md)). It runs the dedicated server, so it needs the EULA accepted as [`locate`](#locate-answers) does. It doesn't take `--pack` yet.

- **The cases** come from the xtask: one layout of each constructed kind and `--random N` (default 40) random layouts from a fixed SplitMix64 sequence, written to `target/oracle/<version>/portals-server/cases.json`. The constructed kinds are:
  - `radius-in` and `radius-out`: a block at the search's radius (at the square's corner) and one past it, each way, into the Overworld and the Nether; `height`: a block 100 above the exit;
  - `y-tie`: equal distance, the lower block wins; `chunk-tie-z` and `chunk-tie-x`: equal distance and height in different chunks; `section-tie`: three in one section;
  - `border-outside` and `border-inside`: candidates at a small Nether border's edges, whole and half-block; `border-clamp`: trips aimed past it; `y-unclamped`: a trip from y 300;
  - `stale`: a record whose block is stone; `end`: a trip from the End; `built`: a trip with no portal in range.

  A random layout has 2 to 6 portals of 1 to 4 by 1 to 5 blocks in the Overworld (within 200 blocks of the origin) and in the Nether (within 25), none touching; six searches in each; and five trips from inside each portal a player can stand in: the low and high corners of its standing range and three positions at random.

- **The run** is `spyglass.oracle.Portals` in that folder, with `server.properties` as for `locate` plus a void superflat Overworld (`level-type=minecraft:flat`). It starts the server in its JVM, finds it as `Join` does, puts a recording `PortalForcer` in each level, and plays each layout on the server thread: borders set, portals placed with `setBlock`, stale records added, searches through `findClosestPortalPosition`, trips through `getPortalDestination` for a marker entity, and everything removed afterwards, the portals the game built included. The game adds a block's record in a task of its own, so setting up, answering and undoing are separate server tasks, and the answers check every placed block has its record first. The folder is deleted once the file is written, and kept with its `portals.log` if the run fails.

One UTF-8 JSON file, `oracle-out/<version>/portals/portals.json`: the cases file with a header and the answers added.

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "layouts": [
    {
      "name": "border-clamp",
      "kind": "border-clamp",
      "borders": [
        {
          "dimension": "minecraft:the_nether",
          "center": [0.5, 0.0],
          "size": 63.0
        }
      ],
      "portals": [
        {
          "dimension": "minecraft:overworld",
          "axis": "x",
          "corner": [1000, 70, 0],
          "width": 2,
          "height": 3
        }
      ],
      "stale": [],
      "searches": [
        {
          "dimension": "minecraft:the_nether",
          "exit": [28, 70, 0],
          "found": [23, 70, 0]
        }
      ],
      "trips": [
        {
          "dimension": "minecraft:overworld",
          "pos": [1001.0, 70.0, 0.5],
          "portal": 0,
          "to": "minecraft:the_nether",
          "exit": [31, 70, 0],
          "found": [31, 72, 3],
          "built": false,
          "transition": true
        }
      ]
    }
  ]
}
```

- A search's `dimension` is the one searched; `found` is the block the game found, or null.
- A trip's `dimension` is where it starts, inside portal `portal` of the layout. `to` and `exit` are what the game searched from, `found` what it found, `built` whether it built a portal, and `transition` whether it returned one.

`portal_links_match_the_game` in `crates/spyglass/tests/portals.rs` compares them: each trip's target must be the game's, each certain link must be the game's block, and each tie must hold it. Only random layouts and section ties may be tied, and section ties must be. It fails if a kind is missing.

**A save's portals.** `cargo xtask oracle portals --world SAVE` (repeatable) plays a copy of a save instead, which must have been last played in the harness's version. The save is copied, without its `session.lock`, into `target/oracle/<version>/portals-world/world` and opened by the server as its level (`level-name=world`, with the same properties otherwise and no generator settings). The cases are one layout, `world`, of kind `world`: `existing`, each portal record `spyglass_world::poi` reads in the three dimensions, and a trip from the middle of each of those blocks, at its bottom, with its block as `entry`. The harness checks each existing block instead of placing it, adding `portal`: whether it's still a portal block; a trip whose `entry` isn't one is marked `skipped`. The file is `oracle-out/<version>/portals/world-<folder>.json`, with the save's path added as `save`.

`a_save_s_portal_links_match_the_game` reads each such file's save as spyglass does (`SaveReport::portals`, its borders included) and requires every record to be a portal on the server, every trip to aim where `Game::portal_target` does, and to land where `portal_link` among the save's portals says, or build one where it finds none. It reads a save on this machine, so neither `cargo xtask oracle-test` nor CI runs it: run it with `cargo test --release -p spyglass --test portals -- --ignored a_save_s`.

## Probe files

Golden files hold biomes only. Porting the layers underneath (random sources, noise) needs the game's raw values, so `cargo xtask oracle probe` writes them into `oracle-out/<version>/probe/`, and `golden` regenerates them too. Like golden files, they're generated locally and never committed ([ADR 0008](../adr/0008-game-derived-test-values-stay-local.md)). The Rust tests that read them are `#[ignore]`d.

Each file is UTF-8 JSON:

```json
{
  "format": 1,
  "harness": 1,
  "version": "26.3",
  "data_version": 5023,
  "cases": [
    {
      "test": "next_int_bounded",
      "kind": "xoroshiro",
      "seed": -1,
      "bound": 7,
      "type": "i64",
      "values": [3, 0, 6]
    }
  ]
}
```

A case names what was called (`test`, and `method` where a test has several), carries every parameter needed to reproduce it, and lists the results. The Rust side replays the cases it finds, so the seed and point lists live only in the harness. `type` says how to read `values`:

| `type` | Values                                                                                  |
| ------ | --------------------------------------------------------------------------------------- |
| `i64`  | JSON integers. `int` results are widened; booleans are 0 or 1.                          |
| `f32`  | Hex strings of the raw bits, 8 digits (`Float.floatToRawIntBits`).                      |
| `f64`  | Hex strings of the raw bits, 16 digits (`Double.doubleToRawLongBits`).                  |
| `text` | One string, e.g. the game's own `parityConfigString` description of a noise or factory. |

Floating-point inputs (`point`) are hex `f64` bits too, so nothing depends on decimal parsing. Parameters: `seed` (a `long`), `kind` (`xoroshiro` for `XoroshiroRandomSource`, `legacy` for `LegacyRandomSource`, each from `new ...(seed)`, and `worldgen` for `new WorldgenRandom(new XoroshiroRandomSource(seed))`), `bound`, `pos` (block `[x, y, z]`), `name` (a string hashed by `seedFromHashOf`, or a noise id).

**`rng.json`** covers `RandomSupport` (`mix_stafford13`, `upgrade_seed_to_128bit`, `upgrade_seed_to_128bit_unmixed`, `seed_from_hash_of`), and for each kind and seed a fresh source per sequence: `next_long`, `next_int`, `next_int_bounded`, `next_float`, `next_double`, `next_gaussian`, `next_boolean` (8 values each), `gaussian_interleaved` (Gaussian, long, Gaussian, Gaussian, `nextInt(10)`, with Gaussians as raw `f64` bits), `consume_count_5` (two longs after `consumeCount(5)`), `fork` (two longs from the fork, then two from the parent), and from `forkPositional()`: `positional_parity`, `positional_at` and `positional_from_hash_of` (two longs each). `decoration_seed`, for each seed and `pos`, on a `worldgen` source: `setDecorationSeed(seed, x, z)`'s result and the next long, then for `setFeatureSeed` with index and step `(0, 0)`, `(7, 3)` and `(2³¹ − 1, 10)`, a long and `nextInt(16)` after each.

**`noise.json`** has, for each golden seed: `perlin` (a `PerlinNoise` built from `new XoroshiroRandomSource(seed)`) and `perlin_parity`; and for each overworld climate noise (`temperature`, `vegetation`, `continentalness`, `erosion`, `ridge`, `offset`) as `RandomState` creates it, `normal_noise` and `normal_noise_parity`. Samples have `method` `get_3d` or `get_2d`, one point each.

**`density.json`** has, for each golden seed, using the overworld's noise settings:

- `density`: every named density function in the registry (`name`, e.g. `minecraft:overworld/offset`), in id order, at each block `pos`, via `RandomState.sampleBlockValueUncached`;
- `climate`, at quart `pos`, from `RandomState.createClimateSampler` as chunk generation builds it: `method` `floats` (the six values, `f32`) and `target` (the six quantized longs of `Climate.Sampler.sample`);
- for each of four chunks (`pos` is `[chunk x, 0, chunk z]`, full overworld height): `climate_volume_vs_point`, the number of cells where the game's volume path and point path differ for any of the six functions, and `climate_digest`, every climate float in the chunk hashed as `h = h·1000003 + bits` (wrapping `long`, `bits` the float's raw bits as unsigned, starting from `h = 1`), over quart cells with y outermost, then z, then x, and the six values in order;
- `density_column`: every named function through the volume path, over a column of blocks as `NoiseBasedChunkGenerator.iterateNoiseColumn` samples `final_density` (a 1 × `height` × 1 volume from block `pos`, the noise settings' `min_y` and `height`, in a fresh caching context with nothing blending and no structures), at eight columns, hashed as above over the volume's values y fastest, then x, then z, each read through `DensityVolume.indexUnchecked`: the buffer's own layout isn't fixed (26.4-pre-2 stores z before x), so the order is the coordinates', not the buffer's. For `minecraft:overworld/final_density`, `density_column_values` has the column's floats too, from the bottom up;
- `density_chunk`: `final_density` over each of the four chunks, 16 × `height` × 16 blocks from `pos`, hashed the same way.

Then the same for the Nether and the End, each case with a `dimension` (cases without one are the overworld's), with each dimension's noise settings and seeded `RandomState`:

- `density` and `density_column` for the dimension's own named functions (`minecraft:nether/…`, `minecraft:end/…`) and for its noise router's seven entries, written inline in its settings and named `noise_router.<entry>` (e.g. `noise_router.final_density`);
- `density_chunk` for `noise_router.final_density`;
- `climate` with method `floats` at the same quarts;
- `climate_digest` per chunk, over the dimension's full height: `pos` is `[chunk x, quart min y, chunk z]` and `height` the height in quarts.

**`terrain.json`** has, for each golden seed and each of the eight columns, the aquifer as `iterateNoiseColumn` builds it (a `NoiseChunk` over the 1 × `height` × 1 column from `pos`, with no beardifier and nothing blending, and the generator's fluid picker): `aquifer_column`, with `computeSubstance` asked about every block from the top down, the `text` value holding one letter per block from the bottom up (`s` for nothing, i.e. the default block, `a` air, `w` water, `l` lava). `method` `final_density` passes each block's density from the column's `final_density`; `fixed` passes one `density` (hex `f64` bits) everywhere: −1, −0.02 and 0, for fluid levels, barriers and the boundary.

### 26.2's probe cases

26.2 has a different evaluator ([density-functions.md](density-functions.md#262-evaluation), [noise.md](noise.md)), so its adapter writes its own cases into the same three files, from the same seeds, points, blocks, quarts, columns and chunks. `rng.json` is the core's, the same in every version. Values are `f64` wherever 26.2 computes in `f64`. Digests are as above but over `f64` raw bits (`h = h·1000003 + bits`, wrapping `long`, from `h = 1`).

**`noise.json`** (26.2), for each golden seed:

- `improved_noise_parity` and `improved_noise`: one `ImprovedNoise` from `new XoroshiroRandomSource(seed)`. `method` `noise` is `noise(x, y, z)` (a `point` of 3). `noise_smeared` is `noise(x, y, z, yScale, yMax)` (a `point` of 5), with the pairs (1, 0.5), (0.05, −1), (2.5, 10⁹) and (0.001, 0) at every point.
- `perlin_noise_parity` and `perlin_noise`, octave sets. `kind` `new` is `PerlinNoise.create(new XoroshiroRandomSource(seed), -4, 1.0, 0.5, 0.0, 2.0)`, the initialization `NormalNoise` uses. `legacy` is `PerlinNoise.createLegacyForBlendedNoise(new LegacyRandomSource(seed), rangeClosed(-7, 0))`, `BlendedNoise`'s. `method` `get_3d` is `getValue(x, y, z)`; `get_smeared` is `getValue(x, y, z, yScale, yMax)` with the pairs above.
- `normal_noise_parity` and `normal_noise` (`method` `get_3d`, `getValue(x, y, z)`; 26.2 has no 2D sample). `kind` `create` is the six overworld climate noises as `RandomState.getOrCreateNoise` makes them (`NormalNoise.create` from the settings' positional factory, hashed by the noise's id). `legacy_nether_biome` is `minecraft:nether/temperature` and `minecraft:nether/vegetation`, made by `NormalNoise.createLegacyNetherBiome(new LegacyRandomSource(seed + 0 or 1), parameters)`, as `RandomState`'s noise wiring makes them in every dimension.
- `simplex_noise`: the End islands' `SimplexNoise`, from `new LegacyRandomSource(seed)` after `consumeCount(17292)`. `method` `get_2d` is `getValue(x, z)` (a `point` of 2: the point's x and z), `get_3d` is `getValue(x, y, z)`.
- `blended_noise`: `old_blended_noise` with the overworld's parameters (`xz_scale` 0.25, `y_scale` 0.125, `xz_factor` 80, `y_factor` 160, `smear_scale_multiplier` 8), built as `new BlendedNoise(random, …)` and computed at each block `pos`. `kind` is how `RandomState` seeds it: `xoroshiro` from `new XoroshiroRandomSource(seed).forkPositional().fromHashOf("minecraft:terrain")`, `legacy` from `new LegacyRandomSource(seed)`.

**`density.json`** (26.2), for each golden seed: the overworld (cases without `dimension`), then the Nether and the End (with it), each with its own settings and `RandomState`.

- `density` (`f64`): `compute(SinglePointContext(pos))`, outside any `NoiseChunk`, where cache and interpolation markers are transparent. It covers every named function (for the overworld, the whole registry; for the Nether and the End, their own), wired to the seed by `RandomState`'s own noise wiring (`RandomState$1NoiseWiringHelper`, built by reflection). It also covers each of 26.2's fifteen router entries from `RandomState.router()`, named `noise_router.<entry>`: `barrier`, `fluid_level_floodedness`, `fluid_level_spread`, `lava`, `temperature`, `vegetation`, `continents`, `erosion`, `depth`, `ridges`, `preliminary_surface_level`, `final_density`, `vein_toggle`, `vein_ridged` and `vein_gap`.
- `climate` at quart `pos`, from `RandomState.sampler()` (markers stripped, no `NoiseChunk`), which the spawn search and structures sample. `method` `doubles` is the six functions' `f64` values at the quart's block, before `Climate.Sampler.sample` narrows them to `float`. `target` is `sample`'s six quantized longs.
- `noise_chunk_climate_digest`, per chunk (`pos` is `[chunk x, quart min y, chunk z]`, `height` in quarts): the sampler chunk generation uses, the chunk's `NoiseChunk`'s `cachedClimateSampler`, at every quart of the chunk's full height. It's hashed over cells with y outermost, then z, then x, and the six `f64` values in order. `noise_chunk_climate_vs_point` (`i64`) counts the values there that differ from `RandomState.sampler()`'s. Only a flat cache over a function that depends on y could make one.
- `noise_chunk_density_column` (`name` `noise_router.final_density`, `f64`): final density as `NoiseBasedChunkGenerator.iterateNoiseColumn` interpolates it, at each of the eight columns. That's a `NoiseChunk` one cell wide at the column's cell (no beardifier, nothing blending), walked cell by cell and block by block from the top as the generator walks it, with `getInterpolatedDensity` at each block. The values run bottom up from `pos` (y is the lowest whole cell's), for `height` blocks.
- `noise_chunk_density_chunk` (`i64`): final density over each of the four chunks as `doFill` walks the chunk's `NoiseChunk` (cells x, then z, then y from the top; blocks y from the top, then x, then z), hashed in index order: y fastest, then x, then z. `pos` is the chunk's lowest block, `height` the walked height.

**`terrain.json`** (26.2) has `noise_chunk_aquifer_column`: the overworld's aquifer as `iterateNoiseColumn` asks it, on a fresh walk like `noise_chunk_density_column`'s for each case. It's `computeSubstance(noiseChunk, density)` at every block from the top down, with the positioned `NoiseChunk` itself as the context, as the generator's material rule calls it. `method` `final_density` passes `getInterpolatedDensity`; `fixed` passes one `density` (−1, −0.02 or 0). The `text` value is one letter per block, bottom up, as for `aquifer_column`.

## Packs

`--pack <folder|zip>` (repeatable, lowest first) and `--name <label>` load data packs over the vanilla one in any harness command, and write its files under the version name `<version>+<label>`, into `oracle-out/<version>+<label>/`. The xtask passes that name to the harness as the `spyglass.oracle.version` system property, which the files' `version` records; the harness alone names a run `<version>+<file name>` for each pack. The harness loads each pack as the game loads a world's ([data-packs.md](data-packs.md#the-games-rules)): a folder or a zip, through `Pack.readMetaAndCreate` (a pack the game wouldn't load is an error) and `Pack.open`, so its overlays and filter apply, then `MultiPackResourceManager` over all of them. The xtask records the packs, as absolute paths, in `oracle-out/<version>+<label>/packs.json`.

`oracle-test` treats `<version>+<label>` as a version wherever `bundles/<version>` and that `packs.json` exist, after `<version>` itself. Its comparisons open the plain bundle with the same packs applied (`spyglass_oracle::open_bundle`, `packs`), so what's checked is spyglass's reading of the packs, overlays, filters and merged tags included. The CLI's comparisons don't pass packs, and are skipped for a variant without its own inputs.

## The test pack

Some forms the game accepts aren't in its vanilla data: 26.4-snapshot-6's [`domain_warp`](density-functions.md#domain_warp), [gradient anchors](density-functions.md#gradient-anchors) and [corner constraints](structure-placement.md#corner-constraints); and older ones, 26.3's [`dimension_origin`](structure-placement.md#dimension-origin) placement and pool elements' `override_liquid_settings`. spyglass supports them because data packs written for a supported version must load ([ADR 0026](../adr/0026-how-game-versions-coexist.md)), and the oracle checks them with a data pack of its own ([ADR 0030](../adr/0030-a-test-pack-for-forms-vanilla-doesnt-use.md)): `oracle/testpack/`, committed, since it's spyglass's JSON. It names only vanilla noises, density functions and templates by id, so no game data is in it ([ADR 0008](../adr/0008-game-derived-test-values-stay-local.md)). Its namespace is `spyglass_test`.

`cargo xtask oracle test-pack --game-version <id>` runs for the versions the pack loads in, which `oracle/testpack/data-versions` lists as data-version ranges in the adapters' format ([ADR 0027](../adr/0027-oracle-harness-across-versions.md)): 26.4-snapshot-6 on. For any other version it stops with an error, since the game would reject the pack. It:

runs the harness's `probe` and `structures` with the pack loaded ([above](#packs)), into `oracle-out/<id>+testpack/`, and records it there in `packs.json`. Its `pack.mcmeta` covers every format from 82 on, so the game loads it in every version spyglass supports.

The probe samples every named function, the pack's included, as it does the vanilla ones, and the pack's also over whole chunks (`density_chunk`), since a warp's volume path depends on the volume's shape. The structure files cover the pack's structure sets as any other: a village whose start elements have corner constraints, one of them with `override_liquid_settings`, and igloos placed at the dimension origin, which the golden regions hold for every golden seed. The [checkerboard biome source](biome-lookup.md#checkerboard-source) isn't in the pack: it would have to replace a Default-preset dimension, and with it every other comparison the pack makes.

`oracle-test` then treats `<id>+testpack` as a version, applying the pack over `bundles/<id>/` ([above](#packs)). Until 2026-11-11, the comparisons read a bundle merged with the pack instead; with the pack applied, the same tests pass.

## The fixture pack

The test pack adds forms vanilla doesn't use; the fixture pack overrides what vanilla has, so every comparison runs with a pack that changes its answers. Overriding a vanilla file means starting from it, and vanilla's files can't be committed ([ADR 0008](../adr/0008-game-derived-test-values-stay-local.md)), so the pack is generated from the user's own bundle: `cargo xtask oracle fixture-pack --game-version <id>` writes it into `target/oracle/<id>/packs/overrides/`, then runs `golden` with it loaded (`--name overrides`), into `oracle-out/<id>+overrides/` ([ADR 0072](../adr/0072-data-packs-as-layers.md)). `--only-pack` writes the pack alone. Its feature files also cover the seeds the two-dungeon search finds under the pack (2, 22, 38 and 69, besides 56), so that test has its inputs. The program is `xtask/src/fixture_pack.rs`. The pack changes:

| What                                                         | Seen by                                  |
| ------------------------------------------------------------ | ---------------------------------------- |
| `minecraft:temperature`'s second amplitude, 0 to 0.75        | probe, biomes, structures, spawn, locate |
| `overworld/continents`' `xz_scale`, 0.25 to 0.3              | probe, heights, blocks, biomes           |
| the Overworld's `sea_level`, 63 to 72                        | heights, blocks                          |
| `ore_iron`'s size, 9 to 14                                   | features                                 |
| `monster_room`'s placed count, 10 to 40                      | features, containers                     |
| `chests/simple_dungeon`'s first pool, two more rolls at most | loot, containers                         |
| `has_structure/village_plains`, only `minecraft:forest`      | structures                               |

and reads them through each part of a pack the game has:

- **an overlay that applies**, `spyglass_applies` (the version's format), holding the temperature noise, over a decoy at the root with the amplitude 0.25;
- **an overlay that never applies**, `spyglass_never` (formats 82 to 83), holding Overworld noise settings that wouldn't load;
- **a filter** hiding vanilla's `has_structure/village_plains`, so the pack's own is the whole tag, where merging would have kept vanilla's members too.

So a reader that ignored the overlays, applied the wrong one, or merged instead of filtering would differ from the game. And a pack spyglass silently didn't apply would fail, since each comparison's answers differ from vanilla's under the pack.

For 26.3 (2026-11-11), 56 of the 69 comparisons have inputs without the server's; `/locate`'s need `cargo xtask oracle locate --pack target/oracle/26.3/packs/overrides --name overrides` ([above](#locate-answers)), and the CLI's don't pass packs. With the pack applied, all 56 pass (2026-11-12), and with the locate files all 59 (2026-11-13), where about half of each seed's 120 answers and most map targets differ from vanilla's. For 26.2 and 26.4-snapshots 5 to 8, all 56 or 57 pass with the pack (2026-11-13). The pack moved seed −1's pillager outpost so that its overgrown watchtower kept its copy of the chest, which replaces the watchtower's and draws the second loot seed; spyglass answered the first chest until a container placed over another replaced it. With the same files and `packs.json` emptied, so spyglass answers for vanilla, every comparison with the game fails: probe, noise, density, biomes, structures with and without terrain, spawn, heights, aquifer, blocks with and without carvers, features, tries, placing, layouts, containers and loot. Only the self-consistency tests pass.

The run found one fault the vanilla golden seeds never reached. Under the pack, seed −1's first stronghold ring position is tie-dependent. Locate gave both chunks the game may use, but containers were answered in spyglass's chunk only, and as certain. Container and structure-piece answers now take a ring's alternatives too, as candidates (`Starts::possible_starts_in`).

## Independent check: real world saves

Every chunk in a save that has reached the biomes generation step stores the biomes the game generated, at quart resolution. Comparing the harness against saves made in the target version, with the Default preset and no worldgen datapacks, checks the harness independently of itself. Ties are allowed, as above.

`check-save` reads the seed from `data/minecraft/world_gen_settings.dat` (`data.seed`, where 26.x keeps it), and the chunks from `dimensions/<namespace>/<path>/region/` with the game's own `RegionFile` and `NbtIo`. It compares every stored cell of every chunk whose status is `biomes` or later.

| World seed             | Chunks | Cells compared | Tied cells | Save chose another tied biome | Unexplained |
| ---------------------- | -----: | -------------: | ---------: | ----------------------------: | ----------: |
| `-4893098694207956070` | 29,416 |     45,182,976 |     39,983 |                        17,679 |           0 |
| `2514887864703934023`  |  8,199 |     12,593,664 |     11,587 |                         4,608 |           0 |

## CI

CI isn't set up yet. When it is:

- Install a JDK of the target major (Temurin through `actions/setup-java`).
- Let `cargo xtask oracle golden` download the server jar from Mojang during the run. Nothing derived from the game is committed or stored as an artifact that outlives the run.
- Cache the jar cache directory (`--cache-dir`) keyed by the jar's SHA-1 from the version JSON, so the 60 MB download happens once per version.
- Generating the golden set takes about a minute on a few cores. Golden files could be cached the same way, keyed by jar SHA-1 plus a hash of `oracle/`.
