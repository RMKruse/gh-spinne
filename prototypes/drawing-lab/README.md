# Drawing lab

Throwaway programs behind [drawing-blocks.md](../../docs/research/drawing-blocks.md). They print text and are not interactive. The data are open tickets of `RMKruse/vennabers` from 2026-12-26.

Run from `prototypes/drawing-lab/lab`:

- Flow with ready tickets on top: `cargo run --bin try-renderdag -- level`
- Flow as boxes with ticket numbers: `cargo run --bin try-orthodag -- raw num`
- Web around ticket 199: `cargo run --bin own -- web c=199 w=100 h=30`
