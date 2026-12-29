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
5. **A call site holds no copy of a default that a later step
   changes.** Cause of the first stop: a call site holds a copy
   of the parameters of a module lambda (`LambdaDefaults.params`),
   made before the checker finishes the arguments that it holds
   for a later step; the step that finishes them does not reach
   the copy. The call site names the lambda, and the consumer
   reads the defaults from the record of the lambda. If a
   consumer cannot reach that record, the one traversal of the
   children of an expression gives the copies, and each step
   that changes a default uses that traversal.
6. **An LIR default function names the lambda whose environment
   it reads.** Cause of the second stop: the default function of
   a lambda that captures has the captures of its owner and no
   lambda identity, and the check of a captured closure follows
   the `MakeClosure` of the function. The record of the function
   carries the owner lambda. The check of the identity of a
   captured value reads the owner where the function is a
   default function. The LIR verifier refuses a default function
   that reads a capture and names no owner.

### 440.2 Not in this section

- A call through a function value passes every parameter
  (C24): `let L = (a, b = …) => …` and a lambda in a field stay
  as they are.

### 440.3 Acceptance

1. Accept entries with a `js-comparable` header, each a stop of
   the build at the pin, each with the output of `node`: the
   rows of the table, with a call that omits the argument and a
   call that gives it.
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
