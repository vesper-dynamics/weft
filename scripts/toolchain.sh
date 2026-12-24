# Sourced from the repository root. A workstation may already have the exact
# compiler under rustup's stable alias while disconnected from the registry.
# Keep overrides process-local and respect any explicit developer selection.
if [ -z "${RUSTUP_TOOLCHAIN:-}" ] && command -v rustup >/dev/null 2>&1; then
    pinned=$(sed -n 's/^channel = "\([^"]*\)"/\1/p' rust-toolchain.toml)
    if ! rustup which --toolchain "$pinned" cargo >/dev/null 2>&1 &&
        [ "$(rustup run stable rustc -V 2>/dev/null | cut -d ' ' -f 2)" = "$pinned" ]; then
        export RUSTUP_TOOLCHAIN=stable
    fi
fi
