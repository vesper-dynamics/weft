# Search and filtering

The same expression works in a panel, in Ctrl+R history, in `/find filter` and in `/research filter`. Each caller chooses its data source. Filtering a list is local. Only an explicit research request can pass file excerpts to the configured local models.

## Try a local search

```text
/find filter ./events.log bltth rst !debug
/find filter ./events.log ~80 bluetoth | 'btusb
/find filter --from=200 "build log" ^error re:GPU[0-9]+
```

The first query looks for two ordered subsequences on one line and excludes debug matches. The second accepts a near spelling of Bluetooth or the substring btusb. The third skips the first 199 lines and requires a prefix plus a regex. The path can be quoted. Weft parses the expression itself, so a pipe surrounded by spaces separates alternatives. The examples run at a Weft prompt.

| Expression | Meaning |
| --- | --- |
| `dkr cmp` | Both fuzzy terms must match. Letters within a term stay in order. |
| `'reset` | Contiguous substring. The apostrophe is a prefix. Leave it open. |
| `!debug` | Exclude a fuzzy match. Use `!'debug` to exclude a substring. |
| `^sudo`, `.log$`, `^ready$` | Start, end, or entire row. Panels search the label plus any displayed value. |
| `re:^GPU[0-9]+$` | A single regex term. For a pattern containing spaces use `/find regex`. |
| `~80 bluetoth` | Require at least 80% edit similarity to one word. |
| `wifi !debug \| btusb` | Either the first group or the second. Exclusions belong to their group. |

Nucleo ranks fuzzy matches. A gap penalty favors compact spans. A ranking score has no percentage meaning. Only an explicit similarity term shows a percentage. Weft computes the Levenshtein edit distance between words, divides by the longer word length, subtracts that fraction from one, and rounds the percentage down. One missing letter out of nine gives 88%. Word boundaries include punctuation except underscore. Multiple positive similarity terms display the lowest of their best matches. Substring, anchor and similarity comparisons fold ASCII case. Regex matching uses its own flags.

## Find a past command

Press **Ctrl+R** and type `cargo status:failed cwd:here since:7d`. The list above the Search field updates as you type. Matching characters are underlined. The counter includes matches beyond the visible rows. The most relevant result starts at the bottom. Up moves toward earlier results and Down returns toward the bottom. Enter recalls the highlighted command for editing. Submit it separately. Esc restores the original draft.

Metadata filters apply to every alternative. `:ok` and `status:ok` select success, `:fail` and `status:failed` select failure. `:cwd` and `cwd:here` restrict the directory. `:cmd=cargo` compares the first word. `:since=1797000000` uses Unix seconds. Relative time accepts minutes, hours and days, measured from the start of the prompt. Equal costs preserve recency. See [history sources and privacy](editor.md#search-and-history).

## Choose evidence for a question

```text
/research filter ./events.log bltth !debug -- Which controller reported a reset?
```

The filter determines eligibility. The question influences which matching lines survive. Research retains the first and last sample independently and ranks interior matches by exact and approximate objective terms. Complete duplicate records can share a candidate. Clipped excerpts remain separate. A copy count covers duplicates observed while the sample was retained. The match count covers the scanned region. The [worker](../README.md#evidence-worker) sees only eligible candidates when routing requires selection. A local search has no model traffic.

Use `/around LINE 3` on a displayed `/find` line to inspect its neighbors locally. Explicit `/find literal`, `/find regex` and `/find fuzzy` retain their individual matching rules. A scan stops at 1 GiB or three seconds and retains up to 16 excerpts. Check the coverage and skipped-record counts before concluding anything about absence.

The shared parser accepts up to eight alternatives with sixteen terms each and a total of 1,024 bytes. A similarity word has a 64-byte limit. File queries and panel filters have a tighter 256-byte limit. An empty interactive filter lists choices. A malformed expression reports an error. Matching cannot trigger inspections or authorize a command.
