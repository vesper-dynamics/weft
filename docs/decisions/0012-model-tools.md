# 0012 · Make /ask model-first with loopback tools and automate step checks

Implemented. Local routing and task projection updated by [0019](0019-guided-questions.md). Extends [0002](0002-praxis.md), [0004](0004-submission.md), [0005](0005-optional-assistance.md) and [0011](0011-context-hygiene.md).

## Problem

Keyword routing intercepted `/ask` questions before they reached a configured local model, producing false local dumps on unrelated prompts and failing on multi-topic questions. Separately, requiring manual `/attest` commands after every step turned multi-step plans into repetitive confirmation busywork.

## Decision

When a local model is configured, `/ask` goes to the model directly through a loopback-only [tool loop](../../../bd-agent/src/tools.rs) with bounded [chat context](../../../bd-context/src/context/chat.rs) (up to four `/ask` exchanges, cleared by `/forget` or provider switches). Nine tools are exposed: `inspect_host` (closed read-only host inspectors with their compiled guide), `read_guide` (compiled skill guides), `shell_context` (non-secret working directory, shell and model), cwd-scoped read-only [workspace tools](../../../bd-agent/src/workspace.rs) (`read_file`, `search_files`, `git_status`, `git_diff`), reviewed [file patches](../../../bd-agent/src/patch.rs) (`propose_patch` with colored diff preview and byte-freshness `/apply`) and `propose_command` (Brush-validated command queued for explicit `Ctrl+X` staging, never executed). Opt-in `/fix [NOTE]` passes the last failed command and exit status (never foreground output) into the same local tool loop. External HTTPS endpoints remain explicit-text-only with no tools or history. No-model local inspection remains available when no model is configured or via `/inspect`.

Plan steps may carry an optional closed, read-only declarative [check](../../../bd-praxis/src/model.rs) (`exit_zero`, `dir`, `cwd`, `file`, `file_contains`, `env_set`). When a staged command returns exit 0, Weft evaluates the check automatically: passing checks confirm and advance, failing checks hold step focus, and `exit_zero` advances honestly without pretending to be machine-checked. Plans auto-retire once every step finishes as `Verified` or `Completed`. Manual `/verify` remains available and confirms its receipt on pass; `/attest` is removed.

## Tradeoffs and checks

Model-driven tool choice trades zero-latency canned dumps for model latency and relies on server tool-call support (falling back cleanly to a plain no-tool turn on HTTP 400/422). Bounded session memory can retain earlier `/ask` text until `/forget`. Declarative checks cover common host assertions without executing shell commands; arbitrary checks remain human-reviewed. [Follow-up tests](../../scripts/followup-test.py) exercise multi-tool `/ask`, session memory, unrelated-question restraint and `propose_command` staging. [Ledger tests](../../../bd-praxis/tests/ledger.rs) and [PTY tests](../../scripts/pty-test.py) verify declarative check evaluation and automatic plan retirement.
