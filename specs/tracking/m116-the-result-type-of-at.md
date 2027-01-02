# M116. The result type of `at`

*(2027-01-02.)* Origin: backlog item 110; §447.4 item 5; §459.3
item 3. A measurement at `6c3db1d3` with the release CLI, `tsc`
with the prelude of this project, and `node`. No prototype was
built, and nothing lands.

Question: must `xs.at(i)` have the result `T | undefined`, with
the absence for an index out of range?

## Measured

`xs` is an `A[]` of a class `A` with one element, or an empty
array where the row says so.

| Form | `6c3db1d3` | `tsc` | `node` |
|---|---|---|---|
| `xs.at(-1).x` | runs | accepts | equal |
| `const a: A \| undefined = xs.at(-1);` | runs | accepts | equal |
| `xs.at(-1) + 1` on an `i32[]`, `"abc".at(-1).toUpperCase()` | runs | accepts | equal |
| `const last = xs.at(-1); if (last) { … }` | S100 (the condition has the type `A`) | accepts | runs |
| `const last = xs[xs.length - 1]; if (last) { … }` | S100, the same text | accepts | runs |
| `if (last !== undefined)` | S012 | accepts | runs |
| `xs.at(-1)?.x ?? -1`, `xs.at(-1) ?? d` | S100 (the operand is not nullable) | accepts | runs |
| `xs.at(-1)` on an empty array | trap `index-out-of-bounds` | accepts | `undefined` |
| `xs[0]` on an empty array | trap `index-out-of-bounds` | accepts | `undefined` |
| `xs.at(0)` on an empty `(A \| undefined)[]` | trap `index-out-of-bounds` | accepts | `undefined` |

## Findings

1. `at` is an index read with a negative index. Each row of
   `at` has the verdict, the text, and the trap of the index
   read `xs[i]`.
2. With the prelude, `tsc` reads the result of `at` as `T`:
   the prelude declares `at(index: i32): T` (`stdlib.md` §8.10,
   §9.10; owner decision of 2026-09-27: a miss of `at` traps).
   So `xs.at(-1).x` checks with `tsc`, and the result type is
   no difference from `tsc`. The differences are the tests of
   a value that has no absence, which `tsc` accepts for each
   type, and the trap where JavaScript gives `undefined`.
3. A result `T | undefined` has these costs: `xs.at(-1).x`
   becomes a rejection (three accept entries use `at`; `a268`
   reads an `i32` and a `string` result directly); an `i32[]`
   has no `i32 | undefined` type, so `at` on a scalar array
   goes, or the result type depends on the element type; `at`
   and the index read get two different rules for one
   operation.
4. The reason of the decision holds at this measurement: a
   scalar element has no absence, and the index read traps.

## Consequence

No section follows. Backlog item 110 and §459.3 item 3 keep the
form as a decided divergence with this note as the evidence. A
change of the rule is a change of the index read also, and it
needs an owner decision.
