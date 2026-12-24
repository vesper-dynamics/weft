"""Exercise guided /ask tool calling, bounded session memory and /forget."""
import json
from pathlib import Path
import runpy
import tempfile

peer = runpy.run_path(str(Path(__file__).with_name("replay-test.py")))
control, response = peer["control"], peer["response"]


def tool_turn(calls, *, contains=(), absent=()):
    return {
        "model": "primary",
        "contains": list(contains),
        "absent": list(absent),
        "parts": [{"tool_calls": calls}],
        "finish": "tool_calls",
    }


def check(home):
    Path(home, "notes.txt").write_text("alpha-line\nbeta-line\n")
    first = "What CPU and memory do I have?"
    cases = [
        # 1. Host reads both requested sources before a single synthesis call.
        response("Combined CPU and RAM summary", contains=[first, "MemTotal", "cpu"],
                 absent=["configured_MT_s", "smbios_speed_MT_s"]),
        # 2. Follow-up uses bounded /ask session memory without re-inspecting.
        response("Yes, that setup is strong", contains=[first, "Combined CPU and RAM summary", "Are they good?"]),
        # 3. Third-party question goes straight to model with zero host inspections.
        response("No idea what Julia Roberts uses", contains=["julia roberts macbook"], absent=["MemTotal"]),
        # 4. Workspace tool read_file reads a file inside cwd cleanly.
        tool_turn([
            {"index": 0, "id": "c3", "function": {"name": "read_file", "arguments": '{"path":"notes.txt"}'}},
        ], contains=["read notes"]),
        response("Notes contain beta-line", contains=["alpha-line", "beta-line"]),
        # 5. /fix sends last failed shell command + exit status and offers a fix via propose_command.
        tool_turn([
            {"index": 0, "id": "c4", "function": {"name": "propose_command", "arguments": '{"command":"ls -la","summary":"List existing files"}'}},
        ], contains=["ls nonexistent-target", "status 2"]),
        response("Use ls -la instead", contains=["queued_for_review"]),
        # 6. Model proposes a reviewed file patch via propose_patch; only /apply writes it.
        tool_turn([
            {"index": 0, "id": "c5", "function": {"name": "propose_patch", "arguments": '{"path":"notes.txt","old_text":"beta-line","new_text":"gamma-line","summary":"Update beta to gamma"}'}},
        ], contains=["change beta to gamma"]),
        response("Run /apply to write notes.txt", contains=["queued_for_review"]),
        # 7. After /forget, prior /ask turns are gone.
        response("No prior context", absent=[first, "Combined CPU and RAM summary"]),
    ]
    with peer["session"](home, cases) as s:
        control(s, b"/ask " + first.encode(), b"Combined CPU and RAM summary")
        control(s, b"/ask Are they good?", b"Yes, that setup is strong")
        control(s, b"/ask how much ram is in julia roberts macbook?", b"No idea what Julia Roberts uses")
        control(s, b"/ask read notes", b"Notes contain beta-line")
        s.command(b"ls nonexistent-target", b"nonexistent-target")
        control(s, b"/fix", b"Proposed command")
        control(s, b"/ask change beta to gamma", b"Proposed patch")
        assert Path(home, "notes.txt").read_text() == "alpha-line\nbeta-line\n"
        control(s, b"/apply", b"Applied patch to notes.txt")
        assert Path(home, "notes.txt").read_text() == "alpha-line\ngamma-line\n"
        control(s, b"/forget", b"cleared")
        control(s, b"/ask Are they good?", b"No prior context")
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    assert rows[0]["event"]["inspection"] and rows[0]["event"]["inventory_sources"] == 2
    assert len(rows[0]["capture"]["calls"]) == 1
    req0 = json.loads(rows[0]["capture"]["calls"][0]["request_body"])
    assert "tools" not in req0
    data = json.loads(req0["messages"][-1]["content"])
    assert [o["source"] for o in data["observations"]] == ["cpu", "memory"]
    # Sequence 1: follow-up carried session memory
    assert rows[1]["event"]["included_subject"] and not rows[1]["event"]["inspection"]
    # Sequence 2: Julia Roberts question never ran a local inspection
    assert not rows[2]["event"]["inspection"]
    # Sequence 8 (after /forget): no prior memory
    assert not rows[-1]["event"]["included_subject"]


with tempfile.TemporaryDirectory() as home:
    check(home)
print("PASS   guided /ask tools, multi-inspector calls, propose_command, memory and /forget")


