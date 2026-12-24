# Forward shutdown to a verified foreground child group

A TERM or HUP directed at Weft could cancel the interactive future, release the
tty to the shell and leave a foreground `sleep` running under another parent.
The prompt, panel and incomplete paste tests never transferred the tty. They
all passed even when the child survived.

## Decision

[Keep the interactive future parked](../../shell/src/main.rs) until
[shutdown](../../shell/src/terminal/shutdown.rs) has checked the kernel's
foreground process group. Reject group 1 and Weft's own group. Require
`waitid(P_PGID, …, WEXITED | WNOHANG | WNOWAIT)` to confirm a direct child in
that group, then check that the group still owns the tty. Forward the
original signal once. Reap exited children in that group for up to 350 ms.
If it still owns the tty, restore the modes saved before the first prompt.
Drop the parked future without executing any continuation. Return 143 on
TERM and 129 on HUP.

Dropping the guard first loses the foreground identity. Polling the normal
command loop to reap may execute a trailing command. Signalling every job
would affect unrelated background work. Human exit, Ctrl+C, Ctrl+Z and
ordinary foreground handoff remain Brush operations. The prompt lease still
restores its own modes on cancellation.

## Limits and check

An unavailable tty, an unverified group, an independently foregrounded
grandchild or a signal-ignoring process can prevent cleanup. The host does
not force-kill, chase detached jobs or resume stopped groups. Earlier changes
to terminal settings made during the session may be lost on this exceptional
exit. This is a Linux controlling-terminal check.

Run `cargo build --locked && python3 scripts/ownership-test.py`. A child
enters raw mode, acknowledges each forwarded signal and exits without
restoring modes. Verify its disappearance, canonical input, echo, shell
status and absence of any command following it.
