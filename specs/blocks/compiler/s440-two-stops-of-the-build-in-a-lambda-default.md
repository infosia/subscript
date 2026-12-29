<!-- §440 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 440. Two stops of the build in a lambda default

*(Added 2026-12-29.)* Origin: backlog items 92 and 93; the
review of §439 (§439.6 items 2 and 3).

Problem, measured at `5b9bb658`. `wrap(s: string): string` is a
function. `tsc` accepts each row and `node` runs it. Each row
checks with no diagnostic, and then the build stops with an
internal error in the two native tiers.

| Program | The stop |
|---|---|
| `const L = (a: string, b = wrap(a)) => a + b;` at the top level, and `L("q")` | the default function holds a constant `Null` of the type `Error` |
| the same with `b = wrap("k")`, and with a call of two arguments | the same |
| in a function: `const a = (n: i32, s: string = z + "1"): string => s;` with a captured `z`, then `const g = (k: string = a(0)): string => k;`, and `g()` | the call target `ClosureDefault` in the default function of `g` has no valid identity |

Each row runs if one part changes. First row: an annotation on
`b`, a result annotation on the lambda, a default that is
`"x" + wrap(a)`, `a.toUpperCase()`, or a call with no argument,
or the lambda in a function. Third row: a default of `a` with
no capture, a call `a(0, "w")` that gives each argument, or
the call `a(0)` in the body of `g`.

### 440.1 Rules

1. **A default with no annotation that is a call with an
   argument runs** in a lambda of a module `const` that has an
   inferred result. The checker finishes each argument that it
   holds for a later step. No record of the HIR that the
   checker gives holds the placeholder of such an argument.
2. **A lambda default calls a lambda that has a default with a
   capture.** The call in the default omits the argument, and
   the default of the callee reads the captured value at the
   call.
3. **The class, not the two sites.** The coding agent states
   the cause of each stop. If another position can keep a
   placeholder (rule 1) or can call a default of a closure from
   a function that does not hold the closure (rule 2), the fix
   covers it, or one check of the checker reports each site.
4. No program that runs today changes its output.
5. **A call site holds no copy of the parameters of a lambda.**
   Cause of the first stop: a call site holds a copy of the
   parameters of the lambda (`LambdaDefaults.params`), made
   before the checker finishes the arguments that it holds for
   a later step; the step that finishes them does not reach the
   copy. `LambdaDefaults` holds the identity of the lambda and
   no parameters. The lambda expression is the one record of
   the parameters and their defaults. Each consumer reads the
   owner through one index of the module by the identity. A
   fact of a default (it can raise, an index is checked, a type
   slot) is decided one time, at the owner, in the scope of the
   owner: one default function exists for each owner and
   parameter. *(Changed 2026-12-29 after the review of round 1:
   the rule let a call site keep a copy that one traversal
   reaches. That form removed the index check of a default
   whose index has the name of a loop variable of the caller,
   left a copy in a copy with the placeholder, and doubled the
   check time for each level of a default that calls a lambda
   with a default.)*
6. **An LIR default function names the lambda whose environment
   it reads.** Cause of the second stop: the default function of
   a lambda that captures has the captures of its owner and no
   lambda identity, and the check of a captured closure follows
   the `MakeClosure` of the function. The record of the function
   carries the owner lambda. The check of the identity of a
   captured value reads the owner where the function is a
   default function. The LIR verifier refuses a default function
   that reads a capture and names no owner. The verifier
   compares the capture parameters of a default function with
   the captures of the owner that it names.

### 440.2 Not in this section

- A call through a function value passes every parameter
  (C24): `let L = (a, b = …) => …` and a lambda in a field stay
  as they are.

### 440.3 Acceptance

1. Accept entries with a `js-comparable` header, each a stop of
   the build at the pin, each with the output of `node`: the
   rows of the table, with a call that omits the argument and a
   call that gives it.
1a. A trap entry: a default reads a `FixedArray` with an index
   that is a parameter, the caller has a loop variable of the
   same name with a range inside the array, and one call gives
   an index outside. The entry reports the index trap. It runs
   at the pin; the two native tiers shared the wrong value of
   round 1, so the differential gate does not see it
   (principle 12).
1b. An accept entry: a lambda default calls a module lambda
   that has a default with a call (a default in a default), in
   a function, in a method, and from an earlier module lambda.
   Each stops the build at the pin.
2. A matrix that the coding agent runs outside the test suite.
   Positions of the lambda: a module `const`, a function, a
   lambda in a lambda, an `async` lambda. Result: inferred and
   annotated. Parameter: inferred and annotated. Default: a
   literal, a parameter, a call with zero, one, and two
   arguments, a generic call, a method call, `new`, a template,
   a `??` with a stored operand, a call of a lambda with a
   default (with and with no capture), a nested form. Each
   program that checks runs with one output in the three tiers
   and the output of `node`. No stop of the build.
3. A unit test for each rule with a control of the same shape
   that ran at the pin. Each test states its cost.
