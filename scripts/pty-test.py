"""Exercise the real binary under a controlling terminal with a disposable HOME."""
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import signal
import struct
import tempfile
import termios
import time
import traceback

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")).resolve()
EXE = ROOT / "weft" if os.getenv("WEFT_TEST_RELEASE") == "1" else TARGET / "debug/weft"
if os.getenv("WEFT_TEST_STANDALONE") == "1":
    EXE = TARGET / "release/weft-standalone"
START = b"\x1b[?2004h"
# An animation tick also starts a synchronized frame. Only an editor redraw
# clears the remaining screen, which distinguishes a finished request.
PROMPT = b"\r\n\x1b[?2026h\x1b[?25l\r\x1b[J"


class Session:
    def __init__(self, home, *options, binary=EXE, **env):
        self.pid, self.fd = pty.fork()
        if not self.pid:
            os.chdir(home)
            os.execve(binary, [str(binary), *options], dict(
                HOME=home, TERM="xterm-256color", PATH="/usr/bin:/bin", **env))
        self.resize(92)

    def resize(self, width, rows=30):
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, width, 0, 0))

    def expect(self, needle, timeout=5, *, after=b""):
        result = b""
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if select.select([self.fd], [], [], .1)[0]:
                try:
                    result += os.read(self.fd, 65536)
                except OSError:
                    break
                # A read can straddle the tail of an earlier redraw. When
                # requested, match only a frame after this operation's output.
                offset = result.find(after)
                if offset >= 0 and needle in result[offset + len(after):]:
                    return result
        raise AssertionError((needle, result[-480:]))

    def send(self, data):
        os.write(self.fd, data)

    def command(self, data, expected):
        self.send(data + b"\r")
        result = self.expect(START)
        result = result.replace(b"\x1b[?2004l\x1b[?25h\x1b[0m", b"")
        result = result.replace(b"\x1b[J", b"")
        assert expected in result, (expected, result[-480:])
        return result

    def close(self):
        os.close(self.fd)
        if self.pid and not os.waitpid(self.pid, os.WNOHANG)[0]:
            os.kill(self.pid, signal.SIGKILL)
            os.waitpid(self.pid, 0)


def smoke(home):
    Path(home, "rc").write_text("PS1='weft> '\nalias hi='echo ALIAS'\n")
    Path(home, "unusual file").write_text("COMPLETE\n")
    s = Session(home, "--rcfile", home + "/rc")
    try:
        first = s.expect(b"Ctrl+G AI")
        assert b"weft> " in first
        s.send(b"\x07")
        s.expect("AI · Ctrl+C cancel".encode())
        s.send(b"\x03")
        s.expect(START)
        s.command(b"hi", b"\r\nALIAS\r\n")
        s.command(b"v=weave; false", START)
        s.command(b'echo "$v:$?"', b"\r\nweave:1\r\n")
        s.command(b"echo ac\x1b[Db", b"\r\nabc\r\n")
        s.command(b"echo word\x1b[1;5Dfirst-", b"\r\nfirst-word\r\n")
        s.command(b"echo unus\t\x03", b"\r\nunus\r\n")
        s.command(b"echo ac\x1b[D\x1b[A\x1b[Bb", b"\r\nabc\r\n")
        s.command(b"echo undone!\x1a", b"\r\nundone\r\n")
        s.command(b"echo one\necho two", b"\r\none\r\ntwo\r\n")
        s.command(b"cat unus\t", b"\r\nCOMPLETE\r\n")
        s.send(b"for i in 1 2; do\r")
        s.command(b"echo RESULT-$i; done", b"RESULT-1\r\nRESULT-2")
        s.send(b"\x1b[200~echo PASTE\necho END\x1b[201~")
        s.expect(b"END")
        s.resize(52)
        s.command(b"", b"PASTE\r\nEND\r\n")
        s.send(b"echo cancel\x03")
        s.expect(START)
        s.command(b"echo ok | tr a-z A-Z", b"\r\nOK\r\n")
        s.send(b"sleep 30\r")
        s.expect(b"\x1b[?2004l")
        time.sleep(.15)
        s.send(b"\x03")
        s.expect(START)
        s.command(b"echo recovered", b"\r\nrecovered\r\n")
        s.send(b"exit 17\r")
        s.expect(b"exit\r\n")
        wait_exit(s, 17)
    finally:
        s.close()


