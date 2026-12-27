# How to place the tickets of a whole repository

Research for [issue 19](https://github.com/RMKruse/gh-spinne/issues/19), done on 2026-12-27. It feeds the prototype in [issue 22](https://github.com/RMKruse/gh-spinne/issues/22) (look) and the decision in [issue 23](https://github.com/RMKruse/gh-spinne/issues/23) (keeping the picture steady).

Findings are marked by how we know them: **tried** (we ran it, on real tickets unless we say otherwise), **documented** (read in a source, linked) or **assumed** (our judgement, not checked).

## Answer

**Write it ourselves, without a new crate. Place each group of linked tickets on its own, then pack the groups into the window.**

1. **Split** the tickets into groups along Dependencies and sub-tickets. Text links play no part.
2. **Place each group by stress**: the distance on the screen should match the number of links between two tickets. Make links longer at tickets with many links. Without that, the hub with 107 links is a lump.
3. **Pack** the largest group into the middle and the smaller ones around it, all at the same scale. **Loose tickets** go in rows along the bottom edge.
4. **One ticket per character cell**: hubs first, every other dot moves to the nearest free cell.
5. **Calculate with `+ − × ÷ √` only**, with whole-number randomness and a fixed order. Then the positions are the same bit for bit on every platform we publish for (tried on two processors, documented for Linux).

It takes about 15 ms for 294 tickets, 30 to 40 ms for 500 and 1.2 to 1.6 s for 5,000, so above about 500 it must not block the window.

**The open conflict is steadiness.** Calculated afresh, one new ticket moves on average 11 to 23 % of the dots by more than two cells, and in bad cases up to 87 %. Starting from the earlier positions it is 1 to 5 %, but then the picture depends on what was there before. Issue 23 has to choose.

## Test data

Dependencies and sub-tickets of the three public test repositories, read with `gh api graphql` on 2026-12-27.

| | Tickets | Links | Loose tickets | Groups | Largest groups | Biggest hub |
|---|---:|---:|---:|---:|---|---|
| `vennabers` | 167 | 260 | 31 | 10 | 83, 17, 8 | #79 with 42 links |
| `mltpy` | 294 | 403 | 33 | 21 | 128, 27, 12 | #176 with 107 links |
| `GraphNAMLSS` | 56 | 51 | 27 | 1 | 29 | #35 with 28 links |
| made up, 500 | 500 | 678 | | | 211 | 107 links |
| made up, 5,000 | 5,000 | 6,919 | 868 | 285 | 2,298 | 107 links |

The made-up repositories are copies of the three real ones, with their largest groups joined by one link each. That is a hard case: nearly half of all tickets hang together.

The picture is 120 x 26 cells unless we say otherwise. A cell counts as twice as high as wide.

## Which methods fit (tried)

"Force" is the model behind d3-force, run with the crate `fjadra`. Obsidian offers the same kind of settings: [centre, repel and link force, link distance](https://obsidian.md/help/plugins/graph).

Each cell shows `vennabers` / `mltpy`.

| Method | Dots sharing a cell before correction | Crossing links | Nearest dots that are linked |
|---|---:|---:|---:|
| Force, whole repository at once | 0 / 55 | 299 / 275 | 46 % / 48 % |
| Force, each group alone | 0 / 6 | 317 / 186 | 43 % / 51 % |
| `kgdiff-layout` | 4 / 12 | 422 / 522 | 43 % / 45 % |
| Stress, all links equally long | 0 / 36 | 495 / 1,368 | 40 % / 44 % |
| **Stress, longer links at hubs** | 0 / 2 | 264 / 302 | **61 % / 65 %** |
| Same, solved by majorisation | 0 / 4 | 243 / 290 | 60 % / 66 % |

"Nearest dots that are linked": for a ticket with *n* links, how many of the *n* nearest dots are its linked tickets. It says how far closeness on the screen can be trusted. The whole-repository force picture and the one from `kgdiff-layout` were scaled evenly into the window as they came; the others went through our packing.

- **Force on everything at once** needs a pull to the centre, or groups drift away ([ForceAtlas2](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0098679), section on gravity, documented). The pull decides where small groups end up, and it squeezes the large one: 55 dots of `mltpy` share a cell. Loose tickets form a ring around the rest (tried).
- **Stress** was better at keeping linked tickets close. The two ways to solve it, [stochastic gradient descent](https://arxiv.org/abs/1710.04626) and [majorisation](https://graphviz.org/documentation/GKN04.pdf), gave equally good pictures. The first also copes with a scattered start (documented) and with 5,000 tickets (tried), so one solver covers all sizes.
- **Layered layouts** like those in [drawing-blocks.md](https://github.com/RMKruse/gh-spinne/blob/main/docs/research/drawing-blocks.md) were not tried. They show order, not groups, and a level with 107 tickets would be wider than the window (assumed).

### The hub with 107 links

With equally long links all 107 neighbours want the same distance, but the ring has too few cells. They fill a lump, and its lines cannot be told apart (cut out of the full picture):

```text
         •⠃      •⡀
   •⡀       •••○••○•••         ○⣄⣀
  ⢠⠃⠈⢆   •••••⡿•○⣼⡾○••○••    ⢀⠜⢀○⠧
 ○⣇⣀⡀ ⠑⢄ ○•○⣟○⣟•⣿○•⣯○••••   ⣔⡡⠒⠁⠘⡇
 ⣾⠈⠓⢮⣉⣒⣚●•••⣟○⣿○⣿○⣿⣿⣿•⣟•••○⠾⠥⠤⠤⠤⠤○
•⢽⠒⠒⣉⠝⢟○⣿•⡵○⠭○⣽⣿⣿●⣿⣿○⣿⢯••⢀⠇
 •⠒⠉   •○•○•⡿○⣿○⣿●⣿●○○⣿••••
        ○⠞•⢷⣿○○⣿•⣿•⣿⣿○⣿○○•
⣀⣀○⣀     •○•••⢿•○⣿⣇○•••••
⠢⡔⠁ ⠉⢒•   ⡎ ••○○•○⢵○•••    •
⠎⢈⡢⡔⠊⠁   ⢰⠁    ••••      •⡀ ⢇
⠮⠥⠤⠬•    ⡎             •⢄⣀⠈⠢⡘⡄
```

The authors of majorisation describe exactly this and suggest [longer links where the neighbourhood is large](https://graphviz.org/documentation/GKN04.pdf) (section 3, documented). We used `max(1, √links ÷ 2.5)`, with the larger link count of the two tickets. The hub then opens into a wide star, and its median link grows from 8 to 15 columns. The factor 2.5 is our first guess and worth playing with in issue 22.

`mltpy` with the recommended method, unedited. `●` 10 or more links, `○` 3 to 9, `•` 1 or 2, `·` none. The big star is #176:

```text
                                        •                        •⣀   •
                                   •⡤•○⣊⢸      •⠤⠤•⠤⠤•   •⡀        ⠑○⣊
                                    ⠈⠑⢼⢵⣹⠒○⢤○           ○⣤⠽○⡤⢤○⡀  •⠊  ⠑•          •
                           •⠤⠤•⠤⠤•    ○⣭●⡾○⡧⠼⡤••        ⡎ ⢑○⡾○⠧•               •⡤⠤○⡀ •
                                    ⢀⡠⡲⢻⣿⢷⣸⣿ ⡇⢸⢸•      •⠕⠊⠁⡎⠘⢄⡇       •   •     •⣀⡏⡱⡊⣎•  •⠤⠤•⠤⠤•
                        •⡀  •     •⡒•⡊ ⡜○⡼○⠸⡇⢸⠸⣸⢸••       •⠁  •     •⣀ ⡇   ⡇   ⢀⣀●•⠾○⠋
                       •⠤⠬○⣊       ⠈⠢⡘•⡁ ⠱○⣇⢿⠸•⣿⡸⡜⡎  •             •⠤⠤⢵○⠤⠤⠤○⠔⠒⠉⠁  ⡏⠢⡀⡇  ⢀•   •⡀  ⢀•
             •            ⢸ ⠑•  •⣀   ⠈⢆⠹⣄ ⠱⣻⡾⡇⣿⣿⡇⣧⠃ ⢠⢻   •• •   •  •⠔⠊⢡⢻⡇         •⠤⠬○⣴⠮⠥•  ○⡧⠬○⣒⠁⢸
              ⡇ ⢀•        •      •⣑⠢⣀ •⡑⢌⢧•⡱⣿⣻⢣⣿⣷⡝ ⢠⠃○ ⣠⡪⣊⢵•⡎ ⢀⠔⠁    •⠃⢸•  •⠤⠤⠤•    ⢠⢻⠱⡉⠒•   •⠊  ⠑•
             ⢀○⠒⠁    •        •⢄⣀  •⣒⢕⡢⣈⠢⢕⢝⣕•⣿⣿⣿⣿⠇⢠⢃○⣣⣟⢥•⡒⢁●⣥○⣮○       •           •⠃• •
           •⠒⠁ ⡇  •⣀ ⢸ ⢀•    •⠤⣀⣀•⢟⣢⡤⣉⡚⠵⣳⣢⣑⢝⢿⣽⣿⣿⣿⢠⣣⣾⣾⣽○⣡○⣿⡷⡟⣏⣟○⣿⡤○             •            •   •⡀     ⢀•
               •    ⢑○⣒⠁   •⠤•⣤•⣤⣍⣉•⣾⣫⣾⣿⣶•⣿⣷⣿•⣿⣿⣧⣷⣿⣿⣿⣿⣻⣭○⣾○⣿○⣯○○⡪⢼•     ⢀○    ⢠⠃      ⢀•⠤⠤○⡊   ○⡧⠬○⠤⠤○⣒⠁⢸
                  •⠒⠁⢸ ⠑•      ⢸   ⠉⠉⠉•⠭⢿⣿⣿⣿⣿⣿⣿●⣿⣿⣿⣿⣿⣿⣿⢭•⠯⡯⠥⠵○⠮⣿⠤○⡃  ⢀○⡲⠋ ⡇ ⢀○⣃    ⢀•⠒⠁    ⠈•   •⠊     ⠑•
                     •      •⠤⠤○⠶⠶⠒⢒⣛⡻⣭⣭⣿⢿⣿⠿⢛⣽⣾⣿⣧⠉⠻⢿⣿⣟•⠿⣻○⠛⠛⠶○⡷○⠚⠤⠬○⣶○⣻⠈•⢀○⣒⠁⢸ ⠑•⠔⠊⠁
                             •⠮⠒⠒•⣝⠷⠞⢛•⠵⠚⠉⣀⣴⣿⣿⣿⣿⣿⣇  ⠈⠛•⡛⠷⣼⢍⡉⠒⡞•      ⠑○⠞⠊⠁  ⠑•             •   •⠤⠤•⠤⠤⠤•⠤⠤•
                  •⡤⠤○⡀      •⠔⠒⠉⢁•⠔⠊⠁  •⣪⢾⣿⢯⣿•⡏⣿⣿⣆    ⠈⠑•⠉⠚•⠓•                 ○⡤⠤○⡀     ○⡃⡇
                   ⠈○⠧⠬○⠤⠤•   •⠔⠊⠁     ⣠⢞⣵⢿⢪⡳⣿⣿⡇⣿⣿⣿⡄             •⡀•          •⣊ ⠱⡀⡎○⡀     ⣏○⣤⠤⠤•
                   ⢠⠃                •⡪•⣾•⣣⢣•⣿⣿⡇•⣷⣿⣿⡄  •⠤⠤⠤•  •⣄⣀ ⡟⣎⣇•  ⣀•      ⠉⢒○⣯⠤○⡀  •⠶○⠧⠤⠵○⠃
                  •⠃       •⣀       •⣊•⣻⢍⢦⢳⣇•⣿⢸⡗⣿⢻••⡷⡀          ⠉⢛○⣷●⣗⠊⠉      •⠔⠊⠁⡎⠈•⠓•
                           ⢸ ⢑○⠤⠤•  ○⣎⣏⡒⢵⣳⣝⣽⣸⣟⡏⣇○⢺⣇⣱⡸•         ○⣖○⡛⢱⣻ ⠉⠒•        •⠁
                           •⠒⠁      •⠷⡤○⡯⡽○⣿●⣷⣿⡷⢽⠭•⠬⡦•    ⢀○⣀    ⠑○⠧○
                                      ○⠗○⠝⣟⠝○⣿⣻⡫⣹⠓•⠢•   •⣒⠁⢸ ⢑•
                                         •⠋○⠥○○⠈•⠑•       ⠑○⠒⠁


· · · · · · · · · · · · · · · · · · · · · · · · · · · · · · · · ·
```

What it shows (our own eye, one viewer): the hub, the separate groups and the loose tickets are recognisable. Inside the star, single links are not. Lines cover 558 cells next to 294 dots, so how strongly they step back matters more than the positions.

## Loose tickets and small groups

- **Tried:** if every group is placed alone, nothing can drift. Packing decides where it goes. We try places from the middle outwards and take the first where neither dots nor lines touch another group. This is the idea of [packing by real shape instead of by rectangle](https://repository.bilkent.edu.tr/items/0330e253-0c96-4a6a-b24a-59c6bfdbaf37) (documented).
- **Tried:** 31 loose tickets take one row at the bottom, one every two columns, ordered by number. A new one is added at the end. In our runs with `vennabers` and `mltpy`, no loose ticket ever moved more than two cells.
- **Documented:** `kgdiff-layout` does the same: it packs groups, and [isolated nodes follow as a compact table](https://docs.rs/crate/kgdiff-layout/0.12.9/source/src/pack.rs).

## Cells

| Picture | Tickets | Dots sharing a cell before correction | Furthest correction | Columns per link |
|---|---:|---:|---:|---:|
| 120 x 26 | 294 | 0 | 0 cells | 3.4 |
| 80 x 16 | 294 | 52 | 1 cell | 2.0 |
| 120 x 26 | 500 (made up) | 56 | 1 cell | 2.2 |
| 80 x 16 | 500 (made up) | 292 | 6 cells | 1.0 |

Tried, with stress from a scattered start; from the recommended start `mltpy` has 2 instead of 0. After the correction every ticket has its own cell.

- **500 tickets fit** into 120 x 26. In 80 x 16 they fit too, but neighbours then touch and lines have no room.
- **5,000 tickets cannot fit.** The window has 3,120 cells. Of the sizes we tried, the first in which each had its own cell was 360 x 78, nine windows. Shrunk to one window, up to 25 tickets fall into one cell. So very large repositories need zooming, or dots that stand for several tickets ([issue 25](https://github.com/RMKruse/gh-spinne/issues/25)).

## The same picture on every platform

**Documented:**

- Rust guarantees that `+ − × ÷` and `sqrt` [match IEEE 754 exactly](https://github.com/rust-lang/rfcs/blob/master/text/3514-float-semantics.md), apart from the bits of "not a number". The known exceptions are 32-bit x86 and old MIPS. We publish for neither (`about.toml`).
- For `sin`, `cos`, `exp`, `ln`, `powf` and `hypot`, the precision [varies by platform, Rust version and even within one run](https://doc.rust-lang.org/std/primitive.f64.html#method.hypot).
- A `HashMap` is [randomly seeded](https://doc.rust-lang.org/std/collections/struct.HashMap.html), so its order changes between runs.

**Tried**, on macOS arm64 and as an x86_64 program under Rosetta 2 on the same machine:

| | arm64 against x86_64 |
|---|---|
| Our code: 6 data sets (the five above and `gh-spinne` itself), up to 5 variants each, 27 pictures | same bits |
| Our code, built without optimisation (arm64), or for a newer x86_64 processor | same bits |
| Our code, starting from earlier positions | same bits |
| `kgdiff-layout` | same bits |
| `fjadra` | different bits in all 4 repositories, and **a different picture for `vennabers`** |
| One million values each: `sqrt`, `ln` | same |
| One million values each: `sin`, `cos`, `exp`, `powf`, `atan` | different |

- **Rounding to cells is not enough.** `fjadra`'s tiny differences changed the picture of `vennabers`.
- **One call is enough to break it.** With our own starting positions, `fjadra` still differed. The cause was a single `hypot` in its [link force](https://docs.rs/crate/fjadra/0.2.1/source/src/force/link.rs). After we replaced it with `sqrt` in a private copy, all four repositories matched bit for bit.
- Three runs of our code in a row were identical, and so were two runs of `fjadra` and `kgdiff-layout`.

**Linux was not tried.** For Linux x86_64 there is independent evidence: `kgdiff-layout` follows the same rule, and its [CI](https://github.com/iiwish/kgdiff/blob/main/.github/workflows/ci.yml) compares the results of x86_64 Linux, arm64 macOS, x86_64 Windows and WebAssembly. The [run of 2026-12-22](https://github.com/iiwish/kgdiff/actions/runs/50962910353) passed. For Linux arm64 we only have the documentation.

**What it takes:**

- Only `+ − × ÷ √`, comparisons and rounding. Our decreasing step sizes come from repeated multiplication instead of `exp`.
- Randomness from whole numbers, seeded with the ticket numbers.
- `BTreeMap` or sorted lists instead of `HashMap`, and a fixed rule for every tie.
- No sums spread over threads, and none of Rust's `algebraic_*` operations, which [allow reordering](https://doc.rust-lang.org/std/primitive.f32.html#algebraic-operators).
- A test that compares stored positions on all three published platforms (assumed to be enough).

## How much moves

A dot counts as moved if it is more than two cells away from its old place.

**One new ticket (tried).** We added the last 30 tickets of each repository one by one, with today's links. Average share of moved dots, worst case in brackets:

| Method | `vennabers` | `mltpy` | `GraphNAMLSS` |
|---|---:|---:|---:|
| Force, whole repository | 34 % (74) | 15 % (26) | 44 % (91) |
| `kgdiff-layout`, afresh | 46 % (93) | 23 % (91) | 52 % (100) |
| Stress, scattered start | 54 % (80) | 14 % (86) | 24 % (47) |
| **Stress, calculated start** | 23 % (77) | 11 % (87) | 18 % (40) |
| Majorisation, calculated start | 24 % (77) | 11 % (86) | 13 % (42) |
| **From the earlier positions** (first picture: scattered start) | 5 % (28) | 1 % (9) | 3 % (18) |
| Replayed in the order of the numbers | 1 % (7) | 0 % (2) | 3 % (18) |

**One link taken away (tried)**, 30 different links, median and worst case:

| Method | `vennabers` | `mltpy` | `GraphNAMLSS` |
|---|---:|---:|---:|
| Stress, scattered start | 38 % (65) | 56 % (87) | 46 % (50) |
| **Stress, calculated start** | 10 % (27) | 11 % (87) | 34 % (50) |
| **From the earlier positions** | 0 % (2) | 0 % (0) | 0 % (2) |
| Replayed in the order of the numbers | 2 % (81) | 19 % (88) | 38 % (52) |

We did not measure adding a link separately. Calculated afresh it is the same comparison backwards. From earlier positions it may differ.

- **The start matters most.** "Calculated start" means classical scaling: positions that follow from the distances alone, so similar data give similar starts. It moves much less than a start scattered by ticket number.
- **Placing groups alone confines the change.** In `mltpy`, 21 of the 30 new tickets moved at most 2 % of the dots.
- **Three causes of the big jumps** (tried): the largest group flips into its mirror image (`mltpy` #324); a new ticket brings 8 to 15 links at once (`vennabers` #169, #176, #191); or small groups are packed elsewhere. In `vennabers`, 47 % of the dots in small groups moved per step, but only 15 % in the largest group.
- **Assumed:** a firmer rule against mirroring and fixed places for small groups would make the fresh calculation calmer. The prototype can try both.
- **Earlier positions work as a start**, and the quality holds over 30 additions (nearest dots linked: 60, 66 and 68 %). But the grown picture is a different one: 46 to 85 % of its dots lie elsewhere than in a fresh calculation of the same data.
- **Replaying** adds the tickets one after another by number, each step from the one before. The picture then depends on the data alone and still hardly moves when a ticket is added. But a changed link between old tickets can move almost everything, and it takes 0.3 s for 294 and 1.5 s for 500 tickets. We do not recommend it for now.

## Time (tried)

Milliseconds on an Apple M5 Pro, one thread, best of 25 runs and median (5 runs for 5,000). Other programs kept the machine busy (load about 24 on 15 cores), so an idle machine should be faster.

| | 294 (`mltpy`) | 500 (made up) | 5,000 (made up) |
|---|---:|---:|---:|
| **Stress, calculated start** | 5 / 6 | 13 / 18 | not used |
| Stress, scattered start | 1 / 2 | 4 / 4 | 54 / 60 |
| Majorisation | 6 / 6 | 14 / 16 | not measured |
| From the earlier positions | 1 / 1 | 2 / 3 | 28 / 38 |
| **Packing and cells** | 10 / 11 | 16 / 20 | 1,128 / 1,509 |
| Force, each group alone (`fjadra`) | 33 / 50 | 55 / 79 | 1,023 / 1,166 |
| Force, whole repository (`fjadra`) | 55 / 81 | 111 / 193 | 2,521 / 2,902 |
| `kgdiff-layout`, with its own packing | 10 / 13 | 16 / 19 | 357 / 402 |

- **Groups above 700 tickets** use the [sparse version](https://arxiv.org/abs/1608.08909) with 100 reference tickets instead of all pairs, and a scattered start. How calm that is was not measured.
- **Packing is the slow part** at 5,000 tickets (picture of 600 x 130). Our version tries one scale after another; searching by halves should be several times faster (assumed).
- We measured `mltpy` with 294 tickets instead of exactly 300.

## Crates

| Crate | Licence | Last release (first) | Lines of source | Crates it adds | Same on every platform | Verdict |
|---|---|---|---:|---:|---|---|
| [`fjadra`](https://crates.io/crates/fjadra) 0.2.1 | MIT or Apache-2.0 | 2024-12 (2024-11) | 2,800 | 1 | No, tried | Fallback, with a patch |
| [`kgdiff-layout`](https://crates.io/crates/kgdiff-layout) 0.12.9 | MIT | 2026-12 (2026-11) | 5,800 | 31 | Yes, tried and documented | Good model, too heavy |
| [`forcefield`](https://crates.io/crates/forcefield) 0.2.0 | **BSD-3-Clause** | 2026-09 (2026-09) | 2,100 | 1 | Default start uses `sin` and `cos` | Licence not accepted |
| [`egraph-layout-stress`](https://crates.io/crates/egraph-layout-stress) 6.0.0-rc.5 | MIT | 2026-12 (2026-11) | 7,500 | 7 | Uses `hypot` and `powf` in some solvers | Only a pre-release |
| [`networky-layout`](https://crates.io/crates/networky-layout) 0.1.0 | Apache-2.0 | 2026-12-25 (same day) | 8,500 | 2 | Uses `ln` and `powf` | Two days old |
| [`kosmeo-energy`](https://crates.io/crates/kosmeo-energy) 0.4.1 | Apache-2.0 | 2026-12 (2026-12) | 13,200 | 4 | [Promised](https://github.com/GrafeoDB/kosmeo), fixed-point numbers | Needs Rust 1.99.1, we use 1.97 |
| [`fdg-sim`](https://crates.io/crates/fdg-sim) 0.9.1 | MIT | 2022-12 (2022-05) | 1,500 | 11 | Random start | No release for four years |
| [`fa2`](https://crates.io/crates/fa2) 0.3.0 | MIT | 2026-07 (2026-05) | 1,600 | 7 | Threads, `sin`, `cos`, `powf` | Unsuitable |
| [`graphviz-pure-layout`](https://crates.io/crates/graphviz-pure-layout) 1.2.0 | **EPL-2.0** | 2026-11 (2026-10) | 67,200 | 4 | Not checked | Licence not accepted |
| [`forceatlas2`](https://crates.io/crates/forceatlas2) 0.8.0 | **AGPL-3.0** | 2025-10 (2021-04) | not counted | not counted | Not checked | Licence not accepted |
| [`rust-igraph`](https://crates.io/crates/rust-igraph) 0.7.0 | **GPL-2.0 or later** | 2026-06 (2026-05) | not counted | not counted | Not checked | Licence not accepted |

Licences and dates are from crates.io, "accepted" means listed in `about.toml`. Lines are our count and include comments and tests. Added crates are counted with `cargo tree` against our `Cargo.lock`, the crate itself included. We ran only `fjadra` and `kgdiff-layout`; the rest is from their source and pages.

**Writing it ourselves:** our throwaway version has about 270 dense lines for all variants, packing and cells, without a dependency. No crate takes over the part that is special here, which is packing into character cells.

**If stress disappoints in the prototype**, use force for each group alone. That means `fjadra` with our own starting positions and without `hypot`, so a patched copy or a fix in the project itself.

## Recommendation for the prototype

- Groups alone, stress with longer links at hubs, calculated start, gradient descent with 30 passes in an order fixed by the ticket numbers.
- Turn each group so that its widest direction is level and older tickets lie left and up.
- One scale for all groups, largest group in the middle, loose tickets in rows at the bottom.
- One ticket per cell, hubs first.
- Keep "earlier positions as the start" as a switch, so that issue 23 can compare both by eye.
- Try the hub factor (2.5), a rule against mirroring and fixed places for small groups.

## Not checked

- **Linux**, on either processor, and real Intel or AMD hardware. Rosetta translates x86_64 programs.
- **Whether people recognise the groups.** Our measures say how close linked tickets lie, not what an eye sees. Issue 22 decides.
- **A real repository with 500 or 5,000 tickets.** Both are made up from the three test repositories.
- **How calm the picture stays** at 500 and 5,000 tickets, and after far more than 30 additions.
- **The true history.** Tickets were added in the order of their numbers, but with today's links.
- **Other Rust versions.** All runs used 1.97.1.
