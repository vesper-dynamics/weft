#!/usr/bin/env python3
"""Find a work area or print one bounded slice of current Rust source."""
import argparse
import os
import json
from pathlib import Path

from context_topics import EDITOR, WORKSPACE

ROOT = Path(__file__).resolve().parents[1]
MAX_BYTES = 16 * 1024
ROOTS = {
    "ctx:": "../bd-context/src",
    "ui:": "../bd-ui/src",
    "theme:": "../bd-theme/src",
    "terminal:": "../bd-terminal/src",
    "search:": "../bd-search/src",
    "provider:": "../bd-provider/src",
    "agent:": "../bd-agent/src",
    "@": "shell/src",
    "core:": "src",
    "praxis:": "../bd-praxis/src",
    "": "../bd-editor/src",
}
EDITOR_DIRS = ("../bd-editor/src", "shell/src/editor", "shell/src/help")


def read_module(key, editor):
    # Keys come exclusively from the checked-in index. User search strings
    # never become paths, glob patterns or shell commands.
    prefix = next(p for p in ROOTS if key.startswith(p))
    folder = Path(ROOTS[prefix])
    path = folder / (key.removeprefix(prefix) + ".rs")
    # Only catalog roots may cross the repository boundary. Reject
    # traversal and symlinks inside the selected module or its parents.
    file = Path(os.path.abspath(ROOT / path))
    if (
        ".." in path.parts[len(folder.parts):]
        or not path.is_relative_to(folder)
        or file.resolve() != file
        or not file.is_file()
    ):
        raise SystemExit(f"Expected a local source module at {path}")
    source = file.read_text(encoding="utf-8")
    if not source.startswith("//!"):
        raise SystemExit(f"{path} needs an ownership header")
    if editor and len(source.splitlines()) > 300:
        raise SystemExit(f"{path} exceeds the editor limit of 300 lines")
    return str(path), source


def describe(topic, spec):
    goal, keys, test = spec
    modules = dict(read_module(key, topic in EDITOR) for key in keys.split())
    body = f"# {topic} · {goal}\n\nCheck with {test}\n"
    for path, source in modules.items():
        body += f"\n## {path}\n\n```rust\n{source}```\n"
    size = len(body.encode())
    if size > MAX_BYTES:
        raise SystemExit(f"Split {topic} into smaller work areas ({size} bytes)")
    return dict(topic=topic, goal=goal, bytes=size, files=list(modules), test=test), body


def check(rows, editor):
    mapped = {path for row in rows for path in row["files"]}
    for folder in EDITOR_DIRS if editor else ROOTS.values():
        for path in (ROOT / folder).rglob("*.rs"):
            if str(path.relative_to(ROOT)) not in mapped:
                raise SystemExit(f"Add {path.relative_to(ROOT)} to a context topic")
    label = "Editor" if editor else "Workspace"
    print(f"{label} context: {len(mapped)} modules, {len(rows)} slices, "
          f"largest {max(row['bytes'] for row in rows)} bytes")


def main(editor_only=False):
    topics = EDITOR if editor_only else EDITOR | WORKSPACE
    if EDITOR.keys() & WORKSPACE.keys():
        raise SystemExit("Duplicate topic name across catalogs")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("topic", nargs="?", choices=topics)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--json", action="store_true", help="machine-readable manifest")
    mode.add_argument("--check", action="store_true", help="validate coverage and budgets")
    mode.add_argument("--source", action="store_true", help="print one source slice")
    parser.add_argument("--find", metavar="TERM", help="match topics, descriptions or source paths")
    args = parser.parse_args()
    if args.find is not None and (args.topic or args.check):
        parser.error("--find searches the catalog")
    if args.check and args.topic:
        parser.error("--check covers all topics")
    if args.source:
        if not args.topic:
            parser.error("--source requires one topic")
        print(describe(args.topic, topics[args.topic])[1], end="")
        return
    rows = [describe(key, topics[key])[0] for key in ([args.topic] if args.topic else topics)]
    if args.find is not None:
        rows = [r for r in rows if args.find.casefold() in
                " ".join([r["topic"], r["goal"], *r["files"]]).casefold()]
    if args.check:
        if not editor_only:
            check([row for row in rows if row["topic"] in EDITOR], True)
        check(rows, editor_only)
    elif args.json:
        print(json.dumps(rows, indent=2))
    else:
        for row in rows:
            print(f"{row['topic']:12} {row['bytes']:5} B   {row['goal']}")
            if args.topic:
                print(*row["files"], row["test"], sep="\n")
        if not rows:
            parser.error("no matching topics")


if __name__ == "__main__":
    main()
