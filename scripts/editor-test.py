"""Black-box editing with synthetic profiles, input, history and VISUAL."""
import json
import re
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
Session, START, PROMPT = (pty[k] for k in ("Session", "START", "PROMPT"))


def open_editor(home, profile, **env):
    Path(home, "profile.json").write_text(json.dumps(profile))
    return Session(home, "--offline", "--editor", "profile.json", **env)


def control(s, request, response):
    s.send(request + b"\r")
    return s.expect(PROMPT, after=response)


def readline(home):
    Path(home, "Documents").mkdir()
    Path(home, "sample data").write_text("needle\n")
    s = open_editor(home, {}, NO_COLOR="1")
    try:
        s.expect(START)
        s.command(b"echo 'two words'", b"\r\ntwo words\r\n")
        s.command(b"printf '<%s>' \x1b.", b"<two words>")
        s.command(b"echo two three\x1b\x08four", b"\r\ntwo four\r\n")
        s.command(b"echo ba\x14", b"\r\nab\r\n")
        s.command(b"junk end\x1b[7~\x1b[3;5~echo\x1b[8~!", b"\r\nend!\r\n")
        s.command(b'echo "a\x1b\rb"', b"\r\na\r\nb\r\n")
        s.command(b"echo ~/Doc\t", (home + "/Documents/").encode())
        control(s,b"/find lit\tsam\tneedle",b"needle")
        s.command(b"echo 'firstlast"+b"\x1b[D"*4+b"\r\x1b[8~'", b"\r\nfirst\r\nlast\r\n")
        for typed,expected in [
            (b"/ask @gr test"+b"\x1b[D"*5+b"\t",b"/ask @graphics test"),
            (b"/plan pa\t",b"/plan pause"),
            (b"/worker journal of\t",b"/worker journal off"),
            (b"/verify #2 di\tDoc\t",b"/verify #2 dir Documents/"),
            (b"/research reg\tsam\t",b"/research regex 'sample data' "),
        ]:
            s.send(typed)
            s.expect(expected)
            s.send(b"\x03\x03")
            s.expect(START)
    finally:
        s.close()


def completion_choice(home):
    # Keep the executable search path deterministic across installations.
    Path(home, "examples").mkdir()
    tool = Path(home, "exampletool")
    tool.write_text("#!/bin/sh\necho RAN\n")
    tool.chmod(0o700)
    s = open_editor(home, {})
    try:
        s.expect(START)
        s.command(b"PATH=$HOME", START)
        s.send(b"ex\t")
        s.expect(b"exampletool", after=b"Enter choose")
        s.send(b"\r")
        accepted = s.expect(b"offline", after=b"examples/")
        assert START not in accepted and b"failed to execute" not in accepted
        # The selected directory is still editable. Brush receives only cd.
        s.command(b"\x01cd ", START)
        s.command(b"pwd", (home + "/examples\r\n").encode())
    finally:
        s.close()


def editing(home):
    s = open_editor(home, {"editing": {"bindings": {"alt-z": "select_all"},
                                      "abbreviations": {"ll": "echo mapped"}}})
    try:
        s.expect(START)
        s.command(b"ll\x1b ", b"\r\nmapped\r\n")
        s.command(b"oops\x1bzecho valid", b"\r\nvalid\r\n")
        s.command(b"echo red\x1btblue", b"\r\nblue\r\n")
        s.command(b"echo first\x1bs!\x1bn", b"\r\nfirst\r\n")
        s.command(b"echo autocomplete", b"\r\nautocomplete\r\n")
        s.send(b"echo au")
        s.expect(b"\x1b[2;38;5;245mtocomplete")
        s.command(b"\x1b[C", b"\r\nautocomplete\r\n")
        control(s, b"/editor mode vi", b"Editor Vi")
        s.send(b"echo abc\x1b")
        s.expect(b"VI NORMAL")
        s.command(b"hxi", b"\r\nab\r\n")
        control(s, b"/editor mode helix", b"Editor Helix")
        s.send(b"echo xyz\x1b")
        s.expect(b"HELIX NORMAL")
        s.command(b"xdi" + b"echo HELIX", b"\r\nHELIX\r\n")
        control(s, b"/editor mode emacs", b"Editor Emacs")
        control(s, b"/editor menu ide", b"menu Ide")
        s.send(b"/editor mode \t")
        s.expect(b"Enter choose")
        s.send(b"\x1b[B\r")
        # The first Enter accepts the menu choice into the draft.
        s.send(b"\x1baecho chosen")
        s.command(b"", b"\r\nchosen\r\n")
        control(s, b"/editor menu description", b"menu Description")
        control(s, b"/editor pairs on", b"pairs true")
        s.command(b'echo "pair', b"\r\npair\r\n")
    finally:
        s.close()


