"""Drive the embedded shell against scripted HTTP peers with no sockets."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
ROOT = pty["ROOT"]
PROMPT = pty["PROMPT"]
PRIVATE = "private-shell-canary"


def test_binary():
    command = ["cargo", "test", "--locked", "--no-run", "-p", "weft-shell",
               "--bin", "weft", "--message-format=json"]
    if os.getenv("WEFT_TEST_RELEASE") == "1":
        command.append("--release")
    records = subprocess.check_output(command, cwd=ROOT).splitlines()
    return next(rec["executable"] for rec in map(json.loads, records)
                if rec.get("executable") and rec["profile"]["test"])


def response(*parts, model="primary", contains=(), absent=(), finish="stop"):
    return dict(model=model, contains=contains, absent=[PRIVATE, *absent],
                parts=parts, finish=finish)


def selection(line, *contains):
    return response(json.dumps(dict(lines=[line], insufficient=False)),
                    model="worker", contains=contains)


def plan(*commands):
    return json.dumps({"steps": [dict(title="Demonstrate", command=command,
                                      verify="Check result") for command in commands]})


def control(s, data, *expected):
    s.send(data + b"\r")
    out = s.expect(PROMPT, after=expected[-1])
    for phrase in expected:
        assert phrase in out, (phrase, out[-700:])
    return out


def investigation(s, home):
    Path(home, "events").write_text("".join(
        "service ERROR match-token ghp_synthetic00001\n" if i == 5 else f"service row-{i:02}\n"
        for i in range(1, 13)))
    s.command(f"echo {PRIVATE}".encode(), PRIVATE.encode() + b"\r\n")
    control(s, b"/worker test", b"Worker test passed")
    query = b"/research literal events service -- Which error?"
    control(s, query, b"selected answer")
    control(s, query, b"Worker fallback", b"fallback answer")
    control(s, b"/research literal events ERROR -- Which error?", b"small page")
    control(s, b"/research filter events ~80 servce !row -- Which error?", b"filtered incident")
    events = [json.loads(line) for line in Path(home, "events.jsonl").read_text().splitlines()]
    probe, chosen, fallback, small, filtered = events
    assert filtered["worker_route"] == "small_page" and filtered["worker_request_bytes"] == 0
    assert probe["worker_accepted"] == 1 and probe["primary_request_bytes"] == 0
    assert chosen["worker_accepted"] == 1 and not chosen["worker_fallback"]
    assert chosen["redacted_tokens"] == 2 and small["redacted_tokens"] == 1
    assert fallback["worker_fallback"] and not fallback["worker_accepted"]
    assert chosen["primary_request_bytes"] < fallback["primary_request_bytes"]
    assert small["worker_route"] == "small_page" and small["worker_request_bytes"] == 0
    print("PASS   worker probe, evidence projection, fallback and small-page bypass")


def streaming(s, home):
    out = control(s, b"/ask say hello", b"Waiting for answer", "café".encode(), b"world")
    assert b"\x1b]52;" not in out
    assert b"Waiting for answer" not in out.split(b"world")[0].split("café".encode())[1]
    out = control(s, b"/ask streaming probe", b"Thinking", b"final-answer")
    assert b"thought-canary" not in out and b"Thinking" not in out.split(b"final-answer")[1]
    out = control(s, b"/edit thinking probe", b"while thinking")
    assert b"thought-canary" not in out
    s.send(b"\x18")
    s.expect(b"no active plan")
    s.send(b"/ask Say slow please\r")
    s.expect(b"partial-before-cancel")
    s.send(b"\x03")
    assert b"cancelled" in s.expect(PROMPT)
    s.command(b"echo back", b"\r\nback\r\n")
    control(s, b"/edit incomplete", b"output limit")
    control(s, b"/edit malformed", b"invalid structured JSON for /edit", b"switch model with /model")
    s.send(b"\x18")
    s.expect(b"no active plan")
    control(s, b"/edit disconnected", b"closed without [DONE]")
    s.send(b"\x18")
    s.expect(b"no active plan")
    s.send(b"/edit while typing\r")
    s.expect(b"Drafting")
    s.send(b"echo typed\x18\r")
    s.expect(b"Typed during request")
    s.send(b"\x18")
    s.expect(b"draft changed")
    s.command(b"", b"\r\ntyped\r\n")
    assert not Path(home, "never-run").exists()
    control(s, b"/edit new command", b"Proposed command")
    s.send(b"\x18")
    s.expect(b"never-run")
    assert not Path(home, "never-run").exists()
    s.send(b"\x03")
    s.expect(pty["START"])
    control(s, b"echo original\x07rewrite it", b"Proposed replacement")
    s.send(b"!\x18")
    s.expect(b"draft changed")
    s.command(b"", b"\r\noriginal!\r\n")
    print("PASS   spinner, filtered streaming, cancellation, cutoffs, staging and stale edits")


def selection_edit(s):
    # Alt+T selects the token at the cursor. The rest of the command is
    # deliberately private, even though the combined command is reviewed.
    control(s, b"echo local-only blue\x1bt\x07make red", b"Proposed replacement",
            b"Full command  echo local-only red")
    s.send(b"\x18")
    s.expect(b"red")
    s.command(b"!\x0f", b"\r\nlocal-only blue!\r\n")
    control(s, b"echo local-only blue\x1bt\x07break syntax", b"rejected by Brush parser")
    s.command(b"", b"\r\nlocal-only blue\r\n")
    print("PASS   selection privacy, combined parsing and independent undo")


def revision(s, home):
    control(s, b"/plan @proj\tRecord a proof", b"echo planned", b"echo remaining")
    s.send(b"\x18")
    s.expect(b"Enter run edited")
    assert not Path(home, "proof").exists()
    s.send(b"\x15echo actual > proof\r")
    s.expect(PROMPT, after=b"Step exit 0")
    assert Path(home, "proof").read_text() == "actual\n"
    control(s, b"/verify file proof actual", b"Observed matching file")
    control(s, b"/plan constraint stay local", b"Keep   stay local")
    control(s, b"/plan finding observed-note", b"Finding   observed-note")
    preview = control(s, b"/plan context improve", b"Local /adapt preview",
                      b"echo actual", b"stay local", b"observed-note")
    predicted = int(re.search(rb"preview .*?([0-9]+) / ", preview).group(1))
    control(s, b"/adapt improve", b"echo revised")
    logs = [json.loads(line) for line in Path(home, "events.jsonl").read_text().splitlines()]
    assert logs[-2]["operation"] == "/plan" and logs[-2]["primary_request_bytes"] == 0
    assert logs[-1]["operation"] == "/adapt" and logs[-1]["primary_request_bytes"] == predicted
    control(s, b"/adapt invalid", b"conflicts with a Weft control")
    out = control(s, b"/plan show", b"echo revised", b"echo actual", b"Matched")
    assert b"echo invalid" not in out
    assert not Path(home, "unsubmitted").exists()
    control(s, b"/plan diff", b"Before", b"After", b"echo remaining", b"echo revised")
    control(s, b"/plan finding kept-after-undo", b"kept-after-undo")
    restored = control(s, b"/plan undo", b"Previous remaining steps restored", b"echo remaining",
                       b"kept-after-undo", b"echo actual")
    assert b"echo revised" not in restored
    control(s, b"/plan undo", b"no reversible plan revision")
    assert not Path(home, "unsubmitted").exists()
    print("PASS   verification, packet preview, atomic rejection, plan diff and undo")


def trace_check(path, logs):
    raw = path.read_text()
    assert path.stat().st_mode & 0o777 == 0o600
    assert all(s not in raw for s in (PRIVATE, "local-only", "private-question", "private-answer"))
    assert all(s not in logs for s in ("café", "say hello", "blue", "replacement"))
    rows = [json.loads(line) for line in raw.splitlines()]
    assert "private-thinking" not in raw and "thought-canary" not in logs
    assert all(r["trace_schema"] == 1 for r in rows)
    assert [r["event"] for r in rows] == [json.loads(line) for line in logs.splitlines()]
    assert rows[-1]["capture"] is None and rows[-1]["event"]["primary_request_bytes"] > 0
    calls = []
    for row in rows[:-1]:
        assert row["capture"]["started_unix_ms"] > 0
        for call in row["capture"]["calls"]:
            body = call["request_body"]
            role = call["role"]
            assert json.loads(body)["model"] == role
            assert len(body.encode()) == row["event"][role + "_request_bytes"]
            assert call["reasoning_bytes"] == row["event"][role + "_reasoning_bytes"]
            calls.append(call)
    assert [c["role"] for c in rows[1]["capture"]["calls"]] == ["worker", "primary"]
    assert "row-09" in calls[1]["request_body"] and "row-09" not in calls[2]["request_body"]
    assert all("[REDACTED]" in c["request_body"] for c in calls[1:3])
    assert all("ghp_synthetic00001" not in c["request_body"] for c in calls)
    assert json.loads(calls[1]["response_text"])["lines"] == [5]
    assert rows[2]["event"]["worker_fallback"]
    assert any("make red" in c["request_body"] and "replacement" in c["response_text"] for c in calls)
    for row in rows:
        event = row["event"]
        if event["operation"] in ("/adapt", "/plan") and event["primary_request_bytes"]:
            assert event["guide"] == "project" and not event["inspection"]
            assert event["guide_route"] == ("explicit" if event["operation"] == "/plan" else "pinned_goal")
            system = json.loads(row["capture"]["calls"][0]["request_body"])["messages"][0]["content"]
            assert "Task guide [project]" in system
            assert system.count("Task guide [") == 1
    residency = next(r for r in rows if r["event"]["guide"] == "inference")
    assert residency["event"]["guide"] == "inference" and not residency["event"]["inspection"]
    assert "ollama ps" in residency["capture"]["calls"][0]["request_body"]
    probe, cutoff = [c for c in calls if c["reasoning_bytes"]]
    assert probe["reasoning_text"] == "thought-canaryé" and not probe["reasoning_truncated"]
    assert probe["reasoning_bytes"] == len("thought-canaryé".encode())
    assert probe["first_reasoning_ms"] <= probe["first_text_ms"]
    assert probe["response_text"] == "final-answer"
    assert cutoff["outcome"] == "output_limit" and cutoff["first_text_ms"] is None
    malformed = next(c for c in calls if "malformed" in c["request_body"])
    assert malformed["outcome"] == "complete" and malformed["response_text"].startswith("invalid-prose")
    greeting = next(c for c in calls if "say hello" in c["request_body"])
    assert greeting["response_text"] == "café\x1b]52;X\x07world"
    assert 0 <= greeting["first_text_ms"] <= greeting["elapsed_ms"]
    assert any(c["outcome"] == "interrupted" and c["response_text"] == "partial-before-cancel" for c in calls)
    assert any(c["outcome"] == "output_limit" and "cutoff" in c["response_text"] for c in calls)
    assert any(c["outcome"] == "error" and "disconnected" in c["response_text"] for c in calls)
    print("PASS   model trace, cancellation, private mode and metadata isolation")


@contextmanager
def session(home, cases, *, context_bytes=None, operations=None, diagnostic_worker=False, **env):
    """Bind scripted responses to one test-only binary and disposable HOME."""
    profile = json.loads((ROOT / "examples/local.json").read_text())
    profile["providers"]["primary"]["model"] = "primary"
    if operations is None:
        profile["providers"]["primary"].pop("operations", None)
    else:
        profile["providers"]["primary"]["operations"] = operations
    if context_bytes is not None:
        profile["providers"]["primary"]["context_bytes"] = context_bytes
    profile["evidence_worker"]["model"] = "worker"
    profile["evidence_worker"]["diagnostics"] = diagnostic_worker
    Path(home, "fixture.json").write_text(json.dumps(profile))
    Path(home, "steps.json").write_text(json.dumps(cases))
    s = pty["Session"](home, "--ignored", "--exact", "replay::terminal",
                       "--nocapture", binary=test_binary(), WEFT_REPLAY="1", **env)
    try:
        s.expect(b"Ctrl+G AI")
        yield s
        s.send(b"exit 0\r")
        s.expect(b"REPLAY COMPLETE")
    finally:
        s.close()


def multiline_plan(home):
    goal = b"/plan Write two lines"
    formatted = "printf 'first\n\tsecond' > sample"
    heredoc = "cat <<'END'\nexample\nEND"
    with session(home, [response(plan("pwd", "x\x1b")),
                        response(plan("pwd", "if true; then")),
                        response(plan(formatted, heredoc), contains=["Write two lines"])]) as s:
        control(s, goal, b"/plan step 2 invalid", b"forbidden control")
        control(s, goal, b"step 2 rejected", b"rejected by Brush parser")
        control(s, goal, b"Ready", b"example")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        assert not Path(home, "sample").exists()
        s.send(b"\r")
        s.expect(PROMPT, after=b"Step exit 0")
        assert Path(home, "sample").read_text() == "first\n\tsecond"
    capture = json.loads(Path(home, "trace.jsonl").read_text().splitlines()[2])["capture"]
    assert "persistent Brush shell" in json.loads(capture["calls"][0]["request_body"])["messages"][0]["content"]
    print("PASS   multiline plan, precise validation and explicit submission")


def plan_recovery(home):
    """A complete-looking plan in provider reasoning must never become a step."""
    goal = b"/plan Create a project directory for a Go example"
    hidden, offered = plan("mkdir invisible"), plan("mkdir review-only")
    cases = [response({"reasoning": hidden}, finish="length"),
             response("extra prose " + offered),
             response({"reasoning_content": hidden}, offered, absent=["invisible"])]
    with session(home, cases) as s:
        for expected in [b"while thinking", b"invalid structured JSON for /plan"]:
            out = control(s, goal, expected)
            assert b"invisible" not in out
            s.send(b"\x18")
            s.expect(b"no active plan")
        out = control(s, goal, b"Ready", b"mkdir review-only")
        assert b"invisible" not in out
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    assert [r["event"]["ok"] for r in rows] == [False, False, True]
    calls = [r["capture"]["calls"][0] for r in rows]
    assert calls[0]["reasoning_text"] == hidden and calls[0]["response_text"] == ""
    assert all(json.loads(c["request_body"])["max_tokens"] == 4096 for c in calls)
    assert not any(Path(home, name).exists() for name in ("invisible", "review-only"))
    print("PASS   plan cutoff, malformed retry and complete proposal without execution")


def guided_planning(home):
    """Use the same question twice. Only an explicit test submission writes a fixture."""
    goal = b"/plan Create a minimal demo with spark.sh and Guide.md"
    choice = json.dumps({"greeting": "It's $(touch unintended) $HOME"})
    exhaustion = response({"reasoning": "private-cutoff"}, finish="length")
    cases = [exhaustion, exhaustion,
             response(choice, finish="length"), response('{"greeting":"Hi","other":"no"}'),
             exhaustion, response(choice, absent=["private-cutoff"], contains=["spark.sh"]),
             response(choice)]
    limits = {"file_plan": {"output_tokens": 1024, "reasoning_effort": "low"},
              "plan_retry": {"output_tokens": 2048, "reasoning_effort": "minimal"}}
    script, guide = Path(home, "spark.sh"), Path(home, "Guide.md")
    with session(home, cases, operations=limits) as s:
        control(s, goal, b"retrying once", b"while thinking")
        control(s, goal, b"reached its output limit")
        control(s, goal, b"invalid structured JSON")
        s.send(b"\x18")
        s.expect(b"no active plan")
        result = control(s, goal, b"retrying once", b"owner execute bit", b"exact bytes")
        assert b"private-cutoff" not in result and not script.exists()
        for path in (script, guide):
            if path == guide:
                script.chmod(0o600)
                control(s, b"/verify #1 dir .", b"Observed directory.", b"expected exact bytes and owner execute bit")
                script.chmod(0o700)
                control(s, b"/verify #1 check", b"verified exact bytes and owner execute bit")

            s.send(b"\x18")
            s.expect(b"Enter run edited")
            assert not path.exists()
            s.send(b"\r")
            s.expect(PROMPT, after=b"verified exact bytes")
        assert script.stat().st_mode & 0o100 and "./spark.sh" in guide.read_text()
        assert subprocess.check_output(["/bin/sh", script], cwd=home) == b"It's $(touch unintended) $HOME\n"
        assert not Path(home, "unintended").exists()
        original = script.read_bytes()
        control(s, goal, b"Ready")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        s.send(b"\r")
        s.expect(PROMPT, after=b"Step exit 1")
        assert script.read_bytes() == original
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    plans = [row for row in rows if row["event"]["operation"] == "/plan"]
    assert [len(row["capture"]["calls"]) for row in plans] == [2, 1, 1, 2, 1]
    success = plans[3]
    assert success["event"]["plan_retry"] and not success["event"]["primary_output_limit"]
    calls = success["capture"]["calls"]
    assert sum(len(c["request_body"].encode()) for c in calls) == success["event"]["primary_request_bytes"]
    requests = [json.loads(c["request_body"]) for c in calls]
    assert [r["max_tokens"] for r in requests] == [1024, 2048]
    assert [r["reasoning_effort"] for r in requests] == ["low", "minimal"]
    assert requests[0]["messages"][0] != requests[1]["messages"][0]
    print("PASS   bounded retry, literal script, explicit submission, exact proof and existing-file guard")


def project_files(home):
    goal = b"/plan @project Create a folder here for release notes"
    description = {"folder": "notes", "files": [{"name": "changes.txt", "lines": ["It's ready", "$USER"]}]}
    cases = [response(json.dumps(description)), response(json.dumps(description))]
    with session(home, cases) as s:
        control(s, goal, b"mkdir -- notes", b"exact bytes")
        folder = Path(home, "notes")
        assert not folder.exists()
        for detail in (b"verified dir", b"verified exact bytes"):
            s.send(b"\x18")
            s.expect(b"Enter run edited")
            s.send(b"\r")
            s.expect(PROMPT, after=detail)
        assert (folder / "changes.txt").read_bytes() == b"It's ready\n$USER\n"
        control(s, goal, b"Ready")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        s.send(b"\r")
        s.expect(PROMPT, after=b"Step exit 1")
    print("PASS   directory and literal text steps with one review per submission")


def permission_recheck(home):
    step = {"title": "Create a script", "command": "printf ok > script && chmod 600 script",
            "verify": "executable script", "check": {"kind": "file_exact", "path": "script",
                                                     "text": "ok", "executable": True}}
    with session(home, [response(json.dumps({"steps": [step]}))]) as s:
        control(s, b"/plan Make a script", b"Ready")
        s.send(b"\x18")
        s.expect(b"Enter run edited")
        s.send(b"\r")
        s.expect(PROMPT, after=b"expected exact bytes and owner execute bit")
        control(s, b"/verify file script ok", b"expected exact bytes and owner execute bit")
        Path(home, "script").chmod(0o700)
        control(s, b"/verify check", b"verified exact bytes", b"plan cleared")
        s.send(b"\x18")
        s.expect(b"no active plan")
    print("PASS   recheck repairs proof without repeating the submitted command")


def main():
    with tempfile.TemporaryDirectory() as home:
        multiline_plan(home)
    with tempfile.TemporaryDirectory() as home:
        plan_recovery(home)
    with tempfile.TemporaryDirectory() as home:
        with session(home, [response(520, "quiet-result")], WEFT_SPINNER="static", NO_COLOR="1") as s:
            out = control(s, b"/ask static probe", b"*  Waiting for answer - 0s", b"quiet-result")
            assert out.count(b"Waiting for answer") == 1
            assert b"\x1b[38;5;215m*" not in out
    with tempfile.TemporaryDirectory() as home:
        guided_planning(home)
    with tempfile.TemporaryDirectory() as home:
        project_files(home)
    with tempfile.TemporaryDirectory() as home:
        permission_recheck(home)
    cases = [
        selection(5, "NX-274"),
        selection(5, "match-token", "row-09"),
        response("selected answer", contains=["row-01", "match-token", "row-12",
                 '"selected_by_worker":true'], absent=["row-09", "row-03"]),
        selection(999, "match-token"),
        response("fallback answer", contains=['"selected_by_worker":false', "match-token", "row-03"]),
        response("small page", contains=["match-token"], absent=["row-01"]),
        response("filtered incident", contains=["match-token"], absent=["row-01", "row-12", "servce"]),
        response(340, "café", 130, "\x1b]52;X\x07world", contains=["say hello"]),
        response({"reasoning": "thought-canary"}, 250, {"reasoning_content": "é"}, "final-answer"),
        response({"reasoning_content": "thought-canary"}, finish="length"),
        response("partial-before-cancel", 5000, "late reply"),
        response('{"command":"echo cutoff > never-run"}', finish="length"),
        response('invalid-prose {"command":"echo discarded > never-run"}'),
        response('{"command":"echo disconnected > never-run"}', finish="disconnect"),
        response(400, '{"command":"echo delayed > never-run"}', contains=["while typing"]),
        response('{"command":"echo offered > never-run"}'),
        response('{"command":"echo replacement"}', contains=["echo original", "rewrite it"]),
        response('{"replacement":"red"}', contains=["blue", "make red"], absent=["local-only", "original_command"]),
        response(json.dumps({"replacement": "'"}), contains=["blue"], absent=["local-only"]),
        response(plan("echo planned > proof", "echo remaining"), contains=["Record a proof"]),
        response(plan("echo revised > unsubmitted"), contains=["echo actual", "echo planned",
                 "echo remaining", "Matched", "Record a proof", "stay local", "observed-note"]),
        response(plan("echo invalid", "/ask hidden"), contains=["echo revised"]),
        response("needs a runtime report", contains=["language models loaded"]),
        response({"reasoning": "private-thinking"}, "private-answer", contains=["private-question"]),
    ]
    with tempfile.TemporaryDirectory() as home:
        with session(home, cases) as s:
            investigation(s, home)
            streaming(s, home)
            selection_edit(s)
            revision(s, home)
            control(s, b"/ask @inference are any language models loaded?", b"needs a runtime report")
            control(s, b"/editor private on", b"private true")
            control(s, b"/ask private-question", b"private-answer")
        logs = Path(home, "events.jsonl").read_text()
        trace_check(Path(home, "trace.jsonl"), logs)
        assert any(json.loads(e)["primary_output_limit"] for e in logs.splitlines())
        assert all(canary not in logs for canary in (PRIVATE, "match-token", "observed-note", "ghp_synthetic00001"))


if __name__ == "__main__":
    main()
