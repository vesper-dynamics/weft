# Writing Rust for Weft

A new contributor should be able to explain a change, locate the authority for it and run its regression test using a small amount of code. Use the same conventions for human and generated patches.

## Give domain words stable meanings

| Term | Meaning in Weft |
| --- | --- |
| Action | A requested edit such as moving or deleting a word. A host effect is represented separately by `Intent`. |
| Proposal | An immutable candidate replacement tied to one draft and revision. |
| Approval | A person's decision with a specific scope. Accepting a completion or staging a proposal grants no execution authority. |
| Revision | A local version of a draft, or a replacement of the pending plan suffix. Name the object when both are in scope. |
| Transaction | One all-or-nothing change, such as validating a complete new suffix before replacing the old one. |
| Execution | A submitted program whose exit status the host associates with a step. Its receipt records intended and actual text separately. |
| Observation | A fact from a named source with a scope, including the possibility that the source was unavailable. |
| Evidence | Selected observations supporting a particular claim. Retain provenance, freshness and gaps in coverage. |
| Context | The bounded information assembled for one operation. A task may retain much more state. |
| Verification | A decision about a particular criterion and current execution. A human attestation is a distinct event. |

## Make a file easy to enter

Start with a short `//!` statement of ownership and the constraint most likely to surprise the reader. Put the public contract before less important mechanics when that clarifies the flow. Keep helpers close to their callers. Put small behavior tests beside private rules and cross-package scenarios in `tests/` or a dedicated driver.

Prefer names with units or roles, such as `elapsed_ms`, `from_line` and `input_limit`. Keep short conventional variables within a narrow scope. Choose a descriptive module for a responsibility. Avoid shared `utils`, `common` or `manager` files that collect unrelated decisions.

Document what a caller must know to use a public item safely. Explain offsets, units, cancellation, error cases, side effects and any intentional panic. Give nontrivial contracts a tested example where helpful. Comments should explain the reason for a constraint. For instance, [proposal staging](../../bd-editor/src/review.rs) needs identity as well as revision because two new prompts both begin at revision zero.

## Prefer ordinary control flow

- Start with concrete values, borrowed inputs and an ordinary function. Introduce a trait, macro or generic parameter when a real caller needs the variation. A short loop often explains ordering and failure better than a nested iterator chain.
- Validate at boundaries and return early on failure. Separate parsing, decisions and effects when they have different owners. A [plan phase](../shell/src/control/plan.rs) excludes a simultaneous staged and submitted command. An independent proposal may still coexist with a staged draft.
- Prefer a domain type when mixing two numbers or strings could grant authority or invalidate proof. The [ledger](../../bd-praxis/src/lib.rs) converts user execution numbers to internal indices in one place. Avoid wrapping values that share exactly the same meaning.
- Use typed errors where a caller needs to branch, such as [edit rejection](../../bd-editor/src/buffer.rs). Preserve existing public error contracts. At a host boundary, add actionable context and redact sensitive data. Handle partial writes, malformed replies, cancellation and exhausted limits explicitly.
- Keep ownership local. Borrow disjoint fields or narrow a lock scope before cloning or adding synchronization. A bounded copy is appropriate for an immutable preview or snapshot. State what it preserves. Every task needs a clear owner at shutdown.
- Keep a visible decision trail from the input to the result. An input filter, syntax highlighter or compiled guide can inform a decision. None can authorize execution.

## Review size in context

| Signal | Review question |
| --- | --- |
| A function is usually 10–50 lines and now approaches 80–100 | Are validation, state changes and I/O independently testable? A cohesive dispatch table may still read best together. |
| A module approaches 500 lines | Can the next reader load only the relevant responsibility? Many Weft modules are well below 300. |
| Nesting exceeds three levels | Would a guard, pattern match or named decision remove an implicit condition? |
| More than five arguments | Do several values form a real concept with a shared lifetime? Avoid a catch-all context object. |

These are review prompts. The [source catalog](development.md#find-a-small-change) has two enforced limits. Each rendered topic must fit in 16 KiB and each module in the editor catalog must fit in 300 lines. Split by responsibility before removing useful explanations or tests.

## Mechanical checks

The workspace uses Rust 2024, four spaces, Unix newlines and a 100-column Rustfmt target. Use `cargo fmt --all`. Workspace lints forbid unsafe code, deny unused must-use results and reject `dbg!`, `todo!`, `unwrap` and `expect` under Clippy. Direct test assertions can unwrap. Test helpers should propagate failures. Public library APIs deny missing docs. Treat warnings as design feedback. A lint exception needs a narrow scope and a reason the invariant still holds.
