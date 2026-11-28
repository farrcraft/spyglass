# 35. Logic in queries

- Status: Completed
- Depends on: [06](06-seed-search.md), [16](16-search-within-a-seed.md)
- Plans: [m35-logic-in-queries](../../plans/completed/m35-logic-in-queries.md)

## Goal

A query can say "a village or a pillager outpost near spawn" and "a jungle or a bamboo jungle within 500", and anchors can nest, such as a fortress near a bastion near the spawn's portal. [ADR 0020](../../adr/0020-search-query-language.md) left boolean logic out because it was harder to explain, to score ("what does a preferred `or` earn?") and to stage cheapest first, and it said nesting could come later. The Cubiomes Viewer has OR and NOT gates and a tree of conditions relative to each other ([prior-art.md](../../research/prior-art.md#cubiomes-compared)), and people write queries that way.

## Today

- Each line is one constraint, and a query's lines must all hold. `no` already negates counts and biomes, so NOT over a single constraint mostly exists.
- A structure anchor (`within R of STRUCTURE place`) is one level deep, and only in structure and slime counts ([search.md](../../specs/search.md#grammar)).
- Biome targets take one id or a tag. A tag works as an OR for biomes the game groups, but not for a set the user picks.
- `find` has `here`, which is a one-level tree: each target, then the constraints relative to it.

## Scope

- **Any-of groups:** `require any of { … }` and `prefer any of { … }` over constraint lines. A group is met when one of its members is met, possibly met when none is met and one may be, and scores as its best member does. That answers ADR 0020's question, in a new ADR that amends it.
- **Lists of targets:** `minecraft:jungle | minecraft:bamboo_jungle` wherever a single structure or biome id goes, so short alternatives don't need a group.
- **Nested anchors**, a few levels deep, for structures: the anchor's place is itself a region. Each level converts between dimensions as anchors do today.
- **The fast path stays sound.** The placement prefilter may reject a seed for a group only when it rejects every member, and the cost order puts a group at its costliest member's place. Tests compare the fast path with the plain evaluation for queries with groups, as they do for every constraint now.
- The canonical text, error columns, `--json`, the viewer's search editor and presets, the spec and the user guide all get the new forms.

Not in scope:

- NOT over a group. `no` covers single constraints, and a negated group's certainty rules would be a second set to explain.
- Scripted conditions like the Viewer's Lua. A script can call the library through `--json` already, and an embedded language is a dependency and a sandbox to keep.

## Exit criteria

1. The new forms parse, round-trip through the canonical text, and give errors at the right column.
2. For queries with groups, lists and nested anchors, the prefilter never rejects a seed the plain evaluation reports, and the fast path's verdict and score equal the plain evaluation's, on a fixture bundle and on 26.3.
3. A group's score and verdict follow the spec's rules in hand-made cases, preferred groups included.