4. No program of `corpus/` and `examples/` changes its verdict
   or its output, apart from the new entries. The emitted C of
   each accept entry that is not new is byte-equal.
5. `tools/gate.sh full`: exit 0.

### 440.4 The form

- `hir::LambdaDefaults` holds the identity of the lambda.
  `Module::lambda_owners` (`hir/lambda_index.rs`) makes the
  index from the identity to the lambda expression by one walk;
  two owners with one identity are an error.
- The lowering (`codegen/src/lir/call.rs`), `raise_sites`,
  `nullable_alias_flow`, and `ModuleEffectScanner` read the
  owner through the index. `trap_sites`, `value_box`,
  `spelling`, and `nullable_alias` reach the owner by the walk
  of the module and have no code for a call site. The checker
  keeps what it needs in its tables.
- `raise_sites` builds the function tables and the index one
  time for the pass. The loop of the fixed point decides the
  facts of the lambda defaults; the bodies and the initializer
  follow after it.
- An LIR default function that has captures carries the owner
  lambda. The verifier compares its capture parameters with
  the captures of the owner: count, order, kind, name, type.
- Accept: `a615` to `a617`; each stops the build at the pin.
  Trap: `t137`, which runs at the pin and guards the index
  check of a default.

### 440.5 Open

1. A group of local lambdas that call each other, where a
   default calls a member of the group, stops the build
   (`unknown local`). At the pin too (backlog item 97).
2. In a function, a default with no annotation that calls a
   lambda declared one line before has a false S100 "read
   before its declaration". At the pin too (backlog item 95).
3. A lambda whose default calls the lambda itself stops the
   checker (the stack ends). At the pin too (backlog item 96).
4. Where the index has no owner for an identity, the lowering
   reports an internal error, `raise_sites` answers that the
   default can raise, and the scanner and the alias check skip
   the call. No program reaches these.
5. No review read round 4.

### 440.6 Phase Review

Ten jobs of the coding agent in four rounds, and two reviews.

- Round 1 kept the copies and made each a child of the call
  (the second form that rule 5 had). Review 1: CRITICAL 1,
  MAJOR 1, MINOR 4. CRITICAL: `trap_sites` read a copy with the
  loop ranges of the caller and removed the index check; the
  two native tiers printed a value from outside the array and
  ended with exit 0. MAJOR: a copy in a copy kept the
  placeholder, and nine programs stopped the build. MINOR: the
  check time doubled for each level of a default that calls a
  lambda with a default (depth 20: 0.015 s to 3.3 s).
- The full gate on the tree of round 1 had exit 0. The two
  native tiers shared the wrong value (principle 12). `t137`
  is the witness: the build of round 1 prints one more number
  and ends with exit 0.
- The contract let the second form in. Rule 5 changed, and
  round 2 removed the field `params`. The first two jobs of
  round 2 moved one or two readers each and stopped at a state
  that builds; the handoff let them. The last job deleted the
  field first and fixed each reader that the compiler
  reported.
- After round 2: the three programs of the CRITICAL trap as at
  the pin; the nine of the MAJOR run with the output of
  `node`; `check` at depth 20 and 22 costs 0.00 s. The matrix
  of 208 programs: 196 run with one output in the three tiers
  and the output of `node`, 12 have the rejection of the pin,
  none stops the build.
- Round 3 added `t137`, `a617`, and the tests. One test of the
  LIR facts failed for `a617`: its support code did not count
  the exception edge of the body of a default. The lowering
  was right (one default function for each owner and
  parameter); the support code changed.
- Review 2, of round 3, with the whole diff: CRITICAL 0, MAJOR
  0, MINOR 6. About 70 programs in the pin, the dev tier, the
  ship tier, `node`, and `tsc`: no program that ran at the pin
  changed. A default that raises in the `try` of the caller,
  index ranges of owner and caller loops, identities in
  generic instances, lambda groups and loops, value classes,
  `V | null`, `A | null`, and 14 forms of the module
  initializer order. `check` of 1,494 files and `run` of 134
  trap entries equal the pin.
- MINOR 1: `raise_sites` decided each lambda fact again in each
  turn of the fixed point (800 functions in one chain: 0.20 s
  to 1.34 s). Round 4: 0.28 s at the pin and 0.28 s now; 2,000
  functions at depth 30: 0.37 s and 0.35 s. MINOR 2 to 6: a
  test header that claimed a cost, a test with no firing
  control, a verifier test with one mismatch only, support
  code that built the index for each call, and leftovers of
  the copy form. Round 4 closed each.
- Round 4 against round 3: `check` of 1,508 files and `run` of
  790 files give equal output. A source-scan test pinned three
  constructor sites of the function table in `raise_sites`;
  round 4 left one, and the count changed.
- The unit tests cost 0.01 s to 0.04 s each.

Gate: `gate full 58c4bfe943955fa38a1a7ebf415a06b03f781d8c dirty:60 debug 4827/0/10 release 4804/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.
