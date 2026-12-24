"""Check declared package boundaries, including optional and test dependencies."""
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LIBRARIES = {
    "bd-context": {"regex", "serde_json", "serde", "bd-praxis", "bd-search"},
    "bd-ui": {"ab_glyph", "bd-search", "ratatui-core", "ratatui-widgets", "bd-theme",
                "unicode-segmentation", "unicode-width"},
    "bd-search": {"regex", "strsim", "nucleo-matcher"},
    "bd-editor": {"getrandom", "serde_json", "bd-search", "serde", "unicode-segmentation", "unicode-width"},
    "bd-praxis": {"serde"},
    "bd-theme": {"serde", "serde_json", "toml_edit"},
    "bd-terminal": {"rustix", "nix", "base64", "miniz_oxide"},
    "weft": {"bd-context", "bd-editor", "bd-praxis", "serde_json"},
    "bd-provider": {"bd-context", "anyhow", "thiserror", "tokio", "serde", "serde_json", "rustix", "tempfile"},
    "bd-agent": {"bd-context", "bd-provider", "anyhow", "tokio", "serde", "serde_json", "rustix", "tempfile"},
}
HOST = "weft-shell"


def check_graph(dependencies):
    expected = {*LIBRARIES, HOST}
    if dependencies.keys() != expected:
        raise ValueError(f"Review workspace membership: {sorted(dependencies.keys() ^ expected)}")
    # Effectful dependencies belong in the host. Its use of the task ledger
    # goes through the root library's integration API.
    for name, allowed in LIBRARIES.items():
        unexpected = dependencies[name] - allowed
        if unexpected:
            raise ValueError(f"{name}: review dependency boundary for {sorted(unexpected)}")
    if dependencies[HOST] & expected != {"weft", "bd-provider", "bd-agent", "bd-editor", "bd-ui", "bd-terminal"}:
        raise ValueError("Update the shell dependency decision before changing its workspace edges")


def check_production(tree, standalone):
    """Verify resolved production features, independent of dev-dependencies."""
    ai = {"bd-agent", "bd-provider"}
    packages = set()
    for row in tree.splitlines():
        package, features = row.rsplit("|", 1)
        name = package.split()[0]
        packages.add(name)
        if name == "bd-provider" and "test-hook" in features.removesuffix(" (*)").split(","):
            raise ValueError("Provider test-hook enabled in production")
    expected = set() if standalone else ai
    if HOST not in packages or packages & ai != expected:
        mode = "standalone" if standalone else "default"
        raise ValueError(f"Review {mode} shell production dependencies: {sorted(packages & ai)}")


def check_manifest(path):
    with path.open("rb") as stream:
        manifest = tomllib.load(stream)
    if not manifest.get("lints", {}).get("workspace"):
        raise ValueError(f"{path}: inherit workspace lints")
    for field in ("version", "edition", "license", "publish"):
        if manifest["package"].get(field) != {"workspace": True}:
            raise ValueError(f"{path}: inherit package.{field}")
    for table in (manifest, *manifest.get("target", {}).values()):
        for group in ("dependencies", "dev-dependencies", "build-dependencies"):
            for name, spec in table.get(group, {}).items():
                if not isinstance(spec, dict) or not spec.get("workspace"):
                    raise ValueError(f"{path}: inherit {name} from workspace.dependencies")


def main():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--filter-platform", "x86_64-unknown-linux-gnu", "--locked", "--offline", "--format-version", "1"],
        cwd=ROOT))
    packages = [pkg for pkg in metadata["packages"] if pkg["source"] is None]
    check_graph({pkg["name"]: {dep["name"] for dep in pkg["dependencies"]} for pkg in packages})
    for package in packages:
        check_manifest(Path(package["manifest_path"]))
    tree = ["cargo", "tree", "--locked", "--offline", "-p", HOST, "--edges", "normal",
            "--prefix", "none", "--format", "{p}|{f}"]
    for flags in ([], ["--no-default-features"]):
        resolved = subprocess.check_output([*tree, *flags], text=True, cwd=ROOT)
        check_production(resolved, standalone=bool(flags))
    print("Workspace boundaries, default and standalone feature graphs passed")


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        raise SystemExit(str(error)) from error
