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

### 423.5 Open

1. A conditional expression as the argument is rejected for a
   function value and for a `RegExp`: `Context.free(c ? a : b)`
   gives S100 at a branch, and `tsc` accepts it. The checker gives
   the expected type `object` to each branch. A binding of the
   conditional, then the free of the binding, is accepted. Two
   arrays are rejected in the same way (§358). Rare.
2. W002 warns for a use of a regex literal or of a lambda with an
   environment in its frame after the free, and the free released
   nothing. Rule 11 keeps the rule of W002.
3. A lambda with an environment in its frame that code of a
   reloaded module frees: the classifier of the development tier
   knows the functions of its own module. By the code, the free
   does nothing, or gives the trap of an address that the Context
   does not own with the diagnostics on. Not run. Contrived.
4. No test injects an allocation failure into a read of `source`
   or `flags`. The trap site is in the policy and in the emitted
   C.
5. A string that a program names stays until a collection or the
   Context release. That is the decision of this section.
6. Closed. A split by §5.y rule 2 moved `codegen/src/lower/mod.rs`
   from 1,992 lines to 1,415, `codegen/src/lir.rs` from 1,991 to
   1,209, and `codegen/tests/lir.rs` from 1,986 to 1,450.

### 423.6 Phase Review

Four rounds of the coding agent (the runtime; the checker and the
three tiers; the tests and the texts; the findings) and one pass
of a reviewer with no context: CRITICAL 0, MAJOR 0, MINOR 6.

| Finding | Fix |
|---|---|
| The free of a regex value and `toString` walked the table of string literals two times for each call: 200,000 `new RegExp` and free took 0.35 s with 1,000 literals, against 0.06 s with no free. | Round D: the free releases the two strings of the value with no walk, and `toString` reads them with no copy. A test counts the walks: 0. |
| `Context.free(c ? a : b)` is rejected. | Open item 1. |
| The tutorial for TypeScript had rows that §423 made wrong, and no row for a `RegExp`. Small defects in three other texts. | Round D. |
| The two trap entries did not have the header and the output of their neighbours. | Round D. |
| The test of a nullable `RegExp` did not test the call. | Round D deleted it: the type itself is S011. |

What the reviewer verified with probes in the two native tiers,
each with more allocation and a `Context.collect()` after the
free: about twenty forms of a function value (returned, freed by
a callee, read back from a field, an array, and a `Map`, a
default parameter, in a generator and in an async function, a
lambda group, a `then` callback); the three tests of the kind of
an environment agree; the source and flags of a regex value are
blocks of the value and never the block of a literal; no form is
accepted here and rejected by `tsc`.

Measured:

- Red: at `b56fb24c` the checker rejects each of the ten calls of
  `a564` with S100.
- Live allocations after 1,000 iterations, collection off, the
  same in the three tiers: a lambda with an owned environment 0
  with the free and 1,000 with no free; `new RegExp` 0 and 3,000;
  a lambda with a counted capture 0 and 1,000. The four forms
  that own nothing: 0, and no trap for a second free with the
  diagnostics on.
- 200,000 iterations with 1,000 literals after round D, a harness
  on the runtime, median of five: make and free 0.033 s, make
  with no free 0.036 s.
- The collection stress sweep with `a564`: mode 2 in the three
  tiers and mode 3 of the ship tier at budgets 64, 16, and 4
  agree.
- `tools/gate.sh full` on the tree of round D: `debug 4691/0/10
  release 4668/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit
  0`. No reviewer read round D.
- `tools/hygiene.sh`: exit 0.

