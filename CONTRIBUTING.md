# Contributing to weft

Run a persistent Brush shell with a collaborative prompt and optional assistance. Start with [AGENTS.md](AGENTS.md). Run `python3 scripts/context.py --find submission` to narrow a shell issue.

Propose one observable behavior. Reproduce it with synthetic input, including a rejection or cancellation case. Record your expected result. Add tests before exposing new public types. Explain units, bounds and authority in Rustdoc. Keep data collection separate from decisions.

Run `./scripts/check` from this directory and inspect `git diff --check`. Compare both consumers when changing a shared interface. Update the lockfile only for intentional dependency changes. Record missing coverage in HANDOFF.md. Do not publish artifacts from a development checkpoint.
