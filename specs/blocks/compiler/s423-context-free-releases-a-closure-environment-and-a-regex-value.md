<!-- §423 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 423. `Context.free` releases a closure environment and a regex value

*(Added 2026-12-26.)* Origin: backlog item 40, part A of
`specs/tracking/m5a-collector-measurements.md`, and the owner
decision of 2026-12-26: a lambda and a `RegExp` are accepted, and
a string stays rejected.

Problem, measured at `5a3a40f3` and the same at `b56fb24c`:

1. **A program cannot release a closure environment or a regex
   value.** `Context.free(f)` with a lambda gives `error[S100]:
   type mismatch: the argument expects `object`, got `() => i32``.
   A `RegExp` gives the same form. With no collection one
   iteration keeps 16 bytes for an environment with one `i32` and
   48 bytes for `new RegExp("x")`. At the manual level they stay
   until the Context release.
2. **`tsc` accepts both calls.** A function and a `RegExp` are
   assignable to `object`. §358 rule 8 rejects them and states no
   reason.

### 423.1 Rules

1. **`Context.free(value)` accepts a function value and a
   `RegExp`.** The argument type is a function type or `RegExp`.
   A nullable function type and a nullable `RegExp` stay rejected,
   as a nullable array is.
2. **A function value with an owned environment releases the
   environment.** An owned environment is a block of the Context
   (§274 rule 1). The call releases the counted captures of the
   environment as the free of an object releases its counted
   fields (§181 rule 3). A capture that is a reference stays.
3. **Each other function value is not an error, and the call
   releases nothing:** a function with no capture, and a lambda
   whose environment is in the frame of its function (§274
   rule 2). The source does not show which lambda owns a block,
   so the call is valid for each of them.
4. **An environment can have more than one holder.** A copy of
   the function value, each lambda of a lambda group (§293), and
   the frame of a call of an async lambda that did not finish hold
   the same environment. Each use through another holder after
   the call is Q6.
5. **A `RegExp` from `new RegExp(…)` releases its three blocks**
   (the header, the source, and the flags) and its entry in the
   store of the Context. The compiled program stays in the cache
   of the Context (it is shared by pattern and flags).
6. **`source` and `flags` return a new string.** A string that a
   program read from a regex value stays valid after the free of
   the value.
7. **A regex literal is not an error, and the call releases
   nothing.** A literal is one value for each site of the module.
   The value of a literal is valid for the life of the Context.
8. **The requested-bytes count of §346 goes down** by the request
   of each block that the call releases.
9. **Each use after the call is Q6,** as for an object: a call of
   the function value, a second free, a method of the regex
   value. With the freed-handle diagnostics of §8.1a on, the
   development tier and the interpreter give the traps of Q6 for a
   second free and for a use of a freed regex value.
10. **A free during a mark or a sweep in steps is valid** for each
    block of this section (§356 rule 9, §357 rule 8).
11. **W002 covers a function value and a regex value** with no
    change of its rule.
12. **A string stays rejected.** §358 rule 8 states the reasons.
    A generator, a handle, a `Date`, a value class, a
    `FixedArray`, and a nullable value stay rejected.
13. **The three tiers agree.** They release the same blocks, and
    each prints the same output.

### 423.2 Acceptance

1. **Red first.** An accept entry frees: a lambda that a function
   returns (one `i32` capture), a lambda in a field of an object,
   an async lambda after its task finished, a lambda with a
   counted capture, a lambda with no capture, a `const` lambda
   that stays in its function, a top-level function, a
   `new RegExp` value after a `test`, a regex value whose
   `source` the program read before the free and prints after it,
   and a regex literal that the program uses again after the
   call. At the pin the checker rejects the entry.
2. **Bytes.** A test for each tier that can read the live
   allocations: a loop of N iterations that makes a lambda with an
   owned environment and frees it keeps 0 blocks, and the same for
   `new RegExp`. Control: the same loops with no free keep N and
   3 N. The lambda with a counted capture keeps 0.
3. **Rule 3 and rule 7.** In the same tests: the free of a lambda
   with an environment in its frame, of a function with no
   capture, and of a regex literal changes the count by 0, and
   with the diagnostics of §8.1a on it gives no trap.
4. **Rule 8.** A test in the form of §358 acceptance 3 for a
   lambda with an owned environment.
5. **Rule 9.** Two trap entries with the diagnostics on: a second
   free of a function value with an owned environment, and a
   `test` of a freed regex value.
6. **Rule 10.** The accept entry of item 1 passes the collection
   stress sweep in mode 2 and in mode 3 at each step budget.
7. **Rule 12.** The reject entry `r565` stays. A unit test for a
   nullable function type and a nullable `RegExp`.
8. The matrix of `compiler/tests/generic_tsc_matrix` records that
   the checker and `tsc` agree for the function role and the
   `RegExp` role of `Context.free`.
9. The texts that state what `Context.free` accepts are correct:
   the API text and the language reference (generated), the three
   tutorials, and `README.md`. Q6 of `specs/blocks/collisions.md`
   and §15.5a of `specs/blocks/stdlib.md` change with this
   section.
10. `perf-gate --gate` meets each criterion. `tools/gate.sh full`
    passes.

### 423.3 Sections this one amends

- §358 rule 8: a closure and a regex value are accepted. A string
  stays rejected.
- Q6 of `specs/blocks/collisions.md`: the argument is also a
  function value or a `RegExp`; rule 4 names the holders of an
  environment.
- §15.5a of `specs/blocks/stdlib.md`: a script reaches the delete
  path of a regex value.

### 423.4 Not in this section

- A string.
- A release that the compiler adds at a last use.
- A `Date`, a generator, and a handle.
