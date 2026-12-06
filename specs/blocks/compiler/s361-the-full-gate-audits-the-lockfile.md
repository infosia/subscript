<!-- §361 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 361. The full gate audits the lockfile

*(Owner decision 2026-11-29.)*

Problem, measured at `facccce8` on this host:

1. `Cargo.lock` names 169 crate dependencies. No gate step compares
   them against the RustSec advisory database
   (<https://github.com/RustSec/advisory-db>). A dependency with a
   published vulnerability passes `tools/gate.sh full`.
2. `cargo audit` 0.23.0 with `--no-fetch` reads the local database
   and makes no network call. It took 0.29 wall seconds, found 0
   vulnerabilities, and exited 0.
3. `cargo audit` without `--no-fetch` fails where the home directory
   of cargo is read-only: it cannot take `advisory-db.lock`. Each
   other gate step runs `--offline`.
4. `--no-fetch` does not examine the age of the database. A copy
   with a last commit of 2026-05-29 (1,099 advisories against 1,571)
   exited 0 with no message.
5. The check for yanked crates opens the crates.io index. Where it
   cannot take the lock, it prints a warning and the check does not
   run. Its result then depends on the host.

### 361.1 Rules

1. **`full` gains one step, `audit`, after `hygiene`.** The command
   is `cargo audit --no-fetch --no-yanked --db "$ADVISORY_DB"`.
   `quick` does not run it. A new advisory can fail a revision whose
   code did not change, and the round gate must not stop for that
   cause.
2. **`ADVISORY_DB` is read from the environment.** The default is
   `${CARGO_HOME:-$HOME/.cargo}/advisory-db`, which is the default of
   `cargo audit`. A test can substitute a directory.
3. **A vulnerability is a failure.** The step fails when the command
   exits non-zero. That includes a missing `cargo-audit` and a
   missing database. The gate declares no skip for this step.
4. **An informational advisory is not a failure.** `cargo audit`
   prints `unmaintained`, `unsound`, and `notice` advisories as
   warnings and exits 0. The record holds them in the step's stdout
   and stderr.
5. **The database has an age limit of 90 days.** The script reads
   the commit time of the last commit with
   `"$GIT" -C "$ADVISORY_DB" log -1 --format=%ct`. The age is the
   number of whole days from that time to the start of the step. If
   the age is more than 90, the step fails. If the script cannot
   read the commit time, the step fails. The limit is the value that
   the `rustsec` crate uses for a fetched database (`STALE_AFTER`,
   `src/repository/git/commit.rs`, version 0.34.0, read from the
   source).
6. **The gate does not fetch.** The owner updates the database with
   `cargo audit update-db` on each gate host. A stale database is a
   failure by rule 5, so a missed update cannot pass silently.
7. **The record names the database.** The `audit` block holds one
   line after the exit status, in this form:
   `advisory-db: <path> commit <hash> age-days <n>`. The hash comes
   from `"$GIT" -C "$ADVISORY_DB" log -1 --format=%H`. If rule 5
   fails on the age, the block also holds this line:
   `gate-audit-stale: the advisory database is <n> days old; the limit is 90`.
   If the script cannot read the commit time or the hash, the
   `advisory-db:` line is `advisory-db: <path> unreadable`, and the
   step fails. A commit time that is not a decimal number is
   unreadable.
8. **The command runs in each case of rule 5.** A stale database
   still gives its list of vulnerabilities, and the record must hold
   that list.
9. **The verdict line gains no field.** The exit status of the
   verdict is 1 when the step fails. A reader finds the cause in the
   `audit` block.
10. **The record header gains one version line**, after the `cc`
    line: the output of `cargo audit --version`.
11. **An accepted advisory needs an owner decision.** No
    `.cargo/audit.toml` exists and the command carries no `--ignore`.
    If an advisory has no fix, the owner decides, and the tracking
    note records the advisory id and the reason.
12. This section amends §85.1: rule 3 gains the step, rule 5 gains
    the version line and the `advisory-db:` line, and rule 7 gains
    `ADVISORY_DB` in its list of overrides. It amends §276.1 rules 4
    and 6: `hygiene` is no longer the last step of `full`.

### 361.2 Sites

- `tools/gate.sh`: the step, the age check, the two record lines.
- `cli/tests/gate.rs`: the cases of 361.3 item 1. The `cargo` stub
  answers `audit`. The `git` stub answers the two `log` calls of
  rules 5 and 7.

### 361.3 Acceptance

1. `cli/tests/gate.rs` holds these cases. Each one compares the
   record against a hand-written expectation, and each one sets
   `ADVISORY_DB` to a directory that the case makes. A case that
   needs the same run as an existing case is part of that case (core
   principle 15): (a) is in §85.3 item 1 (g), (e) is in §85.3 item 1
   (a), and (f) is in the header check that each case makes.
   (a) The plain stub in `full`, with a commit time one day before
   the run: the `audit` block is the last block, after `hygiene`. Its
   command line is the command of rule 1 with the case's path. The
   block holds `advisory-db: <path> commit <stub hash> age-days 1`.
   The verdict has `exit 0`.
   (b) A `cargo` stub whose `audit` prints one vulnerability line and
   exits 1: the verdict has `exit 1`, and the block holds the line.
   (c) A `git` stub whose commit time is 91 days before the run: the
   verdict has `exit 1`. The block holds the `gate-audit-stale:` line
   with `91`, and it holds the output of the `audit` stub (rule 8).
   Case (a) is the control that a recent database passes.
   (d) A `git` stub that exits 1 for the `log` call: the verdict has
   `exit 1`, and the block holds `advisory-db: <path> unreadable`.
   (e) The plain stub in `quick`: the record holds no `audit` block.
   (f) The record header of each case holds the version line of the
   `cargo audit --version` stub, after the `cc` line.
2. Red first, at this contract's pin: cases (a), (b), (c), (d), and
   (f) fail, because the script has no `audit` step. Case (f) fails
   each case of the file. The existing case of §85.3 item 1 (d) also
   fails for a second cause: it reads the list of blocks after
   `hygiene`, and that list gains `audit`.
3. Each existing case of `cli/tests/gate.rs` keeps its verdict line.
4. `tools/gate.sh full` passes on this host at the landing revision.
   Its `audit` block shows the real command, 0 vulnerabilities, and
   the `advisory-db:` line. The tracking note records the wall
   seconds of the step (core principle 15).
5. The Linux host and the Windows host each need `cargo-audit` and a
   fetched database before their next full gate. The default path of
   rule 2 is unverified on the Windows host; the
   windows-portability note records the result of that run.

### 361.4 Phase Review

One fresh review of the diff from `facccce8`. No CRITICAL or MAJOR
finding. Eight MINOR findings.

Fixed, each realistic:

1. §85.1 rule 5 did not hold the `advisory-db:` line. It holds it now.
2. §276.1 rules 4 and 6 named `hygiene` as the last step of `full`.
   Rule 12 amends them.
3. The header check that each case makes had lost its end. It reads
   the full header again, and it holds 361.3 item 1 (f).
4. Cases (a) and (e) each repeated the run of an existing case, at
   1.05 s and 0.78 s. Each one is now part of that case.

Recorded in 361.5: findings 5 to 8.

### 361.5 Open

1. Closed by §363 rule 1. *(realistic)* `cargo audit` reads `$CARGO_HOME/audit.toml` when
   the checkout has no `.cargo/audit.toml` (`cargo-audit` 0.23.0,
   `src/commands.rs`, read from the source). An `ignore` list in that
   file changes the result of the step, and the record does not show
   the file. No such file exists on this host.
2. Closed by §363 rule 3. *(realistic)* The step fails from an age of 91 days. The `rustsec`
   crate calls a database stale from 90 days. No case holds the
   boundary of rule 5.
3. *(contrived)* No case gives a readable commit time with an
   unreadable hash, or a commit time that is not a decimal number.
   `git` prints a decimal number for `%ct`.
4. *(contrived)* With `ADVISORY_DB`, `CARGO_HOME`, and `HOME` all
   unset, the script stops before it makes the record.
5. *(contrived)* A commit time after the start of the step gives an
   age below zero, and the step passes.
