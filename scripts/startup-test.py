"""Exercise unmodified Brush startup in a disposable HOME."""
from pathlib import Path
import runpy
import subprocess
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
Session, START = pty["Session"], pty["START"]
PROFILE = str(pty["ROOT"] / "examples/editor.json")


def fixture(home):
    helpers = home / "tools with spaces"
    helpers.mkdir()
    (helpers / "helper.sh").write_text('echo "$1" >> visits\n')
    (home / "library").write_text('tools="$HOME/tools with spaces"\n'
                                  'library_arg="$1"\nreturn 7\n')
    (home / "shared").write_text('source "$tools/helper.sh" nested\n')
    (home / "startup").write_text(
        'before=loaded\n'
        'rc_location="${BASH_SOURCE[0]}"\n'
        'source "$HOME/library" "one word"\n'
        'library_rc=$?\n'
        'source "$tools/helper.sh" direct\n'
        'direct_rc=$?\n'
        '. "$HOME/shared"\n'
        '. "$tools/helper.sh" dot\n'
        'after=ready\n'
        'alias sample="echo ALIAS-OK"\n'
        'probe() { echo "$before:$library_arg:$library_rc:$direct_rc:$after"; }\n'
        "PS1='own-prompt> '\n")
    (home / ".bashrc").symlink_to(home / "startup")


def bashrc(home):
    fixture(home)
    original = (home / ".bashrc").read_bytes()
    s = Session(str(home), "--bashrc", "--editor", PROFILE)
    try:
        output = s.expect(b"Ctrl+G AI")
        assert b"own-prompt> " in output and b"error:" not in output, output[-600:]
        assert (home / "visits").read_text().splitlines() == ["direct", "nested", "dot"]
        s.command(b'test "$rc_location" = "$HOME/.bashrc" && echo SOURCE-OK', b"\r\nSOURCE-OK\r\n")
        s.command(b"probe", b"\r\nloaded:one word:7:0:ready\r\n")
        s.command(b"sample", b"\r\nALIAS-OK\r\n")
        s.command(b"echo ac\x1b[Db", b"\r\nabc\r\n")
        for name in (b"source", b"."):
            s.command(name + b' "$tools/helper.sh" manual', START)
        assert (home / "visits").read_text().splitlines()[-2:] == ["manual", "manual"]
        assert (home / ".bashrc").is_symlink()
        assert (home / ".bashrc").read_bytes() == original
    finally:
        s.close()


def custom(home):
    fixture(home)
    (home / "other").write_text("PS1='custom> '\n")
    s = Session(str(home), "--bashrc", "--rcfile", str(home / "other"))
    try:
        s.expect(b"custom> ")
        assert not (home / "visits").exists()
    finally:
        s.close()


def invocation(home):
    (home / "init").write_text("PS1='init-ok> '\n")
    s = Session(str(home), "--norc", "--init-file", str(home / "init"),
                SHELL="/bin/example", SHLVL="3")
    try:
        s.expect(b"init-ok> ")
        s.command(b'echo "$SHELL:$SHLVL"', b"\r\n/bin/example:4\r\n")
    finally:
        s.close()

    (home / ".bash_profile").write_text("echo should-not-load\n")
    def child(name, flags, command):
        out = subprocess.run([name, "--noprofile", "--norc", *flags, "-c", command],
                             executable=pty["EXE"], cwd=home, timeout=5,
                             env=dict(HOME=str(home), PATH="/usr/bin:/bin", SHLVL="4",
                                      SHELL="/bin/example"), capture_output=True)
        assert (out.returncode, out.stderr) == (0, b""), out
        return out.stdout

    assert child("-weft", [], 'shopt -q login_shell && echo "$0"') == b"-weft\n"
    assert child("weft", [], 'echo "$SHELL:$SHLVL"') == b"/bin/example:5\n"
    assert child("weft", ["-hBHb"], 'echo {a,b}') == b"a b\n"
    assert child("weft", ["+B"], 'echo {a,b}') == b"{a,b}\n"
    for flag, name in zip("hmBHb", ("hashall", "monitor", "braceexpand", "histexpand", "notify")):
        assert child("weft", ["-" + flag], f'[[ -o {name} ]] && echo on') == b"on\n"
        assert child("weft", ["+" + flag], f'[[ ! -o {name} ]] && echo off') == b"off\n"


def starship(home):
    fixture(home)
    with (home / "startup").open("a") as rc:
        rc.write('eval "$(starship init bash)"\n')
    config = home / "prompt.toml"
    config.write_text("format = 'STARSHIP-OK> '")
    s = Session(str(home), "--rcfile", "absent", "--bashrc", "--offline",
                "--editor", PROFILE, STARSHIP_CONFIG=str(config))
    try:
        s.expect(b"STARSHIP-OK> ")
        assert (home / "visits").read_text().splitlines() == ["direct", "nested", "dot"]
        s.command(b"false", START)
        s.command(b'echo "status=$?"', b"\r\nstatus=1\r\n")
        s.command(b"sample", b"\r\nALIAS-OK\r\n")
    finally:
        s.close()


def clean(home):
    fixture(home)
    s = Session(str(home), "--bashrc", "--norc")
    try:
        s.expect(START)
        assert not (home / "visits").exists()
        s.command(b'echo "clean${before-unset}"', b"\r\ncleanunset\r\n")
    finally:
        s.close()


if __name__ == "__main__":
    tests = [bashrc, custom, clean, invocation]
    if Path("/usr/bin/starship").exists():
        tests.append(starship)
    for test in tests:
        with tempfile.TemporaryDirectory() as directory:
            test(Path(directory))
            print(f"PASS   startup {test.__name__}")
