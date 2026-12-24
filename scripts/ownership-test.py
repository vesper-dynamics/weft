"""Exercise a real controlling terminal and nested foreground groups without inference."""
import os
from pathlib import Path
import runpy
import signal
import tempfile
import termios
import time

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
Session, start = pty["Session"], pty["START"]


def deleted_directory(home):
    for launch, request, expected in [(True, b"exit 19\r", 19), (False, b"\x04", 0)]:
        gone = Path(home, "gone")
        gone.mkdir()
        shell = Session(str(gone) if launch else home, "--offline", "--norc")
        try:
            shell.expect(start)
            if not launch:
                shell.command(b"cd gone", start)
            gone.rmdir()
            shell.send(request)
            output = shell.expect(b"exit\r\n", after=b"\x1b[?2004l")
            assert b"weft:" not in output
            pty["wait_exit"](shell, expected)
            assert termios.tcgetattr(shell.fd)[3] & termios.ICANON
        finally:
            shell.close()


def foreground_shutdown(home):
    # Only the shell receives the original signal. A real foreground process
    # deliberately leaves the tty raw and reports which signal it received.
    Path(home, "owner.py").write_text(
        "import os, signal, time, tty\n"
        "def leave(sig, frame):\n"
        "    os.write(1, f'FORWARDED={sig}\\n'.encode())\n"
        "    os._exit(0)\n"
        "signal.signal(signal.SIGTERM, leave)\n"
        "signal.signal(signal.SIGHUP, leave)\n"
        "tty.setraw(0)\n"
        "os.write(1, b'OWNS-RAW\\n')\n"
        "time.sleep(6)\n"
    )
    for sig in (signal.SIGTERM, signal.SIGHUP):
        shell = Session(home, "--offline", "--norc")
        try:
            shell.expect(start)
            shell.send(b"python3 owner.py; echo SHOULD-NOT-RUN > resumed\r")
            shell.expect(b"OWNS-RAW\n", after=b"\x1b[?2004l")
            child = os.tcgetpgrp(shell.fd)
            assert child > 1 and child != shell.pid and os.getsid(child) == shell.pid
            assert not termios.tcgetattr(shell.fd)[3] & termios.ICANON
            os.kill(shell.pid, sig)
            shell.expect(f"FORWARDED={int(sig)}".encode(), timeout=2)
            pty["wait_exit"](shell, 128 + sig)
            flags = termios.tcgetattr(shell.fd)[3]
            assert flags & termios.ICANON and flags & termios.ECHO
            assert not Path(f"/proc/{child}").exists()
            assert not Path(home, "resumed").exists()
        finally:
            shell.close()


def notification(home):
    shell = Session(home, "--offline", "--norc")
    finish = Path(home, "finish")
    try:
        shell.expect(start)
        shell.command(
            b"sh -c 'echo $$ > job; i=0; while [ ! -e finish ] && [ $i -lt 150 ]; "
            b"do i=$((i+1)); sleep .04; done' &", start)
        shell.send(b"echo ac\x1b[D\x12")
        shell.expect(b"Search  ")
        deadline = time.monotonic() + 4
        job = Path(home, "job")
        while not (job.exists() and job.read_text().strip().isdigit()):
            assert time.monotonic() < deadline, "background child did not start"
            time.sleep(.01)
        process = Path("/proc", job.read_text().strip())
        assert process.exists()
        finish.touch()
        while process.exists():
            assert time.monotonic() < deadline, "child was not reaped during History"
            time.sleep(.01)
        shell.send(b"\x03")
        data = shell.expect(b"Done", after=b"\x1b[?1049l")
        assert data.count(b"Done") == 1 and b"\x1b[?1049h" not in data
        shell.command(b"b", b"\r\nabc\r\n")
        shell.send(b"exit 0\r")
        pty["wait_exit"](shell, 0)
    finally:
        finish.touch()
        shell.close()


def jobs(home):
    shell = Session(home, "--offline", "--norc")

    def foreground(child=None):
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            pgid = os.tcgetpgrp(shell.fd)
            if pgid > 0 and (pgid == child if child else pgid != shell.pid):
                return pgid
            time.sleep(.01)
        raise AssertionError((child, pgid))

    try:
        shell.expect(start)
        foreground(shell.pid)
        shell.send(b"sleep 30\r")
        shell.expect(b"\x1b[?2004l")
        child = foreground()
        assert os.getsid(child) == shell.pid
        shell.send(b"\x1a")
        shell.expect(start)
        foreground(shell.pid)
        shell.send(b"\x12")
        shell.expect(b"Search  ")
        shell.send(b"\x03")
        shell.expect(b"\x1b[?1049l")
        shell.command(b"jobs", b"Stopped")
        shell.send(b"fg\r")
        foreground(child)
        shell.send(b"\x03")
        shell.expect(start)
        foreground(shell.pid)
        assert not Path(f"/proc/{child}").exists()
        shell.send(b"PS1='nested> ' bash --norc --noprofile -i\r")
        shell.expect(b"nested> ", after=b"\x1b[?2004l")
        nested = foreground()
        assert os.getsid(nested) == shell.pid
        shell.send(b"echo NESTED-OK\r")
        answer = shell.expect(b"nested> ", after=b"echo NESTED-OK\r\n")
        assert answer.count(b"NESTED-OK\r\n") == 2
        shell.send(b"exit\r")
        shell.expect(b"offline", after=b"exit\r\n" + start)
        foreground(shell.pid)
        shell.command(b"echo RETURNED", b"\r\nRETURNED\r\n")
        shell.send(b"exit 0\r")
        pty["wait_exit"](shell, 0)
        assert termios.tcgetattr(shell.fd)[3] & termios.ICANON
    finally:
        shell.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        deleted_directory(home)
        jobs(home)
        notification(home)
        foreground_shutdown(home)
    print("PASS   deleted cwd, foreground groups, job resume after History, deferred notification, reaping, nested Bash and foreground shutdown")
