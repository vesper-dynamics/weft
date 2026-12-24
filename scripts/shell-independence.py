"""Run the same persistent shell contract without access to a usable provider."""
import os
from pathlib import Path
import runpy
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))


def exercise(home, *mode):
    root = Path(home)
    (root / "broken").write_text("invalid provider settings")
    (root / "rc").write_text("alias first='head -n 1'\n")
    (root / "work").mkdir()
    s = pty["Session"](home, "--rcfile", str(root / "rc"), "--config", "broken", *mode)
    try:
        opening = s.expect(pty["START"])
        assert b"invalid model configuration" not in opening
        s.command(b"cd work && export N=weft", pty["START"])
        s.command(b'''say() { printf "%s\\n" "$N" second; }''', pty["START"])
        s.command(b"say | first > result", pty["START"])
        assert (root / "work/result").read_bytes() == b"weft\n"
        s.command(b"cat res\t", b"\r\nweft\r\n")
        s.command(b"\x1b[A", b"\r\nweft\r\n")
        s.send(b"for i in a b; do\r")
        s.command(b"echo item-$i; done", b"item-a\r\nitem-b")
        s.send(b"touch cancelled\x03")
        s.expect(pty["START"])
        assert not (root / "work/cancelled").exists()
        s.send(b"/inspect measure root\r")
        result = s.expect(pty["PROMPT"], after=b"% used")
        assert b"/ \xc2\xb7 available " in result and b"GiB" in result
        s.send(b"/inspect measure invalid\r")
        s.expect(pty["PROMPT"], after=b"use /inspect measure")
        s.command(b"sh -c 'exit 37'", pty["START"])
        s.command(b'echo "$N:$?"', b"\r\nweft:37\r\n")
        s.send(b"exit 23\r")
        pty["wait_exit"](s, 23)
    finally:
        s.close()


if __name__ == "__main__":
    standalone = os.getenv("WEFT_TEST_STANDALONE") == "1"
    with tempfile.TemporaryDirectory() as home:
        exercise(home, *([] if standalone else ["--offline"]))
    print("PASS   independent shell, rc, environment, pipes, files, history, completion, cancellation and status")
