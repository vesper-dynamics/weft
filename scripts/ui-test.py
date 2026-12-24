"""Run the workspace inside a real PTY with synthetic profiles and no servers."""
import os
import subprocess
import json
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
ENTER = b"\x1b[?2026h"
LEAVE = b"\x1b[?2026h\x1b[?25l\r"
CANCEL = b"\x03"
APPLY = b"\x13"
CLEAR = b"\x15"
F2 = b"\x1bOQ"


def panel(s, keys, heading):
    s.send(keys)
    output = s.expect(heading, after=ENTER)
    assert b"\x1b[3J" not in output and output.count(b"\x1b[?1049h") <= 1
    return output


def close(s, key=CANCEL, restored=LEAVE):
    s.send(key)
    end = b"\x1b[?25h\x1b[?2026l" if restored == LEAVE else b"\x1b[?2026l"
    output = s.expect(end, after=restored)
    assert b"\x1b[3J" not in output and output.count(b"\x1b[?1049h") <= 1


def control(s, command, marker):
    s.send(command + b"\r")
    return s.expect(pty["PROMPT"], after=marker)


def bottom_row(home):
    """Park a wrapped, mid-line draft over synthetic external output."""
    s = pty["Session"](home, "--norc", "--offline", NO_COLOR="1")
    try:
        s.expect(pty["START"])
        s.resize(42, 9)
        primary = s.command(b"seq 1 50", b"49\r\n50\r\n")
        s.send(b"echo " + b"x" * 48 + "界".encode() + b"ac\x1b[D")
        primary += s.expect(b"ac", after="界".encode())
        enter, leave = b"\x1b[?1049h", b"\x1b[?1049l"
        for cancel in [CANCEL, b"\x1b"]:
            s.send(b"\x12seq")
            opening = s.expect(b"acseq", after=enter)
            s.send(cancel)
            closing = s.expect(b"\x1b[?25h\x1b[?2026l", after=leave)
            trace = opening + closing
            assert trace.count(enter) == trace.count(leave) == 1
            modal = trace.split(enter)[1].split(leave)[0]
            assert b"\n" not in modal and b"\x1b[3J" not in trace
            primary += trace
            if checker := os.getenv("WEFT_VTERM_CHECK"):
                subprocess.run([checker], input=primary, check=True)
        s.command(b"b", "界abc\r\n".encode())
        s.resize(92)
        s.send(b"echo abc\x12")
        s.expect(b"Search  echo abc", after=enter)
        s.send(F2)
        nested = s.expect(b"Workspace")
        s.send(CANCEL)
        nested += s.expect(b"Search  echo abc")
        assert enter not in nested and leave not in nested
        s.send(CANCEL)
        s.expect(b"\x1b[?2026l", after=leave)
    finally:
        s.close()


