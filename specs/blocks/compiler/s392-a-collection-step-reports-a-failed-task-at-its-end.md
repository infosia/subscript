<!-- §392 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 392. A collection step reports a failed task at its end

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 64
(§391.5 item 1); the owner selected the form on 2026-12-03.

Problem, read at `bb48bdb0`.

1. **A failed task that nobody awaits traps** when a collection
   releases its last holder (§342 rule 13). `collect` reports it. An
   automatic collection records it, and a detection at an outermost
   exit reports it (§342 rules 12, 14, 15).
2. **In mode `Off` no exit runs the detection** (§342 rule 14).
3. **`collect_step` runs an automatic collection** (§356 rule 18):
   it records the failure and does not report it.
4. So **a host at the host-timed level that runs only `collect_step`
   never gets the trap**, in each tier. The C ABI example of
   `subscript_rt_ctx_collect_step` is such a host. The failure is
   lost, and the program continues as if the task completed.
5. **The host selects the point of a step**, as it selects the point
   of `collect`. The trap at that point is the result that `collect`
   gives.

### 392.1 Rules

1. **The call of `collect_step` that completes a collection reports
   each recorded failure**: the call that returns 0. It reports the
   failure with the lowest task id as an `UncaughtException` trap at
   the throw position, and drops each record, as `collect` does
   (§342 rule 13). This includes a failure that an earlier automatic
   collection recorded.
2. **A call that returns 1 reports nothing.** The sweep is not
   complete, so a task can still be found.
3. **The rule holds in mode `Off` and in mode `Automatic`**, and in
   each Context: the ship tier with the step form, the ship tier
   without it, the development tier, and the interpreter where it
   runs a step.
4. **The host reads the trap as after `collect`**: from the Context
   in the ship tier; as `Err(RunError::Trap)` of
   `ReloadSession::collect_step`, which returns
   `Result<i32, RunError>` (§391 rule 1 changes).
4a. **The session returns only a trap that the call set.** Before
    the collection, `ReloadSession::collect` and
    `ReloadSession::collect_step` clear the trap record, as a host
    call does at its start. The trap of an earlier host call was
    the error of that call. A call of `collect_step` that returns -1
    or 1 returns `Ok`.
5. **The C ABI text of `subscript_rt_ctx_collect_step` states rule
   1**, and its example reads the trap.

### 392.2 Acceptance

1. **Red first.** At the contract pin, the test of item 2 gets no
   trap.
2. A test in the ship tier (one C build): mode `Off`, an async
   export that throws and that no caller awaits; the host runs
   `collect_step` until it returns 0; the trap is set at that call
   with the message and the position of the throw (the test compares
   the line and the column). Control: the
   program awaits the task; no trap. A second control: with a small
   budget, each call that returns 1 sets no trap.
3. The same test in the development tier through `ReloadSession`
   (the §391 test changes: `collect_step` returns the trap, and no
   `collect()` is needed).
3a. Rule 4a: a host call that traps, then `collect`, `collect_step`
    with a budget of 0, and `collect_step` with a budget of 1 each
    return `Ok`; a second `collect_step` after one that returned the
    trap of a failed task returns `Ok`.
4. A runtime unit test with the step form: the failure is recorded
   in a cycle, the calls that return 1 do not trap, and the call that
   returns 0 traps.
5. Each other test and each golden is unchanged.
6. `tools/gate.sh full` passes.

### 392.3 Sections this one amends

- §342 rule 13: a completed collection step reports.
- §356 rule 18 and the C ABI text of `subscript_rt_ctx_collect_step`.
- §391 rules 1 and 1a: `collect_step` returns `Result<i32, RunError>`
  and its trap; `collect` follows rule 4a.
- §391.5 item 1 closes.
