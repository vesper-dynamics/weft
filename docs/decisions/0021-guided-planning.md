# 0021 · Guided planning and measured answers

Implemented 2026-12-16. [0022](0022-diagnostic-notes.md) supersedes the diagnostic commentary and routing described here. Extends [0020](0020-local-diagnostics.md).

## What failed

The same local demo request produced a plan once and exhausted its output
budget during thinking on another run. The completed plan described execute
permission but checked only for a nonempty file. The process test accepted
the first PID even when the model converted resident memory incorrectly.

## Decision

Keep the model involved where a choice is useful. For a simple greeting
script, let it choose the greeting. For small projects let it describe a
folder and text lines. Rust can construct literal commands and their checks
from those inputs. The host still validates every command, stages only on
Ctrl+X and runs only on a separate submission. A plan is never a file approval.

We considered a larger generation allowance. It would reserve more context
for every answer without addressing the mismatch between a command and its
check. Instead, loopback profiles can cap individual operations and allow
one fresh attempt after a reasoning-only cutoff. The retry costs another
input packet. It cannot spend more than the remaining time or generation
allowance. Traces keep both attempts separate.

For direct measurements the host displays its own rows before inference.
The model gets a narrow observation and can add a qualitative caveat. This
sacrifices streaming for that short comment so additional digits can be
withheld. A model can still misinterpret evidence in words. The grader
checks the rows, units and scope independently of the prose.

## Limits and checks

The greeting grammar deliberately accepts simple basenames and complete
phrases. Project descriptions support one new directory here, eleven files
at most and a final newline per line. Other goals use general plans. A
permission bit proves neither successful execution nor trustworthiness.
The file guards protect ordinary interactive use. Concurrent replacement of
a path by another process remains possible across shell commands.

From Weft, use `python3 scripts/replay-test.py` to exercise both plan forms,
cutoffs, invalid replies, explicit submission and permission repair. After a
debug build use `python3 scripts/auto-session-test.py` to compare rendered
rows with the actual requests. See [the live presets](../debugging.md#run-an-automated-session).
