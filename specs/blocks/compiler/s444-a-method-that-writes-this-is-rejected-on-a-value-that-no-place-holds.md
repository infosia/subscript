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
   that no place holds, is S100 if nothing reads the result
   and the method has no other effect (rule 3a).** Nothing
   reads the result if the result type is `void`, or the
   call is an expression statement, or the call is the
   expression body of a lambda whose context gives it the
   result `void`. The text names the method, the position of
   one write in it, and the two fixes:
   ``` `V.bump` writes `this` at F:L:C, and this call runs it on a copy of the `V` result that nothing reads; bind the result to a variable, or call it on the source ```
3a. **A unit (a method, a function, a lambda, a
   constructor) *has no other effect*** only if each store
   and each call in it is one of these:
   - a store to `this` (rule 1) or to *own value storage*: a
     local or a parameter of the unit whose storage is a
     scalar, a value class, or a `FixedArray`, on a path that
     stays in value storage. A local that holds a `V | null`
     box, a reference class, a dynamic array, a `Map`, a
     `Set`, or a function value is not own value storage;
     a name with two declarations in the unit is own value
     storage only if each declaration is;
   - a call of a method that writes `this`, where the
     receiver is `this` or own value storage and the method
     has no other effect;
   - a call of a method that does not write `this`, of a
     function, of a static method, of a constructor, or of a
     lambda that the unit declares, where the callee has no
     other effect;
   - a numeric function of `Math` other than `Math.random`.

   Each other store and call is an effect, and so are a
   `throw`, an `await`, a `yield`, and each form that the
   check does not know. A trap is not an effect. One walk gives the root of a place
   and of a receiver for rule 1 and for this rule. The rule
   states what a unit can hold, not what an effect is: a
   form that the list does not name is accepted, never
   rejected. *(Added 2026-12-30 after the first review.
   Rule 3 with no such condition rejected
   `new Rng(7).shuffle(a)`: the method reads the state that
   it writes and stores into `a`. Changed the same day after
   the second review: a list of effects did not name a call
   of a writing method on an array element, nor a store
   through a local that holds a box, and rejected right
   programs.)* A method with another effect is accepted on
   each receiver; its writes of a copy have no diagnostic.
4. **A call whose result is read stays accepted**
   (`const n = h.getv().bumped();`, `new V().withX(1).withY(2)`
   where each method gives `this` back and the last result is
   read). The write is in the copy that the result comes from.
5. **A method that does not write `this` stays accepted on
   each receiver** (`h.getv().show();`).
6. **In a generic function, the rule holds for each
   instance.** `f().bump()` with `T extends Bump` is S100 for
   an instance where `T` is a value class with such a
   `bump`, and the text names the instance. A generic class
   and a generic method name the instance too. One source
   position gives one diagnostic. An instance
   where `T` is a reference class is accepted.
7. **No accepted program changes.** The output of each
   program that the pin accepts and that this section
   accepts is the output of the pin. The fact of rule 1 is
   not a cost of a program that has no such call: one walk
   of the checked program finds the calls of rule 3, and the
   walk of the method bodies runs only if one exists.

### 444.2 The form

The facts of rules 1 and 3a need the checked bodies of all
units, so the check is a part of the pass of §221
(`check/element_receiver.rs`, `element_receiver_effects.rs`).
It uses the one walk of that pass and its call graph. The
pass reports each site of rule 3 at once, in source order
with the diagnostics of §221.

- `place_root` gives the root of a place and of a receiver.
  `root_class` gives `This`, `OwnValue`, or `Outside`.
- The fact of rule 1 is complete before the fact of rule 3a.
  Each of them runs only if a site of rule 3 exists.
- A local of the checked program has a name and no
  declaration identity. The pass keeps each declaration of a
  name in a unit.
- `value_temporary` (`check/expr/assign.rs`) decides rule 2
  for the store check and for the call check.
- The rejection site is `MethodWritesValueTemporary`.

### 444.3 Acceptance

