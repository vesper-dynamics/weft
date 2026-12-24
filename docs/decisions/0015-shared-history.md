# 0015 · Choose one history writer and keep complete records across rotation

Implemented. Extends [0014](0014-shell-experience.md).

## Failure

Startup files can activate Atuin after Weft has parsed its options. Opening an old automatic JSONL file before that decision can record a command twice, including in a file the user no longer expects to receive commands. A separate failure occurs at the storage limit. Reconstructing a log from its oldest in-memory entries can discard the newest submission or erase records excluded from one reader’s view.

## Decision

- Resolve recall at the first prompt, after Brush has sourced the requested startup files. Private mode takes precedence. Explicit storage stays explicit. A nonempty `ATUIN_SESSION` suppresses automatic JSONL attachment even if importing the snapshot fails or is disabled. User startup hooks continue to own their writes.
- Keep the original file open and locked while validating the delta. A waiting writer checks that the locked descriptor still names the current file. Bound lock retries to about 250 ms. After a write starts, an error may mean the command already reached disk. Never retry that write automatically.
- At rotation, reserve the new record and keep the longest suffix of complete records that fits the remaining budget. Copy from disk so another reader’s exclusions cannot delete rows. Sync the replacement in the same private directory, rename it and sync the directory.
- Publish only a complete, validated batch to the editor. On failure, retain usable recall in memory for the session and report loss of persistence.

## Tradeoffs and checks

A sidecar lock would require another private file and lifecycle. Cooperating writers instead recheck file identity after locking. This cannot coordinate unrelated programs that ignore the lock. An ordinary append has no per-command durability guarantee after power loss. Rotation copies up to 8 MiB, and a peer that sees a replacement reloads its snapshot at the next prompt.

Run `cargo test --locked -p weft-shell storage` for rotation boundaries, contention, replacement, links and malformed data. After a debug build, run `python3 scripts/atuin-test.py` and `python3 scripts/editor-test.py` for startup precedence and cross-session behavior.
