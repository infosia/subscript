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
- *(Closed by §396, 2026-12-03.)* A call of a getter through an interface constraint (`function
  f<T extends I>(t: T) { t.g(); }` with `get g(): () => void` in
  `I`). It is S018 today, and `tsc` accepts.

### 381.5 Phase Review

Form.

- A call of an instance getter is an indirect call of the getter
  read: `Call { callee: Callee::Value(read), args }`, where the
  read is the call of the getter method with no argument that a
  member read gives. The lowering of an indirect call gives the
  order of rule 1. No lowering changed.
- The class arm of the call dispatch sends an accessor to
  `check_getter_call` before the field and the method table
  (`compiler/src/check/expr/getter_call.rs`). A static accessor has
  the check of rule 3 and keeps its path.
- Site this section adds: `GetterCall` (S100, a form that `tsc`
  rejects). A static getter of a type that is not a function type
  had the text of a call of a nullable value before.

Measured.

| Item | Result |
|---|---|
| `a534` at the contract pin | 11 diagnostics, each S100 |
| The first two rows at the contract pin | Accepted; `calls=0` for each; `node` gives 1 and 2 |
| `a534` after | 11 lines, equal in the three tiers and in `node` 24.22.1; correct by hand. The lines show the order: `GAAC` (the getter, two arguments, the call) and `MGAC` (the receiver one time, before the getter) |
| `r592` | Accepted at the pin; S100 at 19:5 after; `tsc` 5.9.2 gives TS6234 |
| `tsc` 5.9.2 on each program of the test file | No program is accepted here and rejected by `tsc` |
| The review: about 40 programs in the development tier, the ship tier, and `node` | Equal output for each accepted program: the order and the count of the evaluations, each receiver form, a value class getter that stores, a lambda with a capture as the value with a collection in the arguments, an async function, a generator, an exception in the getter and in the value, `using` |
| `check` of 1,307 files of the corpus and the examples, against the pin | Differences: `a534` and `r592` only |
| The LIR text snapshot and each golden | Not moved |
| `compiler/tests/getter_call.rs` | 9 tests |

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
3 MINOR, open (§381.6).

`tools/gate.sh full` on the tree before this record:

```text
gate full 4b6956eb65fc4fdfc97ac5b400b707735bb88798 dirty:19 debug 4486/0/10 release 4463/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 381.6 Open

1. *(realistic)* A call of a getter of a nullable function type
   after a null test is S100, with the class of a form that `tsc`
   rejects. `tsc` accepts it. A read of a getter has no narrowing,
   at the pin too.
2. The fix text of §221 for a getter call on an element of a
   dynamic array shows the read `t.g;` with no call.
3. No unit test holds a call of a storing getter in a `const`
   lambda (`const f = (): i32 => w.g(1);`). The review measured
   S009.
4. The items of §381.4.
