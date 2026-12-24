# Architecture decisions

Each record documents a decision implemented in the current tree. The numbering orders these records for reference. The [architecture](../architecture.md) describes current behavior and the [checkpoint](../../HANDOFF.md) records work in progress.

| Record | Decision | Status |
| --- | --- | --- |
| [0001](0001-brush.md) | Embed Brush for shell execution | Implemented |
| [0002](0002-praxis.md) | Keep task progress in the Praxis ledger | Implemented |
| [0003](0003-draft.md) | Keep one replicated buffer per command | Implemented |
| [0004](0004-submission.md) | Separate review, staging and shell submission | Implemented |
| [0005](0005-optional-assistance.md) | Make inference optional and outbound context explicit | Implemented |
| [0006](0006-context.md) | Budget the current operation before adding history | Implemented |
| [0007](0007-workspace.md) | Isolate four packages along existing ownership boundaries | Graph superseded by 0008 |
| [0008](0008-panels.md) | Share search and render transient panels inside one terminal lease | Screen choice superseded by 0009 |
| [0009](0009-inline.md) | Park the primary screen while transient tools have focus | Default superseded by 0024, retained as fallback |
| [0010](0010-reasoning.md) | Separate streamed reasoning, answer content and output budgets | Implemented |
| [0011](0011-context-hygiene.md) | Clean and account for context before model transmission | Implemented |
| [0012](0012-model-tools.md) | Make /ask model-first with loopback tools and automate step checks | Routing updated by 0019 |
| [0013](0013-ai-crates.md) | Isolate provider transport and agent orchestration into optional crates | Package layout superseded by 0018 |
| [0014](0014-shell-experience.md) | Elevate standalone shell ergonomics: 50k history, rich modal/completion, pickers and native prompt | Implemented |
| [0015](0015-shared-history.md) | Resolve history after startup and protect the newest command during rotation | Implemented |
| [0016](0016-local-context.md) | Rank local evidence before truncation and scope Praxis to explicit task questions | Implemented |
| [0017](0017-collaborative-document-engine.md) | Evolve bd-editor into a shared human–AI collaborative document foundation | Implemented |
| [0018](0018-boundary.md) | Split the libraries into independent sibling repositories and retain public re-exports | Implemented |
| [0019](0019-guided-questions.md) | Gather narrow local evidence, validate tool rounds and test actual inference | Implemented |
| [0020](0020-local-diagnostics.md) | Choose the smallest local observation before inference | Implemented |
| [0021](0021-guided-planning.md) | Build reviewed file steps, bound retries and display measured values locally | Implemented |
| [0022](0022-diagnostic-notes.md) | Separate local readings from optional model-selected notes | Implemented |
| [0023](0023-numbered-notes.md) | Disambiguate note selection and separate diagnostic grades | Implemented |
| [0024](0024-background.md) | Preserve native text under Kwi graphics or compose a validated tmux snapshot | Implemented |
| [0025](0025-foreground-shutdown.md) | Forward shutdown only to a verified foreground child group | Implemented |

## Recording a change

Write a new numbered record for a lasting change to ownership, authority, identity, compatibility, privacy or context policy. Describe the concrete failure, options considered, decision, tradeoffs and observable check. Mark a proposal as proposed until the decision is made. If it replaces an earlier choice, link the records in both directions and mark the earlier one superseded. Keep routine fixes in Git and test results in the handoff.
