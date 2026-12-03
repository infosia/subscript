<!-- §399 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 399. A called lambda passed to a callback built-in

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 16 and
the backlog review at `b718da2f` (rank 4).

Problem, measured at `ee34bf53` with `tsc` 5.9.2. Each program is in a
function with `let n: i32 = 0; const xs: i32[] = [1, 2, 3];`. `tsc`
accepts each row.

| Statements | This checker |
|---|---|
| `xs.forEach((x: i32): void => { n += x; });` | accepts |
| `const bump = (x: i32): void => { n += x; }; bump(1);` | accepts (§387) |
| `const bump = (x: i32): void => { n += x; }; xs.forEach(bump);` | S009 |
| `const add = (x: i32): i32 => { n += x; return x * 2; }; xs.map(add);` | S009 |
| `const keep = (x: i32): boolean => { n++; return x > 1; }; xs.filter(keep);` | S009 |
| `const g = bump; xs.forEach(g);` | S009 |
| `xs.forEach(bump); const k = bump;` | S009 |
| an async `bump` passed to `forEach` | S009 |
| `new Bag().forEach(bump)` with a user method `forEach` | S009 |

1. **§374 makes a lambda literal written directly as the callback
   argument of a callback built-in a staying lambda**: the built-in
   calls it only during the call, so it can capture a binding by
   reference.
2. **§387 makes a `const` lambda whose each use is a callee a called
   lambda**, with the same capture rules.
3. **§387 rule 2 makes an argument a use that is not a call**, also
   the argument of a callback built-in. The built-in calls the value
   only during the call, as it calls a literal there, so this use
   keeps each fact that §387 needs.

### 399.1 Rules

1. **A use of a called lambda can be the callback argument of a
   callback built-in** (§374 rule 2), written as the name of the
   `const` with nothing around it. The lambda stays a called lambda
   (§387 rule 1).
2. **Such a use is a call of the lambda at the position of the
   built-in call** for §387 rules 5 to 7: its write set ends each
   non-null fact of a binding of the set, and the loop summary reads
   it as a store.
3. **Each other use keeps §387 rule 2**: a copy, a store, a return, an
   argument of a user method or a function, and an argument of a
   callback built-in in a lambda that is not staying and not called.
4. **An async lambda is not a called lambda** (§387 rule 1), so an
   async `const` passed to a callback built-in keeps its rule.
5. **The three tiers agree.** The value that the built-in receives is
   the function value of the called lambda, with its environment of
   §387.

### 399.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 gets
   S009.
2. **An accept entry**, `corpus/accept/a545-a-called-lambda-passed-to-a-callback-built-in.ts`,
   `js-comparable: yes`: `forEach`, `map`, `filter`, `some`, `find`,
   `reduce`, and a sort compare function, each with a named writer
   that changes an outer `let`; a read of the binding after the call;
   a loop with the call; the golden checked by hand and against
   `node`.
3. **Reject entries** with their measured `tsc` header: a copy passed
   to `forEach`; a user method `forEach`. Each other row of the table
   keeps its result.
4. Unit tests, each with a control of the same shape: rules 1 to 4; a
   non-null fact of a binding of the write set ends at the built-in
   call (S011 or S100 after it, as after a direct call).
5. Each other accept entry keeps its golden.
6. `tools/gate.sh full` passes.

### 399.3 Sections this one amends

- §387 rule 2; §374 rule 2 (a named callback).
