"""Read local help and resume a live draft in an isolated terminal."""
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))


def read_help(session, query=b""):
    session.send(b"/help" + (b" " + query if query else b"") + b"\r")
    output = session.expect(pty["PROMPT"])
    # Discard the submitted text and the next editor frame. Check just the
    # help content so echoing a typed example cannot make a test pass.
    body = output.split(pty["PROMPT"])[0].rsplit(b"\r\n\x1b[J", 1)[-1]
    assert b"\x1b" not in body, body[:100]
    return body.decode()


def check(home):
    s = pty["Session"](home, "--offline", NO_COLOR="1")
    try:
        s.resize(80)
        s.expect(pty["START"])
        index = read_help(s)
        assert index.count("/plan") == 1 and "/help plan" in index
        assert "Ctrl+X" not in index and "/help keys" in index
        plan = read_help(s, b"plan")
        assert "/plan local COMMAND" in plan and "/plan retry N" in plan
        # /pla has several matches. Choose the first before submission.
        assert read_help(s, b"/pla\t\r") == plan
        assert "Appearance" in read_help(s, b"theme")
        assert "Keyboard shortcuts" in read_help(s, b"keys")
        assert "Alt+V" in read_help(s, b"paste")
        assert "Search past commands" in read_help(s, b"Ctrl+R")
        unknown = read_help(s, b"unrecognized-canary")
        assert "No matching" in unknown and "canary" not in unknown
        s.resize(42)
        narrow = read_help(s)
        assert all(len(row) < 42 for row in narrow.splitlines())
        assert "Plans and checks" in narrow and narrow.count("/plan") == 1
        s.resize(80)

        # F1 works mid-line, in a selection and during a history search.
        s.send(b"echo ac\x1b[D\x1bOP")
        s.expect(b"Keyboard shortcuts")
        s.send(b"\x03")
        s.command(b"b", b"\r\nabc\r\n")
        s.send(b"echo red\x1bt\x1b[11~")
        s.expect(b"Keyboard shortcuts")
        s.send(b"\x03")
        s.command(b"blue", b"\r\nblue\r\n")
        s.send(b"\x12abc\x1bOP")
        s.expect(b"Keyboard shortcuts")
        s.send(b"\x03")
        s.command(b"\r", b"\r\nabc\r\n")

        # Help cannot execute even a staged command. Enter remains separate.
        s.send(b"/plan local echo deliberate > proof\r")
        s.expect(b"Ctrl+X stage")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        s.send(b"\x1bOP")
        s.expect(b"Keyboard shortcuts")
        s.send(b"\x03")
        s.expect(b"Enter run edited")
        assert not Path(home, "proof").exists()
        s.send(b"\r")
        s.expect(b"Step exit 0")
        assert Path(home, "proof").read_text() == "deliberate\n"
    finally:
        s.close()


with tempfile.TemporaryDirectory() as home:
    check(home)
print("Offline help, topic completion, F1 and review passed")
