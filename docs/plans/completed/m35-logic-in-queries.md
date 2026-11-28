# m35. Logic in queries

- Status: Completed
- Milestone: [35. Logic in queries](../../roadmap/completed/35-logic-in-queries.md)
- Started: 2026-11-22
- Completed: 2026-11-25

## Goal

Three new forms in the query language, each sound on the fast path:

```text
# Any-of groups: met when one member is.
require any of {
  #minecraft:village within 300 of spawn
  minecraft:pillager_outpost within 300 of spawn
}
prefer any of {
  biome minecraft:cherry_grove within 500 of spawn
  biome minecraft:flower_forest within 500 of spawn
} weight 3

# Lists of targets, wherever one structure or biome goes.
require biome minecraft:jungle | minecraft:bamboo_jungle within 500 of spawn

# Nested anchors: a village near an outpost near a swamp hut near the spawn.
prefer #minecraft:village within 300 of minecraft:pillager_outpost within 500 of minecraft:swamp_hut within 2000 of spawn
```

This plan covers all three exit criteria:

1. The forms parse, round-trip and give errors at the right column.
2. The prefilter and fast path agree with the plain evaluation, on the fixture bundle and on 26.3.
3. Hand-made cases check group verdicts and scores.

## Approach

### The decision first

[ADR 0082](../../adr/0082-groups-lists-and-nested-anchors-in-queries.md) (amending [ADR 0020](../../adr/0020-search-query-language.md)) records the forms and their meaning before code depends on them:

- the group syntax and the scoring rule (a group scores as its best member);
- that lists are unions, like a tag the user writes;
- the depth limit on anchors;
- the two exclusions the milestone keeps out: NOT over a group, and scripts.

It also rules out groups inside groups. "A village and a temple, or a mansion" would need all-of inside any-of, a second level of logic to explain and stage. The ADR leaves it for later, as ADR 0020 left nesting. It is proposed, then accepted before the group code lands.

### Lists of targets

**Syntax.** A **list** is two or more structures (ids or tags), or two or more biomes, separated by `|` tokens with spaces around them: `minecraft:jungle | minecraft:bamboo_jungle`. `|` joins the tokenizer's single-character tokens. A list goes wherever a single structure or biome does:

- counts, clusters and spots;
- a structure anchor;
- `biome`, `no biome` and `covers`;
- a feature's `in biome`;
- a `find` line's structure or biome target.

Features, items and flowers stay single. A feature already names every placed feature of a configured one, and item tags cover the loot cases, so nothing needs a list there yet. They can get lists later without a format change.

**Resolution.** A list resolves to the union of its names. That's a `StructureQuery` whose targets are the union of each name's, or a `BiomeQuery` whose biomes are. Each union has a combined argument for display (`a | b`), built in `spyglass` (`StructureQuery::union`, `BiomeQuery::union`), so locate and the other callers of `structure_query` are untouched.

**Rules.**

- A list's dimension is inferred as a tag's is: the first dimension that places any of it.
- Certainty is a tag's: a biome sample certainly matches when every candidate is in the union.
- A spot's list must still be all one spawning-space type. `check_spawning_spaces` sees the union, so this needs nothing new.
- A name written twice is an error at its column.

**Model.** The `structure: String` and `biome: String` fields of `Kind`, `Region::NearStructure`, `Target` and `Find` become a `Names` type. It holds the names in written order and displays them joined by `|`. This is a breaking change to `spyglass-search`'s public types, noted in the changelog.

### Nested anchors

**Syntax.** `region = place | "within" INT "of" STRUCTURE region`. The anchor's own region can be another anchor, up to **three anchors** deep: four structures in one constraint. The innermost anchor ends in a place, as today. Nesting goes only where anchors already do: structure and slime counts.

**Meaning.** A start of level k counts as an anchor when it is within its radius of some anchor of level k + 1. The same start is never its own anchor, at any level, as today. In the worst case, a level-k anchor counts only if it is certain and near a level k + 1 anchor that counts in the worst case. So certainty runs down the chain, as a pair's does today. Scores still use the distance from a counted feature to its nearest first-level anchor.

**Dimensions.** Each level resolves its dimension against the level inside it, as the single anchor does against the constraint:

- It is the inner level's dimension if that dimension places the anchor, and otherwise the anchor's own inferred dimension.
- Positions are converted at each step.
- An End link between adjacent levels is an error, at that anchor's column.

**Bounds.** Each level's starts are looked up in the bounding box of the next level's anchors, widened by its radius. With three radii of at most 32,767 and a place of at most 65,536 on a side, every lookup stays bounded. The spec's limits section says so.

**Model.**

- `Region::NearStructure` gets `within: Box<Region>` in place of `place`.
- `Resolved::anchor` becomes a chain: a `Vec` of (dimension, structure query), outermost first.
- `Judge::within` resolves the chain from the innermost level out.
- `Within::Anchors` keeps one list of first-level candidates, each with its chain-derived certainty.

