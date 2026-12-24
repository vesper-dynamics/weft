"""Drive the real auto-session actions with the test-only duplex provider."""

from contextlib import redirect_stdout
from io import BytesIO, TextIOWrapper
import json
import os
from pathlib import Path
import runpy
import signal
import tempfile
from unittest.mock import patch


def tool(name, **args):
    call = {"index": 0, "id": "review", "function": {"name": name, "arguments": json.dumps(args)}}
    return {"model": "primary", "parts": [{"tool_calls": [call]}], "finish": "tool_calls"}


def exercise(mod, binary):
    peer = runpy.run_path(str(Path(__file__).with_name("replay-test.py")))
    response = peer["response"]
    executable = peer["test_binary"]()
    presets = json.loads(mod.DEFAULT_SCENARIOS.read_text())["presets"]
    # Model discovery has its own HTTP test. This fixture speaks completions only.
    guided, _ = mod.load_steps(mod.DEFAULT_SCENARIOS, "guided")
    steps = guided[1:] + presets["investigate"]
    hardware = response("32 GiB RAM and an Example 4820X CPU.", contains=["MemTotal", "4820X"],
                        absent=["4800", "private-part"])
    hardware["observations"] = {
        "cpu": {"model": "Example Processor 4820X", "logical_cpus": 12},
        "memory": {"kernel": {"MemTotal": "30.77 GiB"},
                   "physical": {"observed_gib": 32, "observed_slots_resolved": True,
                                "source": "SMBIOS via udev",
                                "modules": [{"configured_MT_s": "4800", "part": "private-part"}]}},
    }
    original = mod.PtyRunner

    def measurement(source, sample, answer):
        case = response(answer, absent=["omitted-canary", "4820X", "hello-weft.txt"])
        case["observations"] = {source: sample}
        return case

    samples = [
        measurement("packages", {"manager": "pacman", "installed": 1234, "explicit": 34,
                                 "dependencies": 1200, "names": ["omitted-canary"]},
                    "3"),
        measurement("filesystem", "header\n10737418240 1073741824 8589934592 12%", "1"),
        measurement("processes", "header\n101 121.0 name with spaces\n102 6.7 app\n103 1.2 next\n104 1 omitted-canary",
                    "1"),
        measurement("processes", "header\n201 1234 demo\n202 512 next", "2"),
        measurement("boot", '{"PRIORITY":"3","MESSAGE":"omitted-canary"}\n{"PRIORITY":"4"}\n{"PRIORITY":"4"}',
                    "3"),
        measurement("thermal", {"temperatures": ["k10temp · example  45.6 °C"], "partial": False,
                                "fans": ["omitted-canary"]}, "1"),
    ]

    def proposal(old, new):
        return tool("propose_patch", path="hello-weft.txt", old_text=old, new_text=new, summary="test")

    class Replay(original):
        def __init__(self, argv, cwd, env, *args, **kwargs):
            example = "local-worker.json" if worker_notes else "local.json"
            profile = json.loads((mod.ROOT / "examples" / example).read_text())
            profile["providers"]["primary"]["model"] = "primary"
            profile["evidence_worker"]["model"] = "worker"
            (cwd / "fixture.json").write_text(json.dumps(profile))
            cases = [
                response("Sends standard output to standard input."),
                hardware,
                proposal("", "Hello from Weft"), response("Ready for review."),
                response("The file missing_file_for_fix.txt is absent. Which path was intended?",
                         contains=["entry_now", "absent"], absent=["propose_command", "4820X"]),
                response(cwd.name, contains=[cwd.name], absent=[str(cwd.parent)]),
                response({"reasoning": "discarded"}, finish="length"),
                response(json.dumps({"greeting": "Hello there!"}), contains=["greet.sh", "README.md"], absent=["discarded"]),
                response("Create greet.sh", contains=["praxis", "greet.sh", "owner execute bit"]),
                peer["selection"](5, "NX-274"),
                proposal("", "Hello from Weft"), response("Review creation."),
                proposal("Hello from Weft", "Hello again from Weft"), response("Review edit."),
            ]
            cases.extend(dict(sample, model=role) for sample in samples)
            if reject:
                cases = [proposal("", "wrong bytes"), response("Review creation.")]
            (cwd / "steps.json").write_text(json.dumps(cases))
            # The replay binary hardcodes these sinks inside its disposable cwd.
            for flag, name in [("--debug", "events.jsonl"), ("--trace", "trace.jsonl")]:
                Path(argv[argv.index(flag) + 1]).symlink_to(cwd / name)
            super().__init__([executable, "--ignored", "--exact", "replay::terminal", "--nocapture"],
                             cwd, dict(env, WEFT_REPLAY="1"), *args, **kwargs)

    mod.PtyRunner = Replay
    for reject, worker_notes in ((False, False), (False, True), (True, False)):
        role = "worker" if worker_notes else "primary"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cases = root / "steps.json"
            cases.write_text(json.dumps(presets["workflow"][:1] if reject else steps))
            env = {"HOME": tmp, "XDG_DOCUMENTS_DIR": tmp, "PATH": os.environ["PATH"]}
            # The runner writes summaries as text and mirrors PTY bytes to stdout.buffer.
            # Exercise both the visible diagnostic run and quiet rejection path.
            previous = signal.getsignal(signal.SIGWINCH)
            with (
                TextIOWrapper(BytesIO(), encoding="utf-8", write_through=True) as out,
                patch.dict(os.environ, env, clear=True),
                redirect_stdout(out),
            ):
                status = mod.main(["--cases", str(cases), "--binary", str(binary), "--logs-dir", tmp,
                                   "--expect-model", "primary", "--ai-timeout", "8", "--measurement-role", role,
                                   *(["--quiet"] if reject else ["--expect-worker", "worker"])])
                output = out.buffer.getvalue().decode("utf-8", "replace")
            assert signal.getsignal(signal.SIGWINCH) == previous
            report = json.loads(next(root.glob("session-auto-*/report.json")).read_text())
            workdir = Path(report["workdir"])
            for name in ("never-run", "greet.sh", "README.md"):
                assert not (workdir / name).exists()
            demo = workdir / "hello-weft.txt"
            if reject:
                assert status == 1 and not demo.exists(), output
                assert "Review creation." not in output
                assert "/apply did not succeed" in report["results"][0]["error"]
                continue
            assert status == 0 and report["passed"] == len(steps), output
            assert report["diagnostic_grades"] == {
                "measurement": {"passed": 6, "total": 6}, "inference": {"passed": 6, "total": 6}}
            assert demo.read_bytes() == b"Hello again from Weft"
            assert report["traced_calls"] == 14 + len(samples)
            assert "example  45.6 °C" in output, "missing visible investigation reply"
            assert "no answer text · output_limit · cap 1024" in output
            assert "PID 201 · 1.21 MiB RSS · demo" in output
            assert "/plan · " in output and "/fix · " in output and "first text" in output
            for row in report["results"]:
                if row["name"] == "plan-task-question-and-cancel":
                    plan_result, focus = row["operations"]
                    assert plan_result["plan_route"] == "greeting" and plan_result["plan_retry"]
                    assert [call["output_tokens"] for call in plan_result["calls"]] == [1024, 1024]
                    assert focus["calls"][0]["output_tokens"] == 4096
                    continue
                if row["name"] in ("ask-workspace-write-and-cancel",
                                    "worker-selection", "create-and-verify", "edit-and-verify"):
                    continue
                op, = row["operations"]
                call, = op["calls"]
                assert call["tools"] == 0 and call["request_bytes"] < 3200
                if row["name"] in {case["name"] for case in presets["investigate"]}:
                    assert call["response_bytes"] == 1
                    assert call["output_tokens"] == (512 if worker_notes else 768)
                print(f"PASS   {row['name']} · 1 {call['model']} call · {call['request_bytes']} request bytes")
    print("PASS   guided PTY replay, worker, exact create/edit, rejected wrong bytes and no submission")
