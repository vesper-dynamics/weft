"""Measure a real Linux PTY. Only generated data goes into the disposable HOME."""
import argparse
import json
from math import ceil
import os
from pathlib import Path
import runpy
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns

replay = runpy.run_path(str(Path(__file__).with_name("replay-test.py")))
Session = replay["pty"]["Session"]
START_FRAME = b"\x1b[?2026h\x1b[?25l"
END_FRAME = b"\x1b[?2026l"


def report(name, values, unit="us"):
    samples = sorted(values)
    divisor = 1000 if unit == "us" else 1
    result = dict(profile="release" if os.getenv("WEFT_TEST_RELEASE") == "1" else "debug",
                  scenario=name, samples=len(samples))
    result[f"median_{unit}"] = median(samples) / divisor
    for p in (95, 99):
        result[f"p{p}_{unit}"] = samples[ceil(len(samples) * p / 100) - 1] / divisor
    print(json.dumps(result), flush=True)


def frame(s, key, expected=b""):
    start = perf_counter_ns()
    s.send(key)
    out = s.expect(END_FRAME, after=START_FRAME)
    elapsed = perf_counter_ns() - start
    if expected and expected not in out:
        raise AssertionError(f"missing expected frame for {key!r}")
    return elapsed


def rss(s):
    for line in Path(f"/proc/{s.pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    raise RuntimeError("Linux VmRSS unavailable")


def fixture(home, count):
    path = Path(home, "bench.jsonl")
    with path.open("w") as f:
        for i in range(count):
            f.write(json.dumps(dict(command=f"echo row-{i:05d}", directory=home,
                                    status=0, timestamp=i, elapsed_ms=5)) + "\n")
    path.chmod(0o600)
    Path(home, "profile.json").write_text(json.dumps({
        "history": {"backend": "jsonl", "path": str(path)}, "markers": False
    }))


def terminal(home, samples, history=0):
    if history:
        fixture(home, history)
    times = {}
    memory = []

    def take(name, value):
        times.setdefault(name, []).append(value)

    for _ in range(samples):
        options = ("--editor", "profile.json") if history else ()
        start = perf_counter_ns()
        s = Session(home, "--offline", "--norc", *options)
        try:
            first = s.expect(END_FRAME, timeout=15, after=START_FRAME)
            take("fork_to_first_frame", perf_counter_ns() - start)
            if b"unavailable" in first:
                raise AssertionError("fixture failed to load")
            memory.append(rss(s))
            if history:
                # Both measured keys extend a one-byte prefix. Confirm that
                # the newest row really was loaded before trusting the sample.
                frame(s, b"e")
                take("key_to_suggestion", frame(s, b"c", f"row-{history-1:05d}".encode()))
                frame(s, b"\x15")
                frame(s, b"z")
                take("key_no_match", frame(s, b"z"))
                frame(s, b"\x15")
                take("ctrl_r_open", frame(s, b"\x12", b"Search"))
                take("history_filter", frame(s, b"7", b"Search"))
            else:
                # One key in flight. Each sample ends at synchronized output,
                # not the first byte of an unfinished redraw.
                for i in range(128):
                    elapsed = frame(s, b"x")
                    if i < 32:
                        take("key_to_short_frame", elapsed)
                    elif i >= 96:
                        take("key_to_wrapped_frame", elapsed)
                frame(s, b"\x15")
                frame(s, b"\x1b[200~cat ./needle\x1b[201~")
                take("tab_complete_file", frame(s, b"\t", b"needle-file"))
        finally:
            s.close()
    suffix = f"_{history}_rows" if history else ""
    for name, values in times.items():
        report(name + suffix, values)
    report("first_frame_rss" + suffix, memory, "kib")


def provider(home):
    cases = [replay["response"]("fixture reply", contains=["say hello"]) for _ in range(100)]
    samples = []
    with replay["session"](home, cases) as session:
        for _ in cases:
            start = perf_counter_ns()
            replay["control"](session, b"/ask say hello", b"fixture reply")
            samples.append(perf_counter_ns() - start)
    report("scripted_ask_to_prompt", samples)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", type=int, default=100, help="sessions per history size")
    parser.add_argument("--rows", type=int, default=50000, help="history size, 0 to omit")
    parser.add_argument("--shell-only", action="store_true", help="skip scripted provider")
    args = parser.parse_args()
    if args.samples < 1 or not 0 <= args.rows <= 50000:
        parser.error("use a positive sample count and 0–50000 rows")
    with TemporaryDirectory() as home:
        Path(home, "needle-file").touch()
        terminal(home, args.samples)
        if args.rows:
            terminal(home, args.samples, args.rows)
        if not args.shell_only:
            provider(home)
