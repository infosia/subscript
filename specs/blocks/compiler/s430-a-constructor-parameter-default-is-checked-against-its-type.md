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
   so that the two agree. The output equals `node` and the pin.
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
