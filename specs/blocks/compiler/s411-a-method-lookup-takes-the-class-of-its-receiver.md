<!-- §411 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 411. A method lookup takes the class of its receiver

*(Added 2026-12-25.)* Origin: a downstream defect report of
2026-12-17 (subscript-render, through subscript-typegpu), at
`48ec01ea`.

Problem, measured at `0c6614ca` with the debug CLI. `Id` is a
`@ValueType` class. Each program is accepted by the checker and by
`tsc`.

| Program | Result of `run` |
|---|---|
| `Holder.read(id: Id \| null)`, a later class `Other.read()`, a call `new Holder().read(new Id(0, 1))` | internal error: `implicit coercion signature is invalid: kind=Coerce` |
| The same, with `Other.read(n: i32)` | the same internal error |
| The same, each `read` an `async` method | the same internal error |
| `Holder.read(id: Id)`, a later class `Other.read(id: Id \| null)`, a call of each | internal error: `nullable-to-value conversion requires NarrowNonNull` |
| A class `Stack` with `push(n: i32)`, and `a.push(new Id(0, 7))` on an `(Id \| null)[]` | the first internal error |
| Each program with the second class removed | correct output |

1. **A program with two classes that share a method name stops with
   an internal error**, if one of the methods has a parameter
   `V | null`. The error has no source position. A typical program
   reaches it.
2. **The cause is the lookup of `compiler/src/hir/value_box.rs`.**
   `Signatures::functions` is a map from a `Symbol` to the
   parameters. A method symbol is unique in its class only
   (`Callee::Method`), so the last class in the module gives the
   parameters of each class.
3. **The same lookup takes a class method for a built-in member.**
   The `Callee::Method` arm reads the map before it reads the type of
   the receiver, so `push` on an array gets the parameters of a class
   method `push`.
4. **`compiler/src/hir/nullable_alias_flow.rs` (§407) has a copy of
   the map.** The probes of `A | null` with two classes gave correct
   output. The lookup is wrong in the same way.
5. The LIR verifier (§409 rule 9) stopped each program. No probe gave
   a wrong value.

### 411.1 Rules

1. **The key of a method is the class and the symbol.** A lookup of
   the parameters of `Callee::Method` reads the class from the type
   of the receiver. A lookup of `AsyncCallee::Method` reads its
   `class` field.
2. **A receiver that is not a class never gives a class method.**
   Its parameters come from the operation table (§83), as before.
3. **A function and a constructor keep their lookup.** A function
   symbol is unique in the module. A constructor is found by its
   class.
4. **One definition holds the lookup.** `value_box.rs` and
   `nullable_alias_flow.rs` call the same declared-signature lookup.
   No map from a method symbol alone to its parameters stays in
   `compiler/src/hir/`.
5. **No accepted program changes its output**, except a program that
   stopped with the internal error.

### 411.2 Acceptance

1. **Red first.** An accept entry `a556`, `js-comparable: yes`. It
   has the five forms of the table: two classes with `read`, in each
   order; the `async` form; the `push` form; and the form of §407
   with a string-literal alias `A | null`. Each call prints a value
   that shows the argument. Red at the pin: the internal error.
2. Unit tests on the HIR, in `compiler/src/hir/`. A module has two
   classes with a method of one name, where one parameter is
   `V | null` and the other is `V`. The test asserts a
   `ExprKind::BoxValue` at the first call and no box at the second.
   A second test has the classes in the other order. A third test
   has the `push` form.
3. A search of `compiler/src/` and `codegen/src/` finds no lookup of
   declared method parameters by the symbol alone (rule 4).
4. `tools/gate.sh full` passes. `a556` has an `async` method, so the
   LIR text snapshot (`codegen/tests/lir-goldens/corpus.txt`) gets
   the blocks of `a556`. No other line of a golden moves.

### 411.3 Not in this section

- The positions of §409.7 that stay rejected.
- A source position for an internal lowering error.

### 411.4 Open

1. No test fails if the lookup of `nullable_alias_flow.rs` reads a
   method by its symbol alone. The alias form of `a556` gives correct
   output at the pin. MINOR.
2. `compiler/src/hir/sites.rs` and
   `codegen/src/lir/address_taken.rs` each find the parameters of a
   method with code of their own. Each reads the class of the
   receiver, so each is correct. MINOR.

### 411.5 Phase Review

Form.

- `compiler/src/hir/declared_signatures.rs` holds the declared
  lookup. A method key is the class index and the symbol.
  `value_box.rs` and `nullable_alias_flow.rs` call it.
- A static method is in `module.functions`, with a symbol that names
  its class.

Measured.

| Item | Result |
|---|---|
| Red at the pin, `a556` | three `kind=Coerce` errors and one `NarrowNonNull` error |
| `a556` | dev, ship, interpreter, and `node` equal the golden |
| Unit tests (acceptance 2) | four tests; three are red with a lookup by the symbol alone |
| The LIR text snapshot | the block of `a556` arrives; no other line moves |
| `tools/gate.sh full` | `debug 4624/0/10 release 4601/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0` |
| `tools/hygiene.sh` | exit 0 |

Rounds. Two codex rounds (gpt-6.1-sol, medium), each with no stop:
the form (round 1), and the review items (round 2).

Phase Review: a fresh reviewer read the cumulative diff of round 1.
CRITICAL 0, MAJOR 0, MINOR 5.

- The probes of the review reached no internal error and no wrong
  value: each receiver form, generic classes, a constraint, static
  methods, the built-in member names, async calls, two modules, and
  the ship tier.
- MINOR, fixed. Each class of `a556` had the method `read`, so the
  form with the classes in the other order did not give its own
  error at the pin. Each form now has its own method name.
- MINOR, fixed. Acceptance item 3 stated one lookup. Two more
  lookups read the class (§411.4 item 2). The item now states the
  rule.
- MINOR, fixed. `value_box.rs` read the method two times.
- MINOR, fixed. The texts of the tracking note.
- MINOR, open: §411.4 item 1.
- The corrections of round 2 have no second review.
