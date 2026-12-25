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
