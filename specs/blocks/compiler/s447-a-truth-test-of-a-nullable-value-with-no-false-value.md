<!-- §447 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 447. A truth test of a nullable value with no false value

*(Added 2026-12-30.)* Origin: backlog item 69; §416.5 item 2;
the measurement `specs/tracking/m69-truth-test-of-a-nullable-reference.md`.
Owner decision of 2026-12-30: row 1 of the C24 table changes.

Problem, measured at `f2e1bf51`. Row 1 of C24 rejects each
truth test of a value that is not a `boolean`. Its reason is
that a truth test hides which value is false: `0`, `NaN`, `""`,
or `null`. For a class, an array, a `Map`, a `Set`, or a
function, only the absence is false, so the reason does not
hold. `tsc` accepts each row and `node` runs each.

| Program | Result |
|---|---|
| `function f(a: A \| null): i32 { if (a) { return a.x; } return 0; }` | S100 "condition must be boolean" |
| `function f(a?: A): i32 { return a ? a.x : 0; }` | S100 |
| `if (!a \|\| a.x < 1) { return 0; } return a.x;` | S100 "`!` requires a boolean operand" |
| `if (a && a.x > 1)` | S011 |
| `a && a.run();` | S011 |
| `return !!a;` | S100 |

### 447.1 Rules

1. **A type with no false value** is a reference class, an
   instance of a generic class, a value class (in `V | null`),
   an array, a `Map`, a `Set`, a function type, and an `Error`.
   A `string`, a string-literal alias, a numeric type, a
   `boolean`, and a type parameter are not: each has a false
   value, or can have one.
2. **In a truth test, a value of type `R | null` or
   `R | undefined`, where `R` has no false value, is the null
   test of that value**: `x !== null`, or `x !== undefined`.
   The type `R | undefined` is that of an optional parameter of
   a reference type (§416) and of a result such as `Map.get`
   and `find`.
3. **The truth tests** are those of C24 row 1: the condition of
   `if`, `while`, `do…while`, `for`, and `?:`; the operand of
   `!` in each place; an operand of `&&` and of `||` where the
   operator is itself a truth test; and the left operand of
   `&&` and of `||` in a statement place (§300 rule 2).
4. **The facts are those of the written null test**, in each
   branch and after the statement. `if (!a) { return; }`
   leaves `a` present. The right operand of `a && …` reads `a`
   as present; the right operand of `!a || …` too.
5. **No tier, no LIR instruction, and no runtime function
   changes.** The checker builds the form of the written
   test. The cost is that of the written test.
6. **Each other truth test keeps its diagnostic**: a
   `string | null`, an optional `string` or numeric parameter,
   an alias, a type parameter, and a type with no absence
   (`if (a)` for `a: A`). `&&` and `||` used for their value
   (`const v = a && a.x`, `a || b`), and `&&=` and `||=`, do
   not change.
7. **The diagnostic of a nullable type that has a false value
   names the two tests**: for `s: string | null` it shows
   `s !== null` and `s !== null && s !== ""`; for a numeric
   optional parameter, `n !== undefined` and
   `n !== undefined && n !== 0`.
8. No program that `tsc` rejects changes from rejected to
   accepted. The three tiers give the same output. The accept
   entry carries `js-comparable` and equals `node`.

### 447.2 Acceptance

- The six rows of the table run and equal `node`.
- An accept entry (Red at the contract pin) with each test
  place of rule 3 and each type of rule 1, with `| null`, as an
  optional parameter, as a field, and as a `Map.get` and a
  `find` result; the facts of rule 4 with a read in each
  branch. No async function and no generator in the entry.
- Reject entries, if no entry holds the form: `if (s)` for
  `string | null`; `if (n)` for `n?: i32`; `if (t)` for
  `t: T | null`; `const v = a && a.x`. The first two show the
  text of rule 7.
- A matrix test in the checker: the test places by the types,
  with the negative types. For each accepted cell, the same
  program with the written null test has the same verdict; a
  read after a write between the test and the read is rejected
  in the two forms (the firing control of the fact).
- The rejection tables, witnesses, the divergence table, and
  the `apparent_type_shapes` lists follow.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries.
- The cost of `check` over `corpus/accept` against the pin,
  with the two builds optimized (M69 did not measure it).

### 447.3 Not in this section

- `a ||= new A()` (`tsc` accepts; `a ??= new A()` is the
  form).
- `if (a && a)`: the second `a` has no absence, and stays
  rejected. `tsc` accepts.
- The other forms of backlog item 69: `a = undefined`,
  `name?: T | null`, an optional parameter whose type is a type
  parameter, an optional parameter of a lambda.
