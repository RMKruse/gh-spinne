# Prototype: moving, choosing and clicking in the Graph

**Throwaway.** It answers one question from [Moving, choosing and clicking in the Graph](https://github.com/RMKruse/gh-spinne/issues/24): how do you move through the Graph, choose a ticket and read about it? The look comes from [Look of the Graph](https://github.com/RMKruse/gh-spinne/issues/22). No code from here goes into the tool.

Run it from this folder with `cargo run`. The tickets are a snapshot of four repositories from 2026-12-28. It never writes anything.

**Result:** variant A, Compass, with the settings it starts with. See the [decision](https://github.com/RMKruse/gh-spinne/issues/24). The check by hand is [a ticket of its own](https://github.com/RMKruse/gh-spinne/issues/28).

## Three variants (`Tab`, or `1` `2` `3`)

| | A Compass | B Walk | C Crosshair |
| --- | --- | --- | --- |
| An arrow | chooses the nearest dot that way | follows a line, else the nearest dot | moves a crosshair, the nearest dot is chosen |
| About the chosen ticket | below, as in the Web | in a box beside the dot | on the right, with the titles of its neighbours |
| At the start | nothing is chosen, the area explains the picture | the largest hub | the first Ready ticket |
| Wheel | zooms at the pointer | moves the picture | zooms at the pointer |

Every part can also be switched alone, so the variants can be mixed.

## Keys

| Key | |
| --- | --- |
| Arrows, `h` `j` `k` `l` | choose |
| `Shift` + arrows, `H` `J` `K` `L` | move the visible part, in C the crosshair in larger steps |
| `+` `-` | zoom |
| `,` `.` | from hub to hub |
| `PgUp` `PgDn` | scroll the text below or on the right |
| `Esc` | choose nothing |
| `r` | next repository |
| `y` | clicks off and on |
| `o` `0` `q` | hide the yellow bar, reset, quit |

Switches, a capital letter goes backwards: `a` arrows, `b` opposite arrow, `v` visible part, `z` zoom step, `n` names closer up, `i` neighbours, `p` area, `u` nothing chosen, `s` start, `m` what a click means, `e` click on nothing, `d` click on the chosen dot, `w` wheel, `f` dragging, `c` closed tickets, `t` Text links, `x` window size.

## To check by hand in a real window

The yellow bar shows the last thing the mouse did.

1. Click a dot, a number and empty space. Turn the wheel. Zoom in and drag.
2. Mark text with `Shift`, in iTerm2 with `Option`, in Apple's Terminal with `Fn`.
3. Bring another window to the front, then click into this one. Does the bar show the click?
4. Quit, then click into the shell. Nothing may be typed.

## Measured

`cargo run -- measure`. From every ticket to every other one with arrows alone, at 120 x 36 and 80 x 24, in `vennabers`, `mltpy` and `GraphNAMLSS`:

| An arrow chooses | Pairs that can be reached | Presses on average | Worst |
| --- | ---: | ---: | ---: |
| **the nearest dot within 45 degrees** | 100 % | 4 to 10 | 27 |
| the nearest dot within 63 degrees, as in the first prototype | 100 % | 5 to 10 | 31 |
| a neighbour along a line | 10 to 19 % | 3 to 7 | 21 |
| a neighbour along a line, else the nearest dot | 96 to 99 % | 4 to 9 | 26 |
| with a crosshair, 2 columns or 1 row per press | all but 0 to 30 tickets | 14 to 22 | 64 |

- **The opposite arrow leads back** in only 70 to 77 % of the cases, so it needs a rule of its own (`b`).
- **Names:** at 2x every visible dot has its number in `vennabers` and `GraphNAMLSS`, and about nine of ten in `mltpy`. At 4x all have a number or a title. 8x was tried and dropped: only 1 to 14 dots remain visible.
- **No two tickets share a cell**, at 1x, 2x and 4x.
- **Bright neighbours hide their state:** a closed one then looks like a Blocked one, because both are white and bold. "Only lines and numbers" keeps the dots as they are.

480 random sequences of keys, clicks, wheel and dragging at random window sizes ran without a crash (`cargo run -- fuzz`). In a pseudo terminal, clicks are asked for and switched off again at the end. Text snapshot: `cargo run -- snap 120x36 '.++'`, where `@30,12;` is a click.
