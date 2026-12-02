<!-- §381 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 381. A call of a getter calls the value that the getter returns

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 46
(§371.6 item 4) and a review of the backlog at `2b1d3b01`.

Problem, measured at `2b1d3b01` with `tsc` 5.9.2 and `node`
24.22.1 (`let n: i32 = 0; function hd(): void { n += 1; }`). The
development tier and the ship tier agree at each row.

| Program | This checker | Output | `tsc` | `node` |
|---|---|---|---|---|
| `class H { get g(): () => void { return hd; } }` … `h.g(); print(`${n}`);` | accepts | 0 | accepts | 1 |
| The same with `this.g();` in a method of `H` | accepts | 0 | accepts | 1 |
| `get op(): (a: i32, b: i32) => i32` … `h.op(2, 3)` | S100 (0 arguments) | | accepts | 5 |
| `get g(): () => i32` … `const v: i32 = h.g();` | S100 (type mismatch) | | accepts | 7 |
| `get g(): i32` … `h.g();` | accepts | the getter runs | TS6234 | |
| `static get g(): () => void` … `H.g();` | accepts | 1 | accepts | 1 |
| `const f = h.g; f();` | accepts | 1 | accepts | 1 |
| A field `f: () => void = hd;` … `h.f();` | accepts | 1 | accepts | 1 |

1. **The first two rows are a wrong output of an accepted
   program**: the call runs the getter and drops its result. The
   function that the getter returns does not run.
2. **The fifth row breaks design invariant 5.**
3. **The cause is the order of the call dispatch**
   (`compiler/src/check/expr/call.rs`): it reads a field of a
   function type, then the method table. The method table holds
   the getter, and the call reads it as a method with no
   parameter.
4. **The record of §371.6 item 4 was wrong.** It stated that
   `h.g()` is S100. That is the result of the fourth row only.

### 381.1 Rules

1. **A call `o.g(…)` where `g` is an instance getter is a call of
   the value that the getter returns.** The receiver is evaluated
   one time. The getter runs one time, before the arguments. The
   call runs after the arguments.
2. **The value has the rules of an indirect call**: the parameter
   count, the argument types, the result type, and each rule of a
   function value (§118).
3. **If the type of the getter is not a function type, the call is
   rejected.** `tsc` rejects it (TS6234). The message states that
   `g` is a getter and gives the read with no call.
4. **The rule holds for each receiver form**: a local, `this`, a
   field path, and a call result. An `await` of the call awaits
   the handle that the value returns, as for a field of a function
   type.
5. **A static getter keeps its lowering** (the sixth row), and has
   rule 3.
6. **A read of a getter keeps each rule that it has**: the access
   modifiers, and a store through `this` of a value class getter
   (§375 rule 3).
7. **The three tiers agree.**

### 381.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected at the rows with arguments or a result, and the
   reject entry of item 3 is accepted.
2. **An accept entry**,
   `corpus/accept/a534-a-call-of-a-getter-that-returns-a-function.ts`,
   `js-comparable: yes`: the first four rows; a getter with an
   effect that the output shows, called two times; an argument
   with an effect, with the order of the getter and the argument
   in the output; a getter that returns a lambda with a capture; a
   receiver that is a call result with an effect; the sixth, the
   seventh, and the eighth row. The golden is checked by hand.
3. **A reject entry**, `r592`: the fifth row, with its measured
   `tsc` header (TS6234).
4. Unit tests, each with a control of the same shape that gives the
   other result: each receiver form of rule 4; a wrong argument
   count and a wrong argument type (rule 2); a result used with a
   wrong type; rule 3 for an instance and a static getter; a getter
   of a value class that stores through `this`, called in a
   staying lambda and in a `const` lambda (§375); a `private`
   getter called from outside (rejected as a read is); a method
   with the same shape (the control of the dispatch).
5. A test of the HIR: the call of rule 1 is an indirect call of a
   getter read, with one evaluation of the receiver.
6. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it.
7. **The rejection tables are total** (§154) for the site of rule
   3.
8. Each other accept entry keeps its golden, and the LIR text
   snapshot does not move.
9. `tools/gate.sh full` passes.

### 381.3 Sections this one amends

- §371.6 item 4 closes.

### 381.4 Not in this section

- A default lambda that captures `this` (§371.6 item 3).
- An optional call of a getter (`h.g?.()`), if the subset has no
  optional call of a field today.
- A call of a getter through an interface constraint (`function
  f<T extends I>(t: T) { t.g(); }` with `get g(): () => void` in
  `I`). It is S018 today, and `tsc` accepts.
