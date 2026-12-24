# Praxis: A Polymorphic Task Architecture

Sections 1–6 define the task model. Section 7 shows how Rust Weft applies it and preserves the original Go example for comparison. Section 8 lists the [foundational invariants](#8-foundational-invariants). For a working example, see [Propose, act and verify](../README.md#propose-act-and-verify).

Praxis is the reusable task model underlying weft's multi-step workflows. It provides a clean conceptual base for purposeful work performed by humans, AI models, deterministic software, or combinations of all three.

For current local `/ask @task` behavior see [decision 0020](decisions/0020-local-diagnostics.md). The next step and the highest-priority evidence gap can refer to different parts of the task.

## 1. Purpose

A task is not an endless chat transcript, a rigid script, or an autonomous agent. It is a persistent objective pursued through bounded operations, observation, consolidation, and revision.

Consider cleaning a bathroom: you may hold the full layout of the room, tools, cleaners, and desired standard in mind, yet while cleaning the sink you pull only the supplies needed for that piece, inspect the result, put them away, and move on to the next area. The whole task remains known without occupying immediate working attention. Praxis makes this separation explicit.

**Context follows attention, not history.** Small, focused operations compose into large accomplishments. Continuity belongs to the task state rather than any single model or conversation window.

## 2. The abstract task

A task is a stateful contract composed of:

| Component | Meaning |
| --- | --- |
| Objective | Desired outcome and why it matters |
| Acceptance criteria | Observable conditions for success, including qualitative criteria requiring human judgment |
| Constraints | Non-negotiable requirements, permissions, preferences, exclusions, and deadlines |
| Plan | Persistent, revisable task knowledge: direction, operations, dependencies, decisions, progress, and evidence references |
| Knowledge store | Retained observations, artifacts, instructions, and source references; never blindly injected wholesale |
| Participants | Humans, models, deterministic tools, or specialists, each with explicit capabilities and authority |
| Working context | Temporary, operation-specific projection of relevant knowledge |
| Operation receipt | Intended action, actual action, actor, exit status, observation summary, and verification state |
| Lifecycle | Current state, revision counter, pause/block status, and completion status |

The plan is the durable organizing representation of task knowledge. Large evidence and artifacts live outside it and are referenced by ID. Persistence means surviving operation boundaries; disk persistence and cross-session resumption are optional implementation choices.

## 3. Universal operation cycle

1. **Orient:** Read the objective, constraints, and current plan. Determine whether the task is complete, paused, blocked, or ready for the next operation.
2. **Focus:** Select one meaningful bounded operation with a clear purpose, prerequisites, and expected outcome.
3. **Prepare:** Project an immediate working context from relevant plan state, constraints, findings, skills, and current environment. Exclude unrelated history.
4. **Act:** Perform the operation with the appropriate participant or tool under the domain's approval and execution policy.
5. **Observe:** Capture what actually happened, including errors, partial results, and uncertainty. Distinguish intended action from actual action.
6. **Consolidate:** Extract durable findings, decisions, and receipts. Update operation status and release temporary working context.
7. **Reassess:** Compare the updated state against the objective and acceptance criteria. Revise remaining steps if needed, continue, pause, or finish.

The cycle does not require invoking a model at every stage; deterministic transitions are preferred whenever sufficient.

```mermaid
flowchart TD
    A[Persistent plan and task knowledge] --> B[Focus on next operation]
    B --> C[Project immediate working context]
    C --> D[Act or collaborate]
    D --> E[Observe actual outcome]
    E --> F[Consolidate receipt and release context]
    F --> G[Reassess objective and revise plan]
    G --> H{Outcome}
    H -->|Continue| A
    H -->|Satisfied| I[Complete and report]
    H -->|Blocked or paused| J[Preserve state and wait]
    J -->|Resume| A
    H -->|Cancelled| K[Record partial outcome]
```

## 4. State and information model

- **Task lifecycle:** `active` → `completed`; an active task may become `paused`, `blocked`, or `cancelled`. Resuming returns to `active` and revalidates environment-dependent assumptions where needed.
- **Operation lifecycle:** `pending` → `active` → `executed` / `verified` / `failed` / `skipped`.

Keep these representations strictly distinct:
- Facts and observations (with source and freshness).
- Hypotheses and uncertainty.
- Intentions and proposed operations.
- Non-negotiable user constraints and decisions.
- Actual executed actions and observed outcomes.
- Verification evidence supporting acceptance or rejection.

Plan revisions preserve the objective, constraints, durable findings, and completed receipts unless explicitly changed by an authorized participant. Never silently convert a hypothesis into a fact, a proposal into an executed action, or a zero exit code into verified task completion.

## 5. Context architecture

Persistent task knowledge is not prompt history. A working context is a bounded projection assembled for one focused operation:
- Compact objective and all active non-negotiable constraints (constraints survive compaction).
- Relevant durable findings and prior operation receipts (including actual user edits).
- The currently focused operation and any failure/uncertainty details.
- Necessary domain skills and fresh observations.

Deterministic parsing, normalization, deduplication, and filtering run first; specialist models perform semantic selection only when justified. After an operation finishes, retain a concise receipt and durable findings, then release the temporary projection. Reconstructing each step's context from durable task state enables seamless model switching between steps, dedicated worker extraction, and manual human intervention without losing task continuity.

## 6. Collaboration and authority

The human may direct, edit, perform, skip, pause, resume, revise, or cancel operations at any time. Collaboration is ordinary work, not a special escape hatch.

Authority is never implied by model capability or by a plan. For consequential mutations, approval binds to the exact operation being executed; if the human edits a proposed command before submitting it, the receipt records and evaluates the actual submitted command rather than the original proposal.

## 7. Specialization in weft

### Rust Weft

A task lives in memory across commands and model changes within one shell session. The [task ledger](../../bd-praxis/src/lib.rs) keeps the objective, constraints, findings, steps and receipts. The [context builder](../../bd-context/src/context.rs) selects what fits in one request. Use `/plan context` to inspect the proposed revision request locally before invoking `/adapt`.

Consider a step that proposes writing `Hello` to a file with a declarative check (`file_contains`). You stage it with Ctrl+X, change the text to `Hello Weft` and press Enter. Brush runs the edited command. When the prompt returns with exit 0, the receipt records both the proposal and what you submitted, and Weft evaluates the declarative check locally: passing confirms and advances, failing holds focus on the step. Steps without a declarative check advance on exit 0 while recording `exit-0 only` instead of claiming verification.

You can also run `/verify #2 file $WORK/hello.txt Hello Weft` manually to inspect and confirm a receipt on pass. Reopening the step keeps the old receipt for review and invalidates its confirmation for the new attempt. Once every current step finishes, Weft reports `Verified` (all checks passed) or `Completed` (verified vs exit-0 counts) and clears the plan automatically.

See [Praxis and context](architecture.md#praxis-and-context) for the current implementation and [verification and compatibility](testing.md#go-reference-and-release-gates) for remaining work.

### What a file check proves

| Check | Required observation |
| --- | --- |
| `file` | Nonempty regular file |
| `file_contains` | Bounded UTF-8 file containing the requested substring |
| `executable` | Nonempty regular file with owner execute permission |
| `file_exact` | Exact UTF-8 bytes, including the final newline if specified. Setting `executable` to true also requires a nonempty file and the owner execute bit. |

Exact comparison reads at most the expected length plus one byte from a regular file opened without following its final symlink. The expectation is bounded at 4,096 bytes. Host permission checks never execute the file. General model steps that ask to verify executability must supply an appropriate check. The review label describes the declared check.

Use `/verify #1 check` to inspect the original condition again after correcting a file. A matching manual file or directory observation also repeats a declared condition before confirming the receipt. Resolution uses the current shell directory and variables. A stale or failed submission cannot receive confirmation. A successful recheck can settle a zero-exit failure without running its command again.

### Original Go reference

The following example comes from the Go repository’s `docs/praxis.md` at commit `c596b99`. The package paths, file patch workflow and shell integration in this example belong to the Go implementation.

weft is an interactive shell with a collaborative CRDT editing buffer; the native shell remains the execution environment and the human retains sole execution authority.

In weft:
- **Layer 0 (`internal/plan`)** owns durable task state, constraints, findings, intended-vs-actual operation receipts, non-destructive revisions, lifecycle transitions, and bounded working-context projection, independent of terminal rendering or shell I/O.
- **Structured diffs (`internal/patch`)** let models propose targeted file edits while deterministic Go verifies file freshness (SHA-256), renders colored unified diffs, and stages safe reviewable apply commands into the CRDT buffer.
- **Read-only inspection (`internal/inspect`)** and **domain skills (`internal/skills`)** gather grounded evidence without granting execution authority.
- **The interactive coordinator (`internal/app`)** keeps straightforward step transitions deterministic and zero-latency (`Ctrl+X` stage → `Enter` run in the real shell → authenticated `weft-exit` progression), invoking models only for diagnosis, revision (`/adapt`), or verification (`/verify`).

## 8. Foundational invariants

- The objective governs the plan; the plan is revisable.
- Persistent task knowledge and immediate working context are distinct.
- Constraints survive plan revisions and context compaction.
- Every operation has a bounded purpose and an honest intended-vs-actual receipt.
- Observations are distinguishable from assumptions, intentions, and exit codes.
- Completion is assessed against observable criteria, not merely exhausting steps.
- The task core stays independent of any particular model, host, or terminal interface.