**Prefilter.** `Within::Near` gets a nested `Within` in place of its area. `possible_starts` gathers each level's possible chunks from the inner level outward. A chain gets a filter only if every level is in the constraint's dimension. With a level elsewhere, the level outside it has no area that the lower 48 bits bound. That is the rule today for one anchor in another dimension.

### Any-of groups

**Syntax.**

```text
group  = ( "require" | "prefer" ) "any" "of" "{" NEWLINE
           member { member }
         "}" [ "weight" INT ]
member = [ dimension ] constraint NEWLINE
```

- `any` and `{` `}` become keywords. An id spelled `any` needs its namespace, as `spawn` does; no vanilla id is affected.
- `{` ends its line, and `}` starts its own, followed only by `weight` on a preferred group.
- A group has 2 to 16 members, one per line. Comments and blank lines are allowed between them.
- A member has no `require`, `prefer` or `weight`; each of those is an error at its column. So is `find`, or a group inside a group.
- An unclosed group is an error at its `{`. A `}` outside a group is an error too.
- A member may write a dimension, as a line can.

**Model.** `Query::constraints()` stays a flat list of every constraint, members included, so the front ends' zips of constraints with results keep working. What changes:

- `Importance` gets a third variant, `Member { group }`. Any code that treats "not preferred" as required stops compiling until it handles members. That matters: a member treated as required is exactly the bug the fast-path tests exist to catch.
- `Query::groups()` lists each group: its importance, its members as a range of constraint indices, and its opening and closing lines.
- Canonical text writes a group as written above: two-space indented members, `} weight N` only when N isn't 1.

**Meaning.**

- **Outcome:** the best member's. Met if any member is met, possibly met if none is met but one is possibly met, failed if all fail. A spawn that may differ by platform already shows in each member's outcome, so nothing is added for it.
- **Satisfaction:** in each case, the highest member's satisfaction in that case. The best and worst may come from different members.
- **Verdict:** a required group counts as one required constraint, and a preferred group adds `weight × satisfaction`. Members add nothing on their own.

This is the answer to ADR 0020's "what does a preferred `or` earn?". A group is worth what its best member would be alone. Several members holding doesn't add, since the query asked for one.

**Confirmed mode.** Taking the highest of each member's narrowed range is itself narrowed, so confirming still only narrows a group. The fast path's unconfirmed first pass stays sound.

**Results.** `Evaluation` gets `groups: Vec<GroupResult>`, one per group in order, each with an outcome, `best` and `worst`. `Evaluation` is `#[non_exhaustive]`, so the field is additive. `constraints` still has every member's own result, so the front ends can show which member held.

**Cost order.** `order` becomes an order of **statements**: single constraints and groups. A group's cost key is its costliest member's, because rejecting it needs every member judged. Inside a group, members are judged cheapest first.

**Fast path (`check_with`).**

- A required group is kept as soon as one member is kept in the case the search keeps. It fails only when every member fails.
- A preferred group counts `weight × 1000` in `remaining`. Its members are judged until one reaches 1,000 in the scored case, or none are left.
- Feature and loot members keep their early stops, because `kept` is per member.

**Prefilter.**

- A required group becomes `Filter::Any(Vec<Filter>)`, which passes when any of them does.
- It is built only if every member is in one dimension and has a filter. A member with none, such as a biome, could hold in any seed, so the group can't be refuted.
- A spot inside a group never drives the walk. `spot_walk` looks only at top-level spot filters, so a walk can't skip seeds that another member would meet.

**Within a seed.** Groups and lists work in `find` queries unchanged. `here` and its rule that a target never counts itself apply per member.

### Front ends

- **CLI text output.**
  - `spyglass search` and `spyglass find` print a group's line ("any of: met") with its members indented under it, each with its own outcome.
  - Errors name the member's line and column, as for any constraint.
- **`--json`.**
  - Each constraint gets `group`, the index of its group, or null.
  - A new `groups` array gives each group's lines, outcome, best, worst and members.
  - A list shows as its canonical text.
- **Viewer.**
  - The editor is already a text box, so multi-line groups need nothing new there.
  - The results list (`constraint_lines`, `matches`) shows group headers, with each member's matches under its own line.
  - Map overlays of a nested anchor draw its innermost place.
  - A new preset uses a group and a list. The ignored real-bundle preset test then runs it.

## Tasks

