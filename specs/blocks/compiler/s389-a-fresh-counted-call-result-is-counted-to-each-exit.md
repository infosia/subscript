<!-- §389 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 389. A fresh counted call result is counted to each exit

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 47
(§373.6 item 1) and a review of the backlog at `2b1d3b01`.

Problem, measured at `69dbafaf`.

1. **The count verifier of §373 rule 8 starts only at the result
   array of a counted loop** (`codegen/src/lir/verify_map_counts.rs`,
   with the walk of `codegen/src/lir/verify_generator_counts.rs`). A
   fresh counted result of a call, of `Promise.all`, of `Promise.race`,
   and a new async handle have no check. §373 found one defect of this
   class in its review (a borrowed fresh operand of a call with a raise
   edge in a reload build), and fixed it at one site.
2. **A first trial reported about 17 corpus entries** in a reload build.
   The walk did not have two facts: the result of an instruction does
   not exist on the raise edge of that instruction, and an await that
   owns its handle consumes it.
3. **A measurement round built the walk with the two facts and a
   third**: a `Zero` value has no owner. Over 526 corpus entries and
   4,900 functions, in a normal and in a reload build, it reported no
   function. With the first two facts only it reported six functions of
   one entry, each a store of `Zero` after a release. A control that
   removed two releases from a function was reported. The time of the
   LIR tests did not change (10.05 s and 9.96 s). The facts come from
   the LIR as it is: the result and the raise edge of an instruction,
   the owned flag of an async handle suspension, and `Zero`.

The prototype is reverted.

### 389.1 Rules

1. **The count walk starts at each fresh counted value**: each result
   of a counted type whose instruction gives a fresh owner (the
   `fresh_owner` fact of the LIR, which the verifier of instructions
   compares with the kind of the instruction). That holds the result
   of a call, a new async handle, `Promise.all`, `Promise.race`, an
   array literal and a spread literal, an iterator, a retain, and
   the result array of a counted loop (§373 rule 8).
2. **A fresh value is released, moved into a holder, or returned on
   each exit of its function**, also on each raise edge. A value
   that is not is reported, with the function, the instruction that
   made it, and the exit. A balance that differs at a join names the
   source of the value too.
3. **The result of an instruction does not exist on the raise edge
   of that instruction.**
4. **An await that owns its handle consumes it.**
5. **A `Zero` value has no owner.**
6. **One walk holds §373 rule 8 and this section.** The verifier of
   §373 is the same walk with more seeds.
7. **The verifier runs where the verifier of §373 runs**: in each
   build of the LIR, the normal and the reload build.
8. **No lowering changes.** A report is a defect of the lowering.

### 389.2 Acceptance

1. **Each corpus entry passes** in a normal and in a reload build. The
   corpus passes of the LIR tests and of the reload tests run the
   verifier; no test repeats them.
2. **Verifier tests**, each with a control: a function that drops a
   fresh call result on a raise edge is reported; a function that
   releases it on each edge is not; a fresh handle that an owned
   await consumes is not reported; a `Zero` store after a release is
   not reported; a function with one release removed from a correct
   program is reported (the control of the measurement).
3. **The cost**: the report states the time of the LIR tests before
   and after.
4. `tools/gate.sh full` passes.

### 389.3 Sections this one amends

- §373.6 item 1 closes.

### 389.4 Not in this section

- A local replaced by a value of another version of the local; the
  walk keys a local by its id.

### 389.5 Phase Review

Form.

- One walk holds §373 rule 8 and this section
  (`codegen/src/lir/verify_fresh_counts.rs`, with the walk of
  `codegen/src/lir/verify_generator_counts.rs`). The file of the
  verifier of §373 has this name now.
- The walk starts at each result of a counted type with the
  `fresh_owner` fact. The verifier of instructions compares that
  fact with the kind of the instruction, so the seed is not a record
  that the lowering writes for this check.
- The three facts of rules 3 to 5 come from the result and the raise
  edge of an instruction, the owned flag of an async handle
  suspension (the contract that the backends run), and the kind
  `Zero`.
- `verify_module` runs the walk in the normal build, in the reload
  build, and before the emission of C.

Measured.

| Item | Result |
|---|---|
| 526 corpus entries, 4,900 functions, normal and reload build | No report |
| The verifier at the contract pin with the new tests | Each violation test is accepted (no report) |
| Each of rules 3, 4, 5 removed in turn | Its test and corpus entries fail |
| The hold of §373 removed from the lowering | No corpus entry has the form; `make().slice(1)` and `make().concat(make())` are reported in a reload build |
| The two releases of an array literal of handles on a raise edge removed | Reported |
| 10 programs with counted values on raise paths (the review) | No report |
| The time of the LIR tests | 10.0 s before and after |

The rounds ran on codex. Phase Review (a subagent with no context):
no CRITICAL, 2 MAJOR, 5 MINOR, each fixed.

- MAJOR, fixed. The seeds were a list of kinds and left out an array
  literal, a spread literal, an iterator, and a retain; a removed
  release of an array literal of handles was not reported. Rule 1
  reads the `fresh_owner` fact now.
- MAJOR, fixed. A new test repeated the corpus passes of the LIR and
  the reload tests for 14 s. It is removed.
- MINOR, fixed: the source in the report of a join; the control of
  the rule 5 test; the name of the file; an index in library code;
  the reason of an `allow`.
- The changes after the review have no second review. The corpus
  passes in the two builds, and each test fails with its rule
  removed.

`tools/gate.sh full` on the tree before this record:

```text
gate full 6ee59073ae1f076c04582e995a102e51f329668f dirty:7 debug 4518/0/10 release 4495/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 389.6 Open

1. The item of §389.4.
