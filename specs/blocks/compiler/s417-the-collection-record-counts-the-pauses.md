<!-- §417 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 417. The collection record counts the pauses

*(Added 2026-12-26.)* Origin: the measurement of the pauses inside one
host call (`specs/tracking/m5a-collector-measurements.md`, parts D and
E), and the owner decision of 2026-12-26: the automatic level gets no
limit for one host call, and the host-timed level is the answer.

Problem:

1. **In the automatic level, one host call can have many pauses.**
   The budget of §356 rule 16 limits one pause. While a mark is in
   progress, the poll on a loop backedge runs the next step after an
   interval of allocation, inside the same call. Measured at
   `9001b817` (ship tier, 200,000 live objects, the default budget,
   3,000 calls of a frame function): one call has at most 13 pauses,
   and their sum is at most 4.2 to 4.4 ms. The largest single pause
   is 0.53 to 0.62 ms. Half the budget gives at most 24 pauses and
   the same sum.
2. **No text states it.** The header and the tutorial state the
   budget of one pause. A host can read them as a limit for one
   frame.
3. **The record has no count of pauses.** `mark_steps` leaves out
   the start and the end of a cycle, and `automatic_collections`
   counts the ends only. A host cannot compute the pauses of one
   call from the record. The measurement needed a temporary field.

### 417.1 Rules

1. **The automatic level has no limit for the pauses of one host
   call.** The budget is the limit of one pause. The count of the
   pauses in one call follows the allocation of that call (§356
   rule 7, §357 rule 9).
2. **The host-timed level gives the host the count.** In mode 0 no
   poll and no outermost exit runs a pause. Each call of
   `subscript_rt_ctx_collect_step` is one pause (§356 rule 18). A
   host that calls it at most one time for each frame has at most
   one pause for each frame. Measured at `9001b817` with the
   workload of problem 1 (part E): the largest sum of the pauses of
   one frame is 0.65 to 0.73 ms, against 4.2 to 4.4 ms in the
   automatic level.
3. **The host of the host-timed level decides when a cycle starts.**
   The memory that the program drops stays until the cycle ends, so
   the reserved bytes follow that decision. Measured (part E): a
   start after 16 MiB of growth of the live bytes gives at most
   77.5 MiB reserved, against 54.5 MiB in the automatic level; a
   start after 4 MiB gives 54.7 MiB.
4. **The record of §353 gets one field at its end: `pauses`.** It
   counts each pause: a collection in one pause, the start of a
   cycle, a mark step, each try of an end, and a sweep step. It
   counts the pauses of each level, of an automatic and of an
   explicit collection. Each pause that adds to `total_ns` adds one
   to `pauses`, and no other event does. A reset sets it to zero.
   An explicit collection while a cycle is in progress is two
   pauses with no script code between them: the end of the cycle,
   and the collection (§356 rule 16).
5. **The dev tier and the interpreter** run each collection in one
   pause (§356 rule 21), so there `pauses` is the sum of
   `automatic_collections` and `explicit_collections`.
   `ReloadSession::collection_stats()` gives the field (§353 rule
   8).
6. **Cost.** One add for each pause. A program with no collection
   pays nothing (§353 rule 7).
7. **The texts state rules 1 and 2**: the header text of
   `subscript_rt_ctx_set_collection_step` and of the record, and
   the section "A collection in steps" of `docs/tutorial-c-cpp.md`,
   with the way to read the pauses of one frame from the record.

### 417.2 Acceptance

1. A runtime unit test, in the host-timed level, on a heap that
   needs more than one mark step and more than one sweep step: the
   test counts its own calls of `subscript_rt_ctx_collect_step`
   that return 0 or 1, and `pauses` equals that count. The count of
   the test does not come from the record.
2. A runtime unit test: `subscript_rt_ctx_collect` with no cycle
   in progress adds one;
   a call of `subscript_rt_ctx_collect_step` that returns -1 adds
   nothing; a reset gives zero.
3. A runtime unit test, in the automatic level with a budget, with
   an observer that the test installs at the pause sites or with
   the pause sequence that the existing tests of §356 and §357
   build: `pauses` equals the starts plus `mark_steps` plus the end
   tries that complete plus `sweep_steps`, each counted by the
   test. If the existing tests have no separate count of the starts
   and of the completed ends, the test drives the cycle through
   `subscript_rt_ctx_collect_step` in mode 1 and counts the calls.
4. A test of the dev tier (`codegen/src/reload/collection_tests.rs`):
   after two automatic and one explicit collection, `pauses` is 3.
5. `codegen/tests/collection_stats.rs` (ship tier, C host): the C
   host reads `pauses` through the generated header before and
   after an explicit collection, and the second value is larger.
6. The generated header has the field, and the layout test of
   `runtime/src/host_header.rs` covers its offset.
7. Each test states what it costs. No test adds a ship build that
   an existing test of the same file does not make.
8. `tools/gate.sh full`: no golden moves.

### 417.3 Sections this one amends

- §353 rule 2 and §356 rule 17: the record gets the field `pauses`
  at its end.
- §357.5 item 3: measured; closed by this section.

### 417.4 Not in this section

- A limit for the pauses of one host call in the automatic level
  (owner decision, 2026-12-26).
- A size field of the record (§353.6 item 1).

### 417.5 Open

1. A cycle that the host steps with `subscript_rt_ctx_collect_step`
   counts in `automatic_collections`, as §356 rule 17 states. The
   name does not fit the host-timed level. MINOR.
2. No test drives a cycle of the automatic level through the polls
   of a script and compares `pauses` with a count of its own: no
   observer of the pause sites exists. Acceptance 3 uses the steps
   of the host in mode 1. The step sites are the same code
   (`finish`, `finish_pause`, `finish_sweep_step`). MINOR.

### 417.6 Phase Review

One review (a subagent with no context, on the diff of round 1):
CRITICAL 0, MAJOR 0, MINOR 7, each realistic. It verified that
`total_ns` and `pauses` change in one function with three callers,
and that each kind of pause adds one. Round 2 corrected the seven:

1. The record text of the C tutorial and of
   `subscript_rt_ctx_collection_stats` did not name `pauses`.
2. The way to read the pauses of one frame named "the call"; the
   text now names the start and the end of the frame.
3. The new paragraphs came before the text that defines a pause and
   the budget, and they cited rule 7.
4. A doc comment on a re-export.
5. The ship test asserted a value above zero, which the automatic
   collections before it already gave; it now compares the values
   before and after the explicit collection.
6. An explicit collection during a cycle adds two. The field text
   and rule 4 state it; acceptance 2 names the case with no cycle.
7. One sentence of the Rust tutorial had more than 25 words.

Round 2 changed texts and one test, and it had no second review.

Gate, on the tree of round 1:
`gate full 66b48a48ffd70a44bb246fcee7699861d57d4597 dirty:11 debug 4656/0/10 release 4633/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
After round 2: the tests of `subscript-runtime` pass, and
`codegen/tests/collection_stats.rs` passes (2 tests).
`tools/hygiene.sh` exits 0. The Linux and the Windows gate did not
run.

