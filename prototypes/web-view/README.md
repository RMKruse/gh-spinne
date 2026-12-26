# Web view prototype

**Throwaway.** It answers one question from [Look and movement of the Web view](https://github.com/RMKruse/gh-spinne/issues/8): what does the Web view look like, and how do you move through it? No code from here goes into the tool.

Run it from this folder with `cargo run`. The tickets, open and closed, are a snapshot of four repositories from 2026-12-26 (`data/fetch.sh` takes a new one). It never writes anything.

**Result:** variant A, the Compass, with one step and a count beyond, closed tickets dimmed, and `Enter` to move the centre. See the [decision](https://github.com/RMKruse/gh-spinne/issues/8).

## Three variants (`Tab`, or `1` `2` `3`)

- **A Compass:** a fixed side for each kind of link. Blockers left, freed tickets right, the Container above, sub-tickets and Text links below. Titles visible, one step around the centre.
- **B Number web:** boxes with numbers only, one to three steps in both directions. Titles in the detail area, sub-tickets and Text links as numbers below.
- **C Outline:** no drawn links. One list in the order of work: what the centre waits for, the centre, what it frees. Neighbours unfold in place.

## Moving

- Arrows choose a neighbour, `Enter` makes it the centre, `Backspace` goes back. `↩` marks where you came from (B: underlined).
- `/` goes to any ticket by number or by words of its title. This is one way to reach a blocked ticket.
- `n` shows the next example: many links, most sub-tickets, most blockers, most Text links, hardly any links.

## One key per open question

| Key | Question |
| --- | --- |
| `s` | How many steps are shown, and is there a hint of what lies beyond? |
| `x` | Closed tickets: dimmed below the open ones, folded to a count, or hidden? |
| `l` | Hide links that follow from others ("implied"), or show all? |
| `t` | Text links: shown, a count, or not at all? |
| `v` | Does the centre move only with `Enter`, or also with the arrows? (A, B) |
| `a` | Does the picture jump or slide when the centre moves? (A, B) |
| `d` | Detail area on or off |

`r` changes the repository, `q` quits. Colours: magenta is what a ticket waits for, cyan is what it frees, blue is what belongs together, grey is closed or a Text link.

## Measured

Open tickets, of 62 in four repositories, whose whole picture is in sight without scrolling (`cargo run -- measure`):

| Window | A | B, 2 steps | B, 3 steps | C |
| --- | ---: | ---: | ---: | ---: |
| 80 x 24 | 57 | 50 | 34 | 57 |
| 120 x 36 | 60 | 59 | 51 | 60 |
| 160 x 50 | 62 | 59 | 55 | 61 |

- **Crowded centres are rare.** Where a side is too long, A shows as much as fits and a line such as `▼ 8 more`. The chosen ticket always stays in sight.
- **The 1.2 Map of `vennabers`** (30 sub-tickets) shows 22 of them and all 3 Text links at 120 x 36. The rough version in the drawing lab showed 11 and none, at 120 x 30.
- **Largest cases:** 34 blockers and 36 Text links (`vennabers` #79), 93 sub-tickets (`mltpy` #176).
- **Implied links:** `vennabers` #79 has 34 blockers, 21 of them implied. #191 has 16, 9 of them implied.
- **GitHub's other links:** no ticket of `vennabers`, `mltpy` and `GraphNAMLSS` is closed as a duplicate, and `relatesTo` is not used.

5,000 random key sequences at seven window sizes ran without a crash in the final version. For a text snapshot: `cargo run -- snap 120x36 '/191=<j'`, where `=` is Enter and `<` `>` `^` `j` are the arrows.
