# 0018 · Independent sibling projects

Implemented on 2026-12-16. Updates the package layout in [0013](0013-ai-crates.md). Earlier records describe the lineage. [Current graph](../architecture.md) governs direct imports.

The shell and compatibility facade share one workspace. Each independent bd library owns its manifest, lockfile, checks and history. Keep `weft::buffer`, `weft::praxis`, `weft::context`, `weft::evidence`, `weft::selection` and `weft::skills` as re-exports. The guides feature is optional in bd-context. It lets manual inspection work without provider transport.

A model client previously needed the entire root library to obtain sealed request types. It now consumes bd-context. The dependency includes the Praxis and search types, with no editor or shell. The terminal lease and theme roles moved to separate libraries. Brush job control, escape decoding, permission decisions and the only human submission path stay in Weft.

The cost is a coordinated checkout. Cargo resolves optional manifests even when building standalone. Run `python3 scripts/architecture.py` to test both production graphs and `python3 scripts/context.py --check` to verify the cross-repository source index.
