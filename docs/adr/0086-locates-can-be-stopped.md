# 0086. Locates can be stopped

- Status: Proposed
- Date: 2026-12-03

## Context

The viewer's Find › Nearest runs a locate in the background and needs a **Stop**, and a new find replaces a running one ([viewer-design.md](../specs/viewer-design.md#find)). [ADR 0078](0078-map-calls-can-be-stopped.md) made the map calls stoppable through `Session::stopping`, with checks only in the `spyglass` crate and the lower crates unchanged. The locates don't fit that rule: their slow loops are in lower crates.

- `locate_structure` and `nearest_structure` walk rings of placement cells in `spyglass-structure` (`Starts::locate`, `Starts::nearest`), deciding each chunk, with terrain when confirmed. On the 26.3 Overworld most take well under a tenth of a second, but the nearest snowy village from 5000, −7000 took 0.4 s, and a larger radius or a tag over many sets takes longer.
- `locate_biome` walks a spiral of columns in `spyglass-biome` (`find_closest_biome_3d`): 0.13 s for mushroom fields from the origin, more where a biome is rarer.
- `nearest_feature` and `nearest_container` walk rings of chunks in `spyglass` itself, placing each, and can take 15 s or more.

`spyglass_search::Stop` sits above the lower crates, which must not depend on it.

## Decision

We will add the five locates to `Stopping`, as ADR 0078's map calls, and let the two lower-crate searches ask a plain callback:

- `Starts::until(&dyn Fn() -> bool + Sync)` gives starts whose `locate` and `nearest` ask it before each chunk they decide and each ring of cells, and give up with `StructureSearch::stopped` set.
- `Biomes::find_closest_biome_3d_until(volume, matches, stopped)` asks it before each column and returns `None` once stopped. `find_closest_biome_3d` calls it with a callback that never stops.
- `nearest_feature` and `nearest_container` pass their halt to the cache that carves chunks, as `features_in` and `containers_in` do, and check it before each ring.

The `spyglass` crate turns a stopped search into `Error::Stopped`. Asking never changes an answer.

## Consequences

- A running find stops promptly: on 26.3 in a release build, the slow cases above stopped 0.3 ms to 23 ms after the stop was raised (`slow_locates_stop_within_half_a_second`).
- Two lower crates gain a stop hook in their search loops. It names no type from above, so the crate order holds, but it is the in-crate check ADR 0078 avoided for map calls; here there's no `spyglass`-level loop to put it in.
- Each search asks the callback once per chunk or column, an atomic load; callers that never stop pass one that returns false.
- `StructureSearch` gains a field, so code building one by hand must set it.

## Alternatives considered

- **Leaving locates unstoppable:** most finish in under a tenth of a second, but feature and container finds can run for many seconds, and the design asks that every long job can be stopped.
- **Moving the ring walks up into `spyglass`:** the walks follow the game's order closely and share private state with the start checks; splitting them across crates would put the game's search in two places.
- **Making `Stop` a lower-level type** (in `spyglass-math`, say) and passing it down: it ties the lower crates to one stop type for no gain over a callback, and moves a public type that callers already import from `spyglass`.
