# 0008 · Share search and keep panel rendering inside one prompt lease

Screen choice superseded by [0009](0009-inline.md). Search, package and terminal ownership decisions remain in effect.

Extends [0007](0007-workspace.md) and supersedes its four-package graph. See the [current graph](../architecture.md#workspace-dependencies).

## Problem

Editing, discovery, history and evidence selection all need fast filtering. A separate interactive finder would introduce another input loop. A second terminal backend could also redraw over a live command, lose a selection or leave the cursor hidden after an error.

## Decision

- `bd-search` compiles bounded expressions, scores borrowed text and returns byte positions. Nucleo handles subsequences. Word percentages have a separate edit-distance definition. Neither a score nor an item label grants authority to inspect, transmit or run anything.
- `bd-ui` owns presentation, filtered list state and headless Ratatui buffers. It depends on the core and widget crates with default features disabled. It has no connection to the shell, provider client, filesystem or terminal input.
- `weft-shell` lends the alternate screen to one panel stack while the prompt owns the terminal. The shell decodes keys and applies typed choices. The stack must close before normal output resumes. The active editor and its CRDT draft survive the interaction.
- History and completion continue to use the inline renderer. One bounded history snapshot can be searched directly. File retrieval scans a stream off the prompt loop with cancellation, byte and time limits. The worker can select only from already retrieved lines. Search across session history never feeds a request.

## Tradeoffs

Hosting a complete finder or terminal emulator would bring independent lifecycle decisions. Using lower-level components leaves focus routing, Unicode clipping, safe styling and restoration in Weft. The alternate screen keeps redraws out of normal scrollback on supporting terminals. It also hides the main prompt while open. Any independent processes writing directly to the same terminal can still disturb the display.

The original workspace code remains MIT licensed. Ratatui’s core and widget packages use MIT. We use the unmodified [nucleo-matcher 0.3.1 source](https://crates.io/crates/nucleo-matcher/0.3.1) under MPL-2.0. The [notices](../../THIRD_PARTY_NOTICES.txt) include the upstream texts and versioned source locations.

## Evidence

Check [filter semantics](../../../bd-search/tests/filters.rs), [headless frames](../../../bd-ui/tests/frames.rs), [modal restoration](../../scripts/ui-test.py), [evidence retention](../../../bd-context/src/ranking.rs) and [scripted requests](../../scripts/replay-test.py). The package check disallows a UI dependency on the host. The [benchmark](../../../bd-search/benches/filter.rs) separates corpus construction from matching and bounded ranking.
