# Prior art

## Seed-map tools

- [cubiomes](https://github.com/cubitect/cubiomes) / [Cubiomes Viewer](https://github.com/cubitect/cubiomes-viewer): the standard open-source reference implementation for algorithms and features. Per-version tables are hand-ported, so support for new releases lags. That gap is spyglass's main reason to exist. Compared feature by feature [below](#cubiomes-compared).
- **Chunkbase:** the most widely used web tool, closed-source. Useful as a feature checklist only.
- [slime_seed_finder](https://github.com/Badel2/slime_seed_finder): Rust seed finder with a WebAssembly biome viewer. Reference for search architecture and the 48→64-bit seed-extension trick.
- **Amidst:** older Java map viewer that ran against the user's own jar. Precedent for spyglass's local-extraction licensing approach.

## cubiomes compared

Read 2026-11-21: the cubiomes README, `finders.h`, `quadbase.h` and `biomes.h`; the Viewer's README, releases and its `search.h`, `search.cpp`, `scripts.cpp`, `tabbiomes.cpp` and `tabstructures.cpp`. cubiomes is a C library (MIT); the Viewer is Qt and C++ (GPL-3.0), so nothing of the Viewer's is copied into spyglass.

**Versions don't overlap.** cubiomes has layered generators up to 1.17 and noise generators from 1.18; its newest enum is `MC_1_21_WD`, the 2024 Winter Drop. The newest commits on its master, and the Viewer's latest release (4.1.2, "up to 1.21"), are from November 2024, as far as the pages show. spyglass supports 26.2 onward. 26.2 still evaluates density the 1.21 way, and 26.3 rewrote it ([ADR 0026](../adr/0026-how-game-versions-coexist.md)), so cubiomes' 1.21 code doesn't carry over to 26.3.

**Exactness.** cubiomes says it "mimics" the game. It generates no blocks, so in 1.18 and later desert pyramids, jungle temples and mansions that terrain would rule out are false positives, and the Viewer estimates heights from biomes and climate. Spawn before 1.18 is a biome-based estimate. spyglass checks against the game, terrain and jigsaw bounds included.

**What spyglass has that cubiomes doesn't:** a chunk's blocks (surface rules, ore veins, carvers), features as the game decorates, loot, world saves (settings, data packs, generated chunks, stored structures, opened chests, portal links), flower fields, portal linking, markers and saved seeds, `--json` from the same library as the viewer, and ranked search with preferred constraints. The Viewer's conditions only pass or fail.

**What cubiomes has that spyglass doesn't:**

- **Versions** from Beta to 1.21.
- **Quad-structure search.** Random-spread positions are Java LCG draws from `seed + regX·341873128712 + regZ·132897987541 + salt`, so they depend on the lower 48 bits, and the four regions around a corner are related linearly (`moveStructure`). For swamp huts (spacing 32, separation 8, salt 14357620, the same in 26.x's bundles), a close quad constrains the lower 20 bits too: `quadbase.h` lists the 20-bit values that allow one, salt subtracted: 3 "ideal", 4 "classic", 10 "normal" (in range of one AFK spot with a fall chute) and 28 "barely" (bounding boxes within 128 of one spot). That leaves about 2²⁸ 48-bit bases to try for each, against 2⁴⁸. `isQuadBaseFeature24` rejects most of them with four `nextInt(24)` comparisons, about 1 in 100 million reaching the sphere test, and `getOptimalAfk` finds the AFK spot from the huts' sizes (7, 7, 9). Monuments (spacing 32, separation 5, triangular) get no 20-bit shortcut; the Viewer ships precomputed lists of 90% and 95% quad-monument bases instead. `searchAll48` runs any 48-bit check over the space, or a subset of its lower bits, on threads, and saves its hits.
- **A condition tree.** Each condition is tested relative to its parent's position, and conditions at one position must all hold. Helpers add OR (`F_LOGIC_OR`), NOT (`F_LOGIC_NOT`), ×8 and ÷8 for the Nether, and a spiral that steps a test position across an area. Every condition has a fast 48-bit pass, then the full one.
- **Lua conditions.** A script defines `check(seed, at, nodes)`, optionally `check48` for the fast pass, with `getBiomeAt` and `getStructures(type, x0, z0, x1, z1)` to call, and returns the position it triggered at.
- **Climate filters:** limits on the climate noises at a point, the share of noise samples in a range, and the location of a climate extreme or a biome's center.
- **Analysis tabs**, per seed for the current seed or the matching list: biome cell counts over an area at a scale (sampled at random when the area is large), biome centers with their sizes, structure counts and positions by type, and quad huts and monuments with their AFK spot and radius. Each exports to CSV.
- **Speed where estimates are enough:** a fast `estimateSpawn`, the first stronghold to ±112 blocks from the 48-bit seed alone, and biomes at 1:256.
- **Reach:** about 1,700 stars, Flathub and AUR packages, and translations.

The four gaps worth closing are milestones on the [roadmap](../roadmap/README.md): quad structures, logic in queries, area statistics, and 1.21 versions.

## Rust Minecraft projects

- [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin): Rust server whose `pumpkin-world` reportedly ports vanilla's noise router and density functions. Assess its parity and whether parts can be reused before writing terrain from scratch.
- [Azalea](https://github.com/azalea-rs/azalea) / [Valence](https://github.com/valence-rs/valence): templates for generating per-version code and data from the game.
- `fastanvil`: reads region files, which is useful for comparing against real saves.
- [Horizon](https://github.com/horizon-rust/horizon) (MIT): Java Edition 26.3 rewritten in Rust, generation included, checked against vanilla by its own differential harnesses. Its results are its claims, not an oracle; the leads below need spyglass's own measurement. Read 2026-11-11:
  - **`Math` by platform.** `horizon_core::jmath` models which methods HotSpot makes intrinsics: on x86-64, `sin`, `cos`, `tan`, `exp`, `log`, `log10` and `pow` are Intel's stubs, correctly rounded for all but about 0.1% of arguments; `atan2`, `atan`, `asin`, `acos` and `hypot` are fdlibm everywhere; on AArch64, `sin` and `cos` are fdlibm with fused multiply-adds. Microsoft's libm, which spyglass's Windows build calls, rounds `sin` and `cos` unlike Intel's for about 3% of arguments, which fits [ADR 0012](../adr/0012-java-trig-results-that-depend-on-the-platform.md)'s measurement. It has correctly rounded `sin`, `cos` and `log` in double-double arithmetic, and fdlibm 5.3 in Rust. Matching HotSpot this way could settle the float call sites that are unchecked today ([ADR 0068](../adr/0068-float-functions-and-more-clippy-lints.md)), and make spyglass's own builds agree across platforms.
  - **Decoration order.** `worldgen::decoration_order` replays vanilla's chunk scheduler around a standing player. It agrees with vanilla about as well as two vanilla runs agree with each other, which differ on about 6% of neighbouring chunk pairs, measured from JFR `minecraft.ChunkGeneration` events. spyglass measured the same events around the spawn of new worlds, with a player joined, on 2026-11-14 ([decoration-order.md](decoration-order.md#measurements)): two runs differ on about 8 to 9% of neighbouring pairs, and the spawn itself moves between runs, so there's no stable order to model, and [ADR 0074](../adr/0074-no-third-answer-for-the-order-at-creation.md) keeps the two answers.
  - **The port ledger** (`tools/port_ledger.py`) pairs each vanilla method with the Rust function whose doc comment names it, and its version-port report ranks changed methods that are ported but no harness covers. spyglass's doc comments name the game's methods the same way, so `cargo xtask version-diff --code` could list, per changed class, the files that cite it and the oracle tests that cover them.
  - **Data packs** change its generation: each enabled pack's worldgen files replace the bundle's, in pack order, and a fixture pack must match vanilla with the pack and differ from Horizon without it. spyglass only warns about them ([world-saves.md](../specs/world-saves.md)).
  - **Layers** are checked in CI (`tools/check_layers.py`). spyglass's crate order isn't checked: Cargo rejects only cycles.
- [MCToolKit](https://github.com/TwoPlayz/MCToolKit) (LGPL-3.0, so nothing is copied into spyglass): converts worlds between Java, Bedrock and Legacy Console, prunes chunks, edits NBT; "early and untested" at its first release (2026-10-30). Two features it suggests for saves: a layer of the chunks a save has generated (spyglass already reads every chunk's `DataVersion`; its pruner also reads `InhabitedTime`), and the save's own answer in generated chunks: their stored structure starts, and loot containers already opened.
