# 34. Quad structures

- Status: In progress
- Depends on: [06](completed/06-seed-search.md), [21](completed/21-faster-queries.md)
- Plans: [m34-quad-structures](../plans/m34-quad-structures.md)

## Goal

A search for four witch huts in range of one AFK spot, the classic quad-hut farm, finishes in under an hour instead of never. Today it runs through the placement prefilter like any query: 257–384 billion seeds a second when it rejects everything ([21](completed/21-faster-queries.md)), which is about 5 million lower-48 values a second, so all 2⁴⁸ of them would take more than a year. cubiomes restricts the lower 20 bits first ([prior-art.md](../research/prior-art.md#cubiomes-compared)), which leaves about 2²⁸ values for each allowed 20-bit pattern: at today's rate, about half an hour for the 28 loosest patterns.

## Background

- A random-spread start's chunk in its region comes from a Java LCG seeded with `seed + regX·341873128712 + regZ·132897987541 + salt` ([structure-placement.md](../specs/structure-placement.md#the-lower-48-bits)). The four regions around a corner differ by known constants, so a 48-bit value that gives a quad at one corner gives one at any corner, shifted.
- An LCG's low output bits depend only on its low state bits. Four huts in the inner corners of their regions need particular draws, and that constrains the low 20 bits of `seed + salt`. cubiomes lists the 20-bit values by hand-picked quality (3, 4, 10 and 28 values). The lists depend on the placement's spacing and separation (32 and 8 for huts, unchanged in 26.x's bundles), not on the version, but spacing, separation and salt are data, so spyglass derives its lists from the bundle rather than keeping a table.
- A farm needs every hut's spawning space within 128 blocks of one AFK spot, in three dimensions, not pairwise distances: `cluster 4 … within 200 of each other` is the wrong question. The huts' spawning boxes are exact from their pieces (7 × 7 × 9 for a swamp hut).
- Huts still need a swamp at their start, and that needs the upper 16 bits. Placement finds the 48-bit candidates, and the climate check runs only on those.

## Scope

- **The constellation enumeration**, in `spyglass-search`: for a random-spread set, the lower-bit patterns that allow N starts within R of one point, computed from spacing, separation and spread type, and cached. Checked against brute force over every 20-bit value.
- **A query form** for a group in range of one spot, such as `require 4 minecraft:swamp_hut around one spot within 128 within 2000 of spawn`, with the AFK spot and its radius in the outcome. The exact words are for the plan and an ADR amending [ADR 0020](../adr/0020-search-query-language.md).
- **A seed source** that walks only the 48-bit values whose lower bits fit, shifted to each corner the place reaches, in a resumable order. Queries with such a group use it, and every other constraint runs as today.
- **Monuments** (deferred: a base scan takes about a day, [ADR 0081](../adr/0081-quad-monuments-wait-for-a-base-list.md)) (spacing 32, separation 5, triangular), with the 90% and 95% spawning-area cases. The low-bit shortcut doesn't apply, so precompute their 48-bit bases once into a cache file next to the bundles, never into the repo, since it's derived from the game's data.
- `spyglass search` and the viewer's search get the form and a preset. The spec, the user guide and `cargo xtask bench` get a quad-hut line.

Not in scope:

- Quads of pillager outposts and other structures that also need a 1-in-5 draw or a biome. They can reuse the enumeration later.
- Saving 48-bit hits to disk between searches, as `searchAll48` does. `--from` already resumes.

## Exit criteria

1. Every 48-bit value in a test range with four huts around one spot within 128 is found by the new source, and none it skips has one: compared with brute force over the range.
2. On a fixture bundle and on 26.3, a quad-hut query's results equal the plain evaluation's over the same seeds.
3. A search of all 2⁴⁸ placement values for a quad hut within 2,000 blocks of 0,0 runs in under an hour on the dev machine, with the time in the bench table.
