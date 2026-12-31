# weft · handoff

Updated 2026-12-31.

## True now

- A usable Bash-style shell on Brush, with optional assistance. Only the person
  submits a command. A standalone build has no AI.
- History, help and settings open over the prompt and leave it untouched. Each
  visible completion menu takes Enter to choose, never to run.
- Terminal replies cannot reach the draft. Direct TERM and HUP forward to a
  verified foreground child, then the terminal is restored.
- `./scripts/check --release` covers both builds, 60 Bash comparisons with two
  known differences, terminals, tmux and archives.

## Broken or untested

- Live models are unmeasured on this revision.
- Physical terminals, fonts, resize reflow and external SSH need a person.
- Programs that ignore signals can outlive the shell. Other writers to the same
  terminal can disturb the display; `WEFT_OVERLAY=text` avoids graphics.

## Next

- Run [the workstation checks](docs/testing.md#workstation-checks) in Ember.
- Measure models with [automated sessions](docs/debugging.md#run-an-automated-session).
- Keep distribution on hold until both are done.
