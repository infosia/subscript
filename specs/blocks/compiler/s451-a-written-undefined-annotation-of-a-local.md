<!-- §451 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 451. A written `T | undefined` annotation of a local

*(Added 2026-12-31.)* Origin: backlog item 111; §450.3 items 8
and 9. Owner decision of 2026-12-31: §195.1 rule 5 changes for
a local.

Problem, measured at `bf08ccfc` with the release CLI, `tsc`, and
`node`. `gu` and `gv` give an `A | undefined`, `gn` gives an
`A | null`, and `mk` gives an `A`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `let a: A \| undefined = gv();` | S012 | accepts | runs |
| `const a: A \| undefined = m.get("k");` | S012 | accepts | runs |
| `let a: A \| undefined = undefined; a = mk();` | S012 | accepts | runs |
| `let a: A \| undefined; a = mk();` | S012 | accepts | runs |
| `let a: A \| undefined; print(a === undefined)` | S012 | accepts | `true` |
| `let s: string \| undefined = gs(); s = undefined;` | S012 | accepts | runs |
| `let a: A \| undefined = gn();` | S012 | TS2322 | |
| `let n: i32 \| undefined = undefined;` | S012 | accepts | runs |

An inferred local has the type already: `let a = gu();` checks,
takes `a = mk()` and `a = undefined` (§450), narrows, and is
captured. The written form of that type is rejected. The reason
of §195.1 rule 5 for a local was that the token had no value
position; §450 removed it.

The `null` twin of a form is the form with `null` in the place
of each `undefined`. Each twin of the first four rows and of
the sixth row runs at the pin. The twin of the fifth row is
S100 (a read before an assignment), as `tsc` gives TS2454 for
it.

### 451.1 Rules

1. **The position.** A `T | undefined` annotation is legal as
   the declared type of a `let`, `const`, or `using` local. A
   local is a
   declaration inside a function, a method, a lambda, or a
   block, and the declaration of a `for` statement. A block at
   module level is a block. A module variable is not a local
   (§195.1 rule 6).
2. **The set of `T`** is the set of §195.1 rule 4. A type
   parameter is in it, as in a result. A `T` outside the set
   gives the S011 of that rule: `let n: i32 | undefined` is
   S011.
3. **The type** is the type that an inferred local of a
   `T | undefined` value has. Each rule for that local
   applies: the assignment of §195.1 rule 7 and of §450, the
   facts of §450 rule 4, the tests of §447, and the capture
   rules.
4. **The initializer** converts as a returned value converts to
   a `T | undefined` result (§195.2): a `T` and a
   `T | undefined` are accepted. The `undefined` token is a
   value in this position; the declared type gives it its type
   (§450 rule 2). A `null` literal and a `T | null` value give
   the S012 of §195.8.
5. **No initializer.** A `let` local of this type with no
   initializer has the absence as its first value, as
   JavaScript gives it. Its HIR is the HIR of the declaration
   with the initializer `undefined`. A read before an
   assignment is legal. This differs from the `null` twin, as
   `tsc` differs. The local has no fact: its type at a read is
   the declared type, as `tsc` has it. So
   `let a: A | undefined; xs.forEach((v: A): void => { a = v; });
   if (a !== undefined) { a.x }` checks; `tsc` accepts it, and
   `node` runs it.
6. **The fact after the declaration** is the fact of the
   `null` twin: after `let a: A | undefined = mk();`, a read of
   `a.x` is legal. After an initializer that is the token, the
   local has the absent fact, as `tsc` narrows it. After no
   initializer, rule 5 applies.
7. **Each other position stays rejected** (S012, §195.1 rule
   5): a parameter, a field, a module variable, a type
   argument, a type alias, a function type, an arrow result,
   an `async` result, and a generator result.
   `T | null | undefined` stays S011. `let a: undefined` stays
   S012.
   *(Amended by §455: a field, a required parameter, and a
   module variable are legal.)*
8. **The text.** The S012 text of the position names the local:
   "`T | undefined` is legal only as the result type of a
   function declaration or a class method, and as the type of
   a local". Each text that lists the positions of the type or
   of the token names the local and its initializer. The texts
   of §450.3 item 8 name a correction that checks.