def offline(home):
    s = pty["Session"](home, "--norc", "--offline", NO_COLOR="1")
    try:
        s.expect(pty["START"])
        # A correction remains editable. The nearest command is never run.
        s.send(b"/confg\r")
        s.expect(b"did you mean /configure?")
        s.send(b"\x1b[Di\x1b[C\t\r")
        s.expect(b"Configuration")
        close(s)
        control(s, b"/editor", b"0 recalled commands")
        panel(s, b"/the\t\r", b"Appearance")
        close(s)
        panel(s, b"/editor th\t\r", b"Appearance")
        close(s)
        for path in [b" /theme", b"/no/such/path"]:
            s.command(path, pty["START"])
            s.command(b"echo status=$?", b"status=127\r\n")
        s.command(b"/bin/true", pty["START"])
        s.command(b"echo status=$?", b"status=0\r\n")

        # Park a mid-line draft, navigate nested pages, then resize and cancel.
        panel(s, b"echo ac\x1b[D" + F2, b"Workspace")
        s.send(b"skills\r~80 bluetoth")
        s.expect(b"88%")
        s.send(b"\r")
        s.expect(b"/  bluetooth")
        s.resize(26)
        s.expect(b"Resize")
        s.resize(92)
        s.expect(b"/  bluetooth")
        close(s)
        s.command(b"b", b"\r\nabc\r\n")
        panel(s, b"echo red\x1bt\x1b[12~", b"Workspace")
        s.send(b"\x1b[200~touch unwelcome\r\x1b[201~")
        s.expect(b"Invalid filter")
        s.send(b"\r")
        close(s, CLEAR + b"\x1b")
        s.command(b"blue", b"\r\nblue\r\n")
        assert not Path(home, "unwelcome").exists()
        panel(s, b"\x12~80 blue\x1b[57365u", b"Workspace")
        close(s, restored=b"Search  ~80 blue")
        s.command(b"\r", b"\r\nblue\r\n")

        # The launch lock still permits changing editor settings.
        panel(s, b"/configure\r", b"Inference locked")
        s.send(b"editor\rpairs\r")
        s.expect(b"Insert matching")
        close(s)
        control(s, b"/editor", b"pairs false")
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"editor\rpairs\r")
        close(s, APPLY)
        assert not Path(home, "editor.json").exists()
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"apply session")
        s.expect(b"Nothing is saved")
        close(s)
        control(s, b"/editor", b"pairs true")
        control(s, b"/configure on", b"inference disabled")
        panel(s, b"/theme\r", b"Appearance")
        s.send(b"matrix\r")
        s.expect(b"Selected Matrix")
        close(s, APPLY)

        panel(s, b"/configure\r", b"Configuration")
        s.send(b"editor\rabbreviation\rll ls -la\r")
        s.expect(b"Draft updated")
        close(s, CLEAR+b"save editor\reditor.json\r")
        path = Path(home, "editor.json")
        settings = json.loads(path.read_bytes())
        assert settings["theme"] == "matrix" and settings["editing"]["pairs"]
        assert settings["editing"]["abbreviations"] == {"ll": "ls -la"}
        assert path.stat().st_mode & 0o777 == 0o600
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"save editor\r")
        s.expect(b"New editor file", after=b"New editor file only. Apply all changes now.")
        s.send(b"editor.json\r")
        s.expect(b"new writable path")
        close(s)

        control(s, b"/plan local echo deliberate > proof", b"Check  Exit status 0")
        panel(s, b"/plan inspect\r", b"Local /adapt preview")
        close(s)
        panel(s, b"\x18" + F2, b"Workspace")
        s.send(b"receipts\r")
        s.expect(b"/  Plan and receipts")
        close(s)
        assert not Path(home, "proof").exists()
        s.send(b"\r")
        s.expect(b"plan cleared", after=b"Step exit 0")
        assert Path(home, "proof").read_text() == "deliberate\n"
        control(s, b"/plan local false", b"Check  Exit status 0")
        s.send(b"\x18\r")
        s.expect(b"Step exit 1")
        panel(s, F2, b"Workspace")
        s.send(b"receipts\r#1\r")
        s.expect(b"Execution #1")
        close(s)
        control(s, b"/plan cancel", b"Plan cleared")
        Path(home, "fixture").write_text("bluetooth reset\nbluetooth debug\nbtusb reset\n")
        result = control(s, b"/find filter fixture ~80 bluetoth !debug | 'btusb", b"2 matches")
        assert b"88%  bluetooth reset" in result
        control(s, b"/find filter fixture bltth |", b"missing alternative")
        panel(s, b"\x12blue" + F2, b"Workspace")
        close(s, b"configuration\reditor\rprivate\r"+APPLY)
        control(s, b"/editor", b"0 recalled commands")
    finally:
        s.close()


