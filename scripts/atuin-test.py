"""Exercise history with an isolated Atuin database, never the user's store."""
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

pty = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))
atuin = "/usr/bin/atuin"
session = "05488926849b4c9792b3aa56aa23aab8"


def check(home):
    config = Path(home, ".config/atuin")
    config.mkdir(parents=True)
    (config / "config.toml").write_text("auto_sync = false\nupdate_check = false\n")
    env = dict(HOME=home, PATH="/usr/bin:/bin", ATUIN_SESSION=session)

    def history(*args):
        return subprocess.check_output([atuin, "history", *args], cwd=home, env=env,
                                       stdin=subprocess.DEVNULL, text=True).strip()

    for command in ["one", "two", "three"]:
        event = history("start", "--", "echo", command)
        history("end", "--exit", "0", event)

    # Let the real integration set ATUIN_SESSION in Brush, after launch.
    Path(home, ".bashrc").write_text('eval "$(atuin init bash)"\n')
    opts = ["--offline", "--bashrc"]
    s = pty["Session"](home, *opts)
    try:
        s.expect(pty["START"])
        s.send(b"/editor\r")
        s.expect(pty["PROMPT"], after=b"Atuin snapshot")
        s.command(b"\x1b[A", b"\r\nthree\r\n")
        s.command(b"\x1b[1;1A", b"\r\nthree\r\n")
        s.command(b"\x1bOA", b"\r\nthree\r\n")
        # Enter in search returns to editing. Only the second Enter executes.
        s.command(b"\x12\x1b[A\r", b"\r\ntwo\r\n")
        s.command(b"\x12\x1b[A\x1b[B\r", b"\r\ntwo\r\n")
        s.command(b"echo from-weft", b"\r\nfrom-weft\r\n")
        assert history("list").count("echo from-weft") == 1
    finally:
        s.close()
    for profile in ({"private": True}, {"atuin": False}):
        Path(home, "editor.json").write_text(json.dumps(profile))
        s = pty["Session"](home, *opts, "--editor", home + "/editor.json")
        try:
            s.expect(pty["START"])
            s.send(b"\x1b[A")
            s.expect(b"No recalled commands")
            s.command(b"echo clean", b"\r\nclean\r\n")
        finally:
            s.close()


if __name__ == "__main__":
    if Path(atuin).is_file():
        with tempfile.TemporaryDirectory() as home:
            check(home)
            print("Atuin import, arrows and opt-out passed")
    else:
        print("SKIP Atuin CLI unavailable")
