<!-- §444 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 444. A method that writes `this` is rejected on a value that no place holds

*(Added 2026-12-30.)* Origin: backlog item 100. The owner
selected the form on 2026-12-30.

Problem, measured at `7a9f3712`. `V` is a `@ValueType` class
with `x: i32 = 0`, `bump(): void { this.x += 1; }`, and
`bumped(): i32 { this.x += 1; return this.x; }`. `H` is a
reference class with `v: V` and `getv(): V { return this.v; }`.
`tsc` accepts each row.

| Statement, then `h.v.x` | Here | `node` |
|---|---|---|
| `h.getv().bump();` | `0`, no diagnostic | `1` |
| `(c ? h.v : d).bump();` | `0`, no diagnostic | `1` |
| `h.getv().bumped();` | `0`, no diagnostic | not run |
| `const f = (): void => h.getv().bump(); f();` | `0`, no diagnostic | not run |
| `mk().bump();` (`mk` gives a new `V`) | no effect | no effect |
| `h.getv().x = 5;` | S100 "this write changes a copy" (§218.1 rule 12a) | |
| `h.v.bump();` `h.arr[0].bump();` | `1` | `1` |
| `h.getq()?.bump();` (`getq(): V \| null`) | `1` | not run |

A call result of a value class is a copy (C2). The method
writes the copy, and nothing reads it. The store in the same
position is rejected; the method call is not.

### 444.1 Rules

1. **A method of a `@ValueType` class *writes `this`*** if its
   body, or a lambda in its body, holds one of these:
   - a store (plain, compound, increment, decrement) whose
     place starts at `this` and stays in value storage;
   - a call of a method that writes `this`, where the
     receiver is `this` or a place that starts at `this` and
     stays in value storage (`this.m()`, `this.w.inc()`).

   Value storage is the storage of §218.1 rule 12a: a value
   class, a `FixedArray`, and an iteration result. A store
   through a reference class, a dynamic array, or a
   `V | null` box that the path crosses is not a write of
   `this`. A store through a copy (`const t = this; t.x = 5;`)
   and a pass of `this` as an argument are not a write of
   `this`.
2. **A receiver is *a value that no place holds*** by the walk
   of §218.1 rule 12a. The walk goes down field and index
   steps while the object is value storage. A local, a
   global, `this`, a reference class, a dynamic array, or a
   `V | null` box ends the walk: the receiver is a place. Any
   other root (a call, a `new`, a conditional, `??`) is a
   value that no place holds. One function decides this for
   the store and for the call.
3. **A call of a method that writes `this`, on a receiver
   that no place holds, is S100 if nothing reads the result**:
   the result type is `void`, or the call is an expression
   statement, or the call is the expression body of a lambda
   whose result is `void`. The text names the method, the
   position of one write in it, and the two fixes:
   ``` `V.bump` writes `this` at F:L:C, and this call runs it on a copy of the `V` result that nothing reads; bind the result to a variable, or call it on the source ```
4. **A call whose result is read stays accepted**
   (`const n = h.getv().bumped();`, `new V().withX(1).withY(2)`
   where each method gives `this` back and the last result is
   read). The write is in the copy that the result comes from.
5. **A method that does not write `this` stays accepted on
   each receiver** (`h.getv().show();`).
6. **In a generic function, the rule holds for each
   instance.** `f().bump()` with `T extends Bump` is S100 for
   an instance where `T` is a value class with such a
   `bump`, and the text names the instance. An instance
   where `T` is a reference class is accepted.
7. **No accepted program changes.** The output of each
   program that the pin accepts and that this section
   accepts is the output of the pin. The fact of rule 1 is
   not a cost of a program that has no such call: one walk
   of the checked program finds the calls of rule 3, and the
   walk of the method bodies runs only if one exists.

### 444.2 The form

The fact of rule 1 needs the checked bodies of all methods, so
the check is a pass over the checked program, as §221 is. The
pass reports each site of rule 3 at once. The fact is derived
from the bodies. The check of rule 3 compares it with the
receiver walk of rule 2, which the store check derives
separately.

### 444.3 Acceptance

- A reject entry, Red at the pin (the pin runs it): the forms
  of the first four rows of the table, a nested write
  (`deep(): void { this.w.n = 9; }`), a write through
  `this.m()`, a write in a lambda of the body, and a nested
  receiver (`h.getv().w.inc();`). Its header states what
  `tsc` does, measured.
- An accept entry: rules 4 and 5, the place receivers (a
  local, a field, an array element, a `V | null` box through
  `?.` and after a null test, `this`), a method that stores
  through a copy, and a method that passes `this`. Three
  tiers give the golden. The entry is `js-comparable` where
  `node` agrees; if it is not, it cites C2.
- A unit test for each public item. A test of rule 1 builds
  each write form and each form that is not a write, and
  compares with a list written by hand.
- A test of rule 6 with one value-class and one
  reference-class instance.
- `check` of `corpus/` and `examples/`, and `run` of the accept
  and trap entries: each file that differs from the pin. A
  corpus or example file that rule 3 rejects is a finding;
  the report lists each and does not change it.
- Cost: `check` of `corpus/accept` (all files), best of 5,
  against the pin.

### 444.4 Not in this section

- A copy that a binding holds: a parameter, a `const` copy, a
  `for…of` binding (W004 covers the store form;
  `specs/blocks/warnings.md`).
- A method of a reference class.