9. **The form.** The resolver permits the spelling for the
   annotation of a local as it permits it for a result. The
   declaration with no initializer lowers through the path of
   an initializer. No tier, LIR, or runtime change. A program
   that `check` accepts builds.
10. `docs/tutorial-typescript.md` states the rules of §450 and
   of this section in each sentence on `undefined` (§450.3
   item 9).

### 451.2 Acceptance

- The first six rows of the table run and equal `node`. Row
  seven is S012 with the text of §195.8. Row eight is S011.
- An accept entry, Red at the contract pin, `js-comparable`:
  a `let` and a `const` with an initializer from a function
  result, from `Map.get`, and from `find`; an initializer `T`
  with a read of a member; the token as the initializer; no
  initializer with a read before an assignment and with an
  assignment in a loop; a `string`, an array, a `Map`, and a
  function type; a type parameter in a generic method; a
  capture that writes the local; a `for` declaration; and an
  assignment of the token.
- `r428-undefined-local-annotation` is no longer a reject
  entry. The round removes it and each citation of it; its
  program is in the accept entry.
- Reject entries, each with what `tsc` does from a run: an
  initializer `gn()` (rule 4, S012); a read of `a.x` after
  `let a: A | undefined;` (rule 5, S011, "may be undefined");
  a module variable
  `let g: A | undefined = undefined;` with a reference type
  (rule 7, S012). `r13`, `r429`, `r430`, and `r434` keep their
  codes.
- A twin test. The axes: `let` and `const`; the initializer
  (none, the token, a `T` value, a `T | undefined` value, a
  `T | null` value, the `null` literal, a `?:` with the token,
  a `??` with the token); the type (class, array, `Map`,
  `Set`, function type, `string`, a generic instance, a type
  parameter, `i32`); and the use after the declaration (a
  member read, an absence test with a member read, an
  assignment of a `T`, an assignment of the token, a capture
  that writes). For each cell the verdict equals the verdict
  of the `null` twin, apart from the cells of rule 4 and rule
  5; the test asserts the code of each such cell and names its
  rule. For each type the test asserts that the prelude with
  no action checks, and asserts the count of accepted cells.
  It has a control: a pair with different verdicts fails the
  comparison. The test states its count and its cost.
- A test of rule 7: each position, with the code and the text
  compared against the text in the test.
- A unit test of rule 5 with a control: `let a: A | undefined;`
  with a read of `a === undefined` checks, and the `null` twin
  is S100. A unit test of the fact, with a control: the
  `forEach` program of rule 5 checks, and the same program
  with the initializer `undefined` is S011.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries and `r428`.
- The rejection tables, the witnesses, the rejection examples,
  the language reference, and the divergence table follow.
  §195.1 rule 5 and C7 cite this section.
- `tools/gate.sh full`: exit 0.

### 451.3 Open

*(§452 closes items 1 and 5 to 8.)*

1. A test of a local as the left operand of `&&` or `||`
   loses the absent fact:
   `let a: A | undefined = undefined;
   xs.forEach((v: A): void => { a = v; });
   if (a !== undefined && a.x > 0) { … }` is accepted, and
   `tsc` gives TS2339. `run` equals `node`. The pin accepts
   the same program with `let a: A | null = null;` and with
   an inferred local. `if (a !== undefined) { a.x }` is S011.
   Realistic; backlog item 112.
2. `for (let a: A | undefined = mk(); a !== undefined;
   a = undefined) { … }` is S011; `tsc` accepts it. The `null`
   twin is S011 at the pin. The `while` form runs.
3. Accepted while `tsc` gives TS2339, each with the output of
   `node`, each also for the `null` twin at the pin: a store
   of the token at the end of a loop body with a test at its
   start; `a = c ? undefined : a;` and a test; an initializer
   `c ? undefined : undefined` and a test. Contrived.
4. `let a: A | undefined; if (a === undefined) { const f =
   (): i32 => a?.x ?? -1; }` is accepted; `tsc` gives TS2339.
   `let a: A | undefined; if (a !== undefined) { const f =
   (): i32 => a.x; }` is S011; `tsc` accepts it. A local
   with a later assignment has neither. Contrived.
