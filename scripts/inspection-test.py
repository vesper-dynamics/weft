"""Exercise local no-model inspection fallbacks and explicit /inspect without contacting a server."""
import json
from pathlib import Path
import runpy
import tempfile

suite = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))


def check(home):
    trace = Path(home, "events.jsonl")
    # Launch with no model selected so local fallback answers and /inspect stay strictly offline.
    session = suite["Session"](home, "--debug", str(trace), WEFT_PORT="1")
    try:
        session.expect(b"Ctrl+G AI")

        def request(text, marker, *, success=True):
            session.send(text.encode() + b"\r")
            answer = session.expect(suite["PROMPT"], 12)
            event = json.loads(trace.read_text().splitlines()[-1])
            assert marker in answer, (text, event)
            assert event["ok"] == success
            assert event["primary_request_bytes"] == 0 and event["worker_request_bytes"] == 0
            return event

        session.send(b"/ask\r")
        session.expect(b"Type a question")
        overview = request("What kind of system am I running?", b"kernel total")
        assert overview["guide"] == "system" and overview["inspection"]
        assert len(trace.read_text().splitlines()) == 1
        request("/ask what shell am I running?", b"Brush in Bash mode")
        request("/ask what model are you?", b"No model selected")
        request("/skills", b"Guidance only")
        request("/skills graphics", b"/inspect graphics")
        assert request("/ask @syst\tWhat is my system information?", b"kernel total")["guide_route"] == "explicit"
        request("/skills project", b"/plan @project GOAL")
        assert request("/ask Can you give me an overview of my system?", b"kernel total")["guide"] == "system"
        assert request("/ask what distro am I running?", b"os-release")["guide"] == "system"
        # Third-party device question must not dump local host RAM even with no model selected.
        request("/ask how much ram is in julia roberts macbook?", b"No model selected", success=False)
        for question, guide, marker in [
            ("What is my system informATION?", "system", b"kernel total"),
            ("Tell me about my computer", "system", b"kernel total"),
            ("Tell me about the RAM in this computer.", "memory", b"kernel total"),
            ("What are the 5 processes using the most CPU?", "processes", b"CPU %"),
            ("What processes are using the most cpu?", "processes", b"process lifetime"),
            ("Show top 3 processes by RSS", "processes", b"RSS MiB"),
            ("What GPU do I have?", "graphics", b"DRM"),
            ("Is there a game controller plugged in?", "gamepad", b"Game controllers"),
            ("What USB devices are currently connected?", "usb", b"USB devices"),
            ("What is the temperature of my CPU and GPU?", "thermal", b"Temperatures"),
            ("What local AI inference servers are running?", "servers", b"Inference processes"),
            ("Does this computer have enough available memory to run a 32B quantized model?", "memory", b"14.90 GiB"),
            ("Tell me about my partition layout and mount points.", "layout", b"Block devices"),
            ("How long did my system take to boot?", "boot_time", b"Boot duration"),
            ("what kernel am I running?", "kernel", b"Kernel"),
        ]:
            event = request("/ask " + question, marker)
            assert event["guide"] == guide and event["inspection"], (question, event)
        combined = request("/ask How much RAM and what CPU does this machine have?", b"CPU ")
        assert combined["inventory_sources"] == 2 and combined["guide"] == "hardware"
        request("/inspect memory", b"MemTotal")
        request("/worker", b"Worker disabled")
        session.command(b"echo recovered", b"\r\nrecovered\r\n")
    finally:
        session.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        check(home)
        print("Inspection routing and worker isolation passed")
