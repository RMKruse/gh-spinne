# Flow view prototype

**Throwaway.** It answers one question from [Look of the Flow view](https://github.com/RMKruse/gh-spinne/issues/7): what does the Flow view look like with real tickets, and is it readable? No code from here goes into the tool.

Run it from this folder with `cargo run`. The tickets are a snapshot of four repositories from 2026-12-26 (`data/fetch.sh` takes a new one). It never writes anything.

**Result:** variant C, the start list, with `Space` for pretending. See the [decision](https://github.com/RMKruse/gh-spinne/issues/7).

## Three variants (`Tab`, or `1` `2` `3`)

- **A Rails:** one ticket per row, links as rails on the left, like `git log --graph`.
- **B Boxes:** one box per ticket with its number, steps from left to right, titles in the detail area.
- **C Start list:** no drawn links. Left what can start now, right what the chosen ticket frees.

## One key per open question

| Key | Question |
| --- | --- |
| `l` | Hide links that follow from others, or show all? |
| `o` | Rows by step, or chains kept together? (A) |
| `t` | Text links as a mark, as a dashed rail (A), or not at all? |
| `c` | Containers as a line on top (C: as headings), as a tag per row, or not at all? |
| `u` | Tickets without dependencies in their own section, among the others, or folded? (A, B) |
| `i` | How much of a ticket is visible in its row? |
| `d` | Detail area on or off |
| `Space` | An idea of its own: pretend the ticket is closed and see what becomes Ready. `Backspace` undoes it. |

`r` changes the repository, `q` quits. Colours: magenta is what the chosen ticket waits for, cyan is what it frees.

The order of the Ready tickets is a placeholder. [Order of the Ready tickets](https://github.com/RMKruse/gh-spinne/issues/5) decides the real one.

## Measured

At 100 columns, without the detail area:

| A Rails, rows | `vennabers` | `mltpy` | `GraphNAMLSS` |
| --- | ---: | ---: | ---: |
| By step, needed links only | 48 | 24 | 14 |
| Chains together | 47 | 25 | 15 |
| All links | 57 | 24 | 14 |
| Text links as dashed rails | 63 | 24 | 14 |

- **B Boxes** needs 126 x 31 for `vennabers`, 34 x 13 for `mltpy` and 55 x 11 for `GraphNAMLSS`.
- **Order:** by step, seven of the eight tickets in `vennabers` that can start now or are in progress stand in rows 5 to 13. With chains together they are spread over rows 5 to 47.
- **Tickets without dependencies** are often Ready: 1 of 7 in `vennabers`, 8 of 9 in `mltpy`, 5 of 5 in `gh-spinne`. A section below hides exactly those. Among the rails each of them costs an extra blank row, because marks that touch mean a link.
- **Text links** between open tickets that GitHub does not already know lead only to or from Containers in this data.

All combinations of the switches were drawn at four window sizes without a crash. For a text snapshot: `cargo run -- snap 100x40 3jj`.