5. Texts that do not follow rule 8: the `why` text of an
   unbound optional chain
   (`compiler/src/divergence/established_tail.rs`) says "legal
   only as a function result"; the comment on
   `Absence::Undefined` in `compiler/src/types.rs`; the token
   message in `compiler/src/check/diagnostic_text.rs` does not
   name the initializer. Realistic.
6. `docs/tutorial-typescript.md` has runs of three spaces in
   two bullets of the section on the two spellings.
7. Two `unwrap()` calls in library code:
   `compiler/src/check/expr/conditional.rs` (the binding use
   of `conditional_join`) and `nullable_use_error` in
   `compiler/src/check/narrowing.rs`. Neither can fail today.
8. `compiler/src/check/undefined_value_tests.rs` states the
   count and the cost of the twin test two times. No entry and
   no test has a `using` local of the type; a review ran it.
9. An assignment `a = c ? null : mk()` and an argument
   `o(c ? null : mk())` for a `T | undefined` place give two
   diagnostics, S100 and S012. The pin gives the same pair.

### 451.4 Not in this section

- A parameter, a field, and a module variable of the type.
  Each is storage or a call form (§195.1 rule 6, §416).
- A `T | undefined` with a `T` outside the set of §195.1
  rule 4.

### 451.5 Phase Review

*(Added 2026-12-31.)* Three rounds and two reviews, each review
by a fresh reviewer on the tree against `82493d3a`.

- Round 1 gave a local with no initializer the absent fact, as
  the contract said. `tsc` gives it no fact:
  `let found: A | undefined;
  xs.forEach((v: A): void => { found = v; });
  if (found !== undefined) { found.x }` was S011, and `tsc`
  accepts it. Rules 5 and 6 changed, and round 2 followed.
- Review 1, on the tree of round 2: CRITICAL 0, MAJOR 1, MINOR
  12. 12,328 programs: 5,081 accepted; none differs from
  `node`; no regression against the pin. 153 accepted programs
  that `tsc` rejects, each TS2339 or TS2349 on a value that
  `tsc` narrows to `never` (§451.3 items 1, 3, 4). The MAJOR is
  item 1: the pin accepts the same program in the `null`
  spelling, so the section does not own the defect. A `let`
  with no initializer in a loop body is absent again at each
  pass, also across `yield` and `await`. The permission of the
  annotation did not reach a nested type in 30 forms. The
  review left 25 programs with a loop that does not end; `node`
  does not end on them either.
- Round 3 took nine findings: the texts of rule 8, one
  diagnostic for `let n: i32 | undefined = undefined;` and for
  an initializer `c ? null : mk()`, the loop texts in the
  `undefined` spelling, the headers of `r741` to `r743`, and
  two positions of the rule 7 test.
- Review 2, on the tree of round 3: CRITICAL 0, MAJOR 0, MINOR
  7 (§451.3 items 3, 5 to 9; `using` went into rule 1). 1,280
  programs. Round 2 against round 3 on 1,000 programs: no
  verdict and no output differs; 164 programs have fewer
  diagnostics, none has more, and no source line lost each of
  its diagnostics. 200 programs with no `undefined` against the
  pin: verdict, output, count, and code are equal.
- `check` and `run` of 1,543 files of `corpus/` and `examples/`
  (coding-agent report): against the pin, `a637` is accepted,
  `r428` is gone, and reject entries have another text with the
  same code. `a637` is Red at the pin with S012; dev, ship, and
  `node` give its golden. `r741` to `r743` have S012 at the pin
  and S012, S011, S012 now.
- Cost. The twin test (720 cells, 243 accepted) alone in a
  debug build, three runs: 1.33 s to 1.41 s. `check` over
  `corpus/accept`, one process for each file, medians of five:
  3.027 s at the pin and 3.043 s after round 1, with other load
  on the host.
- A gate on the tree of round 2 had exit 1:
  `perf_gate_meets_every_threshold` gave 1.82x for `a22` in the
  ship tier, with a spread of 165.8% for the C subject. At that
  time 31 processes of this work ran loops that do not end. The
  gate below ran with no other process.
- Not run by a review: the ship tier, the interpreter as a
  separate run, a Worker, a function of a host header.
- Gate, on the tree of round 3:
  `gate full 82493d3a50856cc1bf84b7ae2f5aedbe50f05afe dirty:31 debug 4936/0/10 release 4913/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.