def handoff(home):
    stub = Path(home, "fixture")
    stub.write_text("""#!/bin/sh
set -eu
test -t 0
stty -a | grep -w 'icanon' | grep -vq -- '-icanon'
test "$(stat -c %a "$1")" = 600
test "$(stat -c %a "$(dirname "$1")")" = 700
test "$(cat "$1")" = 'echo original'
echo "$1" > "$HOME/location"
echo 'echo from-editor > proof' > "$1"
""")
    stub.chmod(0o700)
    s = open_editor(home, {"kitty": True, "markers": True}, VISUAL=str(stub))
    try:
        start = s.expect(b"\x1b]133;B\x07")
        assert b"\x1b[>1u" in start and b"\x1b]133;A\x07" in start
        s.send(b"echo original\x1be")
        result = s.expect(b"from-editor")
        assert b"\x1b[<u" in result and START in result
        assert not Path(Path(home, "location").read_text().strip()).parent.exists()
        assert not Path(home, "proof").exists()
        s.send(b"\r")
        result = s.expect(b"\x1b]133;B\x07")
        assert b"\x1b]133;C\x07" in result and b"\x1b]133;D;0\x07" in result
        assert Path(home, "proof").read_text() == "from-editor\n"
        s.command(b"echo Z\x1b[97;5uecho ", b"\x1b[<uecho Z\r\n")
        s.command(b"VISUAL=/usr/bin/false", START)
        s.send(b"echo preserved\x1be")
        s.expect(b"editor exited unsuccessfully")
        s.command(b"", b"\x1b[<upreserved\r\n")
    finally:
        s.close()


def mouse(home):
    Path(home, "profile.json").write_text('{"mouse":true}')
    Path(home, "rc").write_text("PS1='> '\n")
    s = Session(home, "--offline", "--editor", "profile.json", "--rcfile", home + "/rc")
    try:
        start = s.expect(START)
        assert b"\x1b[?1006h\x1b[?1000h" in start
        # Cursor after c is in column ten. Click on c in column nine.
        s.send(b"echo ac\x1b[<0;9;10M")
        s.expect(b"\x1b[6n")
        output = s.command(b"\x1b[<0;9;10m\x1b[10;10Rb", b"\x1b[?1006labc\r\n")
        assert b"\x1b[?1000l\x1b[?1006l" in output
        # Completion owns focus. A click cannot request a draft cursor report.
        for name in ("ax", "ay"):
            Path(home, name).touch()
        s.send(b"echo a\t")
        s.expect(b"ay", after=b"\x1b[?1049h")
        s.send(b"\x1b[<0;9;10M\x03")
        assert b"\x1b[6n" not in s.expect(b"\x1b[?1049l")
        s.command(b"b", b"\x1b[?1006lab\r\n")
        # A typed key cancels a pending report. Unsolicited reports do nothing.
        s.send(b"echo ac\x1b[<0;9;10M")
        s.expect(b"\x1b[6n")
        s.command(b"d\x1b[10;11Re", b"\x1b[?1006lacde\r\n")
        # The click is a row above the actual insertion point.
        s.send(b"echo ac\necho next\x1b[<0;9;10M")
        s.expect(b"\x1b[6n")
        s.command(b"\x1b[11;10Rb", b"\x1b[?1006labc\r\nnext\r\n")
    finally:
        s.close()


def invalid(home):
    s = open_editor(home, {"editing": {"bindings": {"ctrl-m": "clear"}}})
    try:
        s.expect(START, after=b"invalid editor settings")
        s.command(b"echo fallback", b"\r\nfallback\r\n")
    finally:
        s.close()



