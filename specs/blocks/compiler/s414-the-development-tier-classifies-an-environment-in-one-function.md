<!-- §414 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 414. The development tier classifies an environment in one function

*(Added 2026-12-25.)* Origin: `specs/tracking/backlog.md` items 67 and 68
(§404.6 items 1 and 2), and the measurement round
`specs/tracking/m68-dev-tier-build-time.md`.

Problem, measured at `98f9e2ed` with the release CLI, `run`. Each
program has N functions and a `main` that calls each one.

| Each function | N = 100 | N = 200 | N = 400 |
|---|---|---|---|
| `a.forEach((v: i32): void => { s += v; })`, `s` a local | 0.87 s | 3.77 s | 27.1 s |
| a `for…of` loop | | | 0.19 s |
| `forEach` with a lambda that captures nothing | | | 0.25 s |
| a capturing lambda that the function calls | | | 1.20 s |

1. **A module with 400 callbacks that capture takes 27 s in the
   development tier.** The ship emission of the same module takes
   0.33 s, and `check` of N = 100 takes 0.06 s. The development tier
   is the fast-iteration tier (invariant 3).
2. **The cause is `borrowed_closure_environment`**
   (`codegen/src/lower/func/value.rs`). At each site that asks if a
   function value has a borrowed environment, it emits one address,
   one comparison, and one OR for each synchronous function with a
   capture parameter. The callback program has `5N` sites and `N`
   such functions: `5N²` comparisons, 800,000 for N = 400, in
   2,505,330 CLIF instructions.
3. **The reservation of §404 reads the LIR instructions**, so it
   does not count this CLIF. The module of N = 400 is built six
   times. The last build takes 10.4 s, and the five before it take
   16.6 s.
4. **The ship tier has the form.** The emitted C has one function
   `sub_borrowed_environment` in each module, and each site calls it
   (`codegen/src/cemit/emitter.rs`).
5. A prototype with one classifier function in the module: N = 400
   takes 0.29 s, with one build and 106,532 CLIF instructions. The
   outputs are equal.

### 414.1 Rules

1. **A module of the development tier has at most one classifier
   function.** It takes the code address of a function value and
   gives 1 if that address is a synchronous function with a capture
   parameter, else 0. That is the predicate of
   `sub_borrowed_environment`. The comparisons are in this function
   only.
2. **Each site calls the classifier.** The test of a null
   environment stays at the site, before the call, as in the ship
   tier: a null environment makes no call.
3. **A module with no such site has no classifier.** Its code is the
   code of the pin.
4. **Each reload generation has its own classifier**, over the
   functions of that generation.
5. **The classifier is not a function of the program.** It is not
   in the LIR, it has no entry in a function table, and no script
   value holds its address. It calls nothing, allocates nothing, and
   cannot trap.
6. **The output of each program does not change.**

### 414.2 Acceptance

1. **Red first.** A unit test builds a module with eight functions
   that pass a capturing lambda to `forEach`. It counts the
   comparisons of a code address against a function address in the
   CLIF of the module. The count is eight. At the pin the count is
   192.
2. A test of rule 3: a module with no function value has no
   classifier.
3. A test of rule 4: a reload session with a capturing callback
   edits the lambda, and the swap prints the new value.
4. Measured with the release CLI, and recorded in the Phase Review:
   `run` of the N = 400 callback program takes less than 1 s, with
   one build. The gate does not time it (core principle 15).
5. `tools/gate.sh full` passes. No golden moves.

### 414.3 Open

1. The classifier is a chain of one comparison for each synchronous
   function with a capture parameter, as the inline chain was. One
   call costs about 116 ns in a module of 400 such functions. A form
   where the function value carries the fact is not measured.
   Contrived: a hot loop in a module of hundreds of capturing
   lambdas.
2. `codegen/src/layout.rs` scans each LIR function for the
   environment layout one time for each function: 643,204 entries
   and 0.003 s for N = 400 (`m68-dev-tier-build-time.md`). MINOR.
3. The first `run` of `cb100.ts` took 0.52 s in one measurement and
   0.07 s in each later one. The cause is not measured.

### 414.4 Phase Review

Evidence: `specs/tracking/s414-dev-tier-environment-classifier.md`.
The contract pin is `65a1fa70`.

Form. `codegen/src/lower/func/classifier.rs` declares one function
with local linkage at the first site of a module build, and defines
it after the bodies of the module. Each site in
`codegen/src/lower/func/value.rs` branches on the null test and
calls it. The reload path, the symbol check, and the LIR verifier
do not change.

Measured.

| Item | Result |
|---|---|
| Red: the comparisons in a module of eight capturing callbacks, at the pin | 192 (the test expects 8) |
| The same now | 8, in one function |
| `run`, N = 100, 200, 400, 800, release CLI | 0.07 s, 0.14 s, 0.29 s, 0.63 s (the pin: 0.87 s, 3.70 s, 27.1 s, not run) |
| The builds of the N = 400 module | 1, with a first reservation of 975,484 bytes |
| `call400.ts` (a capturing lambda that the function calls) | 0.20 s (the pin: 1.20 s) |
| One classification in a module of 400 capturing lambdas | about 116 ns (the pin: about 119 ns) |
| One classification in a module of one lambda | about 1 ns more than the pin |
| The reload test with a classifier that returns 0 | fails |
| Five review programs of closures and environments | dev, the dev tier of the pin, ship, and `node` equal |
| A reload session of three generations with stored lambdas | equal to the lowering of the pin |
| `tools/gate.sh full` | `debug 4643/0/10 release 4620/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0` |
| `tools/hygiene.sh` | exit 0 |

Rounds. One measurement round and two codex rounds (gpt-6.1-sol,
medium): the measurement (6 min), the form (5 min), and the two
tests of the review (2 min).

Phase Review: a fresh reviewer read the diff of round 1. CRITICAL 0,
MAJOR 0, MINOR 4.

- MINOR, fixed. The reload test of rule 4 passed with a classifier
  that returns 0. It now passes a lambda to an async function that
  calls it after a suspension.
- MINOR, fixed. The test of rule 3 had no positive control.
- MINOR, fixed: two texts of the tracking note.
- The corrections of round 2 have no second review. No review ran
  the Linux or Windows host.
