<!-- §452 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 452. A test in a logical operand keeps the null fact

*(Added 2026-12-31.)* Origin: backlog item 112; §451.3 item 1.

Problem, measured at `c45009d2` with the release CLI and `tsc`.
The prelude is `class A { x: i32 = 7; }`, `xs: A[]`, and
`W`: `let a: A | null = null;
xs.forEach((v: A): void => { a = v; });`.

| Statements after `W` | Here | `tsc` |
|---|---|---|
| `if (a !== null) { a.x }` | S011 | TS2339 |
| `a !== null ? a.x : 0` | S011 | TS2339 |
| `if (xs.length > 0 && a !== null && a.x > 0)` | S011 | TS2339 |
| `if (a !== null && a.x > 0)` | accepts | TS2339 |
| `if (a !== null && xs.length > 0) { a.x }` | accepts | TS2339 |
| `const ok = a !== null && a.x > 0;` | accepts | TS2339 |
| `if (a === null \|\| a.x === 0)` | accepts | TS2339 |
| `if (a && a.x > 0)`, `if (!a \|\| a.x === 0)` | accepts | TS2339 |
| `if (a != null && a.x > 0)` | accepts | TS2339 |
| `if ((a !== null) && a.x > 0)` | accepts | TS2339 |
| `while (a !== null && a.x > 0 && i < 1)` | accepts | TS2339 |

The accepted rows are also accepted with no callback, for a
field path after a call (`h.a = null; fill(h);`), for a null
fact from a test (§403), and for the `undefined` spelling
(`let a: A | undefined = undefined;`, §451). Each run is
correct: the test reads the real value.

1. **§378 rule 8 rejects a read of a place that has the null
   fact and the non-null fact.** A test in an `if`, in a `?:`,
   and in the second operand of `&&` gives that state.
2. **A test that is the first operand of `&&` or `||` does
   not.** The read in the next operand, and in the branch of
   the statement, is accepted. `tsc` types the place as `never`
   there, so the program breaks design invariant 5.

Controls, each accepted here and by `tsc`: the loop
`let best: A | null = null; for (const x of xs) {
if (best === null || x.x > best.x) { best = x; } }
if (best !== null && best.x > 0) { … }`; the initializer
`null as A | null`; and `let a: A | undefined;` with no
initializer.

### 452.1 Rules

1. **A test in an operand of `&&` or `||` gives the state of
   the same test in an `if`.** For each test form `T` of a
   place (§219, §403, §447) and each read `R`:
   `T && R` has the verdict of `if (T) { R }`, and `T || R`
   has the verdict of `if (!T) { R }`. This holds for each
   position of the operand (first or later), with parentheses,
   and for a statement, a condition of `if`, `while`, `for`,
   and `do…while`, an initializer, an argument, and a `return`.
2. **The branch of a statement keeps the state.** After
   `if (T && E) { R }`, the read `R` has the verdict of
   `if (T) { if (E) { R } }`. After `if (T || E) { … } else
   { R }`, it has the verdict of `if (!T) { if (!E) { R } }`.
3. **The uses of §395 rule 1 stay accepted** in these
   positions, as in an `if`.
4. **Both spellings.** The rule holds for the `null` and the
   `undefined` spelling, and the text names the spelling of the
   place (§450 rule 11).
5. **No other verdict changes.** A place with no null fact
   has the verdict of the pin in each form. The three controls
   above stay accepted.
6. **The form.** One function gives a test its facts, for each
   position. The first operand of a logical expression has no
   path of its own. No tier, LIR, or runtime change.
7. The open items 5 to 8 of §451.3 close in this section: the
   three texts, the spaces in the tutorial, the two `unwrap()`
   calls, the second cost statement, and a test of a `using`
   local of a `T | undefined` type.

### 452.2 Acceptance

- Each accepted row of the table is S011, with the text of
  §378 rule 8 (§403 rule 3a) and the line of the source of the
  fact. The three controls check and run.
- Reject entries, Red at the contract pin (accepted there),
  each with what `tsc` does from a run: the `&&` row with a
  callback; the `||` row; the truth-test row; the row with the
  read in the branch; a field path after a call; a null fact
  from a test; the `undefined` spelling.
- A twin test. The axes: the test form (`!== null`,
  `=== null`, `!= null`, `== null`, the truth test, `!`, each
  with the direction that makes the read reachable); the
  logical form (`T && R`, `T || R`, `E && T && R`, a
  parenthesized test, the read in the branch of the
  statement); the position (a condition of `if`, `while`,
  `for`, `do…while`; an initializer; an argument; a `return`;
  a statement); the source of the null fact (a store of the
  literal, a store and a callback write, a test of §403, a
  field path with a call, none); the read (a member read, a
  use of §395 rule 1); and the spelling. For each cell the
  verdict and the code equal those of the `if` form of rule 1
  or rule 2. For each source the test asserts that the prelude
  with no action checks, and asserts the count of rejected
  cells. It has a control: a pair with different verdicts
  fails the comparison. The test states its count and its
  cost.
- `tsc` rejects each program that this section newly rejects,
  from a run of the matrix as programs: none that `tsc`
  accepts is newly rejected.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries. If an entry
  changes its verdict, the report lists it with what `tsc`
  does; the round does not change the entry.
- The items of rule 7, each with a run or a test.
- `tools/gate.sh full`: exit 0.
