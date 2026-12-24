"""Opt-in checks for a workstation with real signal and local socket access.

This script transmits only synthetic data to the endpoints configured in the
example. It never submits a generated command, sources a user rc or changes
the user's shell configuration.
"""
import runpy
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
suite = runpy.run_path(str(ROOT / "scripts/pty-test.py"))
Session = suite["Session"]


def check_models(home):
    sample = Path(home, "events")
    sample.write_text("".join(f"service online {i}\n" for i in range(10))
                      + "service ERROR reference NX-274\nservice recovered\n")
    s = Session(home, "--config", str(ROOT / "examples/local.json"))
    try:
        s.expect(suite["START"])
        s.send(b"/worker test\r")
        probe = s.expect(suite["PROMPT"], 130)
        assert b"Worker test passed" in probe, probe[-320:]
        print("PASS   independent worker probe")
        s.send(b"/research literal events service -- What error reference appears? Reply with its ID only.\r")
        response = s.expect(suite["PROMPT"], 315)
        assert b"NX-274" in response, response[-320:]
        assert b"fallback" not in response, response[-320:]
        s.send(b"/status\r")
        status = s.expect(suite["PROMPT"])
        assert b"accepted " in status, status[-320:]
        print("PASS   worker selection and primary answer")
        s.send(b"/plan Create a temporary directory and print its path.\r")
        plan = s.expect(suite["PROMPT"], 190)
        assert b"Ready" in plan and b"Check " in plan, plan[-320:]
        print("PASS   structured plan, no commands executed")
    finally:
        s.close()


if __name__ == "__main__":
    failures = 0
    for check in [suite["suspend"], check_models]:
        with tempfile.TemporaryDirectory() as home:
            try:
                check(home)
                print("PASS  ", check.__name__)
            except (AssertionError, OSError) as failure:
                print("FAIL  ", check.__name__, failure)
                failures += 1
    raise SystemExit(failures > 0)