def focused_plan(home):
    # The task packet must follow actual ledger changes and never enter chat history.
    cases = [
        response("unrelated exchange"),
        response("focused answer", contains=["praxis", "intended_command", "task-canary",
                 "retain logs", "Ready"], absent=["unrelated exchange", "future-canary"]),
        response("attempt seen", contains=["Failed", "latest_attempt", "task-canary"],
                 absent=["focused answer", "future-canary"]),
        response("ordinary answer", absent=["praxis", "task-canary", "attempt seen", "retain logs"]),
    ]
    with peer["session"](home, cases) as s:
        control(s, b"/ask normal question", b"unrelated exchange")
        control(s, b"/ask @task what next", b"no active plan")
        control(s, b"/plan local false task-canary", b"Ready")
        control(s, b"/plan add echo future-canary", b"Ready")
        control(s, b"/plan constraint retain logs", b"retain logs")
        control(s, b"/ask @task what next", b"focused answer")
        s.send(b"\x18\r")
        s.expect(b"Step exit 1")
        control(s, b"/ask @task why did this fail", b"attempt seen")
        control(s, b"/ask why did this fail", b"ordinary answer")
    events = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    bodies = [json.loads(call["request_body"]) for event in events for call in event["capture"]["calls"]]
    assert len(bodies) == 4
    task = json.loads(bodies[2]["messages"][-1]["content"])["praxis"]
    assert task["latest_attempt"]["exit"] == 1 and task["latest_attempt"]["current"]
    assert task["evidence_gap"] == {"step": 1, "execution": 1, "status": "failed"}
    assert task["state"] == "Failed" and task["focus"]["number"] == 1


with tempfile.TemporaryDirectory() as home:
    focused_plan(home)
print("PASS   scoped Praxis focus, failure receipt and isolation across ordinary questions")


def small_window(home):
    rows = [f"ordinary record {i} " + "x" * 48 for i in range(78)]
    rows.append("firmware timeout in bluetooth")
    Path(home, "boot.txt").write_text("\n".join(rows))
    cases = [
        tool_turn([{"index": 0, "id": "evidence",
                    "function": {"name": "read_file", "arguments": '{"path":"boot.txt"}'}}]),
        response("located the incident", contains=["79: firmware timeout in bluetooth", "omitted_lines"]),
    ]
    with peer["session"](home, cases, context_bytes=3200) as s:
        control(s, b"/ask read file boot.txt for bluetooth firmware", b"located the incident")
    trace = json.loads(Path(home, "trace.jsonl").read_text().splitlines()[-1])
    wires = [call["request_body"] for call in trace["capture"]["calls"]]
    assert len(wires) == 2 and all(len(body.encode()) <= 3200 for body in wires)
    offered = {t["function"]["name"] for t in json.loads(wires[0])["tools"]}
    assert offered == {"read_file"}, offered
    result = json.loads(wires[1])["messages"][-1]
    assert result["tool_call_id"] == "evidence" and json.loads(result["content"])["partial"]
    print("PASS   small window · request bytes", *(len(w.encode()) for w in wires))


with tempfile.TemporaryDirectory() as home:
    small_window(home)

def tool(name, args, index=0):
    return {"index": index, "id": f"t{index}", "function": {"name": name, "arguments": json.dumps(args)}}


def evidence_rounds(home):
    # Exercise the late tool / early prose failure with a non-inventory question.
    first = tool_turn([tool("inspect_host", {"source":"memory"}),
                       tool("inspect_host", {"source":"cpu"}, 1),
                       tool("inspect_host", {"source":"cpu"}, 2)])
    first["parts"].insert(0, "wrong-speed-canary<channel|>")
    cases = [
        first,
        response("Complete evidence", "<chan", "nel|>", contains=["MemTotal", "cpu", "already_observed"],
                 absent=["wrong-speed-canary"]),
        response("stdout to stdin", "<chan", "nel|>", absent=["wrong-speed-canary"]),
        response("observed graphics adapters", contains=["graphics"]),
        response("current activity", contains=["graphics"], absent=["observed graphics adapters"]),
        response("new subject", absent=["observed graphics adapters", "current activity"]),
        tool_turn([tool("read_file", {"path":"../outside"})]),
        tool_turn([tool("read_file", {"path":"demo"})], contains=["error"]),
        response("recovered", contains=["demo-canary"]),
        tool_turn([tool("propose_command", {"command":"echo never", "summary":"bad"})]),
        response("ready again"),
    ]
    Path(home, "demo").write_text("demo-canary")
    with peer["session"](home, cases) as s:
        out = control(s, b"/ask Compare my live hardware against a workstation", b"Complete evidence")
        assert out.count(b"Inspecting cpu") == 1
        assert out.count("◆ primary · Ctrl+C cancel".encode()) == 1
        assert b"wrong-speed-canary" not in out and b"<channel|>" not in out
        out = control(s, b"/ask What does the POSIX pipe operator do?", b"stdout to stdin")
        assert b"<channel|>" not in out
        control(s, b"/ask Which GPUs do I have?", b"observed graphics adapters")
        control(s, b"/ask Are they both being used?", b"current activity")
        control(s, b"/forget", b"cleared")
        control(s, b"/ask Are they both being used?", b"new subject")
        control(s, b"/ask Read file demo", b"recovered")
        control(s, b"/ask What is my CPU?", b"advertised set")
        control(s, b"/ask Say hello", b"ready again")
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    assert rows[0]["event"]["guide_route"] == "tool"
    assert len(rows[0]["capture"]["calls"]) == 2
    assert "wrong-speed-canary" in rows[0]["capture"]["calls"][0]["response_text"]
    assert rows[3]["event"]["guide_route"] == "follow_up" and rows[3]["event"]["inspection"]
    assert not rows[5]["event"]["inspection"]
    assert "tools" not in json.loads(rows[1]["capture"]["calls"][0]["request_body"])
    assert not rows[-2]["event"]["ok"] and not rows[-2]["event"]["review"]
    print("PASS   mixed tool prose, fresh GPU follow-up, invalid path recovery and denied tool")