def terminal_response_isolation(home):
    # Unsolicited control-string payloads can contain normal-looking text,
    # Enter, paste markers and C0 bytes. None may submit or edit the draft.
    s = Session(home, "--norc", "--offline")
    try:
        s.expect(START)
        s.send(b"echo CONTROL")
        s.expect(b"CONTROL")
        s.send(b"\x1b]52;c;fixture\r")
        time.sleep(.15)
        s.send(b"echo unexpected > unsubmitted\r\x07")
        s.command(b"-OSC", b"\r\nCONTROL-OSC\r\n")
        s.command(
            b"echo CONTROL\x1bPecho unexpected > unsubmitted\r\x1b\\-DCS",
            b"\r\nCONTROL-DCS\r\n")
        assert not Path(home, "unsubmitted").exists()
        s.send(b"exit 0\r")
        wait_exit(s, 0)
    finally:
        s.close()


def model_choice(home):
    """Keep the choice local and explicit. Unset models never reach transport."""
    trace = Path(home, "choice.jsonl")
    s = Session(home, "--debug", str(trace), WEFT_PORT="1")
    try:
        s.expect(b"Ctrl+G AI")
        s.send(b"/model\r")
        s.expect(PROMPT, after=b"No model selected")
        s.send(b"/ask hello\r")
        s.expect(PROMPT, after=b"use /model NAME or /help model")
        s.send(b"/research literal absent sample -- summarize\r")
        s.expect(PROMPT, after=b"No model selected")
        s.send(b"echo intact\x07shorten it\r")
        s.expect(PROMPT, after=b"No model selected")
        s.command(b"", b"\r\nintact\r\n")
        s.send(b"/ask what distro am I running?\r")
        s.expect(PROMPT, after=b"os-release")
        events = [json.loads(row) for row in trace.read_text().splitlines()]
        assert all(e["primary_request_bytes"] == e["worker_request_bytes"] == 0 for e in events)
        s.send(b"/model session-fixture\r")
        s.expect(PROMPT, after=b"session-fixture")
        s.send(b"/ask hello\r")
        s.expect(PROMPT, after=b"provider unavailable")
        assert json.loads(trace.read_text().splitlines()[-1])["primary_request_bytes"] > 0
    finally:
        s.close()


def workflow(home):
    Path(home, "items").write_text("ab cd\na-b-c\n")
    s = Session(home, "--norc", WEFT_PORT="1", WEFT_MODEL="fixture")
    try:
        s.expect(START)
        s.send(b"/find fuzzy items abc\r")
        s.expect(b"2 matches")
        s.send(b"/plan local echo planned > proof\r")
        s.expect(b"Ctrl+X stage")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        assert not Path(home, "proof").exists()
        # Cancellation must detach this step from the next ordinary command.
        s.send(b"\x03")
        s.expect(START)
        s.command(b"echo ordinary", b"\r\nordinary\r\n")
        s.send(b"/verify\r")
        s.expect(PROMPT, after=b"no submitted plan step")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        s.send(b"\x15echo actual > proof\r")
        s.expect(b"plan cleared")
        assert Path(home, "proof").read_text() == "actual\n"
        s.send(b"/plan show\r")
        s.expect(PROMPT, after=b"no active plan")
        s.send(b"/plan local echo next\r")
        s.expect(PROMPT, after=b"Ready")
        s.send(b"/plan cancel\r")
        s.expect(PROMPT, after=b"Plan cleared")
        s.send(b"echo preserved\x07change it\x03")
        s.command(b"", b"\r\npreserved\r\n")
        s.send(b"/ask RAM and CPU\r")
        s.expect(b"provider unavailable")
        s.send(b"/ask @firmw\tWhich version?\r")
        s.expect(b"provider unavailable")
        s.send(b"echo restored\x07change it\r")
        s.expect(b"provider unavailable")
        s.command(b"", b"\r\nrestored\r\n")
        s.send(b"/ask hello\r")
        s.expect(b"provider unavailable")
        s.command(b"echo still-working", b"\r\nstill-working\r\n")
    finally:
        s.close()


