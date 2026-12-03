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
