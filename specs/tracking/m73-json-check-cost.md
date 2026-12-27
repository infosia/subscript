# M73: where the time of the JSON check goes

Measurement round of 2026-12-27 at `3a00174a` (release CLI,
arm64, wall seconds, one run). The prototype landed nothing.
Origin: backlog item 73.

## Workload

One module with a chain of C classes (class i has two scalar
fields and one field of class i+1) and K calls in `main`:
`JSON.stringify(new C0())` or `JSON.parse<C0>(…)`.

## A. Time of `subscript check` at HEAD

| Classes | Calls | `stringify` | `parse` |
|---:|---:|---:|---:|
| 1 | 400 | 0.07 | |
| 3 | 100 | | 0.09 |
| 3 | 400 | | 0.57 |
| 10 | 50 | 0.05 | 0.13 |
| 10 | 100 | | 0.33 |
| 10 | 200 | 0.27 | 0.97 |
| 10 | 400 | | 3.05 |
| 20 | 100 | 0.25 | 0.92 |
| 20 | 400 | 2.27 | |
| 20 | 800 | 7.37 | |

Four times the calls cost eight to ten times the time. Ten
classes and one hundred `JSON.parse` calls are a size that a
program written in good faith reaches. Backlog item 73 named the
size contrived from a measurement with 60 classes only.

## B. Where the time is

Timers in the checker (the host refused a sampling profile).

| Stage | `10 400 p` | `20 400 s` |
|---|---:|---:|
| `check_program_with`, all | 3.044 | 2.189 |
| `capture::check` | 1.451 (47.7%) | 1.356 (61.9%) |
| `raise_sites::decide_can_raise` | 0.890 (29.2%) | 0.330 (15.1%) |
| `check_bodies` (with the JSON helpers: 0.095 and 0.059) | 0.135 | 0.089 |
| `validate_layouts` | 0.045 | 0.032 |
| `element_receiver::check` | 0.027 | 0.020 |

The stages of the table sum to 2.55 s of 3.04 s. The rest has no
timer.

## C. What grows with the square of the calls

`module.functions`. Each JSON call adds its own helper functions
to the list. `capture::Analysis::function`,
`raise_sites::call_can_raise`, and `call_defaults_can_raise` find
a function with a linear search of that list for each call
expression. The count of searches and the length of the list
grow together.

The time does not depend on the count of distinct root types:
with 100 class declarations, 400 `parse` calls of one root type
take 3.11 s and 400 calls over 10 root types take 3.18 s.

## D. Prototype: one helper for each type and direction

A table `(Type, tracking, text of the type) -> helper name` in
the checker; a second call of the same type calls the helper of
the first. Eight lines in three files.

| Classes | Calls | Kind | HEAD | Prototype |
|---:|---:|---|---:|---:|
| 10 | 100 | parse | 0.33 | 0.010 |
| 10 | 400 | parse | 3.05 | 0.020 |
| 20 | 100 | parse | 0.92 | 0.014 |
| 20 | 400 | stringify | 2.27 | 0.025 |
| 20 | 800 | stringify | 7.37 | 0.044 |

The emitted C of 11 of the 17 `corpus/accept` entries with a JSON
call gets smaller (`a70`: 349,676 bytes to 241,527; `a264`:
101,217 to 52,190). The output of each of the 17 is the same.

The prototype is not a form that can land as it is: a helper
holds the position of the first call. A program that calls
`JSON.stringify` with a finite value at line 4 and with a NaN at
line 5 traps with the position of line 4 (HEAD: line 5). §18
requires the position of the fault.

The two test commands did not run to the end under the
60-second limit of the round (1,358 compiler tests and 594
codegen tests passed before the stop; no failure).

## E. Other operations

A worker `post` (0.005 s at 100 calls, 0.009 s at 400) and a host
completion with `await` (0.017 s and 0.050 s) do not show the
growth. The worker descriptors have a keyed table.

## Result

Two separate changes:

1. The analyses find a function by a keyed table. This removes
   the square for each source of generated functions, and changes
   no output. Section §424 takes it.
2. One JSON helper for each type and direction. It removes the
   helpers themselves (less check time, less emitted C). It needs
   a form that gives the helper the position of the call. Backlog.

## M73b: a shared helper and the position of the call

Second measurement round of 2026-12-27 at `10bad6b2` (after
§424). The prototypes landed nothing. Wall seconds, median of
three runs, release CLI, arm64.

### What a helper holds that belongs to one call

- The fault position: each expression of a helper has the
  position of the call that made it.
