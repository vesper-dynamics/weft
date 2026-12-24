"""Exercise scripts/auto-session offline with disposable XDG Documents and loopback AI."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")).resolve()
SCRIPT = ROOT / "scripts/auto-session"
EXE = ROOT / "weft" if os.getenv("WEFT_TEST_RELEASE") == "1" else TARGET / "debug/weft"
if os.getenv("WEFT_TEST_STANDALONE") == "1":
    EXE = TARGET / "release/weft-standalone"


def load_module():
    loader = importlib.machinery.SourceFileLoader("auto_session_mod", str(SCRIPT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


def test_xdg_documents_resolution():
    mod = load_module()
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp) / "home"
        cfg = home / ".config"
        cfg.mkdir(parents=True)

        # 1. Explicit XDG_DOCUMENTS_DIR wins.
        got = mod.resolve_xdg_documents({"HOME": str(home), "XDG_DOCUMENTS_DIR": str(home / "DocsEnv")})
        assert got == home / "DocsEnv", got

        # 2. user-dirs.dirs with $HOME expansion.
        (cfg / "user-dirs.dirs").write_text(
            '# XDG user dirs\nXDG_DOCUMENTS_DIR="$HOME/MyDocs"\n', encoding="utf-8"
        )
        got = mod.resolve_xdg_documents({"HOME": str(home), "XDG_CONFIG_HOME": str(cfg)})
        assert got == home / "MyDocs", got

        # 3. Default ~/Documents fallback when absent.
        (cfg / "user-dirs.dirs").unlink()
        got = mod.resolve_xdg_documents({"HOME": str(home), "XDG_CONFIG_HOME": str(cfg)})
        assert got == home / "Documents", got
    print("PASS   XDG Documents resolution (env, user-dirs.dirs, fallback)")


def test_pure_preset_and_permissions():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        home = root / "home"
        docs = root / "Documents"
        logs = root / "logs"
        home.mkdir()
        docs.mkdir()

        env = {
            "HOME": str(home),
            "XDG_CONFIG_HOME": str(home / ".config"),
            "XDG_DOCUMENTS_DIR": str(docs),
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "TERM": "xterm-256color",
        }
        proc = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--preset",
                "pure",
                "--binary",
                str(EXE),
                "--logs-dir",
                str(logs),
                "--cols",
                "100",
                "--rows",
                "30",
                "--",
                "--norc",
                "--offline",
            ],
            env=env,
            capture_output=True,
            text=True,
            timeout=60,
        )
        assert proc.returncode == 0, (proc.returncode, proc.stdout, proc.stderr)
        # Default output installs the terminal resize handler before the first prompt.
        assert "WEFT_AUTO_OK" in proc.stdout, "missing mirrored PTY output"

        run_dir, = logs.glob("session-auto-*")
        report_path = run_dir / "report.json"
        cast_path = run_dir / "terminal.cast"
        log_path = run_dir / "terminal.log"
        debug_path = run_dir / "debug.jsonl"
        trace_path = run_dir / "trace.jsonl"

        private_paths = [run_dir, report_path, cast_path, log_path, debug_path]
        standalone = os.getenv("WEFT_TEST_STANDALONE") == "1"
        if standalone:
            assert not trace_path.exists(), "standalone must never capture model payloads"
        else:
            private_paths.append(trace_path)

        for private_path in private_paths:
            assert private_path.exists(), private_path
            assert private_path.stat().st_mode & 0o077 == 0, (private_path, oct(private_path.stat().st_mode))

        report = json.loads(report_path.read_text(encoding="utf-8"))
        assert report["passed"] == report["total"] == 13, report
        assert report["artifacts"]["trace"] == (None if standalone else str(trace_path))

        workdir = Path(report["workdir"]).resolve()
        assert workdir.is_relative_to((docs / "weft-auto-session").resolve()), workdir
        assert (workdir / "notes/hello.txt").read_text(encoding="utf-8").strip() == "written-in-documents"
        assert (workdir / "sample_widget.txt").read_text(encoding="utf-8").strip() == "WIDGET_OK"
        assert (workdir / "jump-target").is_dir()
        # Host state dir in HOME must remain untouched; Weft state stays in workdir.
        assert not (home / ".local/state/weft").exists()

        cast_lines = cast_path.read_text(encoding="utf-8").splitlines()
        header = json.loads(cast_lines[0])
        assert header["version"] == 2 and header["width"] == 100 and header["height"] == 30
        events = [json.loads(line) for line in cast_lines[1:]]
        assert any(ev[1] == "o" and "WEFT_AUTO_OK" in ev[2] for ev in events)
        assert any(ev[1] == "i" for ev in events)
    print("PASS   pure preset writes only to XDG Documents and records private cast/logs")


def test_failure_still_writes_artifacts():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        home = root / "home"
        docs = root / "Documents"
        logs = root / "logs"
        home.mkdir()
        docs.mkdir()
        cases = root / "fail.json"
        cases.write_text(
            json.dumps(
                [
                    {"name": "expected-fail", "command": "printf 'ACTUAL\\n'", "expect": "(?m)^NEVER_MATCHES$"},
                    {"name": "continues-after-fail", "command": "printf 'STILL_RAN\\n'", "expect": "(?m)^STILL_RAN$"},
                ]
            ),
            encoding="utf-8",
        )
        env = {
            "HOME": str(home),
            "XDG_DOCUMENTS_DIR": str(docs),
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "TERM": "xterm-256color",
        }
        proc = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--cases",
                str(cases),
                "--quiet",
                "--binary",
                str(EXE),
                "--logs-dir",
                str(logs),
                "--",
                "--norc",
                "--offline",
            ],
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert proc.returncode == 1, (proc.returncode, proc.stdout, proc.stderr)
        run_dir, = logs.glob("session-auto-*")
        report = json.loads((run_dir / "report.json").read_text(encoding="utf-8"))
        assert report["passed"] == 1 and report["total"] == 2, report
        assert report["results"][0]["status"] == "failed"
        assert report["results"][1]["status"] == "passed"
        assert (run_dir / "terminal.cast").stat().st_size > 0
    print("PASS   failed assertion exits nonzero while continuing session and saving cast/report")


def test_inventory_grade():
    import session_evidence as evidence
    packet = {"observations": [
        {"source": "cpu", "data": {"model": "Example Processor 4820X", "logical_cpus": 12, "physical_cores": 6}},
        {"source": "memory", "data": {
            "kernel": {"MemTotal": "30.77 GiB"},
            "physical": {"observed_gib": 32, "observed_slots_resolved": True}}},
    ]}
    body = {"messages": [{"content": json.dumps(packet)}]}
    calls = [{"request_body": json.dumps(body)}]
    evidence.verify_inventory(calls, "32 GiB of RAM and an Example 4820X CPU")
    evidence.verify_inventory(calls, "32 GiB (30.77 GiB visible), 4820X, 6 cores, 12 threads")
    for wrong in ["32 GiB plus 24 GiB with 4820X", "32 GB with 4820X", "32 GiB and 4820X with 8 cores",
                  "31 GiB with 4820X", "32 GiB with 5120X", "32 GiB and a 4820X at 4800 MT/s"]:
        try:
            evidence.verify_inventory(calls, wrong)
        except AssertionError:
            continue
        raise AssertionError(wrong)
    print("PASS   inventory checks compare RAM and processor identity to fresh evidence")


def test_measurement_grade():
    import session_evidence as evidence

    def check(source, data, rows, repeat=False, *, answer="1", metric="CPU",
              note="Note · Sample only.", **extra):
        packet = {"request": "Show my top 3 processes by " + metric,
                  "observations": [{"source": source, "data": data, "notes": {"1": "Sample only."}}]}
        body = dict(messages=[{"role": "system"}, {"content": json.dumps(packet)}], **extra)
        calls = [{"request_body": json.dumps(body)}] * (2 if repeat else 1)
        visible = "\n".join("  • " + row for row in rows.splitlines())
        evidence.verify_measurement(source, calls, answer, visible + "\n" + note)

    item = {"source": "file_metadata", "entry_now": "absent", "exit": 1,
            "command": "cat missing_file_for_fix.txt"}
    messages = [{"role": "system"}, {"content": json.dumps({"observations": [item]})}]
    missing = [{"request_body": json.dumps({"messages": messages})}]
    evidence.verify_absence(missing, "Cannot find the file. Which path did you intend?")

    totals = {"manager": "rpm", "installed": 1001}
    packages = "rpm · 1001 installed packages"
    check("packages", totals, packages)
    memory = {"scope": "visible processes", "limit": 3, "partial": False, "ranked": [
        {"pid": 24, "name": "example", "rss_kib": 1311, "rss_mib": "1.28"},
        {"pid": 25, "name": "next", "rss_kib": 128, "rss_mib": "0.13"}]}
    rss = "PID 24 · 1.28 MiB RSS · example\nPID 25 · 0.13 MiB RSS · next"
    check("processes", memory, rss, metric="memory")
    counts = dict(scope="current boot", sampled=3, error_or_higher=1, warning_only=2,
                  unreadable=0, older_entries_exist=False, partial=False)
    boot = "Current boot · 3 visible entries sampled\n1 error or higher · 2 warning · 0 unreadable"
    check("boot", counts, boot)
    temps = dict(partial=True, temperatures=["chip A  20.1 °C", "chip B  33.2 °C"])
    check("thermal", temps, "chip A  20.1 °C\nchip B  33.2 °C\nPartial sample")
    for reject in [
        lambda: evidence.verify_absence(missing, "Run ls -l missing_file_for_fix.txt"),
        lambda: evidence.verify_absence(missing, "Use find . -name missing_file_for_fix.txt"),
        lambda: evidence.verify_absence(missing * 2, "File missing."),
        lambda: check("packages", totals, packages, answer="It shows 999 packages."),
        lambda: check("packages", totals, packages, answer="compare"),
        lambda: check("packages", totals, packages, note="Note · Wrong choice."),
        lambda: check("packages", totals, packages, note="Note · Sample only.\nLocal note · Other."),
        lambda: check("packages", totals, packages + "\nOther 100 packages"),
        lambda: check("processes", memory, rss.replace("0.13", "0.12"), metric="memory"),
        lambda: check("processes", memory, rss.replace("MiB", "MB"), metric="memory"),
        lambda: check("processes", memory, rss.replace("25", "24"), metric="memory"),
        lambda: check("processes", memory, rss.splitlines()[0], metric="memory"),
        lambda: check("processes", dict(memory, ranked=list(reversed(memory["ranked"]))),
                      "\n".join(reversed(rss.splitlines())), metric="memory"),
        lambda: check("boot", counts, boot.replace("1 error", "2 error").replace("2 warning", "1 warning")),
        lambda: check("thermal", temps, "chip A  20.1 °C\nchip B  33.2 °F\nPartial sample"),
        lambda: check("packages", totals, "Only 101 installed"),
        lambda: check("packages", totals, "1001 installed", repeat=True),
        lambda: check("packages", totals, "1001 installed", tools=[{}]),
        lambda: check("packages", None, "zero packages"),
        lambda: check("boot", {"events": ["private"]}, "0 errors"),
        lambda: check("processes", {"ranked": [{"pid": 1, "name": "demo", "rss_kib": 40}]}, "PID 1"),
        lambda: check("filesystem", {"available_gib": 102.5}, "32 GiB available"),
    ]:
        try:
            reject()
        except AssertionError:
            continue
        raise AssertionError("unexpected diagnostic pass")
    summary = {}
    packet = {"request": "packages", "observations": [
        {"source": "packages", "data": totals, "notes": {"1": "Fallback"}}]}
    body = {"messages": [{}, {"content": json.dumps(packet)}]}
    visible = "\n".join("  • " + line for line in packages.splitlines()) + "\nLocal note · Fallback"
    evidence.grade_diagnostic("packages", [{"request_body": json.dumps(body)}],
                              {"interpretation": "invalid_choice"}, visible, summary)
    assert summary == {"measurement": "passed", "inference": "failed", "fallback": "passed"}
    print("PASS   wrong metrics, failed sources, extra calls and broad readings rejected")


def test_call_identity():
    import session_evidence as evidence
    from types import SimpleNamespace

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        debug, trace = root / "debug", root / "trace"
        args = SimpleNamespace(no_trace=False, expect_model="expected", expect_worker=None)
        action = {"control": "/ask test", "inference": "primary"}
        wire = json.dumps({"model": "expected"})
        event = dict(sequence=4, operation="/ask", ok=True, elapsed_ms=1, primary_output_limit=False,
                     answer_bytes=2, primary_request_bytes=len(wire))
        call = dict(role="primary", request_body=wire, external=False, input_limit=4096,
                    port=11434, outcome="complete", response_text="ok", elapsed_ms=1,
                    first_text_ms=1, reasoning_bytes=0)
        measured = evidence.summarize(dict(call, first_reasoning_ms=0, first_text_ms=11,
                                           response_text="é", elapsed_ms=17))
        assert measured["first_signal_ms"] == 0 and measured["after_first_text_ms"] == 6
        assert measured["response_bytes"] == 2
        silent = evidence.summarize(dict(call, first_text_ms=None, elapsed_ms=None))
        assert silent["first_signal_ms"] is None and silent["after_first_text_ms"] is None
        debug.write_text(json.dumps(event) + "\n")

        def check(record, offsets=(0, 0)):
            trace.write_text(json.dumps(record) + "\n")
            evidence.verify(action, debug, trace, offsets, args, [], root)

        good = dict(event=event, capture={"calls": [call]})
        check(good)
        for data, offsets in [
            (good, (debug.stat().st_size, 0)),
            (dict(good, event=dict(event, sequence=3)), (0, 0)),
            (dict(good, capture={"calls": []}), (0, 0)),
            (dict(good, capture={"calls": [dict(call, role="worker")]}), (0, 0)),
            (dict(good, capture={"calls": [dict(call, outcome="interrupted")]}), (0, 0)),
            (dict(good, capture={"calls": [dict(call, response_text="")]}), (0, 0)),
            (dict(good, capture={"calls": [dict(call, request_body=wire.replace("expected", "mismatch"))]}), (0, 0)),
        ]:
            try:
                check(data, offsets)
            except AssertionError:
                continue
            raise AssertionError("invalid trace accepted")
    print("PASS   stale, missing, interrupted, empty, wrong-role and wrong-model calls rejected")


def test_missing_inference():
    # A local inventory may even return ok=true. Neither its answer nor the
    # visible question itself establishes that a model request completed.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        cases = root / "cases.json"
        cases.write_text(json.dumps([
            {"control": "/ask Explain POSIX pipes", "inference": "primary"},
            {"control": "/ask What is my CPU?", "inference": "primary"},
        ]))
        env = {"HOME": tmp, "XDG_DOCUMENTS_DIR": tmp, "PATH": os.environ["PATH"]}
        result = subprocess.run([str(SCRIPT), "--binary", str(EXE), "--cases", str(cases),
                                 "--logs-dir", tmp, "--quiet", "--no-trace", "--", "--norc"],
                                env=env, capture_output=True, text=True, timeout=30)
        report = json.loads(next(root.glob("session-auto-*/report.json")).read_text())
        assert result.returncode == 1 and report["passed"] == 0, result.stdout
        errors = [step["error"] for step in report["results"]]
        assert "did not succeed" in errors[0] and "lacks successful" in errors[1], errors
    print("PASS   echoed question and successful zero-wire inventory both fail an inference check")


class SyntheticProvider(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.endswith("/models"):
            payload = json.dumps({"data": [{"id": "auto-test-model"}]}).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            return
        self.send_response(404)
        self.end_headers()

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"])).decode("utf-8")
        self.server.requests.append(body)
        messages = json.loads(body).get("messages", [])
        last_user = next(
            (m.get("content", "") for m in reversed(messages) if m.get("role") == "user"),
            body,
        )
        if "missing_for_fix.txt" in last_user:
            reply = "The file missing_for_fix.txt does not exist yet."
        elif "basename" in last_user:
            reply = "Auto session directory observed."
        else:
            reply = "A pipe connects stdout of one command to stdin of the next."
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        chunk = json.dumps({"choices": [{"delta": {"content": reply}}]})
        self.wfile.write(f"data: {chunk}\n\n".encode("utf-8"))
        self.wfile.write(b'data: {"choices":[{"delta":{},"finish_reason":"stop"}]}\n\n')
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *args):
        pass


def test_ai_flow_with_loopback_provider():
    if os.getenv("WEFT_TEST_STANDALONE") == "1":
        print("SKIP   standalone build omits AI loopback test")
        return
    try:
        server = HTTPServer(("127.0.0.1", 0), SyntheticProvider)
    except OSError as exc:
        print(f"SKIP   loopback socket unavailable ({exc})")
        return
    server.requests = []
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / "home"
            cfg_dir = home / ".config/weft"
            docs = root / "Documents"
            logs = root / "logs"
            cfg_dir.mkdir(parents=True)
            docs.mkdir()

            profile = json.loads((ROOT / "examples/local.json").read_text(encoding="utf-8"))
            profile["providers"]["primary"].update(
                model="auto-test-model",
                url=f"http://127.0.0.1:{server.server_port}/v1",
            )
            profile.pop("evidence_worker", None)
            cfg_file = cfg_dir / "providers.json"
            cfg_file.write_text(json.dumps(profile), encoding="utf-8")
            cfg_file.chmod(0o600)

            cases = root / "ai.json"
            cases.write_text(
                json.dumps(
                    [
                        {
                            "name": "model-list",
                            "control": "/model list",
                            "expect": "auto-test-model",
                        },
                        {
                            "name": "ask-pipe",
                            "control": "/ask What does a pipe do?",
                            "expect": "connects stdout",
                        },
                        {
                            "name": "fix-last-command",
                            "sequence": [
                                {"command": "cat missing_for_fix.txt"},
                                {"control": "/fix"},
                            ],
                            "expect": "does not exist yet",
                        },
                        {
                            "name": "ctrl-g-ask",
                            "sequence": [
                                {"keys": "<Ctrl+G>", "wait": "redraw"},
                                {"keys": "What is the basename?<CR>", "wait": "control"},
                            ],
                            "expect": "Auto session directory observed",
                        },
                    ]
                ),
                encoding="utf-8",
            )
            env = {
                "HOME": str(home),
                "XDG_CONFIG_HOME": str(home / ".config"),
                "XDG_DOCUMENTS_DIR": str(docs),
                "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
                "TERM": "xterm-256color",
            }
            proc = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    "--cases",
                    str(cases),
                    "--quiet",
                    "--binary",
                    str(EXE),
                    "--logs-dir",
                    str(logs),
                    "--",
                    "--norc",
                ],
                env=env,
                capture_output=True,
                text=True,
                timeout=60,
            )
            assert proc.returncode == 0, (proc.returncode, proc.stdout, proc.stderr)
            run_dir, = logs.glob("session-auto-*")
            report = json.loads((run_dir / "report.json").read_text(encoding="utf-8"))
            assert report["passed"] == report["total"] == 4, report

            debug_text = (run_dir / "debug.jsonl").read_text(encoding="utf-8")
            trace_text = (run_dir / "trace.jsonl").read_text(encoding="utf-8")
            assert "connects stdout" not in debug_text
            assert "connects stdout" in trace_text
            assert "Auto session directory observed" in trace_text
            assert len(server.requests) >= 3
        print("PASS   auto-session AI flow discovers XDG config, records cast/trace, keeps debug private")
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    test_call_identity()
    test_inventory_grade()
    test_measurement_grade()
    test_xdg_documents_resolution()
    test_pure_preset_and_permissions()
    test_failure_still_writes_artifacts()
    if os.getenv("WEFT_TEST_STANDALONE") != "1":
        import guided_replay
        test_missing_inference()
        guided_replay.exercise(load_module(), EXE)
    test_ai_flow_with_loopback_provider()
