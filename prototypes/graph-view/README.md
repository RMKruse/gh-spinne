# Graph prototype

**Throwaway.** It answers one question from [Look of the Graph](https://github.com/RMKruse/gh-spinne/issues/22): what does the Graph look like, and does it show groups and hubs with text characters? No code from here goes into the tool.

Run it from this folder with `cargo run`. The tickets are a snapshot of four repositories from 2026-12-28 (`data/fetch.sh` takes a new one). It never writes anything.

**Result:** variant A, Stars, with the settings it starts with. See the [decision](https://github.com/RMKruse/gh-spinne/issues/22).

## Three variants (`Tab`, or `1` `2` `3`)

- **A Stars:** every ticket is a dot, every link a line. The method from [How to place the tickets of a whole repository](https://github.com/RMKruse/gh-spinne/issues/19).
- **B Islands:** the tickets of a Container stand together under its name, open ones first. Lines run only between islands.
- **C Folded:** a Container and its sub-tickets are one dot with a title. This is the simplification the map names.

## Moving

- Arrows choose a dot, `,` and `.` go from hub to hub, `Esc` chooses nothing. This is only enough to look around. [Moving, choosing and clicking in the Graph](https://github.com/RMKruse/gh-spinne/issues/24) decides it.
- `[` takes the newest ticket away, `]` brings it back. The bar says how many dots moved.
- `z` sets the window to 120 x 36, 100 x 24 or 80 x 24. `w` hides the yellow bar, which is not part of the design.
- `r` changes the repository, `d` hides the detail area, `0` resets, `q` quits.

## One key per open question

A capital letter goes backwards.

| Key | Question |
| --- | --- |
| `o` | Dots: discs, round signs, or the marks of version 1? |
| `l` `b` | Lines: dotted, solid, or only some? How faint? |
| `k` | Do Dependencies and sub-tickets differ? |
| `i` | Are links drawn that follow from others? |
| `c` | How do closed tickets step back? |
| `p` | How does a pretended ticket look? |
| `u` | Where do loose tickets lie? |
| `t` | Text links: off, more lines, or do they move the dots? |
| `n` | Numbers or titles in the picture? |
| `h` | How long are links at hubs? |
| `m` `f` | What keeps the picture from jumping: a rule against mirror images, or small groups in rows? Rows appear only in windows with enough height. |
| `e` | After a change: afresh, or from the earlier positions? For [Keeping the picture steady when tickets change](https://github.com/RMKruse/gh-spinne/issues/23) |

## Measured

`cargo run -- measure`, variant by variant. "Same Container" says how many of the five nearest dots of a sub-ticket belong to its Container (Containers with four or more).

| | A, small groups in rows | A, around the largest | B Islands |
| --- | ---: | ---: | ---: |
| `vennabers`, same Container at 120 x 36 | 77 % | 68 % | 97 % |
| `mltpy`, same Container at 120 x 36 | 92 % | 85 % | 96 % |
| `vennabers`, columns per link at 120 x 36 | 3.1 | 4.2 | |
| `mltpy`, columns per link at 120 x 36 | 2.0 | 2.8 | |

- **Everything fits** at 120 x 36, 100 x 24 and 80 x 24, in all three variants and test repositories. In the two smaller windows B shows numbers instead of titles for `vennabers` and `mltpy`, and C does for `mltpy`.
- **Small groups in rows cost height.** The largest group gets about a quarter smaller at 120 x 36. When rows were forced at 100 x 24, only 6 line cells of `mltpy` were left instead of 104, and at 80 x 24 it did not fit. So below 20 rows of picture the small groups go around the largest one. 20 is a guess between the 17 and 25 rows that were tried.
- **Two sizes fit into one cell, not three.** `◉` and `●` look the same. Discs of 3 and 15 cells make hubs stand out.
- **`◇` needs no size** if implied links are left out: then no open ticket that you could pretend closed has more than 8 links.
- **Text links as lines** cover the lower half of `vennabers`, because half of the 160 lead to loose tickets. If they move the dots, almost everything becomes one group.

Dots that move more than two cells when one ticket is added, over the last 30 tickets at 120 x 36, average (worst):

| Variant A | `vennabers` | `mltpy` | `GraphNAMLSS` |
| --- | ---: | ---: | ---: |
| **Afresh, small groups in rows, oldest first** | 9 % (50) | 10 % (63) | 16 % (41) |
| Afresh, small groups around the largest | 25 % (77) | 11 % (86) | 16 % (41) |
| The same with the best rule against mirror images | 20 % (77) | 9 % (78) | 14 % (34) |
| From the earlier positions, rows | 1 % (18) | 4 % (16) | 2 % (18) |
| From the earlier positions, around the largest | 2 % (13) | 1 % (11) | 2 % (18) |

480 random key sequences at random window sizes ran without a crash (`cargo run -- fuzz`). For a text snapshot: `cargo run -- snap 120x36 'r=.'`, where `=` is Tab and `<` `>` `^` `v` are the arrows.

## Replay of the real history

`cargo run --release -- replay`, for [Keeping the picture steady when tickets change](https://github.com/RMKruse/gh-spinne/issues/23). It takes about 2 seconds and prints the numbers behind the decision there: the same tickets always give the same picture, made afresh.

- **Data:** `data/history` holds when each ticket was created and each link added or removed, from 2026-12-28. `data/fetch-history.sh` fetches it again.
- **Steps:** all changes within 5 minutes count as one refresh, and each day as one session. Moves count from 20 tickets on.
- **Rules compared:** always afresh, always continued from the last picture, and afresh each day but continued within it. "Frozen" also keeps groups exactly as they are if none of their tickets and links changed, which made next to no difference.
- **"Same data, afresh"** says how far the last picture of a day is from a fresh one of the same tickets, so what a restart would move.
- **Simplified:** which links are implied, and so the size of a dot, is taken from today's tickets.
