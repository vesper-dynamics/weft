"""Exercise failure cases of the repository's contributor checks offline."""
import json
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from pathlib import Path
from unittest.mock import patch

import architecture
import context


class DevelopmentChecks(unittest.TestCase):
    def test_contributor_links(self):
        # Only local, inline Markdown links. Keep this check independent of
        # hosting-specific heading slugs and external network availability.
        root = context.ROOT
        guides = [root / name for name in ("README.md", "HANDOFF.md", "CLAUDE.md", "GEMINI.md",
                                             "AGENTS.md", "../bd-editor/AGENTS.md", "shell/AGENTS.md",
                                             "src/AGENTS.md", "../bd-praxis/AGENTS.md", "../bd-provider/AGENTS.md",
                                             "../bd-agent/AGENTS.md", "../bd-ui/AGENTS.md", "../bd-search/AGENTS.md")]
        for guide in [*guides, *(root / "docs").rglob("*.md")]:
            for link in re.findall(r"\]\(([^)\s]+)\)", guide.read_text(encoding="utf-8")):
                path = link.split("#", 1)[0]
                if path and "://" not in path:
                    target = (guide.parent / path).resolve()
                    self.assertTrue(target.is_relative_to(root.parent) and target.exists(), (guide, link))

    def test_dependency_drift(self):
        graph = {**architecture.LIBRARIES, architecture.HOST: {"weft", "bd-provider", "bd-agent", "bd-editor", "bd-ui", "bd-terminal"}}
        architecture.check_graph(graph)
        for package, bad in [("bd-context", "bd-agent"), ("bd-context", "tokio"),
                             ("bd-ui", "weft-shell"), ("bd-search", "bd-ui"),
                             ("bd-editor", "bd-praxis"), ("bd-praxis", "tokio"),
                             ("weft", "brush-core"), ("bd-provider", "brush-core"),
                             ("bd-provider", "bd-editor"), ("bd-agent", "brush-core"),
                             ("bd-agent", "bd-ui"), ("weft-shell", "bd-praxis")]:
            with self.assertRaises(ValueError):
                architecture.check_graph({**graph, package: graph[package] | {bad}})

    def test_production_features(self):
        shell = "weft-shell v0.4.0|\n"
        provider = "bd-provider v0.4.0|default\n"
        full = shell + provider + "bd-agent v0.4.0|\n"
        architecture.check_production(full, False)
        architecture.check_production(shell, True)
        for tree, standalone in [(shell, False), (shell + provider, False),
                                 (shell + provider, True), (full, True), ("", True)]:
            with self.assertRaises(ValueError):
                architecture.check_production(tree, standalone)
        with self.assertRaisesRegex(ValueError, "test-hook"):
            architecture.check_production(full + "bd-provider v0.4.0|default,test-hook (*)", False)

    def test_source_index_is_bounded_and_local(self):
        with TemporaryDirectory() as tmp, patch.object(context, "ROOT", Path(tmp).resolve()):
            src = context.ROOT / "shell/src"
            src.mkdir(parents=True)
            path = src / "extra.rs"
            path.write_text("//! " + "界" * 5500)
            with self.assertRaisesRegex(SystemExit, "Split"):
                context.describe("extra", ("Fixture", "@extra", "check"))
            with self.assertRaisesRegex(SystemExit, "Add shell/src/extra.rs"):
                context.check([], False)
            (src / "link.rs").symlink_to(path)
            for key in ("link", "../src/extra", "/external"):
                with self.assertRaisesRegex(SystemExit, "local source"):
                    context.read_module("@" + key, False)

    def test_editor_compatibility_and_manifest_size(self):
        def run(script, *args):
            return subprocess.check_output([sys.executable, context.ROOT / "scripts" / script, *args])

        source = run("context.py", "handoff", "--source")
        self.assertEqual(source, run("editor-context.py", "handoff", "--source"))
        row, = json.loads(run("context.py", "--find", "submission.rs", "--json"))
        self.assertEqual(row["bytes"], len(source))
        self.assertIn("shell/src/editor/submission.rs", row["files"])
        self.assertEqual([], json.loads(run("context.py", "--find", "../config", "--json")))


if __name__ == "__main__":
    unittest.main()
