<!-- §382 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 382. A chain of module constants has a linear check

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 44
(§370.6 item 3) and a review of the backlog at `2b1d3b01`.

Problem, measured at `6bfded21`: the wall time of `check` with the
debug CLI, median of three runs. Each module has `const k0: i32 =
1;`. Each later declaration is `const kN: i32 = kPrevious + 1;`
(the chain) or `const kN: i32 = 1;` (the control). The entry reads
the last constant.

| Constants | The chain | The control |
|---|---|---|
| 125 | 0.100 s | 0.013 s |
| 250 | 0.354 s | 0.021 s |
| 500 | 1.348 s | 0.038 s |

1. **The time of the chain is quadratic in its length.** A table of
   constants where each is the one before plus a step is a usual
   form of a generated module and of a set of flags.
2. **A profile of the review** (800 declarations, one second): 358
   of 363 checker samples were in `ModuleRouteScan::resolve`
   (`compiler/src/check/init_effects.rs`), and 338 of them in
   `ModuleValueFlow::solve`
   (`compiler/src/check/init_effects/values.rs`). The resolver
   calls the solver before it reads the targets of indirect calls,
   also when the route has none. The solver reads each recorded
   source of a value when the flow has a change. Not measured again
   by the contract owner; the round measures it first.
3. **The evaluation of a numeric constant has a record of its own**
   (`compiler/src/check/mirror_constant.rs`). It is not the cause.

### 382.1 Rules

1. **The check of the order of module initializers does work in
   proportion to the reads and the calls of each initializer.** A
   chain of N constants with no call has a cost that is linear in
   N.
2. **The value flow of function values is solved only when a route
   needs the target of an indirect call.** An initializer with no
   indirect call on its routes starts no solve.
3. **Each diagnostic of the order of module initializers
   (§137, §241, and §332) keeps its code, its
   position, and its route text.** The rule holds for an indirect
   call through a function value that reads a later global, after a
   chain of constants.
4. **No output changes**: each accept entry keeps its golden, and
   each reject entry keeps its first diagnostic.

### 382.2 Acceptance

1. **The measurement first.** The round repeats the table and the
   profile on its machine and states the cause. If the cause is not
   that of problem 2, the round stops and reports it.
2. **A count test** in the convention of
   `compiler/src/check/body_check_cost.rs` or of the existing cost
   tests of `init_effects.rs`: the count of solves, or of the unit
   visits of the solver, for a chain of 100 and of 200 constants.
   The count for 200 is at most 2.2 times the count for 100. The
   test fails with the change removed; the round shows that.
3. **A test of rule 3**: a chain of 50 constants, then a `const` of
   a function type that holds a function that reads a later global,
   then a call of that value in an initializer. The diagnostic has
   the code, the position, and the route of the same program with
   no chain. A control with the later global before the call is
   accepted.
4. **The existing tests of `init_effects`** pass with no change of
   an expectation. If one needs a change, the round stops and
   reports it.
5. **The table after the change**, with the same method. The chain
   of 500 is at most 5 times the control of 500.
6. `check` of each `.ts` file of the corpus and the examples gives
   the output of the pin binary.
7. `tools/gate.sh full` passes.

### 382.3 Sections this one amends

- §370.6 item 3 closes.

### 382.4 Not in this section

- The cost of the solver for a module with many indirect calls.
- The cost of a chain of `bind` mirror constants (§364, §365).
