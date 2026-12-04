<!-- §400 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 400. Indirect calls in a chain of module constants have a linear check

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 44
(§382.6 item 1) and the backlog review at `b718da2f` (rank 7).

Problem, measured at `b718da2f` by the backlog review with the debug
CLI (the median of three runs, startup included):

| Typed constants | A plain chain | Each tenth constant calls a function value |
|---|---|---|
| 250 | 0.053 s | 0.135 s |
| 500 | 0.117 s | 0.381 s |
| 1,000 | 0.186 s | 1.283 s |

1. **§382 made a plain chain linear**: the value flow of function
   values is solved only when a route needs the target of an indirect
   call (§382 rule 2).
2. **A chain with indirect calls solves the flow again for each such
   route**, over each source, so the time grows faster than the
   chain: double length gives about 3.4 times the time.
3. **Iteration speed is a goal** (core principle 15): a module of
   game data with a table of handlers is such a chain.

### 400.1 Rules

1. **The value flow of function values is solved one time for a
   module**, or again only for the sources that a change of the flow
   reaches (a work list of dirty sources). A later route reads the
   result.
2. **The work of the check is linear in the reads, the calls, and the
   stores of the initializers** for a chain with indirect calls, as
   §382 rule 1 states for a plain chain.
3. **Each diagnostic of the order of module initializers keeps its
   code, its position, and its route text** (§382 rule 3).
4. **No output changes.**

### 400.2 Acceptance

1. **The measurement first.** The round repeats the table on its
   machine, with a count of solves, of source visits, and of dirty
   updates, and states the cause. If the cause is not that of problem
   2, the round stops and reports it.
2. **A count test** in the convention of the existing cost test
   (`compiler/src/check/init_effects/chain_cost.rs`): for a chain of
   100 and of 200 constants where each tenth calls a function value,
   the count of source visits for 200 is at most 2.2 times the count
   for 100. It runs the driver of the check (§382.6 item 3). The test
   fails with the change removed; the round shows that.
3. **A test of rule 3**: an indirect read of a later global through a
   function value that needs a solve (a parameter or a field, not a
   `const` that holds a lambda: §382.6 item 2), after a chain with
   indirect calls; the diagnostic of the program with no chain. A
   control with the global before the call is accepted.
4. **The table after the change.** The chain of 1,000 with indirect
   calls is at most 2.5 times the plain chain of 1,000.
5. The existing tests of `init_effects` pass with no change of an
   expectation; `check` of each `.ts` file of the corpus and the
   examples gives the output of the pin binary.
6. `tools/gate.sh full` passes.

### 400.3 Sections this one amends

- §382.6 items 1 to 3.

### 400.4 Phase Review

Form.

- The flow of function values (`compiler/src/check/init_effects/values.rs`)
  keeps a work list of jobs and the facts that each job reads (the
  assigned parameters, the values of a parameter, the escaping
  parameters, the escaped set, the callers that are not known). A
  change of a fact queues each job that read it; a new source gets a
  job. Each set only grows, so the result is the full fixed point.
- The count test (`compiler/src/check/init_effects/chain_cost.rs`)
  runs the driver of the check.

Measured. The cause: each solve visited each source again (180,612
visits for 1,000 constants).

| Constants | Plain, pin | Plain, now | Each tenth calls a function value, pin | The same, now |
|---|---|---|---|---|
| 250 | 0.050 s | 0.049 s | 0.119 s | 0.057 s |
| 500 | 0.093 s | 0.092 s | 0.364 s | 0.112 s |
| 1,000 | 0.182 s | 0.183 s | 1.249 s | 0.214 s |

| Item | Result |
|---|---|
| Source visits for 1,000 constants | 180,612 before, 2,404 after |
| The count test, 100 and 200 constants | 488 and 968 visits; with the change removed, 3,744 and 14,664, and the test fails |
| Two tests of a value that reaches a parameter in a later pass | S100 at the line; each fails with the notification of a parameter removed |
| 1,349 `.ts` files under `corpus/` and `examples/` against the pin | No difference in the exit status, the output, or the diagnostics |
| The review: 108 named programs, 4 with two modules, 900 random programs | The result of the pin for each |

The rounds ran on codex. Phase Review (a subagent with no context):
no CRITICAL, no MAJOR, 4 MINOR.

- MINOR, fixed: no test failed with a notification removed (the review
  found it with a mutant; two tests now fail with it); indexes in
  library code; a comment that lost the reason of §332 rule 2.
- The notification of the escaped set has no program that needs it:
  each escape site is loaded before the first route. It stays, with a
  comment that says so.
- MINOR, open: item 1 of §400.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full ea8b4adf091e3d986596636bec00996c09fce5d7 dirty:2 debug 4561/0/10 release 4538/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 400.5 Open

1. *(Narrowed by §405, 2026-12-04: a lambda with no parameter and no effect is excluded; the chain of such lambdas is linear.)* A chain where each constant passes a new lambda to a function value
   is about quadratic: 0.32, 1.11, and 4.11 s for 250, 500, and 1,000
   constants (the pin: 2.2, 8.8, and 35.1 s; the plain chain of 1,000:
   0.11 s). Each route reads each lambda that reaches the parameter
   (`compiler/src/check/init_effects.rs`, the loop over the made
   order); the precision of §332 rule 4 needs that set. Not profiled.
