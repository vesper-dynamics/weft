# 0017 · Evolve `bd-editor` into a shared human–AI collaborative document foundation

**Status:** Implemented (Phase 1 primitives: opaque CRDT anchors, span attribution, immutable snapshots and undo-impact inspection; document-scale span indexing and graphical frontends remain future phases)

## Context

Weft's headless [editor crate](../../../bd-editor/AGENTS.md) already runs on a safe-Rust RGA CRDT (`bd_editor::buffer::Buffer`) with Lamport-ordered merges, independent `Human` and `Assistant` undo tracks and revision-bound proposal staging ([Decision 0003](0003-draft.md), [Decision 0004](0004-submission.md)). Because it has zero Brush, terminal, filesystem, clock, runtime or model dependencies, it is also the natural foundation for a standalone Plain-style everyday text editor (terminal and eventually graphical) where humans, local models, remote models and software agents collaborate directly on real files.

However, auditing `bd-editor` revealed four places where the implementation was still prompt-shaped:

1. **Raw byte offsets instead of CRDT anchors.** `Draft` stored `cursor: usize` and `mark: Option<usize>`, forcing `Draft::undo` to jump the cursor to the end of the line. `Proposal` stored raw `Range<usize>` byte offsets locked to a single `revision`, which is right for strict shell-command submission but cannot express a document proposal that rebases across non-overlapping edits.
2. **Flat storage and full-log replay.** `Buffer` caps shell drafts at 8,192 events / 65,536 atoms, scans UTF-8 prefixes on `replace()`, and replays the full `BTreeMap` on undo or merge. That is fast and predictable for shell prompts but unsuitable for large documents.
3. **Opaque authorship and undo impact.** Visible atoms already carried `(clock, Actor)` provenance internally, but callers could not query contiguous actor-attributed spans, inspect whether undoing an edit affected another collaborator's work, or extract exact changed spans since a prior snapshot for bounded AI context assembly.
4. **Unwritten multi-layer boundaries.** Without an explicit contract separating CRDT convergence, collaborative authority and filesystem persistence, future work could accidentally equate "replicas converged" with "permitted to overwrite `/etc/...`" or leak internal atom indices into frontends and AI tools.

## Decision

Treat **collaboration** — not any specific tree structure or UI toolkit — as the architectural goal, and evolve `bd-editor` in staged, verifiable layers under the following invariants:

1. **Three distinct layers:**
   - *Document consistency:* the CRDT guarantees deterministic convergence, idempotent merge and causal ordering.
   - *Collaborative intent and authority:* separate direct authorized edits from staged proposals; distinguish authorship (who wrote a span) from approval (who accepted it); keep provider/model names out of the CRDT protocol.
   - *Application correctness and persistence:* file open/save, permissions, atomic replacement, external disk edits, validation and privileged writes live in a separate persistence/host layer. CRDT convergence never implies filesystem write permission.
2. **Logical CRDT semantics separated from physical storage:**
   - Expose **opaque stable anchors** (`Anchor` with explicit `Bias::Left` / `Bias::Right`, plus `AnchorRange`), **immutable `Snapshot`s**, **span `Attribution`** and **change-range / conflict queries** (`has_edits_in`, `changed_spans_since`, `undo_impact`) so frontends and AI context builders never bind to raw byte offsets or internal atom indices.
   - Keep the existing bounded RGA in `editor/src/buffer.rs` as both the lightweight shell-prompt engine (protecting keystroke tail latency) and the **executable reference oracle**. Any future document-scale physical index (such as a persistent, copy-on-write, CRDT-aware span tree / SumTree) must match this reference model under randomized differential property tests.
3. **Two frontends, one headless semantic core — AI always optional:**
   - The shell works without AI. The editor works without AI.
   - Terminal (Weft prompt and TUI editor) and graphical (Plain-style desktop editor) frontends share the semantic document engine while keeping separate presentation and input adapters.
4. **Context-engine synergy:**
   - `Snapshot`, `AnchorRange`, `Attribution` and `changed_spans_since` let `bd-context` retrieve only the relevant anchored region and diff since an agent's last observation rather than whole files or transcripts. Authorization over what an agent may see remains in the context layer, never the CRDT.

### Implemented in this record (Phase 1)

- Added `editor/src/buffer/anchor.rs`: opaque `Bias` (`Left`, `Right`), `Anchor` and `AnchorRange` resolved deterministically against the total RGA order (including tombstones), with an O(visible) fast path when the anchored atom is visible and zero extra allocation on `Buffer::replace`.
- Added `editor/src/buffer/snapshot.rs`: `Attribution`, `UndoImpact` and immutable `Snapshot`, plus `Buffer::attributions`, `Buffer::undo_impact`, `Buffer::snapshot`, `Buffer::has_edits_in` (atom-level conflict detection for anchored ranges) and `Buffer::changed_spans_since`.
- Added `editor/src/buffer/proposal.rs`: deletion-aware `Buffer::diff_since(&Snapshot) -> Option<Vec<Change>>` (capturing pure deletions, pure insertions and replacements uniformly with exact patch reconstruction) and multi-hunk `AnchoredProposal` (`rebase` → `Clean` / `Conflict` / `Unrelated`, plus atomic all-or-nothing `apply`).
- Updated `Draft::undo` to preserve the caret across undo/redo via a CRDT `Anchor` (clamped to valid grapheme boundaries) instead of jumping to the end, and exposed anchor/snapshot/attribution helpers on `Draft`.
- Extended `editor/tests/buffer.rs` and `editor/tests/convergence.rs` with deterministic and randomized multi-replica tests verifying anchor convergence, deletion/restoration behavior, attribution partitioning, undo-impact detection, exact deletion-aware diff reconstruction, and atomic anchored-proposal rebasing.

### Deferred to later phases

- Document-scale physical storage (run-length compressed CRDT spans / persistent copy-on-write summarized tree with O(1) structurally shared `Snapshot`s and incremental line indexing, benchmarked across real file distributions), differentially tested against the Phase 1 RGA oracle.
- Generalized participant/replica/transaction/task identifiers beyond the two-actor `Human | Assistant` enum, plus checkpoint compaction / tombstone retention policies for long-lived offline replicas.
- Standalone document host (atomic file persistence, external-change detection, virtualized 2D viewport) and Plain-style graphical frontend.

## Tradeoffs

- Keeping `Buffer::replace` unchanged preserves zero regression in shell prompt memory and p99 keystroke latency, at the cost of deferring multi-megabyte document storage to a subsequent SumTree/span-indexed implementation behind the same opaque `Anchor`/`Snapshot` API.
- Tombstone anchor resolution walks the shared deterministic RGA order on demand rather than maintaining a second persistent index in the prompt buffer. That keeps the prompt buffer tiny and guarantees single-source-of-truth ordering between `rebuild()` and `resolve()`.
- Strict shell-command `Proposal` staging ([Decision 0004](0004-submission.md)) remains revision-locked so a human edit can never silently alter a shell command about to be handed to Brush; anchored rebasing via `AnchorRange` + `has_edits_in` is additive for collaborative document editing.

## Observable checks

- `cargo test --locked --manifest-path ../bd-editor/Cargo.toml --test buffer --test convergence` verifies `Bias::Left`/`Bias::Right` insertion boundaries, deleted-atom anchoring and undo restoration, randomized 32-seed multi-replica convergence of anchors and attributions, `UndoImpact` dependency detection, and `Snapshot` non-overlapping rebase vs. overlapping conflict checks.
- `python3 scripts/context.py --check` and `./scripts/check` verify module size budgets, `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]` and shell-prompt regression immunity.
