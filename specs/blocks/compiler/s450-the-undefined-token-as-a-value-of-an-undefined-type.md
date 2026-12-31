<!-- §450 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 450. The `undefined` token as a value of a `T | undefined` type

*(Added 2026-12-31.)* Origin: backlog item 69; §416.5 item 3.

Problem, measured at `df33b004` with the release CLI, `tsc`, and
`node`. `gu` gives an `A | undefined`, `gn` gives an `A | null`,
and `mk` gives an `A`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `function f(a?: A) { … a = undefined; … }` | S012 | accepts | runs |
| `let a = gu(); a = mk(); a = undefined;` | S012 | accepts | runs |
| `while (cur !== undefined) { n += cur.x; cur = undefined; }` | S012 | accepts | runs |
| `const a = k > 0 ? undefined : gu();` | S012 | accepts | runs |
| `const a = gu() ?? undefined;` | S012 | accepts | runs |
| `let a = gn(); a = mk(); a = null;` | runs | accepts | same output |
| `const a = k > 0 ? null : gn();` | runs | accepts | same output |
| `const a = gn() ?? null;` | runs | accepts | same output |

1. **A `T | undefined` type has places since §195 rule 6 and
   §416**: a local with an inferred type, and an optional
   parameter of a reference type. A program can write a value to
   such a place and cannot write the absence.
2. **The representation exists.** `T | undefined` is the nullable
   pointer of `T | null` (§195.1 rule 1). The `null` token has
   each position of the table for a `T | null` type.
3. **§195.2 rule 2 gave the token three positions** when a
   `T | undefined` type was a function result only. That reason
   does not hold for a local and for a parameter.

The **`null` twin** of a program is the program with each
`undefined` token as `null`, each `T | undefined` type as
`T | null`, and each optional parameter `name?: T` as
`name: T | null`.

### 450.1 Rules

1. **The `undefined` token is a value in three more positions:**
   the right side of `=`, an operand of `?:`, and the right
   operand of `??`. The operator is the consumer of the token.
2. **The other type gives the token its type.** The other type
   is the type of the assigned place, of the other operand of
   `?:`, or of the left operand of `??`. An assigned place and a
   left operand of `??` have the type `T | undefined`. The other
   operand of `?:` has the type `T | undefined`, or a type `T`
   with a nullable form: `k > 0 ? undefined : mk()` and
   `k === 1 ? "one" : undefined` have the types `A | undefined`
   and `string | undefined`. The checker checks the other
   operand of `?:` first, in each order and for each form of the
   operand (a literal also).
2a. **A type that names a type parameter follows rule 2**:
   `xs ?? undefined` for `xs?: T[]`, and
   `c ? undefined : m.get(k)` for a `Map<string, V>`, with and
   without a constraint of `V`. The type names `V`, not the
   constraint.
3. **The assigned place is a local or a parameter of §416 rule
   1**, written directly or through a capture. No other place
   has a `T | undefined` type (§195.1 rule 5).
4. **`a = undefined` gives the absent fact of `a = null`.** After
   it, a read of `a.x` is S011, and `a === undefined` reads the
   place.
5. **The result of the consumer has the type `T | undefined`,
   and no expression has the type of the absence only.** The
   expression `a = undefined` has the type of the place.
   `this.cur = a = undefined` for a field `A | null` is S012,
   the conversion of §195.1 rule 2; `tsc` gives TS2322.
   `c ? undefined : undefined` has the contextual type if that
   is a `T | undefined`, and is S100 with no such type. An
   initializer that is such an assignment only
   (`const r = (a = undefined);`, `let a = b = undefined;`) is
   S100, as the `null` twin is: `tsc` gives the local the type
   `undefined`.
5a. **A `?:` in a statement place needs no common type** (§300
   rule 1). `c ? foo() : undefined;` runs for a `void` `foo`, as
   the `null` twin runs.
6. **The two spellings stay apart.** `undefined` at an assigned
   place of type `T | null` or of type `T` is S100, a type
   mismatch that names the two types; `tsc` gives TS2322. A `?:`
   or a `??` that joins the token with a `T | null` value or
   with the `null` token is S011, with the text of `r436`. A
   `?:` whose other operand has no nullable form is S100, with
   one text for the two orders: the branches have no common
   type, `undefined` and the other type. The site of that S100
   is the site of the twin, so the diagnostic has the block of a
   form that `tsc` accepts. A `??` with such a left operand has
   a text that names `??`, not a conditional. If the other type
   is the error type, the token adds no diagnostic.
7. **Each other position keeps S012**: an initializer with no
   other operand (`let a = undefined;`), an argument at a
   required parameter (§412), an array element, an operand of an
   arithmetic operator, and each annotation of §195.1 rule 5. An
   optional parameter of a value type (§406) keeps
   `OptionalParameterUndefinedStore`: its presence is a part of
   the call.
8. **The S012 text of the token names the new positions.** The
   text ends with "as an argument at an optional parameter
   position, and as a value of a `T | undefined` type".
