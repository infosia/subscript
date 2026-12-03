<!-- §391 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 391. A development session sets and runs its collection

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 34
(§356.5 item 10) and a review of the backlog at `2b1d3b01`.

Problem, read at `120fe6af`.

1. **Design invariant 2 gives the host three levels**, and the host
   selects one. At the host-timed level, the host switches automatic
   collection off and collects at a point it selects.
2. **A ship host has each control** through the C ABI:
   `subscript_rt_ctx_set_collection`,
   `subscript_rt_ctx_set_collection_step`, `subscript_rt_ctx_collect`,
   and `subscript_rt_ctx_collect_step` (§342 rule 17, §356 rules 16
   and 18).
3. **A development host has one of them.** `ReloadSession` takes a
   mode and a minimum headroom when the session is built
   (`RunConfig::collection`). It has no function that changes the
   mode, sets the step budget, or runs a collection. A host that
   selects the host-timed level in a development session can never
   collect, and it cannot change the level after the build.
4. **Design invariant 3 makes the development tier mandatory**, so
   the levels of invariant 2 must be available in it.

### 391.1 Rules

1. **`ReloadSession` has the four controls of the C ABI**, with the
   same meaning and the same results:
   - `set_collection(mode, min_headroom_bytes) -> bool`;
   - `set_collection_step(budget_words) -> bool`;
   - `collect() -> Result<(), RunError>`;
   - `collect_step(budget_words) -> i32`.

   Each one calls the method of the Context of the session. A value
   that the Context refuses gives the result of the Context (false or
   -1), and the session does not change.
1a. **A trap that `collect` sets is the error of the call.** An
    explicit collection that releases the last holder of a failed
    task that nobody awaits traps (§342 rule 13). The ship host reads
    that trap from the Context after `subscript_rt_ctx_collect`. The
    session returns it as `RunError::Trap`, as a host call does, and
    the next call does not clear it before the host reads it.
    `collect_step` runs an automatic collection: it records such a
    failure and does not trap (§342 rule 12), in each tier. A later
    `collect` reports it.
2. **A reload keeps the Context**, so it keeps the mode, the minimum
   headroom, and the step budget.
3. **A Context that the session builds again** (a reload after an
   initializer trap) gets the settings that the session has at that
   time: the mode, the minimum headroom, and the step budget that the
   last accepted call of rule 1 set, or the configured ones if no call
   set them.
4. **`collect_step` in the development tier runs one whole collection
   and returns 0**, as the C ABI states for the development tier.
5. **A collection that the host runs between calls frees the memory
   that no root reaches**, and each root of the session survives it:
   the module globals of each generation and the roots that the host
   registered.
6. Each function has `///` documentation that cites this section.

### 391.2 Acceptance

1. Unit tests (core principle 1), each with a control:
   - the host-timed level: mode `Off`, an export that allocates and
     drops memory, called many times; `live_bytes` grows; after
     `collect()` it falls, and a global that holds an object keeps
     its value (a call that reads it gives the same output);
   - `collect_step` returns 0 and frees the same memory;
   - rule 1a: mode `Off`, an async export that throws and that no
     caller awaits; `collect()` returns the trap; the control awaits
     the task and `collect()` returns `Ok`; `collect_step` returns 0
     and no trap, and a `collect()` after it returns the trap;
   - each module global survives a host collection: the count of
     live allocations after `collect()` equals the count of the
     objects that the globals and the host roots hold;
   - `set_collection` from `Off` to `Automatic` after the build: the
     next calls collect without a host call (`collection_stats`
     counts them); the control stays in `Off` and does not collect;
   - `set_collection_step` changes `collection_step_budget` of the
     Context, and a budget that the Context refuses leaves it;
   - rule 2: the settings after a `reload`;
   - rule 3: the settings after a reload that follows an
     initializer trap, with values that differ from the configured
     ones.
2. Each other test and each golden is unchanged.
3. `tools/gate.sh full` passes.

### 391.3 Sections this one amends

- §356.5 item 10 closes.
