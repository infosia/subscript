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

1. **An interface method parameter has no default.** A default
   on a parameter of an interface method is rejected with a
   diagnostic that names the parameter and the correction:
   write the parameter with no default, and write the default
   in the class.
2. **`null` is not the absence of an optional parameter.** The
   literal `null` as the argument of an optional parameter of a
   string-literal alias type has the S100 of the other
   parameter types: the argument expects `A | undefined`, got
   `null`.

### 436.2 Acceptance

1. Reject entries, each accepted at the pin, each header with
   the measured `tsc` code: the interface default (a used and
   an unused interface, a default with a call); `null` for an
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
