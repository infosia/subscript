<!-- §414 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 414. The development tier classifies an environment in one function

*(Added 2026-12-25.)* Origin: `specs/tracking/backlog.md` item 68
(§404.5 item 2), and the measurement round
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
