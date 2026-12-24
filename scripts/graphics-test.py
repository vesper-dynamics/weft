"""Exercise native panel placement with a synthetic Kwi PTY and optional VT replay."""
import base64
import os
from pathlib import Path
import re
import runpy
import signal
import struct
import subprocess
import tempfile
import termios
import zlib

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
END = b"\x1b[?2026l"
SHOW = b"\x1b_Ga=T,"
HIDE = b"\x1b_Ga=d,d=I,i="
F2 = b"\x1bOQ"
CANCEL = b"\x03"


def native(s, keys):
    s.send(keys)
    data = s.expect(END, after=SHOW)
    assert b"\x1b[?1049" not in data and b"\x1b[3J" not in data
    frame = data[data.index(SHOW):]
    assert b"\n" not in frame
    parts = re.findall(rb"\x1b_G([^;]+);([a-zA-Z0-9+/=]+)\x1b\\", frame)
    header = dict(pair.split(b"=") for pair in parts[0][0].split(b","))
    assert all(b"q=2" in head and len(body) <= 4096 for head, body in parts)
    assert header[b"C"] == b"1" and header[b"z"] == b"1"
    pixels = zlib.decompress(base64.b64decode(b"".join(body for head, body in parts), validate=True))
    assert len(pixels) == 3 * int(header[b"s"]) * int(header[b"v"])
    assert len(set(pixels)) > 32
    return data, header[b"i"]


def resize_badge(home):
    s = pty["Session"](home, "--offline", "--norc", TERM_PROGRAM="kwi")
    try:
        first = s.expect(END, after=b"offline")
        s.send(b"seq 1 55\r")
        first += s.expect(b"offline", after=b"55\r\n")
        s.send(b"echo marker")
        first += s.expect(END, after=b"marker")
        history, image = native(s, b"\x12")
        assert b"\x1b[K" in history[:history.index(SHOW)]
        frames = [first, history]
        for width in (85, 92):
            s.resize(width)
            panel, current = native(s, b"")
            assert current == image
            frames.append(panel)
        s.send(CANCEL)
        frames.append(s.expect(END, after=b"offline"))
        if checker := os.getenv("WEFT_GRAPHICS_CHECK"):
            stream = b"".join(struct.pack("=I", len(data)) + data for data in frames)
            subprocess.run([checker, "resize"], input=stream, check=True)
        s.command(b"!", b"\r\nmarker!\r\n")
    finally:
        s.close()


def exercise(home):
    s = pty["Session"](home, "--offline", "--norc", TERM_PROGRAM="kwi")
    try:
        first = s.expect(END, after=b"offline")
        first += s.command(b"seq 1 55", b"55\r\n")
        s.send(b"echo " + b"x" * 98 + b"ac")
        first += s.expect(END, after=b"ac")
        s.send(b"\x1b[D")
        first += s.expect(END, after=b"ac")
        history, image = native(s, b"\x12")
        workspace, parent = native(s, F2)
        back, restored = native(s, CANCEL)
        assert image == parent == restored
        s.send(b"\x1b")
        close = s.expect(END, after=HIDE + image)
        assert b"1049l" not in close
        if checker := os.getenv("WEFT_GRAPHICS_CHECK"):
            # The last ordinary redraw may span reads. Keep it on the primary.
            if close.count(END) == 1:
                close += s.expect(END)
            stream = b"".join(struct.pack("=I", len(data)) + data for data in
                              [first, history, workspace, back, close])
            subprocess.run([checker], input=stream, check=True)
        s.command(b"b", b"xxabc\r\n")
        s.send(b"echo ax\x1b[1;2D")
        s.expect(END, after=b"SELECT 1")
        native(s, F2)
        s.send(CANCEL)
        s.expect(b"SELECT 1", after=HIDE)
        s.command(b"b", b"\r\nab\r\n")
        native(s, b"/configure\r")
        s.resize(32, 8)
        native(s, b"")
        s.resize(92)
        native(s, b"")
        s.send(CANCEL)
        s.expect(END, after=HIDE)
        native(s, b"\x1bOP")
        os.kill(s.pid, signal.SIGHUP)
        s.expect(b"\x1b[?2004l", after=HIDE)
        pty["wait_exit"](s, 129)
        assert termios.tcgetattr(s.fd)[3] & termios.ICANON
    finally:
        s.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        exercise(home)
        resize_badge(home)
    print("PASS   native graphics panels, nested return, resize and shutdown")