9. **No tier changes.** The HIR has the `null` literal (§195.7
   rule 2), and each type in the HIR is a type that the HIR of
   a `T | null` program has. The three tiers give the output of
   `node`. A program that `check` accepts builds:
   `(s = undefined) === t` for two `string | undefined` values
   runs.
10. **The form.** A type carries the spelling. Each consumer of
   rule 1 builds its result from the other type; the checker has
   no record of token positions, and no text is made by a
   replacement of `null` in a complete message. A diagnostic
   names a type by the type, so a `T | undefined` type has the
   `undefined` spelling in each text.
11. **A text for a `T | undefined` value names `undefined`.** The
   texts of the absent fact after `a = undefined` name the
   `undefined` spelling and no `null as T | null` store. The
   S011 text of a read is "may be undefined here" for such a
   type. The spelling comes from the declared type of the place,
   in the innermost scope that owns the name, so a text after a
   narrowing has it too.

### 450.2 Acceptance

- The five S012 rows of the table run and equal `node`.
- An accept entry, Red at the contract pin, `js-comparable`:
  `a = undefined` for an optional parameter of a class, of an
  array, and of a function type; for a local from a function
  result and from `Map.get`; for a `string | undefined` local;
  through a capture; in a loop that ends with the assignment;
  a chain; the `?:` forms with the token first and second, with
  a `T | undefined` operand, with an `A` operand, and with a
  string literal, in a local, a `return`, and an argument; `??`
  with the token; and a form of rule 2a.
- Reject entries, each with what `tsc` does from a run:
  `a = undefined` for an `A | null` local (rule 6, S100); a read
  of `a.x` after `a = undefined` (rule 4, S011);
  `k > 0 ? undefined : gn()` (rule 6, S011);
  `this.cur = a = undefined` for a field `A | null` (rule 5,
  S012). `r13`, `r117`,
  `r422` to `r438`, and `r641` keep their codes.
- A twin test. The axes: the consumer of rule 1 with the token
  first and second; the form of the other operand (an
  identifier, a call, `new`, a string literal, a template, a
  numeric literal, an array literal, a parenthesized form, a
  nested `?:`, an assignment); the type of the other operand
  (class, array, `Map`, function type, `string`, a generic
  instance, `T[]`, a type parameter with and without a
  constraint, `i32`, a `T | null` value); and the place that
  takes the result (an inferred local, a `T | undefined` local,
  a `T | null` local, a `T` local, a `return` of each of the
  three, an argument at an optional parameter, at a `T | null`
  parameter, and at a required parameter, and a field
  `T | null`). For each cell the verdict equals the verdict of
  the `null` twin, apart from the cells that rule 5 or rule 6
  rejects; the test asserts the code of each such cell and
  names its rule. No cell with a `T | null` or `T` place is
  accepted. For each value of the type axis, the test asserts
  that the prelude with no action checks, and asserts the count
  of accepted cells. It has a control: a pair with different
  verdicts fails the comparison. It has no two cells with one
  program. The test states its count and its cost.
- A `Map.get` place has no twin; the test asserts its verdict.
- A test of rule 7 with each diagnostic compared against the
  text in the test: `let a = undefined;`, `n = undefined` for
  `n?: i32`, an array element, and an argument at a required
  parameter.
- A unit test of rule 4 with a control: the read after
  `a = mk()` is accepted, and the read after `a = undefined` is
  S011.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries.
- The rejection tables, the witnesses, the rejection examples,
  the language reference, and the divergence table follow.
  §195.2 rule 2, §416 rule 7, and C7 cite this section.
- `tools/gate.sh full`: exit 0.

### 450.3 Open

1. `gu() ?? undefined ?? gv()` is accepted, and `tsc` gives
   TS2871. The `null` twin has the same result at the pin.
   Contrived.
2. A parameter default that writes an earlier parameter loses
   the write (`n: i32 = (a = undefined) === undefined ? 1 : 2`).
   The `null` twin has the same result at the pin (backlog item
   53). Contrived.
3. These are rejected, and `tsc` accepts each. Contrived:
   `(a = undefined) === null`; a chain across two reference
   types (`s = a = undefined` for a `string` and an `A`);
   `c ? undefined : 1`; `c ? undefined : undefined` with no
   contextual type; `const r = (a = undefined);`.
4. `a = b = undefined; if (a !== undefined) { a.x }` is
   accepted, and `tsc` gives TS2339 for the read: it gives `a`
   the type `never` there. The `null` twin has the same result
   at the pin. Contrived.
5. The note of a loop under a `T | undefined` read says "test
   the value for null again". The text is older than this
   section.
6. An initializer whose leaves are all the absence, through a
   `?:`, is accepted: `let r = c ? (a = undefined) : (b = undefined);`.
   `tsc` gives the local the type `undefined` and rejects a later
   `r = mk()` (TS2322). The `null` twin is S100 at the pin. The
   walk of rule 5 follows an assignment and not a `?:`. The
   output equals `node`. Contrived.
7. `o ?? w ?? undefined` for a non-nullable `w` is S011 with the
   text "`T | null | undefined` has no representation", and the
   program has no `null`. `tsc` accepts it, and the twin runs.
   Contrived.
