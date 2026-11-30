<!-- §363 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 363. The audit step takes no user configuration, and the stress sweep resolves the runtime archive one time

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` items 21
and 31 (§361.5 items 1 and 2, §355.5 item 3).

Problem, at `4bb5cb1f`:

1. **A file outside the checkout can change the result of the
   `audit` step.** `cargo audit` reads `$CARGO_HOME/audit.toml` when
   the checkout has no `.cargo/audit.toml` (`cargo-audit` 0.23.0,
   `src/commands.rs`, read from the source). An `ignore` list in
   that file removes a vulnerability from the result. The record
   does not name the file. §361 rule 11 states that an accepted
   advisory needs an owner decision.
2. **No case holds the limit of §361 rule 5.** The cases of
   `cli/tests/gate.rs` have an age of 1 day and an age of 91 days. A
   script with a limit of 2 days passes them, and so does a script
   with a limit of 89 days.
3. **A run of the stress sweep alone can fail its first ship link.**
   `codegen/tests/collection_stress.rs` runs each entry in a child
   process. Each child of the ship tier resolves the runtime archive
   itself (`codegen/src/ship.rs`, `runtime_staticlib`). If the
   archive is older than the runtime source, the first children
   each start a `cargo build`, and a link can read the archive while
   `cargo` replaces it. One run after an edit of the runtime failed
   with "library not found" (§355.5 item 3). The full gate builds
   the archive before the sweep, so the gate does not show the
   failure.

### 363.1 Rules

1. **The `audit` step fails if a configuration file of `cargo
   audit` exists.** The script examines two paths before the
   command: `.cargo/audit.toml` in the checkout, and
   `${CARGO_HOME:-$HOME/.cargo}/audit.toml`. If one exists, the
   step fails, and the `audit` block holds this line after the
   `advisory-db:` line, one time for each path that exists:
   `gate-audit-config: <path> exists; the gate takes no audit configuration`.
2. **The command runs in each case of rule 1** (§361 rule 8). The
   record holds the result that the configuration gave.
3. **The age limit of §361 rule 5 has a case on each side.** One
   case has an age of 90 days and passes. One case has an age of 91
   days and fails.
4. **The parent of the stress sweep resolves the runtime archive
   before it starts a child.** It calls `runtime_staticlib_path`
   one time. It gives the path to each child in the environment
   variable that `RUNTIME_STATICLIB_ENV` names.
5. **A child of the ship tier that does not have that variable
   fails** with a message that names the variable. A child does not
   start a build of the runtime.
6. **If the parent cannot resolve the archive, the sweep fails
   before the first child** with the error of the resolution.

### 363.2 Acceptance

1. Red first, at this contract's pin. The case of item 2 fails: the
   script has no `gate-audit-config:` line and the verdict has
   `exit 0`.
2. **A case for rule 1** in `cli/tests/gate.rs`: `CARGO_HOME` is a
   directory that the case makes, with an `audit.toml`. The verdict
   has `exit 1`. The `audit` block holds the `gate-audit-config:`
   line with that path, and it holds the output of the `audit` stub
   (rule 2). The plain case is the control: it sets `CARGO_HOME` to
   a directory with no `audit.toml`, and its block has no
   `gate-audit-config:` line.
3. **The limit.** The plain case of §361.3 item 1 (a) has a commit
   time of 90 days before the run, and its block holds
   `age-days 90`. Case (c) keeps 91 days. No new run of the script
   is added for this item.
4. Each existing case of `cli/tests/gate.rs` keeps its verdict line.
   Each case sets `CARGO_HOME`, so no case reads the home directory
   of the user.
5. **The sweep.** With the modification time of the runtime archive
   set to a time before the runtime source, one run of the sweep
   alone passes, and no child starts `cargo`. The tracking note
   records the method and the wall seconds of the run. This
   measurement is by hand: a gate test of it rebuilds the runtime,
   and the full gate builds the archive before the sweep (core
   principle 15).
6. A child of the ship tier with the variable removed fails with
   the message of rule 5. The measurement is by hand, one entry.
7. Cost: one new case in `cli/tests/gate.rs`; the handoff report
   states its measured time. The sweep gains one call in the parent
   and no run.
8. `tools/gate.sh full` passes. Its `audit` block has no
   `gate-audit-config:` line on this host.

### 363.3 Sections this one amends

- §361 rule 7: the block can hold the line of rule 1.
- §361 rule 11: a configuration file is a failure of the step.
- §361.5 items 1 and 2 close. §355.5 item 3 closes.

### 363.4 Phase Review

Form.

- `audit_configuration` in `tools/gate.sh` examines the two paths of
  rule 1 after `audit_database`, so the lines of the block have this
  order: `advisory-db:`, `gate-audit-stale:`, `gate-audit-config:`.
- Each case of `cli/tests/gate.rs` sets `CARGO_HOME` to a directory
  that the case makes.
- The parent of the sweep calls `runtime_staticlib_path` after the
  two early returns of the test, so the quick shape has no new cost.

Measured.

| Item | Result |
|---|---|
| The configuration case against the script at the pin | The verdict has `exit 0`; the case fails |
| The configuration case after | 0.96 s; the one new run of the script |
| `cli/tests/gate.rs` | 20 cases, 26.28 s |
| The sweep alone, archive time set to 2020-01-01, debug build | Passes in 69.08 s; `cargo` starts one time, from the parent, before the first child |
| A ship-tier child with the variable removed | Stops with a message that names `SUBSCRIPT_RUNTIME_STATICLIB`; exit 101 |
| The `audit` block of the full gate on this host | `age-days 2`, no `gate-audit-config:` line, exit 0 |

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 3
MINOR. Each MINOR is in §363.5.

`tools/gate.sh full` on the tree before this record:

```text
gate full b52007a15dc643469bdcbd1c26038114c0e6cd86 dirty:3 debug 4279/0/10 release 4256/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 363.5 Open

1. *(realistic)* No case holds the first path of rule 1, the
   `.cargo/audit.toml` of the checkout. Each case runs the script in
   the repository, so a case of it writes into the checkout.
2. *(contrived)* The script reads `$HOME/.cargo` if `CARGO_HOME` is
   not set. On Windows `cargo audit` finds the home directory of
   cargo with no read of `HOME` *(docs)*. Under MSYS the two paths
   can differ, and a configuration file then does not fail the step.
   The Windows run of §361.3 item 5 examines this path also.
3. *(contrived)* The plain case expects `age-days 90` exactly. If
   the clock of the host goes back 1 s or more between the read of
   the test and the read of the script, the case fails.
