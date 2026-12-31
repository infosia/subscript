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
3a. **A template span and an operand of a string `+` are uses
   of §395 rule 1**, in an `if` and in each position of this
   section. `tsc` accepts a `never` value in a span. For `+`,
   `tsc` gives `string` only if the other operand is a string:
   `never + never` is `number` for `tsc`. So the read is
   accepted as an operand of `+` only if the other operand
   has a string type (`string` or a string-literal alias) and
   is not a value that `tsc` types as `never` (a read of such
   a place, or an expression of §402 rule 1). With two such
   operands, each read is S011. The right side of `t += r` is
   an operand of this rule if the target `t` has a string type
   and is not such a place. The ordinary check of the use runs
   with the type of the place.
   Measured at the pin: `this.err = null; this.work();
   if (this.err !== null) { print(`e: ${this.err}`); }` for a
   field `err: string | null` is S011, `tsc` accepts it, and
   `node` prints the value. Without this rule, rule 1 gives
   the same S011 to
   `if (this.err !== null && v) { print(`e: ${this.err}`); }`,
   which the pin accepts.
3b. **Each other use of §395 rule 2 follows rule 1**: it is
   S011 after `T && E` as it is in the `if` form at the pin.
   `tsc` accepts some of them (§452.3 item 1).
4. **Both spellings.** The rule holds for the `null` and the
   `undefined` spelling, and the text names the spelling of the
   place (§450 rule 11).
5. **No other verdict changes**, apart from rules 3a, 6a,
   and 6d. A place with no null fact has the verdict of the
   pin in each form. The three controls above stay accepted.
6. **The form.** One function gives a test its facts, for each
   position. The first operand of a logical expression has no
   path of its own. No tier, LIR, or runtime change.
6a. **The record of a value that `tsc` types as `never`
   (§402 rule 1) names one expression.** Its key is the
   extent of the expression (its start and its end), not its
   start. At the pin the key is the start, so an expression
   that starts with such a read is taken for the read:
   `if (a !== null) { if (a === "f" || a === "g") { … } }`,
   `const l = a === "f" ? "x" : "y";`, and
   `const l: string = a + "x";` for a local `a` are S011;
   `tsc` accepts each, and `if (ns.length > 3 || a === "f")`
   checks. Rule 1 then gives the same S011 to
   `if (a !== null && (a === "f" || a === "g"))`, which the
   pin accepts. With the extent as the key, each of these
   forms checks, in an `if` and in each position of this
   section. No two expressions share a record.
6b. **The state of the left operand of `+` is read before the
   right operand is checked.** A call in the right operand
   ends the narrowing of a field and of a global, so
   `this.fa + id(this.fb)` for two such places is accepted at
   the tree of round 6, and `tsc` gives TS2345. Each read is
   S011 (rule 3a).
6c. **An operand with the error type starts no S011.**
   `print("x" + 3 + a);` gives its S100 only.
6d. **An absence comparison is an equality of §395 rule 1.**
   `if (a !== undefined) { if (a === undefined) { … } }` for
   a place with the `undefined` fact, and `a == undefined` for
   a place with the null fact, are S011 at the pin; `tsc`
   accepts each. The comparison with the `undefined` token
   gives its operand the permit that each other equality
   gives.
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
- From a run of the matrix as programs: each newly rejected
  program that `tsc` accepts is a use of rule 3b or a form of
  §452.3 item 0, and the `if` twin of each is S011 at the pin.
  With a member read or a use of rule 3 or rule 3a, none that
  `tsc` accepts is newly rejected.
- The twin test has the read axis of rule 3a (a template span,
  a string `+`) and of rule 3b (an inferred copy), and the
  `else` branch of `if (T || E)` of rule 2. A unit test of
  rule 3a with a control: the `if` form with a template span
  checks, and the same form with a member read is S011.
- A unit test of rule 6a, each row with a stated verdict (not
  a twin): for a local, a parameter, and a global with the
  facts of §378 rule 8, in an `if` and after `T && E`: an
  equality that starts `||`, `&&`, and `?:`; `a + "x"` as an
  annotated initializer, as an argument of a generic
  function, and as the left operand of a second `+`; a second
  test `a !== null && …`. Each checks. Controls: `a.length`
  in the same places is S011, and a `?:` of two such reads
  (§402 rule 1) keeps its verdict of the pin. A unit test of
  rule 6b and of rule 6c.
- A unit test of the `+` condition of rule 3a, each row with
  the code: `a + b` and `a + a` for two places that `tsc`
  types as `never` are S011 (as a `print` argument, an
  initializer with the annotation `string`, a `return`, and
  an operand of `===`); `a + " " + b`, `"x" + a`, `a + "x"`,
  `a + m` for a string-literal alias `m`, and `t += a` for a
  `string` local `t` check. A reject entry for `a + b`, with
  what `tsc` does.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries. If an entry
  changes its verdict, the report lists it with what `tsc`
  does; the round does not change the entry.
- The items of rule 7, each with a run or a test.
- `tools/gate.sh full`: exit 0.

### 452.3 Open