with tempfile.TemporaryDirectory() as home:
    evidence_rounds(home)


def isolated_measurements(home):
    # A failed narrow read must never fall back to full journal access.
    read = response("Observed 999 packages", contains=["431"], absent=["No boot sample"])
    read["observations"] = {"boot": "private-message", "packages": {"manager": "rpm", "installed": 431}}
    cases = [
        read,
        response("No old counts", absent=["Observed 999", "431", "No boot sample"]),
        response("Missing input.txt", contains=["entry_now"], absent=["No old counts"]),
        tool_turn([tool("propose_command", {"command": "echo review", "summary": "Show action"})],
                  contains=["input.txt", "show an example"], absent=["Missing input.txt"]),
        response("Reviewed suggestion", contains=["queued_for_review"]),
    ]
    with peer["session"](home, cases) as s:
        control(s, b"/ask Show my boot error and warning counts", b"No boot sample")
        answer = control(s, b"/ask How many packages do I have installed?", b"431 installed packages",
                         b"Local note")
        assert b"Observed 999 packages" not in answer
        control(s, b"/ask How many packages were there?", b"No old counts")
        s.command(b"cat input.txt", b"input.txt")
        control(s, b"/fix", b"Missing input.txt")
        control(s, b"/fix show an example", b"Proposed command")
        control(s, b"/cancel", b"cleared")
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    assert rows[0]["event"]["interpretation"] == "unavailable"
    assert rows[0]["event"]["primary_request_bytes"] == 0
    assert rows[1]["event"]["interpretation"] == "invalid_choice"
    for row in (rows[1], rows[3]):
        call, = row["capture"]["calls"]
        request = json.loads(call["request_body"])
        assert len(request["messages"]) == 2 and "tools" not in request
        assert not row["event"]["review"] and not row["event"]["worker_request_bytes"]
    assert not Path(home, "input.txt").exists()
    print("PASS   unavailable boot sample, measurement isolation and explicit /fix follow-up")


with tempfile.TemporaryDirectory() as home:
    isolated_measurements(home)


def note_selection(home, worker):
    role = "worker" if worker else "primary"
    cases = [
        response("3", model=role, contains=['"3":"Warnings', "notes", "Warnings outnumber"]),
        response({"reasoning": "discarded"}, finish="length", model=role),
        response("error_or_higher", model=role),
    ]
    for case in cases:
        case["observations"] = {"boot": '{"PRIORITY":"4","MESSAGE":"private"}'}
        case["absent"].append("private")
    with peer["session"](home, cases, diagnostic_worker=worker) as s:
        question = b"/ask Show my boot error and warning counts"
        control(s, question, b"Warnings outnumber errors")
        if worker:
            control(s, b"/worker", "diagnostic · note selected".encode())
        control(s, question, b"Local note")
        control(s, question, b"Local note")
        s.command(b"echo still-ready", b"\r\nstill-ready\r\n")
    rows = [json.loads(line) for line in Path(home, "trace.jsonl").read_text().splitlines()]
    attempts = [r for r in rows if r["event"]["operation"] == "/ask"]
    assert [r["event"]["interpretation"] for r in attempts] == ["compare", "output_limit", "invalid_choice"]
    for row in attempts:
        call, = row["capture"]["calls"]
        assert call["role"] == role and not row["event"]["review"]
        assert not row["event"][("primary" if worker else "worker") + "_request_bytes"]
    print("PASS   bounded diagnostic note and honest fallback via", role)


for use_worker in (False, True):
    with tempfile.TemporaryDirectory() as home:
        note_selection(home, use_worker)
