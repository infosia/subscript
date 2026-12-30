# M69: a truth test of a nullable value with no false value

Measurement of 2026-12-30 at `94ba2b43` (arm64), `tsc` 5.9.2
with the configuration of the gate, `node` 24. A measurement
round: the prototype is reverted and nothing landed. Origin:
backlog item 69; §416.5 item 2.

The rule that the prototype contradicts: row 1 of the C24
table of `specs/blocks/collisions.md`. Its reason is that a
truth test hides which value is false: `0`, `NaN`, `""`, or
`null`. For a class, an array, a `Map`, a `Set`, or a function,
only the absence is false.

## A. The pin

26 programs. `tsc` accepts each, and `node` runs each.

| Form | Types | Result |
|---|---|---|
| `if (a)`, `a ? … : …`, `while (a)` | `a?: A`, `A \| null`, a field, a `Map.get` result, `i32[] \| null`, a function type with `\| null` or `?` | S100 "condition must be boolean" |
| `if (!a)`, `!a \|\| a.x < 1` | the same | S100 "`!` requires a boolean operand" |
| `if (a && a.x > 1)` | the same | S011 |
| `a !== null && a.x > 1`, `a !== undefined` | the same | runs, equal to `node` |
| `if (s)` | `string \| null`, `s?: string`, `n?: i32` | S100; `node` has `""` and `0` in the false branch |

## B. The null tests that the corpus writes

A temporary counter in the checker, one record for each null
test, over `corpus/accept` and `examples/` with no fixture
arguments (80 accept files and 8 example files fail the direct
call, on the pin too). 1,202 tests.

| Type with the absence removed | Whole condition | Operand of `&&` or `\|\|` | Other | Total |
|---|---:|---:|---:|---:|
| No false value (class, interface, array, `Map`, `Set`, function) | 397 | 49 | 71 | 517 |
| `string` | 63 | 3 | 18 | 84 |
| String-literal alias | 487 | 1 | 64 | 552 |
| Numeric, `boolean`, other value type | 7 | 3 | 0 | 10 |
| Other (an error type 24, `null` 13, a type parameter 2) | 30 | 0 | 9 | 39 |

## C. The prototype

Form: where a truth test is checked (a condition, the operand
of `!`, an operand of `&&` and `||` in a test), a value of type
`R | null` or `R | undefined`, where `R` is a handle type other
than a string, becomes the HIR of the written null test. Three
checker files, 15 lines added, one removed. No LIR, tier, or
runtime change.

288 programs: 14 test forms by the types, with negative rows.

| Measure | Result |
|---|---:|
| Accepted by the prototype | 137 |
| Accepted by the prototype and rejected by `tsc` | 0 |
| Output differs from `node` | 0 |
| The dev tier, the ship tier, and the interpreter differ | 0 |
| Accepted truth form whose written comparison is rejected | 0 |
| `corpus/reject` entries that become accepted | 0 of 640 |
| `corpus/accept`, `corpus/trap`, `examples/`: differences | 0 |

- `string | null`, `s?: string`, an alias, a numeric optional
  parameter, and a type with no absence keep their diagnostics
  (40 negative rows).
- `if (a && a)` is rejected at the second `a`: the first test
  removes the absence, and a truth test of a type with no
  absence stays rejected. `tsc` accepts it. 11 rows.
- `const v = a && a.x` and `a || new A()` (a value, not a test)
  keep S011 and S100.
- A read of a field after a write between the test and the
  read is rejected in the two forms.
- A nullable interface stays rejected in the prototype: the
  test of the prototype reads the handle kind, and an interface
  has none there.

A landing section moves the rejection sites
`StatementNonBooleanCondition`, `ConditionalNonBooleanCondition`,
`LogicalNotNonBoolean`, `LogicalNonBooleanOperand`, their rows
in the rejection tables and witnesses (the witness `a-s236`, a
nullable function, changes), `divergence/surface_forms.rs`, and
the `apparent_type_shapes` lists.

## D. Not measured

- The cost of `check`: the prototype build was not optimized,
  so its 6.76 s against 2.80 s for `corpus/accept` is not a
  cost of the change.
- A tuple, a `Set`, a handle of an async function, a generator,
  a `RegExp`, a Worker, `do…while`.
- Two independent values in one test (`a && b`).
- That the fact after the truth test is the same set as the
  fact after the written test: the comparison is of verdicts.
- The corpus with the fixture arguments of the gate.
