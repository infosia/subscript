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
