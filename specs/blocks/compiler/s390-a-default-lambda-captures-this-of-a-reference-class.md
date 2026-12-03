<!-- §390 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 390. A default lambda captures `this` of a reference class

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 46
(§371.6 item 3) and a review of the backlog at `2b1d3b01`.

Problem, measured at `f4ca08d9` with `tsc` 5.9.2. Each program is a
method of `class H { n: i32 = 3; … }`. `tsc` accepts each row.

| Method | This checker |
|---|---|
| `run(f: () => i32 = (): i32 => this.n): i32 { return f(); }` | S009 |
| The same, and the method returns `f` | S009 |
| `each(xs: i32[], f: (x: i32) => void = (x: i32): void => { this.n += x; }): void { xs.forEach(f); }` | S009 |
| `run(k: i32 = this.n): i32 { return k; }` | accepts |

1. **The message states the reason**: "a lambda in a parameter
   default cannot capture `this`". The reason was that the default
   runs outside the frame of the method.
2. **§371 rule 5a changed the form**: a lambda literal that is the
   result of a default value owns its environment, and the
   environment retains each counted capture. `this` of a reference
   class is a reference: the environment holds it as a lambda that
   leaves holds a reference (§274).
3. **A lambda in the body of a method of a reference class captures
   `this`** (§157). The default is the same capture.
4. **`this` of a value class is an address of the receiver**, and a
   default lambda can leave the method: the rule of C24 row 15 holds.

### 390.1 Rules

1. **A lambda in a default value of a parameter of a method of a
   reference class can capture `this`.** The lambda owns its
   environment (§371 rule 5a), and the environment holds the
   reference of the receiver.
2. **The rule holds for a constructor and a method**, sync and async.
   A static method has no `this`.
2a. **In a constructor, a default lambda that captures `this` is a
    use of `this` as a value** for the check of §157: before each
    field holds a value, a store of it to a field, to an element of
    an array literal, or to a global is rejected, as a store of
    `this` is. A call of it, a call through a local, and an argument
    keep the rule of a call before each field holds a value.
3. **A method of a value class keeps the rejection** (C24 row 15),
   with its message.
4. **The lambda can leave the method**: the method returns it, or
   stores it. The receiver stays alive while the lambda holds it.
5. **The three tiers agree.**

### 390.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S009.
2. **An accept entry**,
   `corpus/accept/a539-a-default-lambda-that-reads-this.ts`,
   `js-comparable: yes`: the first three rows, with calls that pass
   the argument and calls that omit it; a constructor; an async
   method; a default lambda that the method returns, called after a
   collection with no other reference to the receiver. The golden is
   checked by hand and against `node`.
3. **A reject entry stays**: the rejection of a value class method
   with a default lambda that reads `this`. The round names the entry
   or adds `r604` with its measured `tsc` header.
4. Unit tests, each with a control of the same shape that gives the
   other result: rules 1 to 4; rule 2a with a store to a field, to
   an array literal, and to a global before the last field
   assignment (rejected), and the same store after it (accepted).
5. A test of the three tiers for rule 4: the lambda that the method
   returns reads a field after the last reference to the receiver is
   dropped and a collection runs; the value is that of `node`.
6. **The rejection tables are total** (§154): the site of the
   default lambda and its examples show a form that stays rejected
   (a value class method).
7. Each other accept entry keeps its golden.
8. `tools/gate.sh full` passes.

### 390.3 Sections this one amends

- §371.6 item 3 closes.
- C24 row 15 and C5: a default lambda of a reference class method.
