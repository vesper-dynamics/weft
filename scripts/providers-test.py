"""Check external request boundaries without credentials or a network request.

The PTY process gets an isolated environment. Its provider requires a missing
key, so the production HTTPS path stops after building the exact traced packet.
"""
import json
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))


def control(s, text, marker):
    s.send(text.encode() + b"\r")
    return s.expect(pty["PROMPT"], after=marker.encode())


def check(home):
    profile = Path(home, "providers.json")
    s = pty["Session"](home, "--norc")
    try:
        s.expect(pty["START"])
        control(s, "/configure add remote https://remote.invalid/api/v1 example WEFT_TEST_KEY", "locked")
        control(s, "/configure use remote", "requires --allow-cloud")
        control(s, "/configure add other http://127.0.0.1:31415/v1 local-test", "31415/v1")
        control(s, "/configure use oth\t", "* other")
        control(s, "/configure save providers.json", "Saved private profile")
        control(s, "/configure save providers.json", "requires a new writable path")
        assert profile.stat().st_mode & 0o777 == 0o600
        assert json.loads(profile.read_text())["default"] == "other"
        control(s, "/configure remove remote", "* other")
        control(s, "/configure use remote", "unknown provider")
    finally:
        s.close()

    trace = Path(home, "wire.jsonl")
    s = pty["Session"](home, "--allow-cloud", "--config", profile.name, "--trace", trace.name)
    try:
        s.expect(pty["START"])
        s.command(b"echo SECRET-COMMAND", b"\r\nSECRET-COMMAND\r\n")
        control(s, "/inspect kernel", '"release"')
        control(s, "/configure use remote", "CLOUD")
        control(s, "/configure off", "Inference paused")
        control(s, "/ask SECRET-PAUSED", "inference paused")
        control(s, "/configure on", "Inference enabled")
        control(s, "/worker test", "worker paused")
        control(s, "/plan local echo SECRET-PLAN", "Ready")
        control(s, "/explain", "explicit text only")
        control(s, "/adapt SECRET-ADAPT", "explicit text only")
        control(s, "/ask @task SECRET-FOCUS", "Praxis context requires a local provider")
        control(s, "/research literal private-file needle -- SECRET-RESEARCH", "explicit text only")
        control(s, "/plan cancel", "Plan cleared")
        s.send(b"echo SECRET-DRAFT\x07")
        s.expect(b"drafts stay local")
        s.send(b"\x03")
        s.expect(pty["START"])
        requests = [("/ask", "What USB devices are currently connected?"),
                    ("/ask", "are they both being used?"),
                    ("/edit", "list files"),
                    ("/plan", "prepare a project"),
                    ("/explain", "df -h")]
        for kind, text in requests:
            control(s, kind + " " + text, "missing launch environment variable")
        raw = trace.read_text()
        assert "SECRET-" not in raw and "WEFT_TEST_KEY" not in raw
        rows = [json.loads(row) for row in raw.splitlines()]
        calls = [c for row in rows for c in row["capture"]["calls"]]
        assert len(calls) == len(requests)
        for (kind, question), call in zip(requests, calls):
            body = json.loads(call["request_body"])
            system = body["messages"][0]["content"]
            assert "External text only" in system
            if kind == "/ask":
                assert "No live host observations" in system and "example" in system
            assert body["model"] == "example" and call["port"] == 443 and call["external"]
            assert json.loads(body["messages"][1]["content"]) == dict(
                request=question, receipts=[], observations=[])
        control(s, "/configure use other", "* other")
        control(s, "/inspect kernel", '"release"')
    finally:
        s.close()

    s = pty["Session"](home, "--offline", "--allow-cloud", "--config", "absent", WEFT_MODEL="ignored-model")
    try:
        s.expect(b"offline")
        assert b"ignored-model" not in control(s, "/status", "inference disabled")
        s.send(b"echo intact\x07")
        s.expect(b"inference disabled")
        s.command(b"", b"\r\nintact\r\n")
        control(s, "/configure on", "inference disabled")
        control(s, "/model test", "inference disabled")
        control(s, "/ask hello", "inference disabled")
        s.command(b"echo independent | tr a-z A-Z", b"\r\nINDEPENDENT\r\n")
    finally:
        s.close()

    xdg = Path(home, ".config/weft")
    xdg.mkdir(parents=True)
    (xdg / "providers.json").write_bytes(profile.read_bytes())
    s = pty["Session"](home, "--norc")
    try:
        s.expect(b"local-test")
        control(s, "/configure list", "* other")
    finally:
        s.close()

    s = pty["Session"](home, "--clean")
    try:
        s.expect(pty["START"])
        assert b"local-test" not in control(s, "/status", "No model selected")
    finally:
        s.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        check(home)
        print("Provider selection, no-clobber save, privacy and offline lock passed")
