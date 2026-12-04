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

### 405.4 Phase Review

Form.

- `route_inert` (`compiler/src/check/init_effects.rs`) holds for a lambda
  whose summary has each of its ten fields empty (no access, call, made
  value, indirect call, call source, argument, escape, parameter,
  assigned parameter, or lambda). The flow (`init_effects/values.rs`)
  classifies such lambdas before the early return of a solve and keeps
  them out of the sources, the registration, and the route targets.

Measured. The cause: each route read each lambda that reaches the
parameter of `invoke` (49,898 route visits for 100 constants, 199,798
for 200).

| Program | Constants | Pin | Now |
|---|---:|---:|---:|
| `const kI: i32 = kI-1 + invoke((): i32 => I);` | 250 | 0.343 s | 0.100 s |
| the same | 500 | 1.160 s | 0.213 s |
| the same | 1,000 | 4.224 s | 0.495 s |
| `const kI: i32 = invoke((): i32 => kI-1 + 1);` | 1,000 | 5.670 s | 5.679 s |
| the plain chain | 1,000 | 0.162 s | 0.163 s |

| Item | Result |
|---|---|
| The count test, 100 and 200 constants | 398 and 798 route visits; with the exclusion removed, 49,898 and 199,798, and the test fails |
| The review: 75 programs where a lambda reaches a later global (a read, a call, a method, a getter, a constructor, a static field, an enum, a nested or a returned lambda, a capture, two modules) | The diagnostics of the pin, byte for byte |
| 1,363 `.ts` files under `corpus/` and `examples/` against the pin | No difference |

The rounds ran on codex. The first round preloaded the effects of the
roots and gave a diagnostic that the pin does not give; it stopped, and
the second round removed the preload.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 4
MINOR.

- MAJOR, fixed in the contract. Rule 1 said that the check is linear for
  a chain that passes a new lambda in each constant; the form excludes
  only a lambda with no parameter and no effect. Rule 1 now states the
  exclusion; the other lambdas are §405.5 item 1.
- MINOR, fixed: the comments of the exclusion; a second filter of each
  route (5 to 9 percent slower on a chain of lambdas with an effect);
  the module documentation of the cost tests.
- MINOR, open: item 2 of §405.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 2fa803cca4ed34bebae2ddf288905a01ed875164 dirty:3 debug 4575/0/10 release 4552/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0

[exited with code 0]
```

`tools/hygiene.sh`: exit 0.

### 405.5 Open

1. A chain where each constant passes a lambda with a parameter or an
   effect stays about quadratic: 5.7 s for 1,000 constants, and 11.5 s
   with a callback with a parameter (backlog item 44).
2. A chain of direct calls with no lambda grows faster than linear above
   1,000 constants: 0.23, 0.63, and 1.94 s for 1,000, 2,000, and 4,000;
   the pin gives the same.
