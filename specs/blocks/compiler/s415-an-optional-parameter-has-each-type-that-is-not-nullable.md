<!-- §415 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 415. An optional parameter has each type that is not nullable

*(Added 2026-12-25.)* Origin: `specs/tracking/backlog.md` item 69
(§406.5 item 2).

Problem, measured at `cb5e804d` with the debug CLI and `tsc` 5.9.2.
The prelude is `class A { x: i32 = 7; }`.

| Form | This checker | `tsc` |
|---|---|---|
| `function f(a?: A): i32 { if (a !== undefined) { return a.x; } return 0; }` | S012 | accepts |
| `function s(v?: string): string { return v ?? "none"; }` | S012 | accepts |
| `function n(xs?: i32[]): i32 { if (xs === undefined) { return -1; } return xs.length; }` | S012 | accepts |
| `function c(cb?: (v: i32) => i32): i32 { return cb !== undefined ? cb(1) : 0; }` | S012 | accepts |
| `function m(k?: Map<string, i32>): i32 { return k !== undefined ? k.size : 0; }` | S012 | accepts |
| `function pass(a?: A): i32 { return f(a); }` | S012 | accepts |
| `function bad(a?: A): i32 { return a.x; }` | S012 | TS18048 |
| `function bad2(a?: A): A { return a; }` | S012 | TS2322 |

1. **`name?: T` is the common TypeScript form of an argument that a
   call can omit**, and a class, a `string`, an array, and a function
   type are its common types. Each is S012.
2. **The accepted form is `name: T | null = null`.** It has another
   type: a call can pass `null`, and each reader tests `null`. A
   declaration that `tsc` reads as `name?: T` does not move to it
   with no edit of each call and each test.
3. **§406 has the mechanism.** The HIR carries the presence of an
   optional parameter as a `boolean` parameter (§406 rule 6), and no
   tier reads a fact about it. §406 rule 1 names the value types
   only, because a value type had no other form.

### 415.1 Rules

1. **§406 rule 1 holds for each type `T` that is not nullable and
   names no type parameter.** The places of §406 rule 1 do not
   change: a function declaration, an instance method, a static
   method, and a constructor.
2. **Each rule of §406 and of §412 holds for such a parameter**: the
   argument count, the presence test, the presence fact, the read
   with the fact, the assignment, the absence that a call passes on,
   the `undefined` argument, `x ?? d`, `x ??= d`, the interface
   member, and each rejection of §406 rule 8 that names a place.
3. **The type of the parameter is `T` in each tier** (§406 rule 5).
   A comparison with `null` stays rejected. The language has no
   truth test of a handle (C24), so `if (a)` stays rejected, as for
   `A | null`.
4. **An absent parameter holds the null handle.** For a function
   type it holds the null code address and the null environment. No
   code of the program reads it (§406 rule 4). Each tier and the
   collector accept a null handle in that parameter, in a frame of
   an async function or a generator, and in the environment of a
   lambda. If a tier needs a fact about the parameter, the round
   reports it and stops (§406 rule 6).
5. **The cost is the boolean of §406 rule 6.** The source shows it:
   the `?` of the declaration.
6. **Two forms keep a rejection, each with a message that names the
   form to write:**
   - `name?: T | null`. The parameter has two absences. The message
     gives `name: T | null = null`.
   - a `T` that names a type parameter of the function or of its
     class, such as `T`, `T[]`, and `(v: T) => void`. The message
     names the type parameter and gives `name: T | null = null`
     with the written type, which is accepted (measured).
7. **The messages agree with the accepted forms.** No message gives
   `name: T | null = null` as the form for a `name?: T` that rule 1
   accepts.

### 415.2 What does not change

- A parameter of a lambda, of a function type, of an interface
  method, and of a mirror declaration stays rejected, and so does
  each other place of §406 rule 8.
- An optional field `x?: T` stays rejected.
- `T | undefined` stays a result type only (§195).
- A program with no optional parameter of the new types has the HIR,
  the LIR, and the output of the pin.

### 415.3 Acceptance

Red first, at the pin, for each item that states it.

1. An accept entry `a559`. It has an optional parameter of a class,
   a `string`, an array, a `Map`, and a function type, in a function, an instance method, a static method, a
   constructor, an async function that reads the parameter after an
   `await`, and a generator that reads it after a `yield`. It has
   each form of the table that `tsc` accepts, an `undefined`
   argument, `x ??= d`, an assignment and then a read, a lambda that
   reads the parameter where the fact holds, and a call with the
   absent parameter in a loop that allocates. The output is equal in
   the three tiers and under `node`; `tsc` accepts the entry; the
   header is `js-comparable: yes`. Red at the pin: S012.
2. Reject entries, each with its measured `tsc` header: a read of a
   class parameter with no fact; `name?: T | null`. The entry `r640`
   has a form that is accepted now: it gets the form
   `name?: T | null`, and its id stays.
3. Unit tests: the presence fact of a class parameter on each arm of
   the two tests; the HIR of a call passes `true` with the argument
   and `false` without it; the two messages of rule 6.
4. A test of rule 4 on the development tier and on the ship tier: a
   function with an absent `string`, array, class, and function type
   parameter runs a collection in its body, and then returns.
5. The totals of §154 and §311 pass: each changed site has its `tsc`
   class, its witness, and its example, and each example of an
   accepted form checks.
6. `check` of each `.ts` file of the corpus and the examples gives
   the output of the pin binary, except the entries of items 1 and 2
   and the witnesses of the changed sites.
7. `tools/gate.sh full` passes. `a559` has an async function and a
   generator, so the LIR text snapshot grows by its blocks. No other
   golden moves.
8. Each new test states its cost.

### 415.4 Sections this one amends

- §406 rules 1 and 8: the type of an optional parameter.
- `collisions.md` C7.
