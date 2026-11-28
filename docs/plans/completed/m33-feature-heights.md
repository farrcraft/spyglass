# m33. Feature heights

- Status: Completed
- Milestone: [33. Feature heights](../../roadmap/completed/33-feature-heights.md)
- Started: 2026-11-18
- Completed: 2026-11-18

## Goal

`at y A [to B]` on feature counts, feature clusters and `find` lines' feature targets, covering both exit criteria.

## Approach

- `spyglass-search`: a `Heights` type, on `Kind::Features`, `Kind::FeatureCluster` and `Target::Feature` (now a struct variant). One parser helper reads `at y A [to B]` for features and flower fields alike.
- `spyglass`: resolving checks both ends against the build height (`check_heights`, beside `check_y`). The evaluator's `features` helper, which feeds counts, clusters and the fast path, skips features outside the range, and the `find` path does the same for its targets.
- Front ends: the CLI's `find` text shows a feature's y. The viewer gains a preset.

Governed by [search.md](../../specs/search.md) and [ADR 0057](../../adr/0057-features-in-the-search-language.md).

## Tasks

- [x] Syntax tree, parser and canonical text, with unit tests.
- [x] Build-height check on resolve.
- [x] Filter in the evaluator and the `find` path.
- [x] Integration tests on the real bundle (`feature_search.rs`): evaluate, fast path and `find`.
- [x] CLI text output and viewer preset.
- [x] Spec, guide and changelog.

## Verification

- `cargo nextest run -p spyglass-search`: parsing, errors, round trip.
- `cargo test --release -p spyglass --test feature_search -- --ignored`: counts and `find` targets match `features_in` filtered by height on seeds 0, 1 and 3, with dungeons on both sides of the range; the fast path agrees with `evaluate` for three height queries in both modes.
- By hand: around seed 1's mushroom island near -640,1824, the `find` query without heights judges 63 dungeons within 511 blocks; with `at y 50 to 100` it judges 2, both on the island, with spawners at y 55 and 56.

## Durable outputs

- [x] [search.md](../../specs/search.md): grammar, limits, canonical form, positions, targets and an example.

## Notes

- Heights don't make placing cheaper: a try's y is drawn when it's placed, so every chunk is still placed. The spec says so.
- The by-hand check above, without heights, took 20 s; with them, 17 s, the difference being the constraints judged on fewer targets.
