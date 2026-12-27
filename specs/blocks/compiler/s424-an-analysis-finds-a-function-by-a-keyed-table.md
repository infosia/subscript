<!-- §424 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 424. An analysis finds a function by a keyed table

*(Added 2026-12-27.)* Origin: backlog item 73, and the
measurement round `specs/tracking/m73-json-check-cost.md`.

Problem, measured at `3a00174a` (release CLI, arm64):

1. **The check time grows with the square of the JSON calls.** A
   module with a chain of 10 classes and 100 `JSON.parse` calls
   takes 0.33 s. 400 calls take 3.05 s. A chain of 20 classes and
   800 `JSON.stringify` calls takes 7.37 s.
2. **Cause.** Each JSON call adds helper functions to the function
   list of the module. The capture analysis and the analysis of
   the raise sites find a function with a linear search of that
   list for each call expression. The two analyses have 77% of
   the check time at 400 calls.
3. **The source does not show the cost.** The cost of one call
   depends on the count of the other calls of the module (core
   principle 16).

### 424.1 Rules

1. **An analysis that finds a function of the module by its
   symbol reads a keyed table.** The table has one entry for each
   function of the list, and the analysis builds it one time for
   each state of the list. This covers the capture analysis
   (`compiler/src/check/capture.rs`), the analysis of the raise
   sites (`compiler/src/raise_sites.rs`), and each other stage of
   the compiler and of the two tiers that finds a function by a
   search of the list inside a walk of the call expressions.
2. **A lookup gives the function that the search gave.** If two
   functions of the list have the same symbol, the table gives
   the first one, as the search did. No result of the compiler
   changes: no diagnostic, no HIR, no LIR, and no emitted C.
3. **A stage that changes the list keeps the table correct.** A
   stage that adds a function after it built the table adds the
   entry, or builds the table again before the next lookup. A
   lookup never reads a table of an older list.
4. **The count of helper functions does not change.** One helper
   for each type and direction is not in this section.

5. **A question about one expression takes the table.** The
   production forms are `Expr::trap_sites_with_lookup` and the
   methods of `FunctionLookup` (`expression_can_raise`,
   `statements_can_raise`). The forms that take a module and
   build a table for one question (`Expr::trap_sites`,
   `Expr::trap_sites_for_reload`, `Module::expression_can_raise`,
   `Module::statements_can_raise`) exist in test builds only.
   Sections §20, §120, §124, and §295 name these functions for
   the rule that they give; the rule is the same.

### 424.2 Acceptance

1. Two tests that read no clock
   (`compiler/tests/function_lookup_totality.rs`):
   - A scan of the production sources of `compiler/src` and
     `codegen/src` reports each linear search of a function list,
     a method list, or a foreign function list. Each site that
     stays is a row of an allow table with its reason. The row
     names the file, the function, the list, the operation, and
     the count. A site with no row fails the test, and a row with
     no site fails it.
   - The calls of each table constructor in the production
     sources equal a fixed list of files and counts. A test of the
     LIR lowering fails for a table that the lowering builds for
     one expression.
   The scan fails if the capture analysis searches the list
   again. Each test states its cost.
2. The times of the table of the tracking note, part A, measured
   again, and the timers of part B for the two analyses.
   `subscript run` of a module with 2,000 and with 4,000 functions
   that each hold two `new` expressions is not slower than at
   `3a00174a`.
3. `subscript check` of each file of `corpus/` and `examples/`:
   no result differs from the CLI of `3a00174a`, stdout and
   stderr included.
4. The LIR snapshot does not move, and no golden moves.
5. A search of the production code of `compiler/src` and
   `codegen/src` for a linear search of a function list by symbol
   or name: each site that remains is listed in the report with
   the reason that it is not inside a walk of call expressions.
6. `tools/gate.sh full`: exit 0.

### 424.3 Not in this section

- One JSON helper for each type and direction (the prototype of
  the tracking note, part D).
- The part of the check time that no timer of the round named.