- The text of the target type of a `parse` (an operand of the
  mismatch message).

The other facts belong to the type: the shape, the tracking
flag, the result type, the mismatch path (the runtime builds it).

### Forms

- A. The helper takes the position as a parameter, and each
  operation of the helper with a position reads it. Prototype:
  the checker and the ship tier, 6 files, 21 lines. The parameter
  exists in the emitted C only, which §20 does not allow: a
  landed form needs it in the HIR and the LIR, and in the three
  tiers.
- B. The helper reports a failure to its caller, and the call
  site gives its own position. Prototype: the checker, the ship
  tier, and the runtime, 6 files, 29 lines. It writes the first
  trap record again and moves the observer notice, against §18.1
  and §18.2a.
- C. No mechanism of the runtime gives a fault of a callee the
  position of the caller.

| Check | HEAD | A | B |
|---|---:|---:|---:|
| 10 classes, 100 `parse` | 0.222 | 0.010 | 0.016 |
| 10 classes, 400 `parse` | 0.997 | 0.019 | 0.019 |
| 20 classes, 400 `stringify` | 0.735 | 0.024 | 0.024 |
| 20 classes, 800 `stringify` | 1.513 | 0.041 | 0.042 |

| Emitted `program.c`, bytes | HEAD | A | B |
|---|---:|---:|---:|
| `a70` | 362,831 | 203,730 | 261,979 |
| `a264` | 101,003 | 51,520 | 54,682 |
| `a372` | 169,808 | 79,621 | 97,132 |

| Ship tier, with the start of the program | HEAD | A | B |
|---|---:|---:|---:|
| 1,000,000 `stringify` of a class with three scalar fields | 0.512 | 0.523 | 0.524 |
| 200,000 `parse` of the same class | 0.117 | 0.118 | 0.118 |

Helper functions for the chain of 10 classes and 100 calls: 2,500
at HEAD and 25 with A or B (`parse`); 1,300 and 13
(`stringify`). Neither prototype shares a helper of a child type
between two root types.

Positions: the ship tier of A and of B reports line 5 for the
call of line 5, as HEAD. The development tier and the
interpreter were not built, and report line 4. The caught
mismatch of a `parse` prints the same message in the three tiers
at HEAD, A, and B. `cargo test -p subscript-codegen`: 1,369
passed with A and with B.

### What a landed form decides

1. A or B. A makes the smaller C and changes no rule of §18. It
   needs a position operand in the shared IR.
2. The text of the target type: a part of the key, or a
   parameter.
3. A helper for each root type, or a helper for each type that
   root types share.

## M73c: §426 as landed (2026-12-27)

Release CLI, arm64, user seconds, the landed tree of §426 against
the pin `0c9b07e6`. One run each, except where a list is given.

| Chain, calls | `check` pin | `check` landed | `run` pin | `run` landed |
|---|---:|---:|---:|---:|
| 10 classes, 100 `parse` | 0.20 | 0.01 | 1.61 | 0.03 |
| 10 classes, 400 `parse` | 0.91 | 0.02 | 6.76 | 0.06 |
| 20 classes, 400 `stringify` | 0.67 | 0.02 | 6.63 | 0.71 |
| 20 classes, 800 `stringify` | 1.38 | 0.04 | 13.65 | 1.67 |

| Emitted C, bytes | pin | landed |
|---|---:|---:|
| `a70` | 318,981 | 209,869 |
| `a264` | 90,303 | 46,616 |
| `a372` | 151,608 | 81,004 |

| Run time, user seconds | pin | landed |
|---|---|---|
| Ship tier, 1,000,000 `stringify` (5 runs) | 0.50, 0.50, 0.49, 0.50, 0.50 | 0.53, 0.50, 0.50, 0.50, 0.50 |
| Ship tier, 200,000 `parse` (5 runs) | 0.14, 0.11, 0.11, 0.11, 0.11 | 0.14, 0.11, 0.11, 0.11, 0.11 |
| Development tier, 1,000,000 `stringify` (4 runs) | 0.600 to 0.613 | 0.606 to 0.623 |
| Development tier, 200,000 `parse` (4 runs) | 0.127 to 0.132 | 0.128 to 0.130 |

The ship tier and development tier run times were measured at
the tree of rounds B and C; the later rounds changed the checker
and the interpreter only.

Helper functions for the chain of 10 classes: 23 for `parse` and
12 for `stringify`, with 1 call and with 100 calls. The prototype
of M73b counted 25 and 13.

