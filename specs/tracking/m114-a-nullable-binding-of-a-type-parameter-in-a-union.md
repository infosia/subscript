# M114: a nullable binding of a type parameter in a union

*(2027-01-01.)* A measurement round for §455.3 item 1 (backlog
item 111). It lands nothing. The prototypes contradict §212.1
rules 1, 2, and 6.

## The pin

Measured at `b0dbc7b4` with the release CLI, `tsc`, and `node`.
`must<T>(a: T | undefined): T` and `mustn<T>(a: T | null): T`
throw on the absence. `gu()` has the result `A | undefined`, and
`gn()` has the result `A | null`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `const b: A \| undefined = must(gu());` | S011 | accepts | runs |
| `const b: A \| null = mustn(gn());` | S011 | accepts | runs |
| `h.f = must(gu());`, `take(must(gu()))`, `b = must(gu());` | S011 | accepts | runs |
| `const b: A \| null = orn(gn(), new A());` for `orn<T>(a: T \| null, d: T): T` | S011 | accepts | runs |
| `new Box<A \| null>(null)` for `constructor(public v: T \| null)` | S011 | accepts | runs |
| `const b: A = must(gu());` | runs | accepts | runs |

The text of the S011 names `A | undefined | undefined` or
`A | null | null`. The contextual candidate of `T` is the
contextual type `A | s` (§212.1 rule 1). The argument takes the
context of its parameter type `T | s` with that candidate, and
the resolver rejects the union of two absences.

## The prototypes

- P1: the contextual candidate of a nullable contextual type is
  the type with no absence. 5 lines. P1b adds a retry with the
  candidate of the pin, 92 lines.
- P2: the candidate of the pin; a union `T | s` with `T` bound
  to `X | s` of the same spelling resolves to `X | s`. 12 lines.
- P3 (a candidate from a non-literal argument removes the
  contextual candidate): not built. The failure is at the
  resolution of the argument context, before the argument gives
  its candidate, and the checker state has no priority for a
  candidate.

## Results

The matrix has 16,575 programs in both spellings: 15 shapes of
the generic function, 11 arguments, 10 contexts, 5 element
types.

| | P1 | P1b | P2 |
|---|---:|---:|---:|
| Pin rejects, prototype accepts | 2,084 | 2,084 | 1,370 |
| of these, `tsc` rejects | 4 | 4 | 0 |
| of these, the output differs from `node` | 0 | 0 | 0 |
| Pin accepts, prototype rejects | 35 | 0 | 0 |
| Both accept, another output or emitted C | 441 | 441 | 0 |
| Corpus and examples (1,576 files): files that change | 1 (`a419`) | 1 (`a419`) | 0 |
| Emitted C of 683 accept entries: files that change | | | 0 |

P2: 20 of 20 programs equal on the ship tier. `check` of
`corpus/accept`, median of five: 7.256 s at the pin, 7.255 s.

## Findings

1. P2 changes no program that the pin accepts, and accepts no
   program that `tsc` rejects. P1 changes the type argument of
   441 accepted programs and loses `a419`.
2. With P2, 3,060 programs that `tsc` accepts stay rejected.
   The largest group, 1,538, is S012 of §195.1 rule 6: the
   inferred type argument is `A | undefined`. The `null` twin of
   each is accepted.
3. With P2, `const b: A | null = first(xs);` for
   `first<T>(xs: T[]): T | null` and `xs: (A | null)[]` is S011.
   The prototype changes the resolution of one form of the
   union only.
4. A union of the two spellings stays S011:
   `const b: A | null = must(gu());`. `tsc` accepts.

## Not measured

An effect in an argument, the interpreter as a separate run, a
Worker.
