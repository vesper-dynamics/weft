# Park the primary screen while tools have focus

[0024](0024-background.md) supersedes this default and the job notification policy. This record describes the remaining text fallback.

Allocating rows under a bottom-row prompt moves earlier output into scrollback. We cannot reconstruct arbitrary child output or safely replay its controls. On terminals supporting DEC 1049 the prompt lease lends one alternate display to the entire interaction. The primary cursor remains parked. Only a sanitized copy of the draft cursor row appears below the picker when space permits. Its position on the alternate screen can differ from the primary row.

History, completion, F1, workbench pages and pickers use the same display. The host keeps typed actions and per-page filters. Up and Down recall and ghost suggestions remain editor operations. Dismissal restores the screen before ordinary redraw. Background messages retire the temporary display before printing above the draft. Resize rebuilds the cell image. Terminal reflow, unsupported alternate buffers and arbitrary concurrent writers remain outside this guarantee.
