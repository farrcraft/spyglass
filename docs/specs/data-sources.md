# Data sources

Status: stable.

Everything spyglass knows about a game version comes from Mojang's own distribution.

## Sources

1. **Version manifest:** `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` lists releases and snapshots with links to server jars and official mappings.
2. **Jar data:** since 1.18 most worldgen lives in JSON under `data/minecraft/worldgen/` (noise settings, density functions, noise parameters, structure sets, biome tags).
3. **Data generator:** `java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --output <dir>` dumps reports, including the biome parameter lists that are built in code. See [Data generator](#data-generator).
4. **Readable code:** decompile with Vineflower. From 26.x the server jar ships unobfuscated (confirmed for 26.2, 26.3 and the 26.4 snapshots: real class names, which the oracle's adapters compile against; 26.3's version JSON has no `server_mappings`), so no mappings step is needed. Older versions need the official mappings.

## Chain of trust

Every download goes over HTTPS only, redirects included (`spyglass_extract::manifest::agent`), and each step is checked by the one before:

1. The **version manifest** is fetched from its fixed Mojang URL. TLS is its only check: nothing earlier gives its hash.
2. A **version JSON** must have the SHA-1 the manifest lists for it. It gives the server jar's URL, size and SHA-1.
3. The **server jar** must have that size and SHA-1 ([below](#jar-cache)).
4. The **jars inside it** are trusted because the outer jar is ([Bundler layout](#bundler-layout)).

The manifest and a version JSON are small, and each must arrive within 30 seconds or the fetch fails with ureq's timeout error. The jar has no time limit; a stop signal ends it ([below](#an-extractions-order-and-stopping-it)).

## Server jar

### Jar cache

Downloaded server jars live in a per-user cache (`spyglass_extract::cache`), never inside the repo: the platform cache folder for `spyglass` (`%LOCALAPPDATA%\spyglass\cache` on Windows, `~/Library/Caches/spyglass` on macOS, `~/.cache/spyglass` on Linux), or a directory given explicitly. Jars are stored by content as `jars/<sha1>.jar`. Before use, a jar's size and SHA-1 are checked against the version JSON's `downloads.server`. A missing or mismatched jar is downloaded again, into a `.part` file that is renamed only once it verifies. The extractor and the oracle share the cache.

### Bundler layout

The server jar is a bundler. The game itself and its libraries are jars inside it, listed in two files of tab-separated `sha256`, `id` and `path` lines:

- `META-INF/versions.list`: the game, one line, e.g. `26.3/server-26.3.jar`, stored at `META-INF/versions/26.3/server-26.3.jar`;
- `META-INF/libraries.list`: the libraries (39 for 26.3), under `META-INF/libraries/`.

`spyglass_extract::bundler` reads both lists and unpacks the jars. List paths that are absolute or contain `..` are rejected. The outer jar's SHA-1 is verified, so the inner SHA-256 values aren't checked again.

## Java runtime

Running the data generator needs a Java runtime whose major version equals the version JSON's `javaVersion.majorVersion`. A runtime is enough; a JDK isn't needed. `spyglass_extract::java` searches, in order, and uses the first exact match:

1. an explicit path (`--java`), either a Java home or the executable;
2. `JAVA_HOME`;
3. each `java` on `PATH`, following symlinks to the real home;
4. standard install locations, scanned up to six levels deep:
   - Windows: `%ProgramFiles%\` + `Eclipse Adoptium`, `Java`, `Microsoft`, `Zulu`, `Amazon Corretto`, `BellSoft`;
   - macOS: `/Library/Java/JavaVirtualMachines` and `~/Library/Java/JavaVirtualMachines`;
   - Linux: `/usr/lib/jvm`;
   - everywhere: `~/.sdkman/candidates/java` (SDKMAN) and `~/.jdks` (IntelliJ downloads);
5. runtimes downloaded by game launchers, scanned the same way:

   | Launcher                             | Windows                                                                                  | macOS                                                          | Linux                                           |
   | ------------------------------------ | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ----------------------------------------------- |
   | Minecraft Launcher                   | `%APPDATA%\.minecraft\runtime`                                                           | `~/Library/Application Support/minecraft/runtime`              | `~/.minecraft/runtime`                          |
   | Minecraft Launcher (Microsoft Store) | `%LOCALAPPDATA%\Packages\Microsoft.4297127D64EC6_8wekyb3d8bbwe\LocalCache\Local\runtime` | —                                                              | —                                               |
   | Modrinth App                         | `%APPDATA%\ModrinthApp\meta\java_versions`                                               | `~/Library/Application Support/ModrinthApp/meta/java_versions` | `~/.local/share/ModrinthApp/meta/java_versions` |

A directory counts as a Java home if it has `bin/java` and a `release` file. The version is read from the `JAVA_VERSION` line of `release`, never by running the executable. Majors follow both schemes: `25.0.3` → 25, `1.8.0_51` → 8. Duplicate homes (by canonical path) are reported once. A home with `bin/javac` is a JDK, which only oracle work needs ([ADR 0004](../adr/0004-oracle-standalone-harness.md)). The oracle uses the same search, filtered to JDKs.

The Windows rows were confirmed on a real machine on 2026-10-24. On Linux, `PATH` and `/usr/lib/jvm` were confirmed with Ubuntu 24.04's `openjdk-25-jre-headless` on 2026-10-25. The macOS paths and the Linux launcher paths follow each launcher's documented data folder but haven't been confirmed yet.

## Data generator

Some worldgen inputs aren't in the jar's JSON but built in code, so they come from the data generator, run with a matching [Java runtime](#java-runtime):

```sh
java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --output <dir>
```

- The bundler unpacks `libraries/` and `versions/` into the **working directory**, and the game writes `logs/` there, so run it in a scratch directory, never in the repo.
- `--reports` is enough; `--server` would regenerate the worldgen JSON the jar already contains. For 26.3 the run takes a few seconds and writes 1,666 files under `<dir>/reports/` (plus a `<dir>/.cache/`).
- The reports the bundle needs are `reports/biome_parameters/minecraft/overworld.json` (7,594 entries for 26.3) and `reports/biome_parameters/minecraft/nether.json`. These are the `multi_noise_biome_source_parameter_list` presets that the jar's JSON only names (`{"preset": "minecraft:overworld"}`). The End has no parameter list. `reports/blocks.json` (6.8 MB for 26.2) lists every block's properties and default state, which block states are named by ([material.md](material.md#the-chunk)). The other reports (`registries.json`, `commands.json`, item components and so on) aren't needed yet.

Each report entry is `{"biome": id, "parameters": {temperature, humidity, continentalness, erosion, depth, weirdness, offset}}`, where the six climate parameters are `[min, max]` pairs or single numbers and `offset` is a number.

### Climate parameter values

The game stores climate parameters as quantized longs: `quantizeCoord(f) = (long)(f * 10000.0f)` (float multiply, then truncation). The report writes each long `q` back as the float `unquantizeCoord(q) = (float) q / 10000.0f`, printed as the shortest decimal that round-trips to that float (`-1.2`).

Recover `q` by parsing the number as `f32` and rounding `value * 10000` to the **nearest** integer, in `f64`. That inverse is exact for every `|q| <= 40000` (checked exhaustively on 2026-10-25), which covers the codec's `[-2, 2]` range. Re-quantizing the way the game's own codec does (`f32` multiply, then truncation) is **not** exact in general: it is off by one for 2,286 values of `q` in `[-20000, 20000]`. It happens to be exact for the 39 distinct values in 26.3's overworld list (range `-12000..=11000`), but the extractor must not rely on that.

### Block report

Placing features reads block behaviour that no report has, because the game computes it in code when it boots (from collision shapes and per-block overrides). So after the data generator, the extractor runs a small program of its own on the unpacked game ([ADR 0054](../adr/0054-block-behaviour-from-the-running-game.md)): `extractor-java/BlockReport.java`, compiled into the committed `BlockReport.class` and embedded in the extractor. It calls the game only through reflection, so the same class works in every version, and it runs on the same Java runtime:

```sh
java -cp <class dir><sep><game jar><sep><libraries…> BlockReport <bundle>/reports/block_behaviour.json
```

It runs `SharedConstants.tryDetectVersion` and `Bootstrap.bootStrap`, then writes every state in `Block.BLOCK_STATE_REGISTRY`, one object per line, by the state ids `reports/blocks.json` lists:

```json
{
  "format": 5,
  "states": [
    { "id": 0, "air": true, "replaceable": true },
    {
      "id": 1,
      "solid": true,
      "solid_render": true,
      "sturdy": ["down", "up", "north", "south", "west", "east"],
      "center_down": true
    },
    {
      "id": 89,
      "liquid": true,
      "replaceable": true,
      "shape_updater": "LiquidBlock",
      "fluid": { "id": "minecraft:water", "amount": 8, "source": true }
    }
  ]
}
```

Only the flags that are true are written: `air` (`isAir`), `liquid`, `solid` (`isSolid`, the legacy solid flag), `replaceable` (`canBeReplaced()`), `solid_render` (`isSolidRender`), `blocks_motion` (`blocksMotion`, a method only 26.2 has: written where the version has it) `leaves` (the block is a `LeavesBlock`) and, from format 2, `loot_container` (the block is an `EntityBlock` whose `newBlockEntity` is a `RandomizableContainer`: it takes a loot table and seed, [loot.md](loot.md#containers)), and from format 4 with it `slots`, that block entity's `getContainerSize()`: the slots its table fills; from format 5, `block_entity`, the registry id of that block entity's type (`BlockEntity.getType()`) for any `EntityBlock` whose `newBlockEntity` makes one: the `id` a save gives it, which isn't always the block's (suspicious sand's is `minecraft:brushable_block`, every shulker box's `minecraft:shulker_box`), [world-saves.md](world-saves.md#containers-in-saves); from format 3, `falling` (the block is a `FallingBlock`) and `center_down` (`isFaceSturdy` of its bottom face for `SupportType.CENTER`, which `Block.canSupportCenter` asks: what can hang below it). `sturdy`, from format 3, lists the faces `isFaceSturdy` holds for, a full face, in `Direction.values()`'s order, where it holds for any; both are asked of an empty level (`EmptyBlockGetter`) at the origin. `shape_updater` is the simple name of the first class from the block's up to `BlockBehaviour` that declares `updateShape`, when one does: which override a neighbour's change runs. `fluid` is the state's fluid when it isn't empty: its id, `getAmount` and `isSource`. For 26.3 it takes about 5 seconds and lists 35,723 states (3.7 MB).

`cargo xtask java-report` rebuilds the class with a JDK 25's `javac --release 21`; `--check`, a commit hook, fails when the committed class isn't what the source compiles to, and skips on machines without a JDK 25.

## An extraction's order, and stopping it

`spyglass_extract::extract` resolves the version, finds its [Java runtime](#java-runtime), fetches the [server jar](#jar-cache) (reporting bytes as they arrive), unpacks it into a scratch directory, runs the [data generator](#data-generator) and the [block report](#block-report), and writes the bundle. Java is found before the jar is fetched, so a missing runtime costs no download. `extract::readiness` asks the same of a version without fetching the jar: its server download (with its size) and the runtime that would be used, or where one was looked for, so a front end can say what getting a version takes before it starts.

An extraction may be given a stop signal (`spyglass_extract::stop::Stop`). It's checked between steps, after each 64 KiB of the download, every 100 ms while Java runs, and before each file the bundle's writing copies, whose output goes to a file in its working directory rather than a pipe. When it's given, the extraction ends with `ExtractError::Stopped` and leaves nothing behind:

- a download in progress is ended and its `.part` file removed;
- a running Java process is killed and waited for;
- the scratch directory is removed;
- no version folder is written: the bundle is staged beside it, the staging folder is removed, and it's renamed into place only when complete ([bundle-format.md](bundle-format.md)). The signal's last check is just before that rename; after it, the version is kept.

## Licensing

Mojang's data and code are never committed or redistributed. The extractor runs locally against a jar the user downloads themselves, the same approach Amidst used. Generated bundles go in `/bundles`, which is gitignored.

## Open questions

- ~~Bundle format and layout on disk.~~ Specified in [bundle-format.md](bundle-format.md), decided in [ADR 0006](../adr/0006-bundle-format-raw-json-tree.md).
- ~~Which data-generator reports are needed vs which can be read straight from the jar?~~ **The overworld and nether biome parameter lists, and `blocks.json`** (see [Data generator](#data-generator)). Everything else comes from the jar's `data/minecraft/worldgen/` JSON.
- ~~Does the extractor need a Java runtime?~~ **Yes.** The overworld biome parameter list isn't in the jar's JSON (`multi_noise_biome_source_parameter_list/overworld.json` is only `{"preset": "minecraft:overworld"}`). It is built in code by `OverworldBiomeBuilder`, so it has to come from the data generator. The required Java version comes from the version JSON's `javaVersion.majorVersion` (25 for 26.3).
