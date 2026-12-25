<!-- §416 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 416. An optional parameter of a reference type is a `T | undefined` value

*(Added 2026-12-25.)* Origin: §415.5 items 1 and 2. The owner
selected this form on 2026-12-25.

Problem, measured at `c7dcddb4` with the debug CLI and `tsc` 5.9.2.
The prelude is `class A { x: i32 = 7; }` and
`function f(a?: A): i32 { … }`.

| Form | This checker | `tsc` |
|---|---|---|
| `function g(m: Map<string, A>): i32 { return f(m.get("a")); }` | S005 | accepts |
| `function f(a?: A): i32 { return a?.x ?? 0; }` | S100 | accepts |
| `function h(a?: A): i32 { return a != null ? a.x : 0; }` | S012 | accepts |
| `function cc(cb?: (v: i32) => i32): i32 { return cb !== undefined ? cb(1) : 0; }` | accepts | accepts |
| `function gen<T>(xs?: T[]): i32 { return xs !== undefined ? xs.length : -1; }` | S012 | accepts |
| `function nul(n: A \| null): i32 { return f(n); }` | S100 | TS2345 |

1. **§415 gave a reference type the presence parameter of §406**: a
   hidden `boolean` argument at each call. A value of type
   `T | undefined` cannot be an argument, because the HIR has no
   form that evaluates an expression one time and reads it two
   times.
2. **A reference type has a representation of the absence.**
   `T | undefined` is the nullable pointer of `T | null`, with the
   `undefined` spelling (§195.1 rule 1). `tsc` gives `a?: A` the
   type `A | undefined`.
3. **A local of type `A | undefined` has each form of the table
   today** (measured): `a !== undefined`, `a?.x`, `a ?? d`,
   `a ??= d`, `a != null`, an assignment, and a capture after a
   test.

### 416.1 Rules

1. **`name?: T` gives the parameter the type `T | undefined`** if
   `T | null` is a legal type (C7, §123.1 rule 1) and `T` is not a
   value type of §406 rule 1. The function has no presence
   parameter for it. The places are those of §406 rule 1.
2. **Each other optional parameter keeps its form.** A value type
   keeps §406. A type with no nullable form (`FixedArray`,
   `Promise`, `Date`, `RegExp`, a generator) keeps the presence
   parameter of §415.
3. **A call that omits the argument passes the null pointer.** An
   `undefined` argument (§412 rule 2) passes it too. An argument of
   type `T` or of type `T | undefined` is the value. An argument of
   type `T | null` is rejected, as `tsc` rejects it (TS2345).
4. **The body reads the parameter under the rules of a
   `T | undefined` value** (§195, §144, and the null fact of §124
   and the sections after it): the tests `!== undefined`,
   `=== undefined`, `!= null`, and `== null`; `a?.x`; `a ?? d`;
   `a ??= d`; an assignment of a `T` or of a `T | undefined` value;
   and a capture. The rules of §406 rule 4 and of §412 rules 3 and 4
   do not apply to it. An argument at an optional parameter position
   of a callee is rule 3.
5. **A type that names a type parameter is accepted where rule 1
   holds for it with each type argument**: `T[]`, `Box<T>`,
   `Map<string, T>`, a function type. A parameter whose type is a
   type parameter (`x?: T`) stays rejected, with the site
   `OptionalTypeParameter`: a type argument can be a value type.
6. **The cost is the cost of `name: T | null = null`.** A call
   passes one pointer for the parameter. The `boolean` of §406 rule
   6 is not in the HIR. If a call omits a parameter with a default
   before it, the default lowering of §256 fills each omitted
   parameter: one call of a default function gives the null value
   (measured for `f(n: i32 = 1, a?: A)` and `f()`).
7. **These keep a rejection:** `name?: T | null` (§415 rule 6); the
   places of §406 rule 8 (a lambda, a function type, an interface
   method, a mirror declaration, a parameter property, an index
   accessor, a function that the host calls, a Worker entry, and a
   function with an optional parameter that a program reads as a
   value); `a = undefined` (§195.2 rule 2); a truth test `if (a)`
   (C24); and each position of §195.1 rule 5 for a written
   `T | undefined` annotation.
8. **A class method with such a parameter implements an interface
   member** under §406 rule 9 and §412 rule 5. A call through the
   constraint passes the null pointer for a parameter that the
   member does not declare.
9. **The messages agree.** A read with no fact of such a parameter
   has the diagnostic of a `T | undefined` value, and the text
   names the test `name !== undefined`. No message of a reference
   parameter names the presence fact.

### 416.2 What does not change

- The output of `a559`, and of each program that §415 accepts.
- An optional parameter of a value type: its HIR, its LIR, and its
  messages.
- A program with no optional parameter has the HIR, the LIR, and
  the output of the pin.

### 416.3 Acceptance

Red first, at the pin, for each item that states it.

1. An accept entry `a560`. It has each form of the table that `tsc`
   accepts, in a function, a method, a static method, a constructor,
   an async function after an `await`, and a generator after a
   `yield`; an argument from `Map.get`, from `find`, and from a
   function with the result `A | undefined`; `a?.x`; `a ?? d`;
   `a ??= d`; `a != null`; an absence passed on through two
   functions; a generic function with `xs?: T[]`; and a class method
   that implements an interface member with fewer parameters. The
   output is equal in the three tiers and under `node`; `tsc`
   accepts the entry; the header is `js-comparable: yes`. Red at the
   pin: S005, S100, and S012.
2. `a559` passes with no change of its source or its output.
3. Reject entries, each with its measured `tsc` header: an argument
   of type `A | null` at the parameter (TS2345); `r659` keeps its
   form, and its expected diagnostic is the one of a
   `string | undefined` value in a template.
4. Unit tests: the HIR of a function with `a?: A` has one parameter,
   of type `A | undefined`, and a call with no argument passes the
   null value; the HIR of a function with `n?: i32` and of one with
   `p?: Promise<i32>` keeps the presence parameter; rule 5 for
   `T[]`, `Box<T>`, a function type, and `x?: T`; each rejection of
   rule 7 that has no reject entry.
5. `codegen/tests/optional_reference_parameter.rs` passes with no
   change of its assertions.
6. The totals of §154 and §311 pass.
7. `check` of each `.ts` file of the corpus and the examples gives
   the output of the pin binary, except the entries of items 1 and 3
   and the witnesses of the changed sites.
8. `tools/gate.sh full` passes. The LIR text snapshot changes by the
   blocks of `a560`, and by the block of `a559` (its functions lose
   the presence parameters). No other golden moves.
9. Each new test states its cost.

### 416.4 Sections this one amends

- §415 rules 1 to 5, for a type that has a nullable form.
- §406 rule 5, for a reference type: the checker gives the
  parameter the type `T | undefined`.
- §195.1 rule 5: an optional parameter is a position of the type
  `T | undefined`, with no written annotation of it.
- `collisions.md` C7.
