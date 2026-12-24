# 0020 · Local diagnosis from bounded observations

Implemented 2026-12-16. [0022](0022-diagnostic-notes.md) supersedes the diagnostic commentary and routing described here. Extends [0019](0019-guided-questions.md).

## Failure and decision

In a guided run, a failed literal read took three primary calls and 11,106 request bytes. After a fresh metadata check established absence, the model queried shell context and proposed another check. Asking it to avoid repetition conflicted with requiring a proposal.

For a failed literal `cat NAME` with a missing entry and no further instruction, Weft now requests one explanation. It omits history, file contents and tools. The entry may have changed since the command. Its original contents and the user's intended source remain unknown. No part of a prose answer can become a pending change. Use `/fix NOTE` to request further work. Keep the full reviewed path for ambiguous failures.

## Check

Run `python3 scripts/auto-session-test.py` after a debug build. The replay tests real request construction and file review with synthetic responses. Use the guided preset to measure live behavior. A model can still give poor advice in prose, so check both the tool permissions and the answer.

## Direct measurements

[0021](0021-guided-planning.md) adds original byte counts and host-formatted GiB for root usage, adds MiB alongside KiB for process RSS and moves display of these measurements into the host.

A complete, unpinned local question can match one typed diagnostic. Weft checks the inspector grant and explicitly opts into the smaller projection. Each one uses a fixed collector with a five-second deadline. The general guide matcher is too broad to authorize this automatically.

| Example question | Evidence in the primary request |
| --- | --- |
| How many packages do I have installed? | Manager and installed count, plus explicit and dependency counts where available |
| Show my root filesystem usage | Total, used and available GiB rounded to two decimals, and the usage percentage from df |
| Show my top 3 processes by CPU | Up to three visible PIDs, names and lifetime CPU percentages. Use memory for RSS in KiB. The maximum is ten. |
| Show my hardware temperatures | First twelve labelled readings at most, with incomplete coverage flagged |
| Show my boot error and warning counts | Current boot, latest forty visible priorities 0–4, with unreadable and older coverage flags. No message text or worker. |

The automatic request includes no tools or prior chat. Neither the question nor its answer enters session dialogue. An unavailable source remains unavailable. This costs some flexibility in exchange for a small, predictable packet. Explicit guide pins and general model-directed inspections can send more, including journal excerpts for boot triage. See the [provider matrix](../providers.md).

## Task questions

A later successful step can conceal an earlier failed check. Praxis selects one current evidence gap and reports its step, status and execution number. Failed commands take precedence over contradictory results, inconclusive checks, unverified successes and skips. A skipped step has no execution number. The context packet retains verified step numbers and all prior unresolved numbers by status. Reopening a step removes obsolete proof. The gap does not move the plan cursor or request another command.
