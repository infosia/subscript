<!-- §425 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 425. A method call finds its method by a keyed table

*(Added 2026-12-27.)* Origin: backlog item 75, a finding of the
Phase Review of §424.

Problem, measured at `10bad6b2` (release CLI, arm64, user
seconds). A module has K classes with N methods in total, N
functions that each call two methods, and one call of each
function:

| Methods | Classes | `check` | `emit` | `run` |
|---:|---:|---:|---:|---:|
| 500 | 25 | 0.03 | 0.09 | 0.20 |
| 1,000 | 50 | 0.06 | 0.19 | 0.47 |
| 2,000 | 100 | 0.13 | 0.40 | 1.34 |
| 1,000 | 1 | 0.06 | | 1.01 |

1. **Many methods in one class cost more than the same methods
   in many classes.** 1,000 methods in one class take 1.01 s to
   run and 0.77 s to emit, against 0.47 s and 0.19 s for 50
   classes. The development tier pays it at each start and at
   each reload.
2. **Cause.** The stages after the checker find the function of a
   method by its id with a search of each class and each method,
   for each method call: `declared_method_function` and
   `target_can_raise` of the LIR verifier, `method_function` of
   the C emitter and of the JIT lowering, and the interpreter.
   The LIR lowering clones the class definition, with each method
   body, for each method call (`resolve_method_call`) and for each
   `new` (`construct.rs`). The LIR verifier, the LIR lowering, and
   the JIT lowering search each field of each class for a field
   by its id at each field access. With N classes of 10 fields
   and N functions of 20 field reads, `emit` takes 0.48 s, 1.21 s,
   and 3.48 s for N of 500, 1,000, and 2,000; the same module with
   locals in place of the fields takes 0.24 s, 0.50 s, and 1.07 s.
   The JIT lowering computes the layout of the closures of the
   module again for each function. The trap site question builds
   a list of each class for each expression.
3. **The source does not show the cost.** The cost of one call
   depends on the count of the other methods of the class and of
   the module (core principle 16).
4. **The growth of `run` with the size of this module has another
   cause.** `run` takes 2.3 and 2.8 times the time for two times
   the methods. Timers of the stages name the native compile of
   the large functions of the module: 36 ms, 141 ms, and 667 ms
   for the three sizes. The `main` of this module holds one call
   for each method. That is a property of the measured module and
   of the code generator of the development tier, and it is not
   in this section (§425.3).

### 425.1 Rules

1. **A stage that finds the function of a method by its id reads
   a keyed table.** The table has one entry for the constructor
   and for each method of each class. The stage builds it one
   time for a module. This covers the LIR verifier, the C
   emitter, the JIT lowering, the interpreter, and each other
   stage of the two tiers that searches the classes for a method
   inside a walk of the instructions. The same holds for a
   field by its id in the LIR verifier, the LIR lowering, and the
   JIT lowering, and for a fact that is the same for each
   function or each expression of a module (the layout of the
   closures, the list of the handle classes): the stage computes
   it one time. A stage that adds a class after it built a table
   adds the fields of that class to the table.
2. **The LIR lowering borrows a class definition.** It does not
   clone a class definition or a method body to resolve a call or
   to lower a `new`.
3. **A lookup gives the function that the search gave.** If two
   entries have the same id, the table gives the first one. No
   result changes: no diagnostic, no LIR, no emitted C, and no
   output of a program.
4. **The scan of §424 covers these searches.** The test
   `compiler/tests/function_lookup_totality.rs` reports a search
   of the classes of a module for a method (`find`, `find_map`,
   `position`, and `any` after an iteration of `.classes` that
   reads the methods or the constructor), with the allow table of
   §424.

### 425.2 Acceptance

1. The scan of rule 4 fails with one of the stages on the search
   again (Red, shown for the C emitter and for the LIR verifier).
   Each site that stays has a row with its reason.
2. The table of the problem measured again, with the pin CLI and
   the new CLI. `emit` and `run` of 1,000 methods in one class
   take less than half of the time at the pin, and no `emit` or
   `run` row is slower. `emit` of the field module with N of 2,000
   takes less than two times `emit` with N of 1,000.
3. `subscript check` of each file of `corpus/` and `examples/`,
   and `subscript emit` of each top-level file of `corpus/accept`
   that the pin can emit: no result and no emitted byte differs
   from the pin.
4. The LIR snapshot does not move, and no golden moves.
5. `tools/gate.sh full`: exit 0.

### 425.3 Not in this section

- The time of the interpreter for one method call at run time,
  beyond the lookup of rule 1.
- The native compile time of one large function in the
  development tier.
- One JSON helper for each type and direction (backlog item 73).
