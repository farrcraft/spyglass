# 37. 1.21 versions

- Status: Planned
- Depends on: [08](completed/08-dimensions-and-versions.md), [23](completed/23-parity-tooling.md)
- Plans: none yet

## Goal

spyglass answers for 1.21 worlds, starting with the last 1.21 release and 1.21.1, which modded servers still use. These are the versions most players have saves in, and the newest that cubiomes and its Viewer support ([prior-art.md](../research/prior-art.md#cubiomes-compared)), so they're where people come from. Today spyglass supports no version that cubiomes does.

## Background

- **The algorithms mostly exist.** 26.2 evaluates density the 1.21 way: `f64` noise and density, `NoiseChunk`'s caches and interpolation, the 15-field router, older noise and settings keys ([adding-a-version.md](../adding-a-version.md), [ADR 0026](../adr/0026-how-game-versions-coexist.md)). Going back from 26.2 is a matter of switches, if the guide's assumptions hold.
- **The jars are obfuscated.** Server jars before 26.x ship obfuscated, with official mappings in their version JSON ([data-sources.md](../specs/data-sources.md)). The data generator runs the same either way, so bundles come out as before. But the extractor's block report reads the game by reflection ([ADR 0054](../adr/0054-block-behaviour-from-the-running-game.md)), and the oracle's adapters compile against the game's names ([ADR 0027](../adr/0027-oracle-harness-across-versions.md)). Both need the jar remapped with the official mappings first, or their names mapped at run time.
- **Every switch needs checking.** A switch's range starts at the first supported version with the change, so adding an older version means checking every switch for it ([adding-a-version.md](../adding-a-version.md)).
- **Saves.** World saves from 1.21 have older chunk and level formats in places, and the reader's versions need checking against them.

## Scope

- **Remapping**, in the extractor and the oracle: the official server mappings downloaded with the jar, verified by hash, and applied locally. The remapped jar stays local like every other game file. An ADR decides between remapping the jar and mapping names at run time, and picks the tool (one in Rust, or a Java remapper run like the data generator).
- **1.21.1 and the last 1.21 release** added by the guide, each with an oracle adapter (or a range of the 26.2 one), its switches, and an entry in `CHECKED`. Every oracle comparison passes for them.
- **The guide** updated for obfuscated versions, so the rest of 1.21, and later 1.20, can follow without a milestone.
- The README's status and the user guide's version list updated.

Not in scope:

- Versions before 1.18: a different biome system ([roadmap](README.md#out-of-scope-for-now)).
- Every 1.21 point release. They follow the guide once the two are in.

## Exit criteria

1. `cargo xtask ci --game-version <v>` passes for both versions, from a clean checkout with nothing but the downloaded jar.
2. A 1.21.1 save opens in the viewer and answers locate queries that match the game's `/locate`.
3. Nothing derived from an obfuscated jar or its mappings is committed.
