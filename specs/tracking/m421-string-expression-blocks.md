# M421: the blocks of a string expression

Measurement round of 2026-12-26 at `5a3a40f3`. Ship tier, release,
arm64 macOS, a C host built with `-O2`, one sample for each cell.
The prototype landed nothing. Origin: backlog item 40 and part A of
`specs/tracking/m5a-collector-measurements.md`.

## Problem

A template with N parts makes one block for each number part and
N-1 blocks for the concatenations, in the two native tiers. Only
the last block has a name. The interpreter makes one block. A
chain `a + b + c` makes one block for each `+`. A program cannot
release a block that it cannot name, at any collection level.

`Context.free` of a string does not close this: the argument is
the last block only. That decision is separate (backlog item 40).

## Prototype

The C emitter gives the parts of a template to one runtime call.
The call adds the lengths, allocates one block, and writes each
part. A number part is formatted into a buffer on the stack of the
caller. A chain of `+` on strings becomes one template in the LIR.
A template with one string hole and no text returns its operand,
as before. A single `x + y` did not change.

Size: 4 files, 199 lines added, 76 removed (the counters of the
measurement included). Two new runtime entry points. No new LIR
operation. The development tier did not change.

## Blocks and requested bytes for one evaluation

`i = 0`, `name = "Joe"`, `x = 1.25`; `a` to `e` have 2 bytes each.

| Form | `5a3a40f3` | Prototype |
|---|---:|---:|
| `` `a${i}` `` | 2 / 19 | 1 / 10 |
| `` `a${i}-${name}:${x}!` `` | 8 / 110 | 1 / 20 |
| `` `a${i}b${i}c${i}d${i}` `` | 11 / 127 | 1 / 16 |
| `a + b + c` | 2 / 26 | 1 / 14 |
| `a + b + c + d + e` | 4 / 60 | 1 / 18 |
| `` "n" + `${i}` `` | 2 / 19 | 1 / 10 |
| Two templates and their sum (part A of M5a) | 5 / 50 | 3 / 32 |

## User time of 1,000,000 evaluations (seconds)

The loop adds each length to a sum. With the collection off no
collection ran.

| Form | Off | Automatic | Automatic collections |
|---|---|---|---|
| `` `a${i}` `` | 0.055 → 0.042 | 0.037 → 0.027 | 1 → 1 |
| `` `a${i}-${name}:${x}!` `` | 0.210 → 0.101 | 0.191 → 0.079 | 9 → 1 |
| `` `a${i}b${i}c${i}d${i}` `` | 0.229 → 0.094 | 0.209 → 0.073 | 15 → 2 |
| `a + b + c` | 0.038 → 0.029 | 0.024 → 0.020 | 1 → 0 |
| `a + b + c + d + e` | 0.056 → 0.037 | 0.040 → 0.025 | 4 → 1 |
| `` "n" + `${i}` `` | 0.056 → 0.054 | 0.038 → 0.036 | 1 → 1 |
| Two templates and their sum | 0.108 → 0.083 | 0.089 → 0.067 | 5 → 3 |

The largest reserved memory of a run was 534,036,480 bytes.

## What moved

- `cargo test -p subscript-codegen --test lir`: 98 passed, 2
  failed. The snapshot moves for `a526` and `a529` (5 basic
  blocks). One test compares the position of each allocation with
  its HIR expression: the one allocation has the position of the
  whole expression.
- `cargo test -p subscript-codegen --test golden`: 3 passed. No
  output differs.

## What the form changes

- Each part evaluates left to right, as before. A part that traps
  has its own position, as before.
- An allocation failure has the position of the whole expression.
  At `5a3a40f3` it has the position of the `+` or the part that
  allocated, and the parts to its right do not evaluate.
- A call in a part is a call: its own allocations do not change.

## Not measured

The development tier (estimate of the round: 100 to 160 lines in
three files) and the interpreter (20 to 40 lines).
