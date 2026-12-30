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
   A `string`, a string-literal alias, a numeric type, and a
   `boolean` are not: each has a false value.

   A type parameter has the type of its type argument. The
   body of a generic function or class has two checks. In the
   check with the type parameter not replaced, a truth test of
   `T | null` and of `T | undefined` is the null test, with
   its facts. The check of each instance decides the verdict:
   `if (t)` for `t: T | null` is accepted in `f<A>` and is
   S100 in `f<string>`, and the diagnostic names the type of
   the instance. A body with no instance has the verdict of
   the first check. *(Changed 2026-12-30, two times. The
   first text rejected each type parameter; `T extends A` has
   no false value. The second text named the instance check
   only, and the review measured that the other check built no
   fact: `const p = this.free.pop(); if (p) { return p; }` in
   `Pool<T>` was S100.)*
2. **In a truth test, a value of type `R | null` or
   `R | undefined`, where `R` has no false value, is the null
   test of that value**: `x !== null`, or `x !== undefined`.
   The type `R | undefined` is that of an optional parameter of
   a reference type (§416) and of a result such as `Map.get`
   and `find`.
2a. **A value whose type had the absence before a fact
   removed it is tested as the written test is.** Where the
   checker accepts the written null test of an expression,
   and the type with the absence is in the list of rule 1, the
   truth test is that test:
   `if (!s.a) { s.a = new A(); } if (s.a) { … }`,
   `if (!h) { return 0; } return h ? h.x : 2;`,
   `const z: A | null = new A(); if (z) { … }`, and
   `if (a && a)`. A value whose type never had an absence
   (`a: A`) keeps its diagnostic, as its written test does.
   *(Added 2026-12-30 after the review: the first text
   rejected each of these, and `tsc` accepts each.)*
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
   an alias, and a type with no absence
   (`if (a)` for `a: A`). `&&` and `||` used for their value
   (`const v = a && a.x`, `a || b`), and `&&=` and `||=`, do
   not change.
7. **The diagnostic of a nullable type that has a false value
   names the two tests**: for `s: string | null` it shows
   `s !== null` and `s !== null && s !== ""`; for a numeric
   optional parameter, `n !== undefined` and
   `n !== undefined && n !== 0`.
   For a string-literal alias it names the null test. The
   diagnostic is that of a truth test only: a comparison
   `n > 0` of an optional parameter keeps the diagnostic of a
   read. A statement `n && f();` has the diagnostic of rule 7.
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
  `t: T | null` in `f<string>`; `const v = a && a.x`. The first two show the
  text of rule 7.
- A matrix test in the checker: the test places by the types,
  with the negative types. For each accepted cell, the same
  program with the written null test has the same verdict; a
  read after a write between the test and the read is rejected
  in the two forms (the firing control of the fact).
- The matrix has generic bodies that use the value as `T`
  after the test (`pop`, `find`, `Map.get`, a constraint), and
  the forms of rule 2a, each with its written control.
- The rejection tables, witnesses, the divergence table, and
  the `apparent_type_shapes` lists follow.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries.
- The cost of `check` over `corpus/accept` against the pin,
  with the two builds optimized (M69 did not measure it).

### 447.3 The form in the code

`nullable_truth_test` (`check/expr/entry.rs`) is the one
decision. It restores the storage type of the operand on a
copy, as the written null comparison does (rule 2a). If that
type is `R | null` or `R | undefined` with `R` in the list of
rule 1, or a type parameter not replaced, it returns the HIR
of the null test; if not, it returns the operand with no
change. The statement conditions, the conditional, `!`, and
the operands of `&&` and `||` call it. Two sets of positions
in the record of the checker name the operands that are in a
truth test, for the diagnostics of rule 7; the permit of §441
does not change.

### 447.4 Open

1. A `@Descriptor` member with a default in a statement
   `d.on && f();` stays S100 (§441 rule 2 does not name the
   place); `if (d.on) { f(); }` is accepted. `tsc` accepts
   each.
2. `for (a && a.run(); i < 1; i++) {}` is S100 and S011; the
   written test is accepted, and so is the same operand in the
   update clause. The initializer is not a statement place.
   Contrived.
3. `const p = a === null; if (p) { return a ? a.x : 24; }` is
   accepted, and `tsc` gives TS2339 on `never`. The branch
   cannot run. The written test has the same result at the
   pin (backlog item 55). Contrived.
4. `a ||= new A()` and `a &&= …` stay rejected; `tsc` accepts.
5. `xs.at(-1)` for `A[]`, and `pop()` for an array of a value
   class, have a result type with no absence, so the truth
   test and the written test are each rejected. `tsc` accepts.
   At the pin too.
6. `if (h.g) { h.g.x }` for a getter is S011 (backlog item 61).
7. The allowlist of `apparent_type_shapes` has one new group,
   for the test of a type parameter before its constraint
   gives the apparent type.
8. The two sets of positions of rule 7 have a position as
   their key. 420 programs of the review found no wrong mark.
9. No review read rounds 3 and 4. Not run by a review: a
   handle of a host header, a Worker, the interpreter as a
   separate run.

### 447.5 Phase Review

Four jobs of the coding agent and two reviews.

- Round 1. The six rows of the table run. 155 of 1,772
  earlier programs change verdict, none of them rejected by
  `tsc`. The coding agent reported that rule 1 could not
  reject a type parameter: an instance body has none.
- Review 1 (round 1): CRITICAL 0, MAJOR 1, MINOR 6. MAJOR: the
  check of a generic body with its type parameter not replaced
  built no null test, so `if (p) { return p; }` for
  `p: T | undefined` was S100; 15 of 19 pairs differed from
  the written test. About 520 programs; no wrong value, and no
  program accepted that `tsc` rejects.
- Round 2: rule 1 for the two checks of a generic body; rule
  2a. 51 of 5,416 programs change verdict against round 1,
  each from rejected to accepted.
- Review 2 (round 2): CRITICAL 0, MAJOR 0, MINOR 8. 97 shapes
  of rule 2a in the two forms: the verdict and the output of
  each pair are equal, and each accepted output equals `node`
  and the ship tier. 147 generic programs: each instance with
  a `string` or an alias is rejected at the instance. A value
  whose type never had an absence stays rejected. One finding
  was a verdict of §441 that round 2 changed with no contract
  text (item 1 above), with a row deleted from the controls of
  §441.
- Round 3: the verdict and the controls of §441 are those of
  the pin; the operand keeps its type where no null test is
  built; the alternatives of an alias declare the alias, and
  the five alternatives that the checker selects by type are
  in the total check of the alternatives; a value use keeps
  its diagnostic. 6 of 7,478 programs change verdict against
  round 2, each a descriptor member in a statement `&&`.
- Round 4: the reject entry `r736` has a program with S100 as
  its first diagnostic. The handoff said one S100; the
  program has two.
- Cost of `check` over `corpus/accept`, one process for each
  file, the median of three: 2.764 s at the pin, 2.765 s
  after round 2. Not measured after round 3.
- The explanation of each C24 row 1 diagnostic has a new
  text, so the text of `r444` changes.

Gate: `gate full 4a641f91b5f3537786ace9251f177d7015146c13 dirty:26 debug 4908/0/10 release 4885/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
The Linux and Windows gates did not run.

### 447.6 Not in this section

- The other forms of backlog item 69: `a = undefined`,
  `name?: T | null`, an optional parameter whose type is a type
  parameter, an optional parameter of a lambda.
