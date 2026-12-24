"""Opt-in paired research trials using synthetic data and the example profile.

Only a fixed /research operation enters the editor. No generated command is
submitted. A failed request is reported separately from an incorrect answer.
This is a regression probe, not a general accuracy benchmark.
"""
import json
from pathlib import Path
import re
import runpy
import tempfile

ROOT = Path(__file__).resolve().parents[1]
suite = runpy.run_path(str(ROOT / "scripts/pty-test.py"))
ID = re.compile(rb"\b[A-Z]{2}-[0-9]{3}\b")


def cases():
    routine = "service normal\n"
    yield ("middle", routine * 12000 + "service ERROR reference NX-274\n" + routine * 8000,
           "Which error reference was logged?", b"NX-274")
    yield ("correction", "service preliminary reference XA-101\n" + routine * 30
           + "service corrected reference FT-731\n",
           "What is the corrected reference?", b"FT-731")
    yield ("distractor", "service closed report WD-482\n" * 14
           + "service report still open BK-614\n" + routine * 10,
           "Which report is still open?", b"BK-614")


def run(home, case, worker):
    name, log, question, expected = case
    # Supply enough distinct routine events to exercise the selector even
    # when duplicate lines are grouped. Preserve the original boundaries.
    first, rest = log.split("\n", 1)
    log = first + "\n" + "".join(f"service poll {i}\n" for i in range(12)) + rest
    profile = json.loads((ROOT / "examples/local.json").read_text())
    if not worker:
        del profile["evidence_worker"]
    config = Path(home, "local.json")
    config.write_text(json.dumps(profile))
    Path(home, "events").write_text(log)
    trace = Path(home, f"{name}-{worker}.jsonl")
    session = suite["Session"](home, "--config", str(config), "--debug", str(trace))
    try:
        session.expect(suite["START"])
        session.send(f"/research literal events service -- {question} Reply with its ID only.\r".encode())
        answer = session.expect(suite["PROMPT"], 320)
        event = json.loads(trace.read_text())
        assert event["operation"] == "/research"
        assert event["search"]["matches"] == log.count("\n")
        assert event["search"]["complete_scan"]
        # A response parroting both the correct and a superseded ID fails.
        if not event["ok"]:
            outcome = "unavailable"
        elif worker and not event["worker_accepted"]:
            outcome = "fallback"
        else:
            outcome = "correct" if set(ID.findall(answer)) == {expected} else "wrong"
        print(f"{name:<12} {'worker' if worker else 'local rank':<10} {outcome:<12}"
              f" {event['primary_request_bytes']:>8} {event['worker_request_bytes']:>8}"
              f" {event['elapsed_ms']:>9}", flush=True)
        return outcome
    finally:
        session.close()


if __name__ == "__main__":
    print("case         selection  answer        primary   worker   wall ms")
    results = []
    with tempfile.TemporaryDirectory() as home:
        for index, case in enumerate(cases()):
            # Alternate order to reduce the bias of a cold first model load.
            for worker in ([False, True] if index % 2 == 0 else [True, False]):
                results.append(run(home, case, worker))
    raise SystemExit(int(any(result != "correct" for result in results)))
