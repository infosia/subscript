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

### 424.2 Acceptance

1. A cost test in the form of the cost tests of the tree (for
   example `compiler/src/check/body_check_cost.rs`), for the
   chain of 10 classes: the check of 400 `JSON.parse` calls takes
   less than five times the check of 100 calls. The test fails at
   `3a00174a` (measured ratio: 9.2), and it fails if one of the
   analyses searches the list again. The test states its cost.
   A test of the LIR lowering counts the builds of the table: the
   count does not depend on the count of expressions.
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
