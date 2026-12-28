<!-- §429 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 429. An optional alias parameter shows its absence

*(Added 2026-12-28.)* Origin: the first Phase Review of §428;
backlog item 77.

Problem, measured at `a21ea9d2` with the release CLI, with
`type A = "x" | "y";`. `node` 24.22.1 gives the second column.

| Program | subscript | `node` |
|---|---|---|
| `function fa(a?: A): string { if (a === undefined) { return "U"; } return a; }`, `fa()` | `x` | `U` |
| `fa(undefined)` | `x` | `U` |
| `function fw(a?: A): string { return fa(a); }`, `fw()` | `x` | `U` |
| `function fg(a?: A): string { a ??= "y"; return a; }`, `fg()` | `x` | `y` |
| `function fq(a?: A): string { return a ?? "y"; }`, `fq()` | `x` | `y` |
| `static s(a?: A)`, a constructor, and an async function, with the test | `x` | `U` |
| `function fd(n: i32 = 3, a?: A)` with the test, `fd()` | `U3` | `U3` |
| `fa("y")`, `fw("x")` | `y`, `x` | `y`, `x` |

The same functions with `a?: i32`, `a?: E` of an enum, and
`a?: string` print `U`. So an omitted alias argument arrives as
a present value, the first member, in each form except the one
with a default before it. §406 rule 2 states the result that the
program does not get: "An omitted optional parameter is absent."
The checker accepts each program, `tsc` accepts each program,
and the output is wrong with no diagnostic. No corpus entry has
an optional parameter of an alias type with no default before
it.

### 429.1 Rules

1. **§406 rules 2 to 4 and §412 hold for a string-literal alias
   `A`**, plain or wire-mapped (§52), as they hold for an
   integer: an omitted argument and an `undefined` argument are
   absent; the presence test, `??`, and `??=` read the absence;
   an optional parameter with no fact passes its absence on.
2. **The cause is a class, and the round names it.** The round
   finds where the presence of an alias argument differs from
   the presence of an integer argument, and states the rule that
   the code broke. If the cause is a list of types or a list of
   call forms that leaves the alias out, the fix replaces the
   list with the rule of §406 rule 1 (as amended by §415): each
   type that is legal for an optional parameter. If another
   type has the same defect, the same fix closes it, and the
   report names the type.
3. **One constructor, and one total check.** One function
   builds the value of an absent optional argument, and each
   site that needs one calls it: a call with an omitted
   argument, a call with an `undefined` argument, a call through
   a constraint, and a call whose type arguments are inferred.
   The pass that maps the null of an alias to its reserved
   discriminant (§407 rule 10) reports an internal diagnostic at
   the build for each `Zero` expression whose type is a nullable
   string-literal alias: the zero of such a type is the first
   member, so no correct program holds one.
4. **No other result changes.** The output of each program that
   is correct today stays equal.

### 429.2 Acceptance

1. An accept entry, `js-comparable`, in the three tiers, with
   each row of the table and these forms: an instance method, a
   static method, a constructor, an async function, a
   generator, an instance of a generic function, a wire-mapped
   alias, two optional alias parameters with the second
   omitted and with both omitted, a default after the optional
   parameter that reads the presence (§406 rule 3), and a call
   through an interface member (§406 rule 9).
   The entry also holds a call with inferred type arguments and
   an `undefined` argument, for a generic function, a generic
   method, a static method, and a constructor, and an
   `undefined` argument before a passed one.
2. Red at the pin `a21ea9d2`: the entry prints `x` where the
   expected output has `U` or `y`. The report holds the output
   of the pin.
3. The argument of an omitted optional parameter comes from
   one function that reads the absence form of the type
   (`Type::absence`), so no list of types decides it. A test
   runs one generated program for each kind of type that §406
   rule 1 admits (each integer width, each float, `boolean`, an
   enum, an alias, a `@ValueType` class, a `string`, a class, an
   array, a function type), with the presence test, called with
   and with no argument, in the three tiers. The cost of the
   test is stated and measured.
4. `tools/gate.sh full`: exit 0.

### 429.3 Cause

Two sites of `compiler/src/check/expr/call.rs` and one site of
`compiler/src/check/inference.rs` built the argument of an
absent optional parameter as `Zero` for each type. A type with
no absence form gets a presence parameter beside the value, so
its `Zero` is not read. An alias holds its absence in the value
(the reserved discriminant), so its `Zero` is the first member.
The form with a default before the optional parameter went
through the default lowering, which passed `Null`.

### 429.4 Open

1. Not run by a reviewer: the ship tier and the interpreter
   beyond the tier test and the two entries, a mirror or host
   boundary, a Worker, and the reload path.
2. `g(1, undefined)` for `g<T>(v: T, a?: T[])` is S012 if no
   context gives `T`. The pin gives the same text.

### 429.5 Phase Review

Three rounds of the coding agent (the third changed two
comments), and two reviews by reviewers with no context, each
against the pin CLI and `node`.

| Review | Tree | CRITICAL | MAJOR | MINOR |
|---|---|---|---|---|
| 1 | round 1 | 0 | 1 | 4 |
| 2 | round 2 | 0 | 0 | 2 |

- Review 1, MAJOR: the site of `inference.rs`. Round 1 fixed
  the two sites of `call.rs` and reported the other sites as
  read; that list did not hold this one. Round 2 made the one
  constructor and the total check of rule 3. With the
  `inference.rs` site set back to `Zero`, `label(1, undefined)`
  fails at the build: "internal error: a nullable
  string-literal alias has a Zero expression".
- Review 1, MINOR: a tier test that repeated the corpus harness
  (removed), the exclusion of `a573` from the LIR snapshot
  (removed), two forms that the entries did not hold (added),
  the HIR test with a plain alias only (a wire-mapped alias and
  the inferred call added).
- Review 2, MINOR: two comments (round 3).
- Review 2 ran 1,179 programs with `A | null` in 21 positions:
  the total check gave no internal error, `check` equals the
  pin for each, and `run` differs from the pin in 3 programs,
  each with an absent optional alias. In the matrix of the
  defect, 690 accepted programs equal `node`; the pin is wrong
  in 621 of them. 396 programs with an optional parameter of 22
  other types: one difference, with an alias.

Gate, on the tree of round 2: `gate full ea60577c… dirty:18
debug 4765/0/10 release 4742/0/10 skips 2/0 clippy 5/10/12
goldens-moved 1 exit 0`. Round 3 changed two comments; after it,
`cargo fmt --check` and the build of `subscript-compiler` pass,
and the full gate did not run again. The Linux and Windows gates
did not run.

The golden that moved is the LIR snapshot: `a573` is new in it,
and in `a559` and `a560` the absent argument of a reference type
is a `Null` operand in place of a `Zero()` instruction.

Red at the pin `a21ea9d2`, by output: `a572` prints `x` where
the expected output has `U` or `y` for an absent argument, and
`a573` prints `x` for each absent case. `node`
24.22.1 prints the expected output of each.

Cost of `optional_types_in_three_tiers`: 4.71 s (debug, 18
programs, each built one time for each tier).

Found by review 2 and not part of this section; the backlog
holds each in group 1:

- A default of a constructor parameter is not checked against
  the type of the parameter. `class C { s: string;
  constructor(n: i32, b: string = n) { this.s = b; } }` checks
  at `a21ea9d2`; the same default on a method is S100.
- `q = p = null` with two places of type `A | null` gives the
  internal error of §407 rule 10 at `a21ea9d2`.

