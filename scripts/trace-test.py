"""Exercise trace file creation with no model, provider or personal history."""
import json
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))


def check(home):
    path = Path(home, "trace.jsonl")
    session = pty["Session"](home, "--trace", path.name)
    try:
        session.expect(pty["START"], after=b"sensitive model tracing enabled")
        session.command(b"echo secret-command", b"secret-command\r\n")
        session.send(b"/ask secret-question\r")
        session.expect(pty["PROMPT"], after=b"No model selected")
        raw = path.read_text()
        assert "secret-" not in raw and path.stat().st_mode & 0o777 == 0o600
        record = json.loads(raw)
        assert record["event"]["operation"] == "/ask" and not record["event"]["ok"]
        assert record["capture"]["calls"] == []
    finally:
        session.close()

    link = Path(home, "link")
    link.symlink_to(path)
    for target in (path, link):
        session = pty["Session"](home, "--trace", target.name)
        try:
            session.expect(pty["START"], after=b"model trace disabled")
            session.command(b"echo recovered", b"recovered\r\n")
            assert path.read_text() == raw
        finally:
            session.close()


with tempfile.TemporaryDirectory() as home:
    check(home)
print("PASS   independent trace, exclusive creation and shell recovery")
