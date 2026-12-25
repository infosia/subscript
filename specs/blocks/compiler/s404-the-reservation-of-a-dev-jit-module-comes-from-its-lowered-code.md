<!-- §404 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 404. The reservation of a dev-JIT module comes from its lowered code

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 63.

Problem, measured at `a7704225` with the debug CLI (`run`, the development
tier).

| Program | Source bytes | Result |
|---|---|---|
| 100 functions, each with one `forEach` callback that captures two bindings | 13,907 | "the reservation of one dev-JIT module ran out" |
| 300 such functions | 42,107 | the same |
| 300 small lambdas, each called one time, in one function | about 16,000 | runs |
| 100 `forEach` callbacks in one function | about 8,000 | the reservation runs out |

1. **§110 rule 3 derives the reservation from the source bytes**:
   floor + 3 × source bytes, times 1.5.
2. **The code of a source byte is not bounded by 3 bytes.** A callback
   of a built-in (§374) lowers to a loop, an environment, and a
   function of its own; about 4.5 KB of code for a line of about 130
   bytes. The ratio depends on the forms, so no slope over the source
   bounds it.
3. **The development tier is mandatory** (invariant 3); a module of
   ordinary handlers must run in it.

### 404.1 Rules

1. **The reservation of a module is derived from its lowered code**:
   the count of LIR instructions of each function of the module (the
   lambdas and the synthesized functions included), known before the
   first function is defined. The size is

       reserve = floor + 3 × source bytes
                 + slope × LIR instructions, times the margin 1.5

   The source term of §110 rule 3 stays: it bounds the data of the
   module (its literals are in its source), and the lowered module
   knows its data bytes only after the functions are defined. The
   term of the LIR instructions bounds the code. `slope` is the worst
   `(bytes used − floor − 3 × source bytes) / LIR instructions` over
   the modules of the corpus and the tests (the method of §110),
   measured, never chosen; `floor` is the §110 floor unless a module
   with no LIR instruction term needs more. A module of the tests of
   this section does not set a constant.
1a. **No count before the code bounds the code.** Measured: over 2,646
    modules of the tests, the worst slope is 49 bytes for each LIR
    instruction; a module of 100 functions with one `forEach` callback
    each needs about 350 (1,210 instructions use more than 432,208
    bytes). A callback lowers few LIR instructions to much machine code.
    So rule 1 gives the first reservation, and **if the reservation runs
    out, the module is built again with a reservation two times as
    large**, until it fits or the reservation reaches 1 GiB. The message
    of §110 rule 4 is the error only at that limit. A module that the
    first reservation holds is built one time; the cost of a rebuild is
    the build of that module again, and the test of item 2 states it.
2. **§110 rules 1, 2, 4, and 5 hold.** The message of rule 4 names the
   source bytes and the LIR instruction count.
3. **A reload builds each generation with the reservation of its own
   lowered code.**

### 404.2 Acceptance

1. **Red first.** At the contract pin the test of item 2 gets the
   message of §110 rule 4.
2. A measurement, not a gate test: the program of 100 functions with
   one callback each runs in the development tier (the pin runs out),
   its value checked by hand, with the count of builds and the time.
   The gate test of rule 1a builds a small program with a first
   reservation that a test hook makes too small, and checks that the
   module is built again and runs; a unit test checks the doubling and
   the limit. Each states its cost; none builds a ship binary (core
   principle 15).
3. The derivation: the round measures, for each module of the corpus,
   the examples, and the reload tests (the method of §110), the bytes
   the module uses and its LIR instruction count, and gives `floor` and
   `slope` with the module that sets each.
4. The test of §110 rule 2 (the displacement bound) passes.
5. Each other test and each golden is unchanged. The time of the
   codegen suite does not grow by more than the noise of the machine
   (two runs before and two after, with no other work).
6. `tools/gate.sh full` passes.

### 404.3 Sections this one amends

- §110 rule 3 and its constants.

### 404.4 Not in this section

- 300 callbacks in one function stop Cranelift with `CodeTooLarge`,
  and 1,000 run for more than 2 minutes in the compile. One function of
  that size is not the case of this section.

### 404.5 Phase Review

Form.

- `reservation_bytes` (`codegen/src/jit/memory.rs`) gives
  `(196,608 + 3 × source bytes + 49 × LIR instructions) × 1.5`, at most
  1 GiB. The floor is the §110 floor (`a338-counted-array-holders`); the
  slope 49 is the worst `(bytes used − floor − 3 × source bytes) / LIR
  instructions` over 2,646 modules of the debug tests (48.794036,
  `array_alias_measurement_rows_and_zero_controls_release_every_task`).
- One helper builds a module for the JIT runner and for each reload
  generation (`codegen/src/jit/compile.rs`, `codegen/src/reload.rs`). The
  LIR is lowered one time. If a define runs out of the arena (a flag of
  the reservation, not a message text), the partial module is released
  with `free_memory()` and the module is built again with two times the
  reservation. A failed attempt calls no Context, installs no table
  entry, and registers no root. An error that is not exhaustion is not
  retried.

Measured.

| Item | Result |
|---|---|
| 100 functions with one `forEach` callback each, at the contract pin | "the reservation of one dev-JIT module ran out" |
| The same now, development tier | Prints the value checked by hand; 3 builds (432,208, 864,416, 1,728,832 bytes); 24.9 s |
| The same through a reload session with one edit | The swap runs and prints the new value |
| The gate test of rule 1a: one page as the first reservation | At least 2 builds, the right output; 0.04 s |
| The codegen suite with no other work | 346.6 and 374.0 s before; 345.6 and 346.5 s after |
| The gate (debug tests) | 634 s at the previous gate, 675 s now |

The rounds ran on codex. The first form had a floor of 1,064,962 bytes
that a 1 MiB string literal set, and a test of 185 s; the contract kept
the source term for the data. A round measured that no count before the
code bounds the code, and the contract added rule 1a.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 6
MINOR.

- MAJOR, fixed. The test of rule 1a asserted exactly 2 builds with a
  first reservation of 16,384 bytes; that is one page on arm64 macOS and
  four pages on a host of 4 KiB pages, where the module fits one build.
  The test takes one page of the host now.
- MINOR, fixed: two copies of the retry loop, and no test of the reload
  copy; no test that an error that is not exhaustion is not retried; the
  message at the limit named the constant; documentation of the
  constants.
- MINOR, open: items 1 and 2 of §404.6.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 799d09354c97d35f846d3ce4db58bf2f522854c7 dirty:9 debug 4572/0/10 release 4549/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 404.6 Open

1. The first reservation of a module of many callbacks is too small, so
   the module is built two or three times: 26.7 s against 12.0 s when the
   first reservation holds it. *(Closed by §414: the module builds
   one time.)*
2. One build of the development tier is far slower than linear in the
   count of functions. *(Closed by §414.)*
3. The items of §404.4.