def shared(home, backend):
    if backend == "sqlite" and not Path("/usr/bin/sqlite3").exists():
        print("SKIP   shared SQLite (optional sqlite3 unavailable)")
        return
    path = Path(home, "history." + backend)
    profile = {"markers": True, "history": {"backend": backend, "path": str(path),
                                             "exclude_prefixes": ["echo excluded"]}}
    marker = b"\x1b]133;B\x07"
    s = open_editor(home, profile)
    try:
        assert b"unavailable" not in s.expect(marker)
        command = b"""echo "shared O'Brien ; .shell" >> proof"""
        for data in (command, b"false", b" echo leading", b"echo excluded"):
            s.send(data + b"\r")
            assert b"unavailable" not in s.expect(marker)
        control(s, b"/editor private on", b"private true")
        s.send(b"echo private\r")
        s.expect(marker)
        assert path.stat().st_mode & 0o777 == 0o600
        if backend == "sqlite":
            import sqlite3
            with sqlite3.connect(path) as db:
                entries = [json.loads(row[0]) for row in db.execute(
                    "SELECT entry FROM weft_history ORDER BY id")]
        else:
            entries = [json.loads(row) for row in path.read_text().splitlines()]
        assert [(e["command"], e["status"]) for e in entries] == [
            (command.decode(), 0), ("false", 1)], entries
        assert all(e["directory"] == home and e["timestamp"] > 0 for e in entries)
        # Open a second live terminal, search the first one's history. Enter
        # only recalls. The second physical Enter executes the recalled text.
        other = open_editor(home, profile)
        try:
            other.expect(marker)
            other.send(b"\x12:cwd :ok :cmd=echo shared")
            other.expect(b"1 result", after=b"Search  :cwd :ok :cmd=echo shared")
            other.send(b"\r")
            other.expect(b"proof")
            proof = Path(home, "proof")
            assert len(proof.read_text().splitlines()) == 1
            other.send(b"\r")
            other.expect(marker)
            assert len(proof.read_text().splitlines()) == 2
            other.send(b"\x12:fail false")
            results = other.expect(b"1 result", after=b"Search  :fail false")
            # The visible row precedes the input and uses separate SGR for matches.
            clean = re.sub(rb"\x1b\[[0-9;]*m", b"", results)
            assert "›   1 false".encode() in clean.split(b"Search  :fail false")[0]
        finally:
            other.close()
        print(f"PASS   {backend} sharing, search, privacy and status")
    finally:
        s.close()


def native_job_refresh(home):
    s = open_editor(home, {"prompt": "native"}, NO_COLOR="1")
    try:
        s.expect(START)
        s.send(b"sleep .4 &\r")
        s.expect("✦1".encode())
        s.send(b"echo preserved")
        output = s.expect(b"echo preserved", after=b"Done")
        assert "✦1".encode() not in output.split(b"Done")[-1]
        s.command(b"-draft", b"\r\npreserved-draft\r\n")
    finally:
        s.close()


def history_precedence(home):
    # Brush may set ATUIN_SESSION after process launch. An import opt-out
    # must not silently turn that into permission to write another log.
    log = Path(home, ".local/state/weft/history.jsonl")
    log.parent.mkdir(parents=True, mode=0o700)
    log.touch(mode=0o600)
    config = Path(home, ".config/weft/editor.json")
    config.parent.mkdir(parents=True)
    config.write_text(json.dumps({"atuin": False, "markers": True}))
    Path(home, ".bashrc").write_text("export ATUIN_SESSION=synthetic\n")
    for args, env in [(("--bashrc",), {}), (("--norc",), {"ATUIN_SESSION": "synthetic"})]:
        s = Session(home, "--offline", *args, **env)
        try:
            marker = b"\x1b]133;B\x07"
            s.expect(marker)
            s.send(b"echo isolated\r")
            s.expect(marker, after=b"isolated\r\n")
            assert not log.read_bytes()
        finally:
            s.close()


