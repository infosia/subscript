<!-- §412 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 412. An optional parameter passes its absence on

*(Added 2026-12-25.)* Origin: §406.5 items 1, 3, and 4 (backlog
item 69).

Problem, measured at `0c6614ca` with the debug CLI. `tsc` accepts
each program (measured, with the prelude).

| Form | Result of `check` |
|---|---|
| `function f(size?: u64) { return g(size); }`, where `g(size?: u64)` | S100: a read needs the presence fact |
| `g(undefined)` | S012 |
| `const s: u64 = size ?? 7;` | S100: a read needs the presence fact |
| `size ??= 7;` | S100: a read needs the presence fact |
| `class C implements I { m(a?: u64) … }`, where `I` has `m()` | S100: a type mismatch |

1. **A wrapper function cannot pass an optional argument on.** It
   needs one call for each combination of present arguments: two
   optional parameters need four calls.
2. **A call cannot omit an optional argument before a passed one.**
   `g(1, undefined, 4)` is the only spelling, and it is S012.
3. **The default of an absent parameter needs the conditional
   form**, `x !== undefined ? x : d`. `tsc` users write `x ?? d`.
4. **In `node`**, `g(undefined)` is equal to `g()`, and
   `undefined ?? 7` is 7 (measured).

### 412.1 Rules

1. **An optional parameter with no presence fact is a legal
   argument at an optional parameter position of the same type
   `T`.** The call passes the presence of the caller and its value.
   No test runs. With the fact, the argument is a value of type `T`,
   as before.
2. **`undefined` is a legal argument at an optional parameter
   position.** The parameter is absent, as with an omitted argument.
   The position can have a passed argument after it.
3. **`x ?? d`, with an optional parameter `x` of type `T` and a `d`
   of type `T`, has type `T`.** It evaluates `d` only if `x` is
   absent. It is equal to `x !== undefined ? x : d`.
4. **`x ??= d` assigns `d` if `x` is absent.** After the statement
   `x` has the presence fact. It is equal to
   `if (x === undefined) { x = d; }`.
5. **A class method can have optional parameters after the
   parameters of the interface member that it implements.** A call
   through the constraint with the arguments of the interface member
   omits them.
6. **Each other read with no fact stays rejected** (§406 rule 4). An
   optional parameter at a position that is not an optional
   parameter of type `T` is such a read.
7. **The S012 message of `undefined` names the accepted argument
   form**: an argument at an optional parameter position.
8. **The cost does not change**: one boolean for each optional
   parameter of a call (§406 rule 6). The LIR and the tiers read no
   new fact.

### 412.2 What does not change

- An optional parameter with no fact at a required parameter position
  stays rejected. `tsc` rejects it (TS2345, measured).
- An `undefined` argument at a required parameter position stays S012.
  `tsc` rejects it (TS2345, measured).
- A parameter with a default is not an optional parameter position.
  An optional parameter with no fact, and an `undefined` argument,
  stay rejected there. `tsc` accepts each (measured). The call needs
  a test of the presence and a call of the default function.
- `x ?? d` where `d` is an optional parameter with no fact stays
  rejected: the result has no type `T` (§406 rule 5).
- An optional parameter of type `u64` at an optional parameter
  position of type `f64` stays rejected. No conversion is implicit.
- `x ?? d` and `x ??= d` on an optional parameter with the presence
  fact stay rejected: the operand has the type `T`, which is not
  nullable. `tsc` accepts each (measured).
- A program with none of the forms of rules 1 to 5 has the HIR, the
  LIR, and the output of the pin.

### 412.3 Acceptance

Red first, at the pin, for each item that states it.

1. An accept entry `a557`, `js-comparable: yes`. A wrapper with two
   optional parameters passes each on, and the calls give the four
   combinations. One call passes `undefined` before a passed
   argument. One body has `x ?? d`, and one has `x ??= d`; each is
   called with no argument and with `0`. The call kinds are a
   function, an instance method, a static method, a constructor, and
   an async function. The types are `u64`, an enum, and a
   `@ValueType` class. One class implements an interface member with
   fewer parameters (rule 5), and a call through the constraint
   prints that the parameter is absent. Red at the pin: S100 and
   S012.
2. Reject entries, each with its measured `tsc` header. `r641`
   changes to an `undefined` argument at a required parameter
   position. New entries: an optional parameter with no fact at a
   required parameter position; an optional parameter with no fact
   at a position with a default; `x ?? d` where `d` is an optional
   parameter with no fact.
3. Unit tests on the HIR. Rule 1: the presence argument of the call
   is a read of the presence parameter of the caller. Rule 2: the
   presence argument is `false`, and the argument after it is
   passed. Rule 3: `d` is in the absent arm only. Rule 4: a read
   after the statement is accepted, and a control with the statement
   removed is rejected.
4. The totals of §154 and §311 pass: each changed site has its `tsc`
   class, its witness, and its example, and each example of an
   accepted form checks.
5. `check` of each `.ts` file of the corpus and the examples gives
   the output of the pin binary, except the entries of items 1 and 2
   and the witnesses of the changed sites.
6. `tools/gate.sh full` passes. `a557` has an async function, so the
   LIR text snapshot gets the block of `a557`. No other line of a
   golden moves.

### 412.4 Sections this one amends

- §406 rule 2: an `undefined` argument is legal at an optional
  parameter position.
- §406 rule 4: the forms of rules 1, 3, and 4 are not reads that
  need the fact.
- §406 rule 9: the class method can have more optional parameters
  than the interface member.
- §406.5 items 1, 3, and 4 close.
- `specs/blocks/collisions.md` C7 names the forms of this section.

### 412.5 Not in this section

- §406.5 item 2: an optional parameter of a reference type, of a
  lambda, and of a function type.
- §406.5 item 5: the message of an optional field.
- The forms of §412.2 at a parameter with a default.
