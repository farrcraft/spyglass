# 0082. Groups, lists and nested anchors in queries

- Status: Accepted
- Date: 2026-11-25
- See also: [0020](0020-search-query-language.md), which this amends

## Context

[ADR 0020](0020-search-query-language.md) made a query a list of lines that must all hold, each required or preferred. It left boolean logic out. Logic was harder to explain, it was unclear what a preferred `or` should earn, and it was harder to stage cheapest first. ADR 0020 also said nesting could come later.

People still write queries with logic:

- "a village or a pillager outpost near spawn";
- "a jungle or a bamboo jungle within 500";
- a fortress near a bastion near something near the spawn.

The Cubiomes Viewer has OR and NOT gates, and a tree of conditions relative to each other ([prior-art.md](../research/prior-art.md#cubiomes-compared)). Today spyglass can only fake some of this. A tag works as an OR when the game happens to group the biomes or structures. `no` negates a single constraint. A structure anchor is one level deep.

Four things make adding logic hard:

- **Soundness.** The search is fast because of two shortcuts, and both must stay sound:
  - the placement prefilter rules out seeds from their lower 48 bits;
  - the fast path checks required constraints cheapest first, stops at the first that fails, and skips preferred constraints once the score can't reach the threshold.

  An OR can only be ruled out when all of its members are, so a careless form could reject a seed the plain evaluation reports.

- **Best and worst cases.** Every constraint has a best case and a worst case ([search.md](../specs/search.md#outcomes)). Confirming a seed's terrain must only narrow them, because the confirmed fast path relies on that.
- **Front ends.** The CLI, `--json` and the viewer all pair each constraint with its result by position in one flat list.
- **The format is kept in files.** A form added now has to keep its meaning, as ADR 0020 says.

## Decision

We will add three forms to the language. Each keeps the line-oriented shape and a canonical text. The grammar and the full rules go in [search.md](../specs/search.md).

1. **Any-of groups.** A group is written as `require any of {` or `prefer any of {`, then one member constraint per line, then `}`, optionally followed by `weight N` on a preferred group.
   - A group has 2 to 16 members. Members have no `require`, `prefer` or `weight` of their own, and a member may write a dimension.
   - A group's **outcome** is its best member's: met if any member is met, possibly met if one is possibly met, failed if all fail.
   - Its **satisfaction** in each case is the highest of its members' in that case. That's the answer to "what does a preferred `or` earn?": a group is worth what its best member would be alone, and a second member that also holds adds nothing.
   - Groups don't nest, and there is no NOT over a group.
2. **Lists of targets.** `a | b`, with spaces around each `|`, goes wherever a single structure or biome does. That covers anchors and `find` targets too. A list means the union of its names, as a tag the user writes would. Its dimension is inferred as a tag's is, and its certainty is a tag's. Features, items and flowers stay single for now.
3. **Nested anchors.** An anchor's own region may be another anchor, up to three anchors deep, in structure and slime counts only. In the worst case an anchor counts only when it is certain and near an anchor of the next level that counts. Each level picks its dimension against the level inside it, as one anchor does today.

Two rules keep the shortcuts sound:

- **Prefilter.** It may reject a seed for a required group only when every member would reject it, so a group with a member it can't judge is never filtered. A spot inside a group never drives the seed walk ([ADR 0080](0080-structures-in-range-of-one-spot.md)).
- **Fast path.** A required group is kept as soon as one member is kept, and is placed in the cost order at its costliest member.

## Consequences

- The queries people write with Cubiomes' OR gates, and chains of anchors, can be written directly. Short alternatives need a list, not a group.
- A group can't do worse than its best member, so confirming still only narrows each result, and the confirmed fast path's first unconfirmed pass stays sound.
- Scoring a group by its best member treats a group of a few easy members like one easy constraint. A user who wants members to add up writes them as separate `prefer` lines, which already works that way.
- A required group costs as much as its costliest member to reject. The prefilter often can't filter it, because one biome member is enough to stop that. A group of cheap members with one feature count is slow to reject, which the spec and the guide need to say.
- The language gets new keywords: `any`, `{`, `}` and `|`. An id spelled `any` now needs its namespace. No vanilla id is affected.
- Queries now span lines, so errors, canonical text and the front ends' result lists have to handle a statement that is several lines.
- `spyglass-search`'s public types change:
  - structure and biome names become a list type;
  - `Importance` gets a variant for group members;
  - `Evaluation` gets the groups' results.

  These are breaking changes for library users. The flat list of constraints stays, so the front ends keep pairing constraints with results by position.

- "A village and a temple, or a mansion" still can't be written, since that needs all-of inside any-of. It can come later as nested groups without changing these forms.
- Nested anchors make a constraint's lookups larger: each level searches around the next level's starts. They stay bounded, at three radii of at most 32,767 around a bounded place.

## Alternatives considered

- **A general expression language** (`and`, `or`, `not` over predicates, nested freely): the most power, but every combination would need certainty and scoring rules, and the prefilter and fast path would need to be correct for arbitrary trees. ADR 0020's reasons still hold for the general case. One level of any-of covers the queries people write.
- **Scoring a group by the sum, or the mean, of its members:** a sum rewards a group whose members all hold, which is what separate `prefer` lines already do, so the group would add nothing. A mean penalizes listing an extra alternative, so adding an option could lower a seed's score. Taking the best member keeps "or" meaning "or".
- **Groups on one line** (`require any of { a ; b }`): shorter for two members, but members are whole constraints, often long enough to fill a line. A second separator would also need its own errors and canonical form. One member per line matches the rest of the language.
- **Lists as an implicit group** (`biome a | b` meaning a group of two biome constraints): simpler to explain as sugar, but wrong for counts. `2 a | b within 500` should count both together, so one of each makes two, which a group of `2 a` and `2 b` would miss. A union is what a tag does, so lists follow tags.
- **NOT over groups:** `no` already negates a single count or biome. A negated group swaps its best and worst cases and its members' early stops, a second set of rules to explain for little use. The milestone leaves it out.
- **A tree of statements in the API instead of a flat list:** a cleaner model, but every front end and test pairs `constraints()` with `Evaluation::constraints` by position. A member variant of `Importance` keeps those pairings, and the compiler then finds every place that assumed "not preferred" means required.
- **Embedded scripting** (like the Viewer's Lua): needs a dependency and a sandbox to maintain. Scripts can already build queries and read `--json`.
