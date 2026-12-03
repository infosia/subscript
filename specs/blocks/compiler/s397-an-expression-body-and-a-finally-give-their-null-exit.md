<!-- §397 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 397. An expression body and a `finally` give their null exit

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§386.4) and the backlog review at `b718da2f` (rank 6).

Problem, measured at `c7dcd9e8` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }` and `class H { a: A | null = new A(); }`.
Each statement comes before `if (h.a !== null) { return h.a.x; }`.

| Statement | This checker | `tsc` |
|---|---|---|
| `((): A \| null => (h.a = null))();` | accepts | TS2339 |
| `const r = ((): A \| null => (h.a = null))();` | accepts | TS2339 |
| `((): boolean => (h.a = null) === null)();` | accepts | TS2339 |
| `((): i32 => { try { return 1; } finally { h.a = null; } })();` | accepts | TS2339 |
| `((): void => { h.a = null; })();` | S011 | TS2339 |
| `((): A \| null => { return (h.a = null); })();` | S011 | TS2339 |
| `((k: H): A \| null => (k.a = null))(h);` | accepts | accepts |

1. **§386 gives the caller the null fact of a sync lambda called at
   once** if the fact holds at each normal exit of its body.
2. **An expression body has one normal exit**, the end of the
   expression. The checker makes a return for it and does not
   collect its exit, so the body gives no fact. The first three rows
   break design invariant 5.
3. **A `return` in a `try` with a `finally`** leaves through the
   finalizer. The exit of §386 is the flow before the finalizer, so a
   store in the finalizer gives no fact. The fourth row breaks design
   invariant 5.

### 397.1 Rules

1. **The end of an expression body is a normal exit** of §386 rule 1,
   with the facts after the expression.
2. **A `return` that leaves through a `finally` has the facts at the
   end of each finalizer that it runs**, as its exit of §386 rule 1.
   A finalizer that ends in a `return`, a `throw`, or a `break` out
   of the lambda gives its own exit.
2a. **The form records a return edge** as it records a `break` edge
    (`compiler/src/check/exception.rs`): a `return` in a `try` with a
    `finally` carries its facts to the entry of the finalizer. The
    finalizer is checked one time, with the join of each edge that
    enters it (the normal end of the `try` and of each `catch`, and
    each return edge). The exit of such a `return` is the facts at
    the end of the outermost finalizer that it runs. A fact at that
    end holds on each entry edge, so it holds on the return edge.
3. **§386 rules 2 to 8 hold for these exits.** A place of the lambda
   (a parameter, a local) gives no fact to the caller.

### 397.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first
   four rows (one entry each, or fewer entries with one read each),
   S011 at the read.
3. **An accept entry**, `corpus/accept/a543-an-expression-body-and-a-finally.ts`,
   `js-comparable: yes`: the last row; a store of a non-null value in
   an expression body and the read after it; a `finally` that stores
   a non-null value; the golden checked by hand and against `node`.
4. Unit tests, each with a control of the same shape: rule 1 in a
   statement, an initializer, and an operand; rule 2 with one and two
   finalizers, and a finalizer that returns; rule 3 with a
   parameter and a shadowed name.
5. Each other accept entry keeps its golden.
6. `tools/gate.sh full` passes.

### 397.3 Sections this one amends

- §386 rule 1 and §386.4 items 3 and 4.

### 397.4 Phase Review

Form.

- The end of an expression body is a normal exit of §386 rule 1,
  through the collector of an explicit return, also for a `void`
  result (`compiler/src/check/expr/lambda.rs`).
- A `return` in a `try` with a `finally` is held as an edge until its
  finalizers end (`compiler/src/check/exception.rs`). The finalizer is
  checked one time with the join of its entry edges. The exit of the
  `return` is the facts at the end of the outermost finalizer
  (`compiler/src/check/null_exits.rs`).
- No lowering changes.

Measured.

| Item | Result |
|---|---|
| `r613`–`r616` at the contract pin | Accepted; `tsc` TS2339 each |
| `r613`–`r616` now | S011 at the read |
| `a543` now: interpreter, development tier, ship tier, `node` | Equal, 3 lines, each checked by hand |
| `compiler/tests/null_exit_of_an_expression_body.rs` | 18 programs, each negative case with its code and line, each rule-3 case with a control that gives S011 |
| The review: about 90 programs with a `try`, a `finally`, and a `return` outside a lambda called at once | The diagnostics of the pin, byte for byte |
| The review: lambdas called at once | 20 forms changed from accepted to S011, each TS2339 in `tsc`; none changed to accepted |
| 1,339 `.ts` files under `corpus/` and `examples/` against the pin | Only `r613`–`r616` differ |

The rounds ran on codex. The first round stopped: the form had no
return edge through a finalizer, and rule 2a was added.

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 3
MINOR.

- MINOR, fixed: an expression body with a `void` result gave no exit;
  the rule-3 tests could not fail (the store and the read were on two
  places) and had no firing control; the negative tests did not assert
  the code.
- MINOR, open: items 1 and 2 of §397.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 1fd8ceeb1694f4f4aa6a2e7b93b36453957d5381 dirty:13 debug 4552/0/10 release 4529/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 397.5 Open

1. *(Closed by §401, 2026-12-04.)* A store of `null` in the body of a `try` with a `finally` gives no
   null fact after the statement, and the read after it is accepted;
   `tsc` gives TS2339. A `return` in that body after the store gives
   no fact either. Older than this section (backlog item 66).
2. A lambda called at once in a default value of a parameter, with an
   expression body that stores `null` to a global, gives a fact to the
   body of the function: a read there is S011, and `tsc` accepts it.
   The block body had the same result at the pin.
