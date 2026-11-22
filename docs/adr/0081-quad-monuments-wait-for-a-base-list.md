# 0081. Quad monuments wait for a base list

- Status: Accepted
- Date: 2026-11-21
- See also: [0080](0080-structures-in-range-of-one-spot.md), which left this decision open

## Context

[ADR 0080](0080-structures-in-range-of-one-spot.md) made quad witch huts fast by their low bits: huts' bound `spacing − separation` is 24, so the low 20 bits of a region's seed fix each offset mod 8, and only a few 20-bit values allow a quad. The walk over the rest took all 2⁴⁸ lower-48 values in 36 minutes on 16 threads.

Ocean monuments (spacing 32, separation 5) get no such shortcut. Their bound is 27, odd, so no low bits fix an offset's residue, and their spread is triangular, the mean of two draws. Every lower-48 value has to be tried. A quad of whole monument boxes (58 × 58 blocks) within 128 of one spot needs every pair across a border within 12 chunks, so each offset is bounded on its own: a window's first region at least 20, its second at most 6. With that, a prototype tried 281 million values a second on one thread, and about 1 in 10 million passed. One window of two by two regions over all 2⁴⁸ would take about 31 hours on the dev machine (8 cores, 16 threads); a looser radius, 58. A base found at one window gives a quad at every window, shifted by the window's region offsets, so the scan would be done once and its list cached, the way the Viewer ships precomputed lists of 90% and 95% quad-monument bases ([prior-art.md](../research/prior-art.md#cubiomes-compared)).

## Decision

We will not build the monument base list in milestone 34. Quad monuments wait for a milestone of their own, listed on the [roadmap](../roadmap/README.md#not-yet-planned) as not yet planned. Until then `cluster N minecraft:monument within R of one spot …` works through the placement prefilter like any spot constraint, with no walk: a hut spot query ran at about 10,000 lower-48 values a second that way.

## Consequences

- The quad-hut search is done, and its walk, patterns and tests don't wait for monuments.
- A monument quad search over every seed stays as slow as a hut one was before ADR 0080: at that rate, all 2⁴⁸ would take centuries.
- The follow-up needs three things: a base scan that takes about a day and can resume, a cache file next to the bundles that's never committed (it's derived from the game's data), and the 90% and 95% cases, which need a spawning share rather than whole boxes in range. It can reuse this milestone's spot, window and fast-test code.

## Alternatives considered

- **Build the scan now, on the user's machine:** a day of all cores before the first search is too much to ask, and it would hold up the hut work.
- **Ship precomputed base lists:** they're derived from the game's placement data, which spyglass doesn't commit ([ADR 0008](0008-game-derived-test-values-stay-local.md)), and they'd need regenerating whenever a version changes the placement.
- **A narrower test on the triangular draws' low bits:** with an odd bound there are none to use, and the per-offset bounds above are already the narrowing the geometry allows.