def artifacts(home):
    """Replay multi-step artifact checks entirely offline in the test HOME."""
    s = Session(home, "--offline", "--config", "absent")
    try:
        s.expect(START)

        def control(data, message):
            s.send(data + b"\r")
            s.expect(message, 10)

        def run_step():
            s.send(b"\x18")
            s.expect(b"Enter run edited")
            control(b"", b"Step exit 0")

        control(b"/ask hi", b"inference disabled")
        control(b"/skills bltth", b"bluetooth")
        control(b'/plan local WORK=$(mktemp -d "$PWD/work.XXXXXX")', b"Ctrl+X stage")
        control(b'/plan add echo original > "$WORK/hello.txt"', b"Ctrl+X stage")
        control(b'/plan add python3 -m venv --without-pip "$WORK/venv"', b"Ctrl+X stage")
        control(b"""/plan add echo 'import platform; print(platform.system())' > "$WORK/info.py" """,
                b"Ctrl+X stage")
        control(b'/plan add "$WORK/venv/bin/python" "$WORK/info.py" > "$WORK/output"', b"Ctrl+X stage")
        assert not list(Path(home).glob("work.*"))
        run_step()
        folder, = Path(home).glob("work.*")
        assert folder.is_dir()
        control(b"/verify #1 dir $WORK", b"Observed directory.")
        (folder / "two words").write_text("Hello Weft\n")
        (folder / "shortcut").symlink_to(folder)
        control(b"/verify dir $WORK/shortcut/", b"final path is a symbolic link")
        control(b"/verify dir $WORK/..", b"without parent traversal")
        control(b"/verify dir $(touch)", b"simple directory variable")
        control(b"/verify dir $WORK", str(folder).encode())
        control(b"/skip", b"Ctrl+X stage")
        control(b"/plan retry 2", b"Previous shell effects remain")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        control(b'\x15echo corrected > "$WORK/hello.txt"', b"Step exit 0")
        assert (folder / "hello.txt").read_text() == "corrected\n"
        control(b"/verify file $WORK/hello.txt original", b"File content differs")
        control(b"/verify file $WORK/hello.txt corrected", b"Observed matching file")
        control(b'/verify #2 file "$WORK/two words" Hello Weft', b"Observed matching file")
        control(b"/verify #1 dir $WORK", b"Observed directory.")
        control(b"/verify #0 dir $WORK", b"execution numbers start at one")
        run_step()
        assert (folder / "venv/bin/python").is_file()
        run_step()
        assert "platform.system()" in (folder / "info.py").read_text()
        # Keep step 5 pending while contradicting step 1 to verify reopen behavior.
        control(b"/verify #1 dir $WORK/hello.txt", b"The path is not a directory")
        control(b"/plan show", b"inconclusive")
        control(b"/plan retry 2", b"Previous shell effects remain")
        control(b"/verify #4 file $WORK/info.py x", b"execution belongs to an earlier attempt")
        control(b"/plan cancel", b"Plan cleared")
    finally:
        s.close()


def starship(home):
    Path(home, "rc").write_text('eval "$(starship init bash)"\n')
    config = Path(home, "star.toml")
    config.write_text("format = 'WEFT-PROBE> '")
    s = Session(home, "--rcfile", home + "/rc", STARSHIP_CONFIG=str(config))
    try:
        s.expect(b"WEFT-PROBE> ")
        s.command(b"x=foo; false", START)
        s.command(b'echo "$x:$?"', b"foo:1")
    finally:
        s.close()


def wait_exit(s, code):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        pid, status = os.waitpid(s.pid, os.WNOHANG)
        if pid:
            s.pid = 0
            assert os.waitstatus_to_exitcode(status) == code, status
            return
        time.sleep(.02)
    raise AssertionError("shell did not exit")


