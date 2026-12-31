# M113: uses of a value that `tsc` types as `never`

Measurement of 2026-12-31 at `51949389` (arm64), `tsc` 5.9.2
with the configuration of the gate, `node` 24. A measurement
round: the prototype is reverted and nothing landed. Origin:
backlog item 113; §452.3 item 1.

The rule that the prototype contradicts: §395 rule 2 and §402
rule 5. A read of a place with the facts of §378 rule 8 is
S011 at each use that the contract does not name.

## A. The pin

`W` is `let a: string | null = null;
ns.forEach((v: string): void => { a = v; });`, the same for
`o: A | null` and `q: i32[] | null`, and then
`if (a !== null && o !== null && q !== null) { … }`.

| Use in the branch | `tsc` | Pin |
|---|---|---|
| `const s = a; print(s);` | accepts | S011 |
| `const s = a; print(`${s.length}`);` | TS2339 | S011 |
| `const p = o; xs.push(p);` | accepts | S011 |
| `let s = a; s = "z"; print(s);` | TS2322 | S011 |
| `switch (a) { case "f": …; default: … }` | accepts | S011 |
| `const l = [a, "x"];`, `const l = [a];` | accepts | S011 |
| `if (o) { … }`, `if (!a) { … }` | accepts | S011 |
| `const v = a ?? "d"; print(v);` | accepts | S011 |
| `const v = c ? a : null; print(v ?? "d");` | accepts | S011 |
| `print(`${q[0]}`);` | accepts | S011 |
| `const { x } = o;`, `const l = [...q];` | accepts | S011 |
| `const l = wrap(a);` (`wrap<T>(v: T): T[]`) | accepts | S011 |
| `for (const v of q) { … }` | TS2488 | S011 |

`tsc` gives the copy the type `never`. A form that accepts the
copy must keep the member read of the copy rejected.

## B. The prototype

39 lines added in three files of `compiler/src/check`.

| Form | Lines |
|---|---:|
| P1: an inferred `const` whose initializer is a never value gets the facts of §378 rule 8 | 11 |
| P2: a `switch` subject is an equality operand of §395 rule 1 | 2 |
| P3: a truth test of a never value with no false value | 4 |
| P4: a never element of an array literal adds nothing to the join | 22 |

## C. Results

The matrix of the coding agent has 504 programs.

| Form | Programs | Prototype accepts, `tsc` rejects | Accepted by both |
|---|---:|---:|---:|
| P1 | 444 | 0 | 123 |
| P2 | 10 | 0 | 8 |
| P3 | 27 | 5 | 10 |
| P4 | 14 | 0 | 10 |

- Of the 350 programs of the P1 place axis, 280 are rejected
  for a cause that is not the copy (a bracket member, an
  enum, an optional parameter with no fact). Their count is
  not a result.
- 152 programs that both accept: no `run` output differs from
  `node`. 20 of them: dev and ship agree.
- P1 and P2, 22 programs run again on the prototype CLI: a
  copy passes to `print`, to a `string` parameter, to a
  template, to a second copy, to a lambda that returns it,
  and to `[s, "x"]`; the origins `a ?? "d"` and `id(a)` copy
  too. A member read, a method call, and a member read in a
  lambda are S011 where `tsc` gives TS2339. A `let` copy
  stays S011. `const s = a; if (s !== null) { … }` is S100
  (`tsc` accepts): the copy has the type `string`.
- P3 as built is wrong. Its permit is a position, and a member
  receiver shares the position of its truth expression:
  `r744`, `r745`, `r746`, `r749`, and `r750` become accepted
  (`tsc`: TS2339).
- P4 as built is wrong. It checks each element of an inferred
  array literal two times: ten accept entries become
  rejected, and three unit tests fail.
- `check` over `corpus/accept`, medians of five: 9.267 s at
  the pin and 9.202 s with the prototype (one process for each
  file, with a wrapper process).

## D. Form

- P1 needs no new record. The binding takes the two facts that
  a place has, so each existing rule for a read (§395, §402,
  §452) holds for the copy, a capture included.
- P2 is one site with an existing permit.
- P3 needs the identity of the tested operand (its extent,
  §452 rule 6a), not its position.
- P4 needs one check of each element, with the never state
  taken from that check.

## E. Not measured

- An element read `q[0]`, a destructuring, a spread, a
  `?:` with a `null` arm, and a generic call whose result type
  is not its type parameter: not in the prototype.
- A module-level `const`, a `using` binding, a `for`
  declaration, and a Worker.
- The interpreter as a separate run.
