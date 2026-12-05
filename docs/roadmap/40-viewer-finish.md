# 40. Viewer finish

- Status: Planned
- Depends on: [39](completed/39-viewer-experience.md)
- Plans: [m40-viewer-finish](../plans/m40-viewer-finish.md)

## Goal

The viewer matches its design in the details: control sizes, padding and alignment, the map's controls, and the pieces of milestone 39's mockups that didn't land. A screenshot of each screen beside its mockup shows no drift nobody chose.

## Background

Milestone 39 built the redesign. On 2026-12-05 the running viewer (83b9db5, 1400 × 900, Windows) was screenshotted on every screen the mockups cover and laid beside them, on the design canvas's "4 · Shipped vs. mockup" page (<https://claude.ai/artifact/4YQHkYFZ7Lu9KSraZ6qviw>). The layout and words landed almost everywhere. What drifted is mostly finish, where egui's own sizes and looks show through instead of [the visual system](../specs/viewer-design.md#visual-system): text off center in the command bar, keycaps stretched to their row, too little padding in buttons, a map control column nearly twice as wide as designed. The audit counted 38 drifts, 2 missing pieces, 2 bugs, 2 things not in the mockups and 1 to check. One more bug was found after it: shortcut labels say Ctrl on macOS, where the keys are Cmd.

## Scope

- Every finding in the plan, fixed or closed with a decision recorded in the plan's notes (and in [viewer-design.md](../specs/viewer-design.md) where the decision changes the design).
- Tests that keep the system's sizes from drifting again where a test can: buttons only through `style`'s helpers, keycaps at their own size, shortcut labels per platform.

Out of scope: new screens or features, and changes to the library.

## Exit criteria

1. Each screen on the canvas's comparison page, screenshotted again at 1400 × 900, matches its mockup except where the plan records a decision to differ.
2. The four problems the user named (command bar text, keycaps, button padding, zoom and height) are fixed and shown in new close-ups.
3. On macOS, every shortcut shown says ⌘ where the key is Cmd.
4. `cargo xtask check` passes.
