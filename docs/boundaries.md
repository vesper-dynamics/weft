# Weft ownership

The root library preserves public imports. weft-shell owns terminal handoff and optional inference. Start with a single matching source topic. For example, run python3 scripts/context.py handoff from the Weft repository.

## Invariant

A human owns each interactive submission. Preserve ordinary Bash-style operation with the AI feature disabled. The shell alone owns execution, session state, foreground jobs and host observations.

## Change one behavior

Start with [shell/src/editor/submission.rs](../shell/src/editor/submission.rs). Reproduce it in [scripts/pty-test.py](../scripts/pty-test.py) before changing the implementation. Run `python3 scripts/context.py --find submission` to narrow a shell issue.

Direct sibling dependencies in the manifest — `bd-agent`, `bd-context`, `bd-editor`, `bd-praxis`, `bd-provider`, `bd-terminal`, `bd-ui`. Other packages resolve through Cargo.lock.