### 424.4 Open

1. The check time stays linear in the JSON calls with a large
   factor: the chain of 10 classes with 400 `JSON.parse` calls
   takes 0.92 s. Each call makes its own helper functions. One
   helper for each type and direction is backlog item 73.
2. The two tiers, the LIR verifier, and the interpreter find a
   method by its id with a search of each class and each method,
   for each method call (`declared_method_function`,
   `target_can_raise`, `method_function` of the C emitter and of
   the JIT lowering, the interpreter). The LIR lowering clones the
   class definition, with each method body, for each method call
   and for each `new`. Older than this section. Measured: 1,000
   methods in one class with 1,000 callers take 0.86 s to run, and
   2,000 take 2.09 s; the same counts with free functions take
   0.19 s and 0.41 s.
3. `FunctionLookup::new` is public, because the LIR lowering
   builds its table. The test of the constructor calls reports a
   new call site; no type rule forbids one.
4. The reload mode of the lowering has no probe of this section;
   the argument is the same by the code.

### 424.5 Phase Review

Five rounds of the coding agent and two passes of a reviewer with
no context. Pass 1: CRITICAL 0, MAJOR 1, MINOR 5. Pass 2 (rounds 2
and 3 only): CRITICAL 0, MAJOR 0, MINOR 7. No pass found a change
of a result.

| Finding | Fix |
|---|---|
| MAJOR, realistic: round 1 made the form that takes a module build a table, and three sites of `new` in the LIR lowering called it for each expression. `run` of 4,000 functions with two `new` each: 4.55 s at the pin, 6.95 s with round 1. The acceptance of the contract measured `check` only. | Round 2: the sites take the table of the lowering, and rule 5 removes the form from production builds. 4.18 s. |
| The cost test counted the work of the table only, so a consumer on the linear search passed it. | Rounds 3 to 5, with the next row. |
| The time ratio that replaced it had 10% to 18% of headroom in release, one trial of 5.42 against the limit of 5.0 with no defect, and a red ratio that load moves under the limit. | Round 4: two tests that read no clock (acceptance 1). Round 5: a row names a function, not a line. |
| The fixed point of the raise sites built its table in each iteration. | Round 2: one table of indices before the loop. |
| The LIR fact tests built a table for each HIR node: `tests/lir.rs` took 17.3 s in debug against 10.1 s. | Round 4: one table for each walk. 10.6 s. |
| Doc comments named the test-only functions; a field had no comment; `FunctionLookup` had a `Deref` to the module. | Rounds 2 and 4. |
| The searches by id and the clone of a class definition. | Open item 2. |

Measured:

- `subscript check`, user seconds, pin `3a00174a` and the landed
  tree: 10 classes with 100 `JSON.parse` calls 0.31 and 0.20;
  with 400 calls 2.97 and 0.92; 20 classes with 400
  `JSON.stringify` calls 2.15 and 0.66; with 800 calls 7.21 and
  1.37.
- The two analyses, 10 classes with 400 `parse` calls (round 1):
  the capture analysis 1.45 s to 0.22 s, the raise sites 0.89 s to
  0.06 s.
- `check` of the 1,406 files of `corpus/` and `examples/`: no
  result differs from the pin. The reviewer compared the emitted
  files of 518 accept entries byte for byte, and `check`, `run`,
  and `emit` of eight chains of 12 functions whose last link
  throws: no difference.
- Red: with the capture analysis on the linear search the scan
  names `compiler/src/check/capture.rs`, `function`, `functions`,
  `find`. With a table built at a `new` site the lowering test
  names `codegen/src/lir/construct.rs`.
- The cost of the tests in debug: the scan 0.64 s, the
  constructor list 0.55 s, the lowering test 0.04 s.
- `tools/gate.sh full` on the tree of round 5: `debug 4695/0/10
  release 4672/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit
  0`. No reviewer read rounds 4 and 5, which changed tests and
  comments.
- `tools/hygiene.sh`: exit 0.