8. Two texts name a correction that is S012 for a `T | undefined`
   place: the text of the copy `let q = a; q = mk();` after
   `a = undefined` names an annotation of the local, and the
   text of the absent fact names an annotated local and a field
   store. `tsc` rejects each program. `let q = a ?? null;`
   checks.
9. `docs/tutorial-typescript.md` has two sentences from before
   this section: "`undefined` has one narrow use, a function
   result", and the S012 row of its table. Other lines of the
   file state the rule of this section. Realistic.
10. The header of `compiler/src/check/undefined_value_tests.rs`
   states the counts and no cost. The cost is in §450.5.
11. `a ??= undefined` is S012 (rule 7), and the text names the
   form of the program. `tsc` accepts it. Contrived.

### 450.4 Not in this section

- `n = undefined` for an optional parameter of a value type.
- A written `T | undefined` annotation of a local, a field, a
  parameter, an array element, or a lambda result.
- `void 0`.

### 450.5 Phase Review

Four jobs of the coding agent and four reviews. Each review ran
programs on the pin, the new binary, `tsc`, and `node`.

- Round 1: each consumer gave the token a type from the apparent
  type of the other operand, and a pass changed literal types
  afterwards by a list of shapes. 294 cells (6 positions, 7
  places, 7 types): 252 accepted, each equal to `node`.
- Review 1: CRITICAL 0, MAJOR 2, MINOR 9. MAJOR: a type with a
  type parameter was rejected in `??` and in `?:`; a `?:` with a
  non-nullable other operand was S100
  (`return k > 0 ? undefined : mk();`), and its `null` twin ran.
  The contract of that round required a `T | undefined` other
  type; the twin does not.
- Round 2: the token was the `null` literal, and a set of token
  positions held the spelling. The contract of that round
  required this form, to keep the HIR equal to the twin.
- Review 2: CRITICAL 0, MAJOR 2, MINOR 9. MAJOR: an expression
  of the absence only had no spelling, so
  `let a = gn(); let b = gu(); a = b = undefined;` ran, printed
  `true` for `a === null` where `node` prints `false`, and `tsc`
  gives TS2322 (192 of 7,000 matrix programs);
  `k === 1 ? "one" : undefined` was S012 and the other order
  ran. No regression in 10,320 programs with no token.
- Round 3: rules 5 and 10 as they are now. 2,640 generated
  cells: no accepted cell that `tsc` rejects, none that differs
  from `node`.
- Review 3: CRITICAL 0, MAJOR 3, MINOR 10. In 18,696 programs no
  `T | null` place and no `T` place took a result of the token.
  No regression in 22,908 programs with no token, with the
  complete text compared. MAJOR: a text of the absent fact named
  `null` and a store that is S012; `c ? 1 : undefined` had the
  site of a form that `tsc` rejects; 1,144 of the 2,640 test
  cells failed in their prelude. MINOR that round 4 closed:
  `(s = undefined) === t` for strings passed `check` and stopped
  in the LIR construction; `c ? foo() : undefined;` was S100.
- Round 4: rules 5a, 6, 9, and 11 as they are now. The twin test
  has 252 place cells and 1,508 operand cells with no duplicate
  program; each type prelude checks, and the count of accepted
  cells of each type is a constant of the test. The same cells
  as programs: none accepted that `tsc` rejects, none that
  differs from `node`.
- Review 4: CRITICAL 0, MAJOR 0, MINOR 6 (§450.3 items 6 to 11).
  7,669 programs in the forms that round 4 changed: 4,110
  accepted, 30 of them rejected by `tsc` (item 6) and 28 more
  that are item 4; none differs from `node`; 2,336 ran in the
  ship tier and equal `run`. 6,313 programs with no token:
  verdict, output, and complete diagnostics equal the pin.
- `check` of 1,546 files of `corpus/` and `examples/` against
  the pin: `a636` is accepted, and 13 reject entries have
  another text with the same code. `a636` is Red at the pin with
  S012; dev, ship, and `node` give its golden. `r737` to `r740`
  have S012 at the pin and S100, S011, S011, S012 now.
- Cost. The twin test alone in a debug build, three runs: 1.04 s
  for the place cells, 6.7 s for the operand cells. The unit
  tests of the compiler in the gate: 7.80 s (7.33 s before the
  operand cells). `check` over `corpus/accept`, one process for
  each file: the medians of five runs are 3.70 s at the pin and
  3.71 s after round 3, with other load on the host.
- A gate on the tree of round 3 had exit 1: three release tests
  did not find `target/release/libsubscript_runtime.a` at link
  time. A review ran the ship tier at that time, and a ship run
  of the review had the same failure once. The gate below ran
  with no other process.
- Not run by a review: the interpreter as a separate run, more
  than one module, a Worker, a function of a host header.
- Gate, on the tree of round 4:
  `gate full bdc408459a5ef801a4f2819f026f6055fc4bdff6 dirty:40 debug 4931/0/10 release 4908/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.