def prompt_events(home):
    profile = Path(home, "terminal.json")
    profile.write_text(json.dumps(dict(markers=True, mouse=True, kitty=True)))
    s = Session(home, "--norc", "--offline", "--editor", str(profile), NO_COLOR="1")
    try:
        s.expect(b"]7;file://")
        s.command(b"sleep .3 &", START)
        s.send(b"echo kept")
        out = s.expect(b"echo kept", after=b"Done")
        assert b"sleep" in out
        s.command(b"-draft", b"\x1b[<ukept-draft\r\n")
        s.send(b'echo "multi\nline"')
        s.expect(b'line"')
        for width, rows in [(180,40),(50,20),(120,34)]:
            s.resize(width,rows)
            s.expect(b'line"')
        s.command(b'',b"\x1b[<umulti\r\nline\r\n")
        s.command(b'echo size=$COLUMNS,$LINES', b"size=120,34\r\n")
    finally:
        s.close()


def foreground_modes(home):
    """The terminal must be cooked for foreground programs and on exit."""
    s = Session(home, "--norc", "--offline")
    try:
        s.expect(START)
        assert not termios.tcgetattr(s.fd)[3] & termios.ICANON
        s.send(b"echo not-submitted\x03")
        s.expect(START)
        s.command(b"python3 -c 'import termios; print(termios.tcgetattr(0)[3] & termios.ICANON != 0)'",
                  b"\r\nTrue\r\n")
        s.send(b"exit 0\r")
        wait_exit(s, 0)
        assert termios.tcgetattr(s.fd)[3] & termios.ICANON
    finally:
        s.close()


def shutdown(home, sig, mode):
    profile = Path(home, "terminal.json")
    profile.write_text(json.dumps(dict(markers=True, mouse=True, kitty=True)))
    s = Session(home, "--norc", "--offline", "--editor", str(profile))
    try:
        s.expect(b"]133;B")
        if mode == "panel":
            s.send(b"\x1bOQ")
            s.expect(b"Workspace")
        if mode == "paste":
            s.send(b"\x1b[200~echo unexpected > unsubmitted\r")
            time.sleep(.12)
        if mode == "control":
            s.send(b"\x1b]52;c;echo unexpected > unsubmitted\r")
            time.sleep(.12)
        os.kill(s.pid, sig)
        out = s.expect(b"\x1b[?25h", after=b"\x1b[?2004l")
        assert b"\x1b[?1000l" in out and b"\x1b[<u" in out
        wait_exit(s, 128 + sig)
        assert not Path(home, "unsubmitted").exists()
        assert termios.tcgetattr(s.fd)[3] & termios.ICANON
    finally:
        s.close()


def stopped_guard(home):
    for request in (b"\x04", b"exit 7\r"):
        s = Session(home, "--norc", "--offline")
        try:
            s.expect(START)
            s.send(b"sleep 3\r")
            s.expect(b"\x1b[?2004l")
            time.sleep(.15)
            s.send(b"\x1a")
            s.expect(START)
            s.send(request)
            s.expect(b"There are stopped jobs.")
            s.send(request)
            s.expect(b"\x1b[?2004l")
            if request.startswith(b"exit"):
                wait_exit(s, 7)
            else:
                wait_exit(s, 148)
        finally:
            s.close()


def suspend(home):
    s = Session(home, "--norc", "--offline")
    try:
        s.expect(START)
        s.send(b"sleep 10\r")
        s.expect(b"\x1b[?2004l")
        time.sleep(.2)
        s.send(b"\x1a")
        s.expect(START, 3)
        s.command(b"jobs", b"Stopped")
        s.send(b"fg\r")
        time.sleep(.2)
        s.send(b"\x03")
        s.expect(START)
    finally:
        s.close()


def diagnostics(home):
    """Only opted-in operation metadata may reach disk, including on failure."""
    trace = Path(home, "metrics.jsonl")
    Path(home, "secret-file").write_text("secret-record\n" * 30)
    s = Session(home, "--debug", str(trace), WEFT_PORT="1", WEFT_MODEL="secret-model")
    try:
        s.expect(START)
        s.command(b"echo secret-command", b"\r\nsecret-command\r\n")
        s.send(b"/find literal secret-file secret-record\r")
        s.expect(b"30 matches")
        s.send(b"/ask secret-question\r")
        s.expect(b"provider unavailable")
        s.command(b"true", START)
        raw = trace.read_text()
        assert "secret-" not in raw
        assert trace.stat().st_mode & 0o777 == 0o600
        events = [json.loads(line) for line in raw.splitlines()]
        assert [e["operation"] for e in events] == ["/find", "/ask"]
        assert events[0]["search"]["matches"] == 30 and events[0]["ok"]
        assert events[1]["primary_request_bytes"] > 0 and not events[1]["ok"]
        assert events[1]["search"] is None
    finally:
        s.close()
    s = Session(home, "--debug", str(trace), "--config", str(trace))
    try:
        s.expect(START)
        s.command(b"echo recover", b"\r\nrecover\r\n")
        s.send(b"/ask hello\r")
        s.expect(b"inference disabled")
        assert trace.read_text() == raw
    finally:
        s.close()


