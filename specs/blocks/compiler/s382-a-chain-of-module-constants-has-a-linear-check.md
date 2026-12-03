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

### 382.5 Phase Review

Form.

- `ModuleRouteScan::resolve` calls the solver of the value flow only
  if the route has an indirect call
  (`compiler/src/check/init_effects.rs`). The loop over the indirect
  calls is the only reader of the solved flow, and it runs under
  the same condition.
- The scan records the made values and their order; the solver does
  not. Each change of the solver is an insert in a set, so one
  solve over the sources of that moment gives the result of the
  solves that did not run.

Measured (the debug CLI, median of three runs; the review).

| Program | The pin | After |
|---|---|---|
| The cause: the source visits of the solver for a chain of 100 and of 200 constants | 14,850 and 59,700 | 0 and 0 |
| The chain of 250 | 0.350 s | 0.033 s |
| The chain of 500 | 1.330 s | 0.060 s; the control is 0.037 s |
| The chain of 1,000 | 5.194 s | 0.115 s; the control is 0.070 s |
| The chain of 500 with one indirect call at its end | 1.349 s | 0.068 s |
| A chain where each tenth constant calls a function value, 250, 500, and 1,000 | 0.414 s, 1.577 s, 6.251 s | 0.073 s, 0.215 s, 0.741 s |
| `check` of 17 programs with a function value in an initializer, 10 corpus entries of the initializer order, and 4 programs of two modules | | Equal output |
| The same 27 programs with a chain of 50 constants at each statement boundary (296 files) | | Equal output |
| `check` of 1,307 files of the corpus and the examples | | Equal output and exit status |
| The count test with the change removed | Fails: 14,850 and 59,700 | |

The round ran on codex. Phase Review (a subagent with no context):
no CRITICAL, no MAJOR, 3 MINOR, open (§382.6).

`tools/gate.sh full` on the tree before this record:

```text
gate full 68a3b944c2538131a2b405bd097f413fafa5412b dirty:3 debug 4488/0/10 release 4465/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 382.6 Open

1. *(Closed by §400, 2026-12-04.)* A chain with many indirect calls is not linear: each tenth
   constant with a call of a function value takes 0.741 s for
   1,000 constants, and a double length takes about 3 times the
   time (§382.4).
2. The test of rule 3 does not fail if no solve runs: its callee is
   a `const` that holds a lambda, and that needs no solve. Three
   older tests of `init_effects` fail in that case.
3. *(Closed by §400, 2026-12-04.)* The count test makes its own scan with no summaries. It does not
   run the driver of the check.
4. The test file has a second `cfg(test)` in a module that has one.
