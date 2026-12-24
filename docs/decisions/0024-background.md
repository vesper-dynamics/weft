# Preserve the visible background under transient tools

[0009](0009-inline.md) restored the primary screen on dismissal. During History
and Configuration it left an empty alternate screen around the picker. The
retained scene only knew the draft row. Neither Brush nor the editor owns
inherited cells or the final grid of a foreground program. A cursor report
cannot supply that grid. Recording and replaying child bytes would repeat
terminal effects and miss inherited content. Interposing a permanent PTY
would change ownership of job control, input and scrollback.

## Decision

Keep one [prompt lease](../../../bd-terminal/src/overlay.rs), the current
line and one input loop. Route History, F1, F2, configuration, model selection,
completion and transient pickers through [Inline](../../shell/src/display/inline.rs).
Nested pages replace the foreground layer. Only the top page consumes input.
Defer queued job notifications until the prompt returns. Direct recall,
suggestions, submitted text reports and intentional full-screen children keep
their existing behavior.

- In a direct local Kwi session, [the host](../../shell/src/display/graphics.rs)
  supplies system fonts to [bd-ui](../../../bd-ui/src/raster.rs). The terminal
  library places the opaque panel above native text using the
  [Kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/).
  It saves and restores the cursor, requests no cursor advance, and replaces
  or deletes only its own image ID. No capture or terminal reply is needed.
  Before opening, Weft erases the right-hand status on the prompt or hint
  row while retaining the caret and draft. Otherwise a narrower window
  can wrap the parked status below the command. Dismissal recomputes the
  label for the current width.
  The panel reserves the painted prompt height at the bottom. It can cover
  an earlier prompt elsewhere on screen until dismissed.
- Inside tmux on Linux, [the host](../../shell/src/display/pane.rs) checks
  that the targeted pane owns the input and display tty, then reads the
  visible pane and cursor row once. The client uses a pipe, a 4 MiB limit
  and an 80 ms read deadline. It requests no scrollback or paste buffer.
  [bd-ui](../../../bd-ui/src/viewport.rs) converts bounded physical rows and
  supported SGR attributes to cells. The alternate display shows the frozen
  base and active panel. Resize clips the original snapshot around the cursor.
  The snapshot stays in memory for this interaction only.
- Otherwise use [0009](0009-inline.md). A missing font, unsupported cluster,
  oversized image, failed capture or unsupported control also takes this path.
  A sanitized copy of the current draft row can be shown while the primary
  screen is parked. This requires DEC 1049. Earlier output reappears on close.

## Boundaries

`WEFT_OVERLAY=text` forces the portable text path. Use it for accessible,
selectable text or if graphics are disabled. The host trusts `TERM_PROGRAM=kwi`
on a direct local connection. Silent rejection of images cannot be detected
without a reply on the shell input stream. `WEFT_OVERLAY=graphics` opts another
compatible direct local terminal in. SSH and multiplexers never opt into
graphics. A tmux session on the remote host can use its own pane capture.

Image glyphs and palette may differ from the terminal's. Text captures do
not reproduce images or arbitrary terminal attributes. Terminal reflow and
uncoordinated writes directly to the tty can change the background. No
application-level solution prevents those. See [the checks](../testing.md#transient-displays)
for comparisons during the interaction as well as after dismissal.