- A reject entry, Red at the pin (the pin runs it): the forms
  of the first four rows of the table, a nested write
  (`deep(): void { this.w.n = 9; }`), a write through
  `this.m()`, a write in a lambda of the body, and a nested
  receiver (`h.getv().w.inc();`). Its header states what
  `tsc` does, measured. A test compares the full list of its
  diagnostics with a list written by hand.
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

### 444.4 Open

1. A method with another effect is accepted on a value that
   no place holds, and its writes of the copy have no
   diagnostic (`h.getv().bumpAndLog();`). `node` changes
   `h.v` there. This is the price of rule 3a.
2. A write is lost with no diagnostic where the call is a
   part of a discarded expression (`h.getv().bumped() + 1;`),
   and in a lambda whose result type is inferred and not
   `void`. Contrived.
3. A method whose lambda writes `this` is rejected by rule 3
   only if no lambda of the same function type in the program
   has an effect: a call of a function value has one edge for
   each type (§221). The miss is an accepted program.
4. A store to a captured local counts as an effect, because
   the checked program does not say which unit owns the
   local. The miss is an accepted program.
5. `(): void => new V().bumped()` with a written `: void` is
   S100 "a void function cannot return a value" before this
   check.
6. At the pin too: an element of a fresh dynamic array
   (`[new V()][0].bump()`, `h.arr.slice(0)[0].bump()`) and
   `new R().v.bump()` lose the write, and the store in that
   place is accepted. Backlog item 108.
7. A method whose one visible act is a trap
   (`pick(a: i32[], i: i32): void { this.x = a[i]; }` with an
   index out of range) is S100 on a temporary. Contrived.
8. Not run by a review: the tree of round 4; the ship tier
   outside `a631` and about ten programs; a host mirror
   class (tests only); a foreign call (tests only).

### 444.5 Phase Review

Four jobs of the coding agent and three reviews. The form of
rule 3 changed two times; each change was an error of the
contract.

- Round 1 built rules 1, 2, and 3 with no rule 3a. Review 1
  (about 700 programs): CRITICAL 0, MAJOR 1, MINOR 4. No
  missed form of rule 1 in 55 forms. The store check and the
  call check agree on 228 programs. MAJOR: a method that
  reads the state that it writes and has another effect was
  rejected (`new Rng(7).shuffle(a)`; the pin and `node` print
  `2,3,4,1`). Rule 3a.
- Round 2 built rule 3a as a list of effects. Review 2:
  MAJOR 2, MINOR 4. 438 programs with other effect kinds
  were right. MAJOR: the list did not name a call of a
  writing method on shared storage (`ps[i].place(…)`, 41
  bodies) nor a store through a local that holds a box (19
  bodies), and each was rejected. Rule 3a now states what a
  unit with no other effect can hold.
- Round 3 built that form with one walk. Review 3: MAJOR 1,
  MINOR 5. The review removed the rejected statement from
  each program that the pin runs and that is rejected, and
  compared the output of the pin: 180 new programs of 529
  bodies and the 344 earlier ones are equal; no miss of the
  list. MAJOR: the pass kept one type record for each local
  name of a unit, so a box local and a later value local of
  one name gave "own value storage" for the box (15 body
  forms). Round 2 had it too.
- Round 4 keeps each declaration of a name. 5,396 review
  files on the builds of rounds 3 and 4: 40 verdicts differ,
  each from rejected to accepted, each with a name that has
  two declarations; the output of the 2,125 files that both
  run is equal. `corpus/` and `examples/` against the pin:
  only `r732` differs. `check` of `corpus/accept`: 2.574 s at
  the pin, 2.598 s now.
- No review read the tree of round 4.
- The full gate had exit 0 on the trees of rounds 1, 2, and
  3, each with a MAJOR: no corpus entry calls a method with
  another effect on a temporary. `a631` and the tests of
  `check/method_temporary_tests.rs` hold those forms now.

Gate: `gate full 22a45ef355c7b5e454749859b2a5e5ad47bdb732 dirty:21 debug 4892/0/10 release 4869/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.

### 444.6 Not in this section

- A copy that a binding holds: a parameter, a `const` copy, a
  `for…of` binding (W004 covers the store form;
  `specs/blocks/warnings.md`).
- A method of a reference class.
