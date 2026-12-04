<!-- §405 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 405. A chain that passes a lambda in each constant has a linear check

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 44
(§400.5 item 1).

Problem, measured at `c106379a` with the debug CLI (`check`, startup
included). Each constant is `const kI: i32 = kI-1 + invoke((): i32 => I);`
with `function invoke(f: () => i32): i32 { return f(); }`.

| Constants | Time |
|---|---|
| 250 | 0.40 s |
| 500 | 1.16 s |
| 1,000 | 4.24 s |

A plain chain of 1,000 constants takes about 0.11 s (§400). Double the
length gives about 3.6 times the time.

1. **§400 solves the flow of function values one time**, with a work
   list.
2. **Each route of an indirect call reads each lambda that reaches the
   parameter** (`compiler/src/check/init_effects.rs`, the loop over the
   made order, §400.5 item 1). The parameter of `invoke` holds each
   lambda of the module, so each of N routes reads N lambdas.
3. **§332 rule 4 needs the targets** of an indirect call: a target that
   reads a later global gives the diagnostic of the order.

### 405.1 Rules

1. **A lambda with no parameter and no effect is not a target of a
   route and not a member of a flow set.** No effect: its summary has no
   access, no call, no indirect call, no lambda, no escape, and no
   argument (`route_inert`). Such a lambda reads no global and calls
   nothing, so it cannot give a diagnostic of the order. The check of a
   chain where each constant passes such a lambda is then linear.
   A lambda with a parameter or an effect keeps the work of problem 2
   (§405.5 item 1).
2. **Each diagnostic of the order (§137, §241, §332, §382, §400) keeps
   its code, its position, and its route text.**
3. **No output changes.**

### 405.2 Acceptance

1. **The measurement first.** The round repeats the table, counts the
   work of a route (the lambdas read for each route), and states the
   cause. If the cause is not that of problem 2, the round stops and
   reports it.
2. A count test (the convention of
   `compiler/src/check/init_effects/chain_cost.rs`, the driver of the
   check): the count of the work for 200 constants is at most 2.2 times
   the count for 100. It fails with the change removed.
3. A test of rule 2: a lambda passed to `invoke` that reads a later
   global, after a chain of such constants, gives the diagnostic of the
   same program with no chain; a control with the global before it is
   accepted.
4. The table after the change: each doubling of the length is at most
   2.5 times the time. The chain has a lambda and a call in each
   constant, so its time is not compared with the plain chain.
5. `check` of each `.ts` file of the corpus and the examples gives the
   output of the pin binary.
6. `tools/gate.sh full` passes.

### 405.3 Sections this one amends

- §400.5 item 1 closes.
