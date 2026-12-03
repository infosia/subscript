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

### 392.4 Phase Review

Form.

- `collect_step` of the Context (`runtime/src/context/mark_cycle.rs`)
  calls the report of §342 rule 13 when it returns 0: after a whole
  collection in a Context with no step form, and when
  `run_cycle_pause` completes the sweep in a Context with the step
  form. A call that returns 1 or -1 reports nothing.
- `ReloadSession::collect` and `ReloadSession::collect_step`
  (`codegen/src/reload.rs`) clear the trap record before the
  collection and return the trap that the call set (rule 4a).
- The C ABI text and its example are generated from the doc comment
  of `runtime/src/ffi.rs`.

Measured.

| Test | Red at the contract pin | Control |
|---|---|---|
| Runtime, step form: a failure recorded in a cycle; the calls that return 1 do not trap; the call that returns 0 traps at the throw position; a failure of an earlier automatic collection is included; modes `Off` and `Automatic` | No trap | The awaited task |
| Ship tier (`codegen/tests/collection_step_failure.rs`, one C build, 0.58 s): mode `Off`, a budget of 1, the trap at the call that returns 0, with the line and the column of the throw | No trap | The awaited task; each call that returns 1 sets no trap |
| Development tier (`ReloadSession`): `collect_step` returns the trap | `Ok(0)` | The awaited task |
| Rule 4a: a host call that traps, then `collect`, `collect_step(0)`, `collect_step(1)`; a second step after a trap | Each returned the earlier trap | — |

The rounds ran on codex. Phase Review (a subagent with no context):
no CRITICAL, 1 MAJOR, 2 MINOR.

- MAJOR, fixed (rule 4a). The session returned the trap of an earlier
  host call from each later `collect` and `collect_step`, also from
  a call that returned -1, until a script call cleared it.
- MINOR, fixed: the ship test compared only a nonzero position.
- MINOR, open: item 1 of §392.5.
- The fix of rule 4a has no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full a73a6e619e7a81b6fc1eb68a4d7a7b6d629b0f0b dirty:8 debug 4530/0/10 release 4507/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 392.5 Open

1. If a trap is set when a step completes, the report drops each
   record and keeps the first trap, so the new failure is not seen.
   `collect` does the same (§342 rule 13). Contrived.
