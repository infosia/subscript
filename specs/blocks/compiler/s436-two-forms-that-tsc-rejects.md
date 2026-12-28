<!-- §436 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 436. Two forms that `tsc` rejects are rejected

*(Added 2026-12-29.)* Origin: backlog items 82 and 84; reviews
of §430 and §431. Invariant 5: each accepted program
type-checks under `tsc`.

Problem, measured at `85b8a886`.

| Program | subscript | `tsc` |
|---|---|---|
| `interface I { m(a: i32, b: i32 = 3): i32; }`, used or not | accepted; the default is not read (`i.m(1)` is S100, 2 arguments required); `b: i32 = side()` is accepted | TS2371 |
| `o1(null)` for `function o1(v?: A)`, `type A = "x" \| "y"`, plain or wire-mapped; a method too | accepted; the parameter is absent | TS2345 |
| `o1(null)` for `v?: string`, `v?: i32`, `v?: K` | S100 "the argument expects `string \| undefined`, got `null`" | TS2345 |
| `o1(n)` with `n: null` for `v?: A` | S100 | TS2345 |

### 436.1 Rules

1. **A signature with no body has no parameter default.** A
   default on a parameter of an interface method, of a function
   type, and of a constructor overload signature is S100, with
   a diagnostic that names the parameter and the correction:
   write the default where the body is.
2. **`null` is not the absence of an optional parameter.** The
   literal `null` as the argument of an optional parameter of a
   string-literal alias type has the S100 of the other
   parameter types: the argument expects `A | undefined`, got
   `null`.

### 436.2 Acceptance

1. Reject entries, each accepted at the pin, each header with
   the measured `tsc` code: the interface default (a used and
   an unused interface, a default with a call), a function
   type, a constructor signature; `null` for an
   optional alias parameter of a function and of a method,
   plain and wire-mapped.
2. An accept control in an existing or a new entry: the
   interface with no default and a class method with a default;
   an optional alias parameter with no argument, with a member,
   and with `undefined` where the checker accepts it today.
3. A unit test for each rule with a firing control of the same
   shape.
4. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   equal the pin; the emitted C of each accept entry is
   byte-equal.
5. `tools/gate.sh full`: exit 0.

### 436.3 The form

- Rule 1 has three rejection sites, one for each kind of
  signature (`check/interface.rs`, `check/tyres.rs`,
  `check/class_shape.rs`). The other declarations with no body
  (an abstract method, an overload of a function, a `declare`
  function or class, a mirror class) are rejected at the pin
  for the missing body.
- Rule 2: the conversion of a `null` literal to an alias place
  (`check/type_rules.rs`) requires a place of the form
  `A | null`. A place `A | undefined` gave the same context,
  so `null` passed. A conditional with a `null` arm takes the
  same path.
- Entries: `r694` to `r704`, each accepted at the pin
  `fdbae5a5`; the control `a603`.

### 436.4 Open

1. The checker does not compare a constructor overload
   signature with its implementation:
   `constructor(a: string, b: string); constructor(a: i32) {…}`
   is accepted, and `tsc` gives TS2394 (backlog item 88). At
   the pin too.
2. `l = null` for `l: X | null` with `X extends A` is S100, and
   `tsc` accepts it (backlog item 85). At the pin too.

### 436.5 Phase Review

Two rounds of the coding agent and one review, of round 1:
CRITICAL 0, MAJOR 0, MINOR 6.

- 656 programs with a `null` literal for a place `A | null`
  (82 forms, plain and wire-mapped): the verdict and the output
  equal the pin; 424 of them run and equal `node`.
- 334 more programs: each program that the pin accepts and the
  new build rejects is rejected by `tsc`. The matrix of round 1
  (480 programs): no program is accepted where `tsc` rejects;
  16 moved from accepted to S100, each TS2345.
- MINOR 1: the default sites had the code S012, whose rule line
  is about `T | undefined`. Round 2 gave them S100.
- MINOR 2 to 4: rule 1 named the interface method only (the
  text above has the three kinds); entry headers; one control
  of a unit test. Round 2.
- MINOR 5, at the pin: a default on a constructor overload
  signature. Round 2 rejects it (`r704`); the planner ran five
  constructor forms with a default as controls, each equal to
  the pin.
- MINOR 6, at the pin: item 2 of §436.4.

No review read round 2: it changed a code, headers, a test, and
eight lines of `class_shape.rs`.

Gate, on the tree of round 2: `gate full fdbae5a5… dirty:30 debug 4804/0/10 release 4781/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The gate of round 1
passed too. The Linux and Windows gates did not run.

`check` and `run` of the 1,478 existing files equal the pin;
the emitted C of the 591 existing accept entries is byte-equal.