0. `a + b + "!"` and `"x" + (a + b)` with two places that
   `tsc` types as `never` are S011 (rule 3a); `tsc` accepts
   each, as an outer string takes the number. `a + " " + b`
   and a template with two spans check. `a + a`, `a + b`, and
   `a + 1` are S011 also where `tsc` accepts the number: an
   inferred initializer, a template span, and the right side
   of `out += …`. The pin accepts these three after `T && E`.
   The same holds for `id(a + a)` and for an operand
   `(c ? a : b)`, `(a ?? "x")`, or `id(b)` beside such a
   place. `a + (t = a)` for a `string` local `t` is accepted;
   `tsc` gives TS2345. Contrived.

1. Uses of §395 rule 2 that `tsc` accepts and that are S011,
   in an `if` at the pin and after `T && E` since this
   section: an inferred copy (`const s = hit; print(s);`), a
   `switch` subject, an element of an array literal, a call of
   a generic function, `c ? a : null`, a spread `[...a]`, a
   destructuring `const { x } = a;`, and a truth test `!a`.
   The list is not complete (rule 3b). The S011 text names
   the correction. Realistic for a nullable `string`.
2. Accepted where `tsc` gives TS2339, at the pin too: a
   member of a generic method call (`U.sid(a).x` for
   `static sid<T>(v: T): T`), a member of an assignment
   `(k = a).x`, and `j = k = a; if (j !== null) { j.x }`.
   §402 rule 1 names a generic function only. Contrived.
3. `PartialEq` and `Debug` of `hir::Expr` name their fields by
   hand, so a later field is left out with no report. One
   `unwrap()` of the left facts is in the `B::Addition` block
   of `compiler/src/check/expr/operator.rs`; it cannot fail
   today. The rule 6d test has `!==` only.

### 452.4 Sections this one amends

- §395 rule 1: a template span, an operand of a string `+`,
  and an absence comparison with the `undefined` token are
  uses (rules 3a and 6d).
- §402.4 and §402.5 item 1: the key of a record is the extent
  of the expression (rule 6a); the item closes.
- §451.3 item 1 and items 5 to 8 close.

### 452.5 Phase Review

*(Added 2026-12-31.)* Seven rounds and four reviews, each
review by a fresh reviewer on the tree against `a731f0e7`.

- Round 1: the cause. `check_logical_right` ended a null fact
  where the other direction of the test named the same place.
  Two lines of `compiler/src/check/expr/operator.rs` changed.
  Rounds 2 and 4 changed the twin test only (cost).
- Review 1, on the tree of round 2: CRITICAL 0, MAJOR 1.
  About 3,550 programs; no output differs from `node`; no
  regression in 262 programs with no logical operator. The
  MAJOR: rule 1 gave the S011 of the `if` form to uses that
  `tsc` accepts, and the pin accepted them after `T && E`
  (`if (this.err !== null && v) { print(`e: ${this.err}`); }`).
  The first matrix of the section had member reads only.
  Rules 3a and 3b followed.
- Review 2, on the tree of round 4: MAJOR 2. Rule 3a said that
  the result of `+` is `string` for each read; `tsc` types
  `never + never` as `number`, so `print(a + b)` was accepted
  (TS2345). `out += this.err` stayed S011. The `+` condition
  and the `+=` rule of rule 3a followed.
- Review 3, on the tree of round 6: MAJOR 1. The record of a
  `never` value had the start position as its key (§402.5
  item 1, open since §402). Rule 6a followed, with rules 6b
  and 6c.
- Review 4, on the tree of round 7: CRITICAL 0, MAJOR 0, MINOR
  6 (§452.3 items 1 to 3; rule 6d and §452.4 state what the
  review found not stated). About 1,390 program files and
  9,600 functions in packs. Round 6 against round 7 with the
  new key: no accept verdict differs in 992 programs and 5,250
  functions; 440 cells lose a wrong second diagnostic. Rule
  6a: 2,390 functions, none newly rejected that `tsc` accepts.
  Rule 6d: 50 of 1,120 comparisons go from S011 to accepted;
  `tsc` accepts each, and the output equals `node`. 491
  functions with no null fact: the diagnostics of the pin, of
  round 6, and of round 7 are equal in full text.
- The matrix of the coding agent as programs with `tsc`, round
  7: 1,120 programs, none accepted that `tsc` rejects. Round
  5, for `+` and `+=`: 215 programs, none accepted that `tsc`
  rejects.
- `check` and `run` of 1,412 files of `corpus/` and
  `examples/` against the pin (coding-agent report): `a638` is
  accepted, `r744` to `r751` are rejected, and no other
  verdict, output, or code differs. Each new reject entry is
  accepted at the pin; `tsc` gives TS2339 for `r744` to `r750`
  and TS2345 for `r751`. `a638` is S011 at the pin; dev, ship,
  and `node` give its golden.
- Mutation: with the two lines of round 1 in the form of the
  pin, the twin test fails at its first cell.
- Cost. The twin test alone in a debug build: 12.2 s to 13.6 s
  after round 1 (4,320 cells, one module for each cell and for
  each twin); 2.62 s to 2.63 s at the end (2,340 cells, 798
  checker calls: several cells are functions of one module,
  and each different twin is checked one time). `check` over
  `corpus/accept`, one process for each file, medians of five:
  4.571 s at the pin and 4.584 s after round 7.
- Not run by a review: the ship tier, the interpreter as a
  separate run, a Worker, a generator, a function of a host
  header.
- Gate, on the tree of round 7, with no other process:
  `gate full a731f0e7e35a27fe19959d849b27985047df275d dirty:97 debug 4943/0/10 release 4920/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.
