# Building blocks for drawing the Flow and the Web

Research for [issue 3](https://github.com/RMKruse/gh-spinne/issues/3), done on 2026-12-26. It feeds the prototypes in [issue 7](https://github.com/RMKruse/gh-spinne/issues/7) (Flow) and [issue 8](https://github.com/RMKruse/gh-spinne/issues/8) (Web).

Findings are marked by how we know them: **tried** (we ran it on real tickets), **documented** (read in the crate's source or docs, linked) or **assumed** (our judgement, not checked).

## Answer

**Flow: use [`sapling-renderdag`](https://crates.io/crates/sapling-renderdag) 0.4.1, with [`petgraph`](https://crates.io/crates/petgraph) 0.8.3 in front of it.** It draws one ticket per row with rails on the left, like `git log --graph`.

- It was the only candidate that drew all links of the real data without losing one or suggesting a wrong one.
- 26 linked tickets on 10 levels take 41 rows and 82 columns, with titles of up to 60 characters.
- We write the order of the rows, the state marks, the selection and scrolling, and the drawing into Ratatui.

**Web: write it ourselves in plain Ratatui, without a layout crate.** Give each kind of link a fixed side: blockers left, freed tickets right, the container above, text links and sub-tickets below.

- Our rough version is about 30 dense lines plus a line painter of about 60, and it is readable at 78 columns.
- A fixed side per kind is what keeps the picture calm. The force-directed layout we tried moves almost everything.

**Boxes with arrows fit the Flow only without titles.** From left to right, ten levels take 278 to 315 columns with 22 to 24 characters of title per box (top down 176). With bare ticket numbers they take 98 to 126 columns, and the titles have to move to a detail area. For that variant, take the geometry from [`orthodag`](https://crates.io/crates/orthodag) 0.1.1 and paint it ourselves. It is worth a second sketch in issue 7.

**Unreadable on our data (tried):** `ascii-petgraph` for both views, `rataflow`'s built-in links for the Flow, and our own quick layered layout with lines.

## What we would have to write

| View | From crates | Ours |
|---|---|---|
| Flow | Rails, merging and crossing of lines, dashed rails, a line id per link (`sapling-renderdag`). Topological order, cycle check and removal of redundant links (`petgraph`) | Which ticket comes in which row; marks and colours for states; selecting and scrolling; turning the text pieces into Ratatui spans; what to do with a cycle; a place for tickets without links |
| Web | Nothing beyond Ratatui | Positions per side; line painter with solid and dashed lines; a "more" line when a side is full; choosing a neighbour with the arrow keys; moving the centre |

`sapling-renderdag` wants each ticket before the tickets its lines lead to, so we pass a blocker first and name the tickets it frees as its "parents". The names in its API come from commit graphs and point the other way round from ours.

## Test data

The open tickets of the public repository `RMKruse/vennabers`, read with `gh api graphql`: 29 tickets, 47 dependencies recorded in GitHub, 10 levels. Three open tickets (#109, #162, #169) have no open dependency, so the Flow pictures contain 26.

Two facts shape every drawing:

- **Fan-in:** #191 has 14 open blockers, #190 has 8.
- **Redundant links:** 13 of the 47 links follow from others (if A blocks B and B blocks C, then "A blocks C" adds nothing). Without them 34 remain. `petgraph` does this with [`algo::tred`](https://docs.rs/petgraph/0.8.3/petgraph/algo/tred/index.html) (tried, same 34 links as an independent calculation).

## How we measured readability (tried)

A small script follows the lines in the finished text the way a reader would, never against the direction of the Flow, and compares the links it finds with the real ones. "Lost" is a real link the lines do not show. "False" is a link the lines suggest although it does not exist. `┼` can mean a crossing or a junction, so we counted both readings and show the better one for each tool.

| Drawing | Size (columns x rows) | Lost / false, 34 links | Lost / false, all 47 links |
|---|---|---|---|
| `sapling-renderdag`, by level | 82 x 41 | **0 / 0** | **0 / 0** |
| `sapling-renderdag`, short rails | 80 x 40 | **0 / 0** | **0 / 0** |
| `orthodag` | 306 x 31, numbers only 126 x 31 | 2 / 1 | 1 / 8 |
| `ascii-dag`, left to right | 278 x 23, numbers only 98 x 23 | 1 / 9 | 9 / 32 |
| `ascii-dag`, top down | 176 x 58, numbers only 61 x 46 | 0 / 12 | 4 / 19 |
| `tui-nodes` | 285 x 35 | 5 / 0, 3 links not routed | not measured, 14 links not routed |
| `rataflow` with dagre | 295 x 42 | 11 / 16 | not measured |
| own layered layout | 315 x 21 | 5 / 29 | 10 / 27 |

Limits of this check: it ignores colour, which helps a human, and it looks at one repository. "False" is therefore an upper bound. Sizes are for the 34 links and for titles cut at 22 characters (own layout: 24), except `sapling-renderdag` with 60. "Numbers only" boxes show just `#179`; lost and false links are the same as with titles, except 1 / 16 for `ascii-dag` top down.

## Comparison of the named candidates

| | `sapling-renderdag` | `orthodag` | `ascii-dag` | `rataflow` | `tui-nodes` | `ascii-petgraph` |
|---|---|---|---|---|---|---|
| Layout | One row per node, a column per open line, in the order we give | Layered, left to right only | Layered, four directions | Layered (`rust-sugiyama` or dagre) or our own positions | Recursive placement from the last node backwards | Force-directed |
| Links | Rails that merge towards a shared target | Right angles, at most four bends; can fit a width | Right angles with waypoints | Stepped line between two sides, not around other nodes | Grid search with a step limit; gives up with a letter | One L-shape, straight through boxes |
| Dashed links | Yes, vertical parts only | No, but we can paint its geometry | Yes, per link | Yes, dotted or own characters | No, four solid line types | No, colour only |
| Selecting | Ours; line ids allow highlighting | Ours; geometry per node and link | Ours; geometry and hit test | Built in, also by direction | Ours | Ours |
| Ratatui | Independent of it | Independent of it | Independent of it | 0.30 | 0.30 | **0.29** |
| Licence | MIT | MIT or Apache-2.0 | MIT or Apache-2.0 | MIT | MIT | MIT |
| Last release | 0.4.1, 2026-11-30 | 0.1.1, 2026-09-23 | 0.11.0, 2026-09-06 | 0.2.0, 2026-11-30 | 0.10.0, 2026-01-07 | 0.2.1, 2026-11-20 |
| Behind it | Meta; used by `jj` | One person, "alpha", first release in September 2026 | One person | One person | One person | One person |
| Crates it adds next to Ratatui 0.30.2, itself included | 3 | 1 | 1 | 7 | 1 | 19, with a second Ratatui |

Sources: release, licence and repository from the crates.io pages of [`sapling-renderdag`](https://crates.io/crates/sapling-renderdag), [`orthodag`](https://crates.io/crates/orthodag), [`ascii-dag`](https://crates.io/crates/ascii-dag), [`rataflow`](https://crates.io/crates/rataflow), [`tui-nodes`](https://crates.io/crates/tui-nodes) and [`ascii-petgraph`](https://crates.io/crates/ascii-petgraph). The number of added crates is our own count with `cargo tree` on macOS (tried). `petgraph` alone adds 5.

None of the named crates or `petgraph` contains a build script (checked in the published archives).

### `sapling-renderdag`

- **Documented:** the [pipeline API](https://docs.rs/crate/sapling-renderdag/0.4.1/source/src/pipeline.rs) separates row shapes, line prefixes and text. Its [types](https://docs.rs/crate/sapling-renderdag/0.4.1/source/src/pipeline/types.rs) offer dash style, crossing priority and column spacing. [Line ids](https://docs.rs/crate/sapling-renderdag/0.4.1/source/src/pipeline/coloring.rs) mark which link a piece of text belongs to; where lines share a cell, the text piece carries only one id.
- **Documented:** `jj` draws its log with it ([dependency](https://github.com/jj-vcs/jj/blob/main/Cargo.toml), [use](https://github.com/jj-vcs/jj/blob/main/cli/src/graphlog.rs)). The Sapling repository as a whole is GPL-2.0, but this crate [declares MIT](https://docs.rs/crate/sapling-renderdag/0.4.1/source/Cargo.toml) and ships an [MIT licence file](https://docs.rs/crate/sapling-renderdag/0.4.1/source/LICENSE).
- **Tried:** highlighting every link of #179 through line ids in a Ratatui buffer works.
- **Tried:** dashes are weak. Only vertical parts are dashed (`╷`), horizontal parts stay solid, and seven dashed links made the picture grow from 40 to 52 rows. For Text links a mark beside the title may be better.
- **Tried:** it scales. All 98 linked tickets of `vennabers`, closed ones included, take 165 rows and 83 columns. Drawing took 0.2 ms for the open tickets and 0.6 ms for all 98.
- **Tried:** the order of the rows decides the look. By level puts what is ready at the top. Short rails keeps a chain together but scatters the ready tickets.

### `orthodag`

- **Documented:** [`layout`](https://docs.rs/orthodag/0.1.1/orthodag/fn.layout.html) returns boxes and link corners in cells. The [README](https://docs.rs/crate/orthodag/0.1.1/source/README.md) names a few dozen nodes with heavy fan-out as its purpose, forbids merging unrelated lines, and rules out interactivity.
- **Tried:** its geometry goes cleanly through our own Ratatui painter, with a dashed and highlighted selection.
- **Tried:** by far the best of the box drawings, but its own characters hide two real links (179 to 181, 180 to 199) where a crossing and a junction fall on the same cell.
- **Tried:** layout takes 88 to 118 ms, and about 385 ms when asked to fit a width, so it must not run on every frame.
- **Assumed:** the main risk is maintenance. It has one author and no commit on its main branch since 2026-09-24. It is small enough (about 9,600 lines, two dependencies) to take over if needed.

### `ascii-dag`

- **Documented:** [styles per link](https://docs.rs/crate/ascii-dag/0.11.0/source/docs/rendering.md) including dashed, [geometry for own painters](https://docs.rs/crate/ascii-dag/0.11.0/source/docs/layout.md), and cycles drawn with dashed return lines. The [README](https://docs.rs/crate/ascii-dag/0.11.0/source/README.md) states that wide characters count as one cell.
- **Tried:** very fast (under 1 ms), but unrelated lines share cells. In the excerpt below #172 seems to free #186, which is wrong.

### `rataflow`

- **Documented:** pan, zoom, mouse, and [selection by direction](https://docs.rs/rataflow/0.2.0/rataflow/state/struct.Flow.html). Links are routed from where nodes are now, [never from what a layout planned](https://docs.rs/crate/rataflow/0.2.0/source/src/layout.rs).
- **Tried:** in the Flow, lines disappear behind boxes, for example 164 to 166 behind #178 and #180.
- **Tried:** in the Web, with our own positions, it draws a clean picture with a dotted Text link, and the arrow keys pick neighbours. It is the fallback if the Web needs panning, zooming or the mouse.

### `tui-nodes`

- **Documented:** [four solid line types](https://docs.rs/crate/tui-nodes/0.10.0/source/src/connection.rs) and a search limit of 5,000 steps per link; nodes that do not fit the area [are skipped](https://docs.rs/crate/tui-nodes/0.10.0/source/src/graph.rs).
- **Tried:** crossings are clear, but 3 of 34 links became Greek letters (14 of 47), there are no arrow heads and no scrolling. [`ratatui-flow`](https://crates.io/crates/ratatui-flow) is a fork that adds scrolling and warnings (documented).

### `ascii-petgraph`

- **Documented:** starts from a grid and [simulates forces](https://docs.rs/crate/ascii-petgraph/0.2.1/source/src/physics.rs); positions are points, so box sizes play no part. [Links](https://docs.rs/crate/ascii-petgraph/0.2.1/source/src/render.rs) are one L-shape and take no notice of boxes.
- **Tried:** boxes cover each other in both views. Unreadable.

### Our own layered layout on `petgraph`

- **Tried:** levels, order and rows are quick to write (about 90 lines). Lines are the hard part. Our simple rule of one vertical track per blocker lets unrelated lines run into each other, with up to 29 false links.
- **Assumed:** doing it properly means rebuilding what `orthodag` already has.

## Other candidates (documented, not tried)

| Crate | Why it is not in the first row |
|---|---|
| [`rust-sugiyama`](https://crates.io/crates/rust-sugiyama) 0.4.0 | Gives positions only; a [fork](https://crates.io/crates/rust-sugiyama-bvh) exists to expose the points for routing |
| [`dugong`](https://crates.io/crates/dugong) 0.14.0, [`graphlay`](https://crates.io/crates/graphlay) 0.5.0, [`merman-layout-shoal`](https://crates.io/crates/merman-layout-shoal) 0.14.0 | Layered layouts in continuous coordinates; rounding to cells without lines touching would be ours |
| [`elk-layout`](https://crates.io/crates/elk-layout) 0.12.7 | Wide choice including radial, but EPL-2.0 or GPL-3.0-or-later and 17 crates of its own |
| [`mermaid-text`](https://crates.io/crates/mermaid-text), [`mmdflux`](https://crates.io/crates/mmdflux), [`vt-mermaid`](https://crates.io/crates/vt-mermaid) | Take Mermaid text as input, a detour for a graph we already hold |
| [`graph-tui`](https://crates.io/crates/graph-tui) 0.23.0 | A complete graph editor; we found no Ratatui widget in it to embed |
| [`tuiflow`](https://crates.io/crates/tuiflow) 0.2.2 | An editor on Ratatui 0.29 |
| [`orthel-core`](https://crates.io/crates/orthel-core) 0.1.0 | Aims at stable positions, but was first published this month |
| [`connector-routing`](https://crates.io/crates/connector-routing) 0.3.1, [`ortho-router`](https://crates.io/crates/ortho-router) 0.1.1 | Route links between given boxes; useful only if we place boxes ourselves |

## Calmness of the Web (tried)

We moved the centre along each of the 47 dependencies and looked at the tickets visible before and after.

| Layout | Tickets in both pictures | Moved two cells or less | Middle distance moved |
|---|---|---|---|
| Fixed side per kind (own) | 91 | 63 | 0 cells |
| Force-directed (`ascii-petgraph`, measured from the centre) | 73 | 1 | 21 cells |

With fixed sides 28 tickets moved further. 16 of them changed their relation to the centre, for example from blocker to freed ticket, so they have to change sides. The other 12 stayed on their side and slid because it held more or fewer tickets; a steadier choice of rows could avoid that. Force-directed pictures also hid tickets: 153 of 162 labels were legible, against all 162 with fixed sides (window 120 x 40).

## Excerpts of the real drawings

All of these are unedited output, cut to size.

**Flow with `sapling-renderdag`, by level.** `●` ready, `◐` in progress, `○` blocked. First 24 of 41 rows:

```text
●  #106 Score each fold once for prediction and details
│ ●  #110 Review calibrated-explanations 1.1.x and raise its pin
│ │ ●  #123 Reconcile the planned ADRs with each other and the tooling
│ │ │ ●  #133 Settle domain terms that differ between code and CONTEXT.md
│ ├───╯
│ │ │ ●      #164 Keep shared test helpers in helper files only
│ │ │ ├─┬─╮
│ │ │ │ │ │ ◐  #172 Add a weekly test run against the development versions of t…
│ ├─────────╯
│ │ │ │ │ │ ●  #198 Keep unselected columns of prepared resamples out of the in…
│ │ │ ○ │ │ │  #166 Share one subprocess helper across the tests
│ ├───╯ │ │ │
│ │ ○   │ │ │  #177 Cover pairwise, tuned, Tailor and frozen workflows in the a…
│ │ ○   │ │ │  #120 Fence every use of upstream internals (ADR 0003)
│ │ ├───┬─╮ │
│ │ ○   │ │ │  #108 Add a logit input for Sigmoid postprocessing
│ │ │   ○ │ │  #178 Register case weights and survive an update within a runnin…
├───────╯ │ │
│ │ │     ○ │  #186 Add adjust_venn_abers_probability() for tailor
○ │ │     │ │    #179 Fit the Inductive binary source model with case weights
├───┬─┬─┬─────╮
│ │ │ │ │ ○ │ │  #187 Add adjust_venn_abers_numeric() for tailor
○ │ │ │ │ │ │ │  #180 Extend case weights to Cross, full models, multiclass, pair…
├───────────╮ │
```

**Flow with `orthodag`, ticket numbers only, complete at 126 columns.** A line that is cut (`╴│╶`) passes under the other one:

```text
                                                                 ┌──────┐
                                                             ┌──▶│ #183 │───┐
                                                             │   └──────┘   │
         ┌──────────────────────────────────────────────────╴│╶────────────╴│╶────────────────────────────────────┐
┌──────┐ │                                                   │   ┌──────┐   │                                     │
│ #110 │─┘                                                   ├──▶│ #184 │──┐│                                     │
└──────┘                               ┌──────┐              │   └──────┘  ││                                     │
                                   ┌──▶│ #108 │──┐           │             ││                                     │
┌──────┐                           │   └──────┘  │           │   ┌──────┐  │└────────────────────────┐            │
│ #106 │──────────────────────────╴│╶───────────┐└──────────╴│╶─▶│ #181 │─┐│                         │            │
└──────┘                           │            │            │   └──────┘ │└─────────────────────────┤            │
                                   │            │   ┌──────┐ │            │                          │   ┌──────┐ │
┌──────┐     ┌──────┐              │            ├──▶│ #179 │─┤            │    ┌──────┐              ├──▶│ #190 │─┤
│ #123 │────▶│ #177 │─┐   ┌──────┐ │            │   └──────┘ │            ├───▶│ #199 │─┐   ┌──────┐ │   └──────┘ │
└──────┘     └──────┘ └──▶│ #120 │─┤   ┌──────┐ │            │   ┌──────┐ │    └──────┘ └──▶│ #200 │─┤            │
                          └──────┘ ├┬─▶│ #178 │─┘            ├──▶│ #180 │╴│╶┐               └──────┘ │            │
┌──────┐  ┌───────────────────────╴│┘  └──────┘              │   └──────┘ │ │  ┌──────┐ ┌────────────┘            │
│ #198 │─╴│╶──────────────────────╴│╶───────────────────────╴│╶───────────┘ ├─▶│ #189 │─┘                         │
└──────┘  │                        │                ┌──────┐ │   ┌──────┐   │  └──────┘                           │   ┌──────┐
          │                        │             ┌─▶│ #187 │╴│╶─▶│ #188 │───┘                                     ├──▶│ #191 │
┌──────┐  │                        │   ┌──────┐  │  └──────┘ │   └──────┘   ┌─────────────────────────────────────┤   └──────┘
│ #164 │──┼────────────────────────┴──▶│ #186 │──┘           │              │                                     │
└──────┘  │                            └──────┘              │   ┌──────┐   │                                     │
          │                                                  └──▶│ #185 │───┘                                     │
┌──────┐  │  ┌──────┐                                            └──────┘                                         │
│ #133 │─┐└─▶│ #166 │─────────────────────────────────────────────────────────────────────────────────────────────┤
└──────┘ │   └──────┘                                                                                             │
         └────────────────────────────────────────────────────────────────────────────────────────────────────────┤
┌──────┐  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────┘
│ #172 │──┘
└──────┘
```

**Flow with `ascii-dag`.** The line from #172 at the bottom joins the one from #164 and seems to lead to #186:

```text
[● #164 Keep s…]─┬───────────────────┼┘                  └┬→[○ #186 Add ad…]┘
                 │                   │                    │
[● #133 Settle…]┐├─→[○ #166 Share …]─┼────────────────────┼───────────────────┐
                ││                   │                    │                   │
[◐ #172 Add a …]┼┴┬──────────────────┼────────────────────┘                   └─────────────
```

**Flow with `rataflow`.** The line from #164 runs behind #178 and #180 on its way to #166:

```text
                             │                       │       │
                             │  ╭────────╮           │       │
                             ├─▶●○ #179 …●───┬───────┼───────┴──
                             │  ╰────────╯   │  ╭────────╮
╭────────╮                   │               ├─▶●○ #180 …●───╮
●● #164 …●───┬──╭────────╮───┼───────────────┼──╰────────╯   │
╰────────╯   ├─▶●○ #178 …●───╯               │               ├─▶
             │  ╰────────╯                   │  ╭────────╮   │
╭────────╮   │                               ├─▶●○ #188 …●───┤
●○ #120 …●───┼───────╮                       │  ╰────────╯   │
╰────────╯   │  ╭────────╮      ╭────────╮   │               │
             ╰─▶●○ #186 …●─────▶●○ #187 …●───┤               │
                ╰────────╯      ╰────────╯   │  ╭────────╮   │
```

**Web around #199, own layout, 100 columns.** The dashed line is a Text link, `✓` is closed:

```text
                                      │
                                      │
                                      │
                                      │
                                      │
○ #180 Extend case weights …────╮     │                           ╭──▶ ○ #190 Document case weight…
                                │  ╭───────────────────────────╮  │
○ #181 Extend case weights …────┼─▶│○ #199 Carry case weights …│──┼──▶ ○ #191 Minor checkpoint and…
                                │  ╰───────────────────────────╯  │
● #198 Keep unselected colu…────╯     ┊                           ╰──▶ ○ #200 Carry case weights t…
                                      ╰┈ ✓ #182 Prototype how inner tun…

```

**Web around #191 with 16 blockers, own layout.** Still readable:

```text
                                      │
✓ #79 Minor checkpoint and …────╮     │
● #106 Score each fold once…────┤     │
○ #108 Add a logit input fo…────┤     │
● #110 Review calibrated-ex…────┤     │
○ #120 Fence every use of u…────┤     │
● #123 Reconcile the planne…────┤     │
● #133 Settle domain terms …────┤  ╭───────────────────────────╮
● #164 Keep shared test hel…────┼─▶│○ #191 Minor checkpoint an…│
○ #166 Share one subprocess…────┤  ╰───────────────────────────╯
◐ #172 Add a weekly test ru…────┤
○ #177 Cover pairwise, tune…────┤
✓ #182 Prototype how inner …────┤
○ #185 Compare weighted Ind…────┤
○ #190 Document case weight…────┤
○ #199 Carry case weights t…────┤
```

**Web around #199 with `ascii-petgraph`.** #198 lies under #200, and lines break off:

```text
                          ╭────────────────────────────╮
                          │ ○ #199 Carry case wei…     │
                          ╰────────────────────────────╯
                 ┌───────────────────────┘────────────────────────┐
                 ↓                       │                        ↓
  ╭────────────────────────────╮         │         ╭────────────────────────────╮
  │ ✓ #182 Prototype how …     │         │         │ ○ #191 Minor checkpoi…     │
  ╰────────────────────────────╯─────────└─────────╰────────────────────────────╯
                               │                    │
                               │                    │
                               │                    │
                               │                    │
                                                    ↓
                ╭────────────────────╭────────────────────────────╮
                │ ● #198 Keep unselec│ ○ #200 Carry case wei…     │
                ╰────────────────────╰────────────────────────────╯

```

## Still open

- **Which links to show.** Leaving out redundant links makes the Flow calmer (41 rows instead of 50), but #191 then shows 6 blockers instead of 14. Issue 7 should decide.
- **Rows or boxes.** Rows with titles, or boxes with numbers and a detail area. Our measurements favour the rows; whether they also answer "what does that free?" faster is a question for the eye.
- **Order of the rows.** By level or short rails; issue 7 should compare both.
- **Text links in the Flow.** Dashed rails are only half dashed and cost rows.
- **Very many neighbours.** Our Web shows 11 of the 30 sub-tickets of #169 at 120 x 30 and none of its Text links. Issue 8 needs a rule.
- **Cycles.** Row order needs a graph without cycles, and `petgraph` reports one. We did not check whether GitHub allows circular dependencies.
- **Not tried:** `mltpy`, a terminal without Unicode, titles with wide characters, and a real terminal instead of Ratatui's test buffer.