def providers(home):
    s = pty["Session"](home, "--norc", "--editor", "editor.json", WEFT_MODEL="first")
    try:
        s.expect(pty["START"])
        control(s, b"/editor", b"1 abbreviations")
        s.command(b"echo one", b"\r\none\r\n")
        s.command(b"echo two", b"\r\ntwo\r\n")
        opened = panel(s, b"\x12", b"2 results")
        assert opened.index(b"echo one") < opened.index(b"echo two") < opened.index(b"Search  ")
        assert b"38;5;46" in opened and b"48;5;22" in opened
        s.send(b"wo")
        changed = s.expect(b"1 result", after=b"Search  wo")
        assert b"\x1b[J" not in changed
        s.resize(48)
        s.expect(b"Search  wo")
        s.resize(92)
        s.expect(b"Search  wo")
        close(s, b"\r")
        s.command(b"!", b"\r\ntwo!\r\n")
        s.send(b"\x12\x1b[A\r")
        s.expect(b"two", after=LEAVE)
        s.command(b" again", b"\r\ntwo again\r\n")
        control(s, b"/configure add remote https://remote.invalid/v1 test", b"locked")
        panel(s, b"/model pick\r", b"Model picker")
        s.send(b"remote\r")
        s.expect(b"requires --allow-cloud")
        close(s)
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"models\rreasoning effort\rhigh\r")
        s.expect(b"Draft updated")
        # Saving just the editor profile also activates the new provider
        # setting. A failed save must leave the running profile alone.
        s.send(CLEAR + b"\x1b[D" + CLEAR + b"save editor\reditor.json\r")
        s.expect(b"new writable path")
        close(s)
        assert b"reasoning_effort high" not in control(s, b"/status", b"ready")
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"models\rreasoning effort\rhigh\r")
        s.expect(b"Draft updated")
        close(s, CLEAR + b"\x1b[D" + CLEAR + b"save editor\rnew-editor.json\r")
        editor = json.loads(Path(home, "new-editor.json").read_bytes())
        assert "editing" in editor and "providers" not in editor
        control(s, b"/status", b"reasoning_effort high")
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"models\radd provider\rsecond http://127.0.0.1:31415/v1 sample\r")
        s.expect(b"Draft updated")
        close(s, APPLY)
        panel(s, b"/model pick\r", b"Model picker")
        s.send(b"smpl\r")
        s.expect(b"Selected second")
        close(s, APPLY)
        control(s, b"/configure list", b"* second")
        panel(s, b"/configure\r", b"Configuration")
        s.send(b"worker\radd worker\rhttps://remote.invalid/v1 bad\r")
        s.expect(b"loopback")
        s.send(CLEAR + b"http://127.0.0.1:31416/v1 little\r")
        s.expect(b"Draft updated")
        s.send(CLEAR + b"save providers\r")
        s.expect(b"New provider file", after=b"New provider file only. Apply all changes now.")
        close(s, b"models.json\r")
        saved = Path(home, "models.json")
        settings = json.loads(saved.read_bytes())
        assert saved.stat().st_mode & 0o777 == 0o600
        assert settings["providers"]["local"]["reasoning_effort"] == "high"
        assert settings["default"] == "second"
        assert settings["evidence_worker"]["model"] == "little"
        control(s, b"/inspect system", b'"source": "system"')
        status = control(s, b"/status", b"ready")
        for term in (b"Session memory", b"output tokens", b"reasoning_effort", b"Worker little"):
            assert term in status, (term, status[-650:])
        dashboard = panel(s, b"/status ui\r", b"Worker little")
        for term in (b"Diagnostics", b"Session memory", b"output tokens", b"reasoning_effort"):
            assert term in dashboard, (term, dashboard[-800:])
        close(s)
        panel(s, b"/help browse\r", b"/  Help")
        s.send(b"^plan\r")
        s.expect(b"/plan local")
        close(s)
        s.command(b"echo restored", b"\r\nrestored\r\n")
    finally:
        s.close()


with tempfile.TemporaryDirectory() as home:
    bottom_row(home)
    if os.getenv("WEFT_TEST_STANDALONE") != "1":
        offline(home)
        providers(home)
print("Transient interface checks passed")
