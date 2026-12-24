"""Compare the actual pane, parked cursor and saved scrollback on an isolated server."""
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import tempfile
import time

exe = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))["EXE"]


def exercise(home):
    server = ["tmux", "-f", "/dev/null", "-S", home + "/mux"]
    env = dict(PATH="/usr/bin:/bin", HOME=home, LANG="C.UTF-8", SHELL="/bin/sh")

    def mux(*args):
        return subprocess.check_output([*server, *args], env=env, cwd=home, timeout=5).decode()

    def view(*flags):
        return mux("capture-pane", "-p", *flags)

    def expect(marker, *, absent=""):
        deadline = time.monotonic() + 4
        while time.monotonic() < deadline:
            text = view()
            if marker in text and not (absent and absent in text):
                return text
            time.sleep(.02)
        raise AssertionError((marker, text[-650:]))

    def state():
        return view("-S", "-", "-e"), mux("display", "-p", "#{cursor_x},#{cursor_y},#{history_size}")

    cmd = f"printf 'inherited screen\\n'; exec {shlex.quote(str(exe))} --norc --offline"
    mux("new-session", "-d", "-x", "134", "-y", "30", cmd)
    try:
        expect("offline")
        mux("send-keys", "F2")
        assert "inherited screen" in expect("Workspace")
        mux("send-keys", "C-c")
        expect("offline", absent="Workspace")
        mux("send-keys", "seq 1 60", "Enter")
        expect("59\n60\n")
        mux("send-keys", "echo ac", "Left")
        before = expect("echo ac")
        saved = state()
        for cancel in ["Escape", "C-c"]:
            mux("send-keys", "C-r")
            during = expect("Search  echo ac")
            assert before.splitlines()[:19] == during.splitlines()[:19]
            assert before.splitlines()[-1] == during.splitlines()[-1]
            mux("send-keys", "F2")
            assert during[:24] == expect("Workspace")[:24]
            mux("send-keys", "C-c")
            assert expect("Search  echo ac") == during
            mux("send-keys", cancel)
            assert expect("echo ac", absent="Search  ") == before
            assert state() == saved
        mux("send-keys", "b", "Enter")
        expect("\nabc\n")
        mux("send-keys", "/configure", "Enter")
        expect("Configuration")
        mux("resize-window", "-x", "78", "-y", "22")
        narrowed = expect("Filter", absent="Save editor")
        assert "59\n" in view("-a")
        assert any(row.isnumeric() for row in narrowed.splitlines()[:8])
        mux("resize-window", "-x", "134", "-y", "30")
        assert "40\n" in expect("Save editor")
        mux("send-keys", "C-c")
        expect("offline", absent="Configuration")
        mux("send-keys", "echo recovered", "Enter")
        expect("\nrecovered\n")
    finally:
        mux("kill-server")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as root:
        exercise(root)
    print("PASS   isolated tmux inherited and external rows, history, cursor, nested focus and resize")
