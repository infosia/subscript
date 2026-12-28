<!-- §430 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 430. A constructor parameter default is checked against its type

*(Added 2026-12-28.)* Origin: the second Phase Review of §429;
backlog item 79.

Problem, measured at `6cc3f2a2` with the release CLI and
`tsc` 5.9.2 (`strict`, with the prelude).

| Declaration with the default `b: string = 5` (or `= n` for `n: i32`) | subscript | `tsc` |
|---|---|---|
| a function, a lambda, a static method, an instance method | S100 "type mismatch: the default value expects `string`, got `i32`" | TS2322 |
| a constructor: `class C { s: string; constructor(n: i32, b: string = n) { this.s = b; } }` | checks; `new C(1)` stops the process (signal 11 in the dev tier) | TS2322 |
| a parameter property: `constructor(public s: string = 5) {}` | checks | TS2322 |
| a constructor of a generic class: `constructor(v: T, b: string = 7)` | checks | TS2322 |
| `constructor(b: E2 = new D())` with two unrelated classes | checks; `new C()` stops the process | TS2741 |

The constructor path of `compiler/src/check/bodies.rs` checks
the default expression with the type of the parameter as a hint,
and does not test that the result converts to that type. The
path of a function and a method calls `require_expr_assignable`
with the place "the default value". So a constructor accepts a
program that `tsc` rejects, and the program stops or prints a
wrong value (§429.5 holds two more measured forms).

### 430.1 Rules

1. **A default of a constructor parameter converts to the type
   of the parameter**, by the rule and with the diagnostic of a
   default of a function parameter: the same code, text, and
   place ("the default value"). That is S100 for a type
   mismatch, and S005 for two unrelated classes. The rule holds for a plain parameter, a parameter
   property (§198), a constructor of a generic class, and a
   default that reads an earlier parameter.
2. **One function checks a parameter default.** Each kind of
   declaration that has parameter defaults calls it: a function,
   a method, a static method, a constructor, a lambda, a named
   lambda, and each other kind that the round finds. The
   function checks the expression, tests the conversion, and
   gives the checked expression. A path that checks a default
   with its own code is the defect class; the round reports each
   such path and moves it.
3. **A program that is correct today keeps its result.** A
   default that converts stays legal, with the implicit
   conversions that a function default has (for example an
   alias member literal for an alias parameter, a `null` for a
   nullable parameter, an integer literal for a float
   parameter, if a function default accepts them).

### 430.2 Acceptance

1. Reject entries, each Red at the pin `6cc3f2a2` (the pin
   checks them): each row of the table that the pin accepts.
   The header states the `tsc` code, measured.
2. An accept entry, `js-comparable`: constructor defaults that
   convert, of each implicit conversion that a function default
   accepts, with the same defaults on a function beside them,
   so that the two agree. The output equals `node`. Where the
   pin runs the form, the output equals the pin (`a574`); the
   forms that the pin does not run are a second entry (`a575`,
   §430.3).
3. A test compares a constructor and a function: for a table of
   pairs (parameter type, default expression) that holds legal
   and illegal pairs of each type kind, the verdict and the
   diagnostic text of the default are equal for a function, a
   method, a static method, a lambda, a constructor, and a
   parameter property. The cost is stated and measured.
4. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   are equal to the pin, except the new entries. An existing
   entry that the new check rejects is reported with its text:
   it is a wrong program in the corpus or a wrong rule, and the
   round does not change it without the report.
5. `tools/gate.sh full`: exit 0.

### 430.3 A second result of the one function

A constructor default that needs a conversion (an alias value
for a `string` parameter, a function with fewer parameters for a
function type) checks at the pin, and `run` stops: "internal
lowering error: function conversion requires a matching pair",
exit 2. The constructor path did not apply the conversion that
the function path applies. With the one function of rule 2 the
forms run, and the output equals `node` (`a575`, Red at the pin
by the stopped run).

### 430.4 Defaults that the rule now rejects

Of 545 pairs (parameter type, default) on a constructor, the pin
accepts 378 and the tree accepts 275. Each of the 103 pairs gets
the code and the text of the same default on a function. `tsc`
rejects 64 of them. 28 of them ran at the pin with the output of
`node`, and `tsc` accepts them; a function rejects each of them
at the pin too, so rule 1 gives the result:

- an implicit numeric width (`b: i64 = n` with `n: i32`, and 20
  more pairs): S007, "spell it `as i64`";
- an enum member for an integer and an integer for an enum (4
  pairs): S100;
- an alias for a wider alias (2 pairs): S100;
- a `@ValueType` class for another class (1 pair): S005.

### 430.5 Open

1. Not run by a reviewer: the ship tier, a class of a mirror
   header, and a program of two files.
2. `constructor(public v = 1)` gives "a parameter property
   requires a type annotation", as at the pin. An inferred
   default is legal on a function.

### 430.6 Phase Review

Two rounds of the coding agent (the second added one entry and
rows of the test table, and changed no library code), and one
review by a reviewer with no context, against the pin CLI,
`node`, and `tsc`: CRITICAL 0, MAJOR 0, MINOR 2.

- MINOR 1: no entry held the forms of §430.3. `a575` holds them.
- MINOR 2: the test table had no row for some type kinds. It
  has 52 rows now: 312 programs, 330 ms, no tier run.
- The review ran 6,540 programs: 545 pairs in 12 kinds of
  declaration. A constructor and a function agree on each pair.
  The diagnostics of a function, a method, and a lambda are
  byte-equal to the pin. No constructor default gives two
  diagnostics. Each constructor program that checks gives the
  output of `node`. The order of evaluation of the defaults is
  equal on the pin, the tree, and `node`.
- The contract stated S100 for each mismatch; a function gives
  S005 for two unrelated classes. Rule 1 has the corrected
  text.

Gate, on the tree of round 2: `gate full 240be6d8… dirty:16
debug 4766/0/10 release 4743/0/10 skips 2/0 clippy 5/10/12
goldens-moved 0 exit 0`. The Linux and Windows gates did not
run.

Red at the pin `6cc3f2a2`: the pin checks `r677` to `r681` with
no diagnostic; the pin stops at `a575`. `a574` is a control and
is not Red.

Found by the review and not part of this section; the backlog
holds each:

- A default of a lambda in a module `const` with `??` on a call
  result checks, and the build fails: `const F = (v: string =
  gns() ?? "d"): string => v;` gives "internal lowering error:
  LIR construction failed … unknown local". The same lambda as a
  local runs. The same default on a function is S100. Measured
  at this tree and at the pin.
- An interface method with a parameter default checks
  (`interface I { m(a: i32, b: i32 = 3): i32; }`); `tsc` gives
  TS2371.