def unrelated_database(home):
    if not Path("/usr/bin/sqlite3").exists():
        return
    import sqlite3
    path = Path(home, "unrelated.sqlite")
    with sqlite3.connect(path) as db:
        db.execute("CREATE TABLE personal (value TEXT)")
    path.chmod(0o600)
    original = path.read_bytes()
    s = open_editor(home, {"history": {"backend": "sqlite", "path": str(path)}})
    try:
        s.expect(b"using session recall")
        s.command(b"echo fallback", b"fallback\r\n")
        assert path.read_bytes() == original
    finally:
        s.close()


def refuse(history_home):
    path = Path(history_home, "data")
    path.write_text("do not modify")
    link = Path(history_home, "link")
    link.symlink_to(path)
    for location, mode in ((link, 0o600), (path, 0o644), (path, 0o600)):
        path.chmod(mode)
        profile = {"history": {"path": str(location), "backend": "jsonl"}}
        s = open_editor(history_home, profile)
        try:
            s.expect(b"using session recall")
            s.command(b"echo still-works", b"\r\nstill-works\r\n")
            assert path.read_text() == "do not modify"
        finally:
            s.close()


def shell_experience(home):
    work = Path(home, "alpha-dir")
    work.mkdir()
    s = Session(home, "--norc", "--offline", NO_COLOR="1")
    try:
        s.expect(START)
        control(s, b"/editor persist on", b"persist true")
        s.command(b"cd alpha-dir && pwd", b"alpha-dir\r\n")
        s.command(b"cd .. && echo back", b"\r\nback\r\n")
        # Alt+Q cycles bare -> single -> double quotes on the token at cursor.
        s.send(b"echo hello\x1bq")
        s.expect(b"echo 'hello'")
        s.send(b"\x1bq")
        s.expect(b'echo "hello"')
        s.send(b"\x03")
        s.expect(START)
        # Prefix-aware Up recalls only matching commands.
        s.command(b"echo alpha-first", b"\r\nalpha-first\r\n")
        s.command(b"printf beta", b"beta")
        s.send(b"echo al\x1b[A")
        s.expect(b"echo alpha-first")
        s.send(b"\x03")
        s.expect(START)
        # Alt+J opens frecency directory jumper and stages cd without running.
        s.send(b"\x1bj")
        s.expect(b"Jump to directory")
        s.send(b"alpha\r")
        s.expect(b"Directory staged")
        s.command(b"", START)
        s.command(b"pwd", b"alpha-dir\r\n")
        # Alt+K saves a parameterized snippet and auto-selects {{who}}.
        s.send(b"echo hi {{who}}\x1bk")
        s.expect(b"Snippets")
        s.send(b"\x13greet\r")
        s.expect(b"Saved snippet 'greet'")
        s.send(b"\x03")
        s.expect(b"\x1b[?25h\x1b[?2026l", after=b"\x1b[?2026h\x1b[?25l\r")
        s.send(b"\x03")
        s.expect(START)
        s.send(b"\x1bk")
        s.expect(b"greet")
        s.send(b"\r")
        s.expect(b"type to replace placeholder")
        s.command(b"weft", b"\r\nhi weft\r\n")
        # Contextual git subcommand completion.
        s.send(b"git st\t")
        s.expect(b"git sta")
        s.send(b"\x03")
        s.expect(b"git st")
        s.send(b"\x03")
        s.expect(START)
        # Native built-in prompt renders cleanly without forking.
        control(s, b"/editor prompt native", b"prompt Native")
        s.command(b"echo native-ok", b"\r\nnative-ok\r\n")
    finally:
        s.close()
    # Second session auto-attaches to XDG persisted history without --editor.
    other = Session(home, "--norc", "--offline", NO_COLOR="1")
    try:
        other.expect(START)
        other.send(b"echo al\x1b[A")
        other.expect(b"echo alpha-first")
        other.send(b"\x03")
        other.expect(START)
    finally:
        other.close()


if __name__ == "__main__":
    for test in (
        readline,
        completion_choice,
        editing,
        handoff,
        mouse,
        invalid,
        refuse,
        native_job_refresh,
        history_precedence,
        unrelated_database,
        shell_experience,
    ):
        with tempfile.TemporaryDirectory() as home:
            test(home)
            print(f"PASS   editor {test.__name__}")
    for backend in ("jsonl", "sqlite"):
        with tempfile.TemporaryDirectory() as home:
            shared(home, backend)
