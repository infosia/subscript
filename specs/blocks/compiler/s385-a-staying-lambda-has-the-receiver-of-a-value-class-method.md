<!-- §385 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 385. A staying lambda has the receiver of a value class method

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 58
(§375.4, the first item) and a review of the backlog at
`2b1d3b01`.

Problem, measured at `c95849b3` with `tsc` 5.9.2. Each program is a
method of `@ValueType class V { n: i32 = 0; … }`. `tsc` accepts
each row.

| Method body | This checker |
|---|---|
| `xs.forEach((x: i32): void => { this.n += x; });` | S100 |
| `return xs.reduce((acc: i32, x: i32): i32 => acc + x + this.n, 0);` | S100 |
| `xs.forEach((x: i32): void => { this.bump(); });` with a method `bump` that stores | S100 |
| `return ((): i32 => this.n + 1)();` | S100 |
| `return (): i32 => this.n;` | S100 |
| The first row in a class with no `@ValueType` | accepts |

1. **The rejection has one reason**: a lambda captures a value by
   a copy, and a store to a copy of the receiver has no effect
   (C24 row 15). The check rejects each `this` in a lambda of a
   value class method.
2. **A staying lambda does not need a copy.** It runs only during
   its call, and §374 gives it the address of a binding of its
   function. In a method of a value class, `this` is the address of
   the receiver (§68).
3. **The first four rows are usual loops** in a method that reads
   or changes its object.

### 385.1 Rules

1. **In a method of a value class, a staying lambda (§374 rule 1)
   can read and store through `this`.** The lambda has the address
   of the receiver. A read and a store in the lambda use the
   storage of the receiver, and the caller reads the result after
   the method returns.
2. **The capture crosses only staying lambdas** (§374 rule 4). If a
   lambda that is not a staying lambda is between the method and
   the use, `this` is rejected with the site and the message of
   today. The message gives the form of rule 1.
3. **A method that stores through `this` in a staying lambda stores
   through `this`** for §375 rule 4: a call of the method is a
   path store of its receiver.
4. **The rule of §221 holds for the body of the lambda**: a call of
   the method on an element of a dynamic array is rejected if the
   method, with its lambdas, can move an array of that element
   type.
5. **The rule holds for a method and a getter.** A constructor, an
   async method, and a generator method keep the rejection.
6. **A lambda in a default value of a parameter keeps its
   rejection.**
7. **The form**: the capture record of `this` states the capture by
   address, as §374 rule 7 does for a binding. The receiver of a
   value class method is an address and has no frame slot: the
   maker of the lambda puts that address in the environment, and a
   nested staying lambda receives the same address. In the lambda,
   `this` is that address, and each read and store through it has
   the lowering of the method. The verifier of
   §374 holds the rule for the receiver: an address of a receiver
   is not in a function with an owned environment, an async
   function, or a generator.
8. **The three tiers agree.**

### 385.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S100 at each `this` in a lambda.
2. **An accept entry**,
   `corpus/accept/a536-a-staying-lambda-in-a-value-class-method.ts`,
   `js-comparable: no C2`: the first four rows; a nested staying
   lambda; `map`, `sort`, and `Map.forEach` as the built-in; a
   getter; a receiver that is a local, a field of a reference
   class, and an element of a `FixedArray`, with the value that the
   caller reads after the call; a nested value class field
   (`this.inner.n += x`). The golden is checked by hand, and against
   `node` with a shim for the decorator: each line that differs is
   a copy with a form (C2).
3. **Reject entries**, each with its measured `tsc` header
   (accepts): `r596`, the fifth row (a lambda that the method
   returns); `r597`, a `const` lambda in the method that stores
   through `this`.
4. **A test of the three tiers** in the test of §374 acceptance
   item 4, with no second C build: a store through `this` in a
   callback, read by the caller; a collection in the callback; a
   callback that throws after a store, with the value after the
   `catch`; recursion of the method.
5. Unit tests, each with a control of the same shape that gives the
   other result: each row; rule 2 with a leaving lambda in a
   staying lambda and the reverse; rule 3 (`w.add(xs)` in a `const`
   lambda of the caller is S009 by §375; a method that only reads
   in its lambda is not a store); rule 4 with a `push` in the
   lambda; rule 5 for each member kind; rule 6.
6. A LIR verifier test of rule 7, with a control. If the LIR does
   not carry the fact, the round stops and reports it.
7. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it.
8. **The rejection tables are total** (§154): the witness programs
   and the example of the site show a lambda that stays rejected.
9. The texts that state the rule are correct: the language
   reference, the tutorials, and C24 row 15 (the report lists the
   row for the contract owner).
10. Each other accept entry keeps its golden. The LIR text
    snapshot moves only for a new entry.
11. `tools/gate.sh full` passes.

### 385.3 Sections this one amends

- §375 rule 13 and §375.4, the first item.
- §157 and C24 row 15: a staying lambda in a value class method.

### 385.4 Not in this section

- A constructor, an async method, and a generator method of a
  value class.
- A lambda that is not a staying lambda (a shared cell,
  `backlog.md` item 16).
