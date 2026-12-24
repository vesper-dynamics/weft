"""Opt-in end-to-end cast and trace check with a disposable loopback provider."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import runpy
import tempfile
import threading
import time

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
root = pty["ROOT"]
question = "Which error?"
answer = "Found the violet error"
selection = json.dumps(dict(lines=[5], insufficient=False))


class Provider(BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        model = json.loads(body)["model"]
        self.server.requests.append(body.decode())
        parts = [selection] if model == "worker" else ["Found the ", "violet error"]
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        field = "reasoning" if model == "worker" else "reasoning_content"
        hidden = dict(choices=[dict(delta={field: f"{model}-trace-only"})])
        self.wfile.write(f"data: {json.dumps(hidden)}\n\n".encode())
        time.sleep(.22)
        for part in parts:
            event = dict(choices=[dict(delta=dict(content=part))])
            self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())
        self.wfile.write(b'data: {"choices":[{"delta":{},"finish_reason":"stop"}]}\n\n'
                         b'data: [DONE]\n\n')

    def log_message(self, *args):
        pass


def check(home, provider):
    Path(home, "weft").symlink_to(pty["EXE"])
    profile = json.loads((root / "examples/local.json").read_text())
    for name, cfg in [("primary", profile["providers"]["primary"]),
                      ("worker", profile["evidence_worker"])]:
        cfg.update(model=name, url=f"http://127.0.0.1:{provider.server_port}/v1")
    config = "test 'profile' $(touch unintended).json"
    Path(home, config).write_text(json.dumps(profile))
    Path(home, "events").write_text("".join(
        "service violet\n" if i == 5 else f"service row-{i:02}\n"
        for i in range(1, 13)))
    Path(home, ".bashrc").write_text("PS1='demo> '\n")
    s = pty["Session"](home, "--bashrc", "--config", config,
                       "--editor", root / "examples/matrix.json",
                       binary=root / "scripts/record-session", SHELL="/bin/sh")
    try:
        s.expect(pty["START"], after=b"sensitive model tracing enabled")
        s.command(b"echo matrix-demo", b"\r\nmatrix-demo\r\n")
        s.send(b"\x12demo")
        s.expect(b"Search  demo")
        s.send(b"\x03")
        s.expect(b"demo> ")
        s.send(f"/research literal events service -- {question}\r".encode())
        s.expect(pty["PROMPT"], after=answer.encode())
        s.send(b"exit\r")
        s.expect(b"Recorded to")
    finally:
        s.close()

    assert not Path(home, "unintended").exists()
    run, = Path(home, "logs").glob("session-*")
    cast, trace, debug = (run / name for name in ("terminal.cast", "trace.jsonl", "debug.jsonl"))
    assert all(path.stat().st_mode & 0o077 == 0 for path in (run, cast, trace, debug))
    payload = json.loads(trace.read_text())
    assert payload["event"] == json.loads(debug.read_text())
    assert question not in debug.read_text() and answer not in debug.read_text()
    calls = payload["capture"]["calls"]
    assert [call["role"] for call in calls] == ["worker", "primary"]
    assert [call["request_body"] for call in calls] == provider.requests
    for call in calls:
        role = call["role"]
        assert call["reasoning_text"] == f"{role}-trace-only"
        assert call["first_reasoning_ms"] <= call["first_text_ms"]
        assert payload["event"][role + "_reasoning_bytes"] == len(call["reasoning_text"])
    assert "trace-only" not in debug.read_text()
    assert [call["response_text"] for call in calls] == [selection, answer]
    frames = map(json.loads, cast.read_text().splitlines()[1:])
    output = "".join(frame[2] for frame in frames if frame[1] == "o")
    assert "Search  demo" in output and "38;5;46" in output and "\x1b[?1049h" in output and "\x1b[?1049l" in output
    assert "Thinking" in output and "trace-only" not in output
    assert question in output and answer in output and selection not in output
    print("PASS   private cast and trace match the streamed exchange and worker selection")


with HTTPServer(("127.0.0.1", 0), Provider) as server, tempfile.TemporaryDirectory() as home:
    server.requests = []
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        check(home, server)
    finally:
        server.shutdown()