def neighbors(home):
    """A file cursor must survive cd but refuse a replacement or a new scan."""
    source = Path(home, "source log")
    data = b"ordinary\n" * 50000 + b"before\x1b]52;X\x07\r\ncenter\nlast"
    source.write_bytes(data)
    s = Session(home, "--offline")
    try:
        s.expect(START)

        def check(command, phrase):
            s.send(command + b"\r")
            return s.expect(PROMPT, after=phrase)

        query = b'/find literal --from=50000 "source log" center'
        check(query, b"50002  center")
        check(b"/around 50001", b"choose a displayed line")
        check(b"/around 50002 9", b"use /around")
        s.command(b"cd /", START)
        out = check(b"/around 50002 1", b"50003  last")
        assert b"50001  before" in out and b"50002  center" in out
        assert b"\x1b]52;" not in out and b"ordinary" not in out
        s.command(b'cd "$HOME"', START)
        replacement = Path(home, "replacement")
        replacement.write_bytes(data.replace(b"center", b"secret"))
        replacement.replace(source)
        out = check(b"/around 50002", b"source changed")
        assert b"secret" not in out
        check(b'/find regex "source log" secret', b"50002  secret")
        check(b"/forget", b"Search locations cleared")
        check(b"/around 50002", b"run /find first")
        check(b'/find fuzzy "source log" scrt', b"50002  secret")
        check(b'/find literal "source log" missing', b"0 matches")
        check(b"/around 50002", b"run /find first")
    finally:
        s.close()


def busy(home):
    """A sparse, oversized record keeps the search running during typeahead."""
    with Path(home, "big").open("wb") as source:
        source.truncate(768 * 1024 * 1024)
    s = Session(home, "--norc")
    try:
        s.expect(START)
        s.send(b"/find literal big missing\r")
        time.sleep(.10)
        s.send(b"echo kept > saved\r")
        s.expect(b"Typed during request", 7)
        assert not Path(home, "saved").exists()
        s.command(b"", START)
        assert Path(home, "saved").read_text() == "kept\n"
        s.send(b"/find literal big missing\r")
        time.sleep(.10)
        s.send(b"echo cancelled > no\x03")
        s.expect(b"cancelled\r\n")
        s.command(b"echo success", b"\r\nsuccess\r\n")
        assert not Path(home, "no").exists()
    finally:
        s.close()


if __name__ == "__main__":
    # An unavailable signal facility must fail the gate without concealing
    # independent failures in command handoff, job control or rendering.
    cases = [prompt_events, foreground_modes, smoke, terminal_response_isolation, model_choice, workflow,
             diagnostics, neighbors, artifacts]
    if Path("/usr/bin/starship").exists():
        cases.append(starship)
    if os.getenv("WEFT_TEST_STRESS"):
        cases.append(busy)
    if os.getenv("WEFT_TEST_SUSPEND"):
        cases.extend([suspend, stopped_guard])
    checks = [(case.__name__, case, ()) for case in cases]
    checks.extend((f"shutdown_{mode}", shutdown, (sig, mode)) for sig, mode in (
        (signal.SIGTERM, "prompt"), (signal.SIGHUP, "panel"), (signal.SIGTERM, "paste"),
        (signal.SIGTERM, "control")))
    failed = []
    for name, case, args in checks:
        with tempfile.TemporaryDirectory() as home:
            try:
                case(home, *args)
                print(f"PASS   PTY {name}", flush=True)
            except Exception:
                traceback.print_exc()
                failed.append(name)
    if failed:
        raise SystemExit("Failed PTY checks: " + ", ".join(failed))
    print("PTY smoke passed")
