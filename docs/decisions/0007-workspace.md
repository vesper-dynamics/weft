# 0007 · Isolate four packages along existing ownership boundaries

Package graph superseded by [0008](0008-panels.md). The host and library ownership rules remain in force. · [Decision index](README.md)

## Problem

The editor already had independent callers. The task ledger could run without the editor, Brush, JSON packet construction or model I/O. The remaining host pieces share terminal and provider lifetimes.

## Decision

Keep independent `bd-editor` and `bd-praxis` packages. The root `weft` library owns request projection, retrieval and guide selection, and preserves existing public paths. `weft-shell` integrates all effects. Keep provider and terminal adapters as focused modules within the host.

## Consequences

The [graph check](../../scripts/architecture.py) enforces direct dependency boundaries. The root library still brings in the editor for compatibility. A new crate should have a useful independent check, a distinct owner and a dependency it can leave behind. Review this decision before introducing a reverse edge.

## Check

Use `python3 scripts/context.py budget`. See `scripts/architecture.py` and `scripts/development-test.py` for regression coverage.