- [x] ADR 0082: groups, lists and nested anchors; scoring a group by its best member; no NOT over groups, no groups in groups. Accepted before the group work.
- [x] Lists: the `|` token, the `Names` type, parsing, canonical text and errors (a duplicate name, a dangling `|`), with parser tests.
- [x] Lists: `StructureQuery::union` and `BiomeQuery::union`, and resolution, inference and the spot check, with tests on the fixture's tags and ties.
- [x] Nested anchors: the recursive `Region`, depth limit, parsing, canonical text and errors.
- [x] Nested anchors: chain resolution with a dimension per level, conversion, End-link errors.
- [x] Nested anchors: evaluation with chain certainty, and hand-checked counts on the fixture, including a start that would be its own anchor two levels up.
- [x] Nested anchors: the prefilter's nested `Within::Near` and its same-dimension rule.
- [x] Groups: `Importance::Member`, `Query::groups()`, parsing, canonical text, every error above.
- [x] Groups: `GroupResult`, verdict and score in `evaluate_at`, and hand-made cases covering every outcome mix, required and preferred, with best and worst from different members (exit criterion 3).
- [x] Groups: statement order and cost keys, and `check_with` for required and preferred groups.
- [x] Groups: `Filter::Any`, built only when every member filters in one dimension; walk only from top-level spots.
- [x] Fast-path tests: the fixture's prefilter and fast-path agreement tests get queries with groups, lists and nested anchors, confirmed or not (exit criterion 2).
- [x] The ignored 26.3 test across dimensions gets the same forms, with an anchor chain that crosses into the Nether, and is registered in `cargo xtask oracle-test`.
- [x] CLI: text output and `--json` (`group`, `groups`), for `search` and `find`.
- [x] Viewer: results with group headers, nested anchors' overlays, a new preset.
- [x] Spec, guide and changelog (below).
- [x] `cargo xtask bench`: queries without the new forms take no longer.

## Verification

- **Parsing:** every new example in the spec parses. Canonical text round-trips for each form and combination, a list inside a group's nested anchor included. Each error has an exact line and column.
- **Hand-made cases:** group outcomes and scores on the fixture, every mix of member outcomes, required and preferred. Lists against the equivalent group of single members: equal for counts of 1, and at least as good otherwise, since one count over the union may reach N where no single member does. Nested anchors against a hand-built loop over each level's starts.
- **Fast path:** for every seed in the test ranges, the prefilter never rejects a seed the plain evaluation reports. `check` gives the plain evaluation's verdict and score, confirmed or not, for queries with each new form. On the fixture this is a normal test; on 26.3 it is an ignored one.
- **No regressions:** the existing search, find, feature and loot test suites, and `cargo xtask oracle-test --game-version 26.3`. The quad-hut walk test shows the walk still builds and matches for a query whose spot is top-level.

## Durable outputs

- [x] ADR 0082, accepted, linked from ADR 0020's "See also".
- [x] `docs/specs/search.md`:
  - tokens (`any`, `{`, `}`, `|`) and the grammar;
  - limits: members, depth, lookup bounds;
  - canonical form;
  - outcomes and scores for groups, lists and chains;
  - dimensions per anchor level;
  - cost order, the prefilter and the fast path for groups;
  - the JSON fields;
  - testing.
- [x] `docs/guide/src/seed-search.md` and `search-in-seed.md`: the three forms with examples.
- [x] `CHANGELOG.md`: the forms, `Names`, `Importance::Member`, `Evaluation::groups`, and the JSON fields.

## Notes

- 2026-11-25: timed against the commit before this milestone (`452f12e`), release builds, alternating runs on 26.3. "Search, witch huts" on one thread, over eight runs a side, averaged 2,547 and 2,371 seeds a second before (unconfirmed, confirmed) and 2,467 and 2,208 after, with single runs from 2,000 to 3,150 on both sides; on all threads the lines were even, and "huts and preferences" was 2,308 against 2,189 on one thread and 20,571 against 21,921 on all. No difference shows beyond the machine's noise.
- 2026-11-25: groups done. The group type is `AnyOf`, since `Group` was already the seed walk's. Three things came up:
  - A member that starts with a tag (`#minecraft:village …`) read as a comment, since a `#` starting a line opens one, and a group would have lost it silently. Inside a group only a `#` followed by a blank starts a comment now; the spec says so.
  - The CLI and the viewer paired the canonical text's lines with constraints one to one, which group lines break. `Query::text_lines` labels each line (find, constraint, group start, group end), and the front ends use it.
  - The viewer's preset test (`presets_agree_with_the_library_on_real_data`) read a bundle but wasn't in `cargo xtask oracle-test`'s list; it is now, with a group preset.
- 2026-11-25: nested anchors done, as a flat chain: `Region::NearStructure { anchors: Vec<StructureAnchor>, place }`, outermost first, in place of a recursive `Box<Region>`. Every user of a region wants its innermost place or walks the chain in order, which a list makes plain, and the prefilter's `Within::Near` holds the same list. A start is kept only from being its own anchor, the next level's: a chain through a village may come back to the village counted. Ruling that out means searching paths of distinct starts rather than one level at a time, for a case a count says better (`2 #minecraft:village …`); the spec gives the example.
- 2026-11-25: lists done. They resolve with the existing `StructureQuery::with` and a biome union in `search.rs`, so no new public `union` methods were needed. Testing them showed that a biome sample's feature was marked certain only when its cell wasn't tied, while its outcome already counted a tied cell whose candidates all match as certain; fixed, which also corrects tags.
- 2026-11-22: drafted. The flat constraint list with an `Importance::Member` variant was chosen over a tree of statements. Every front end zips `constraints()` with `Evaluation::constraints`, and a variant makes the compiler find each place that assumed "not preferred" means required.
