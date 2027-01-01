<!-- §457 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 457. A union of a type parameter with a nullable binding is flat

*(Added 2027-01-01.)* Origin: §455.3 item 1; backlog item 111;
`specs/tracking/m114-a-nullable-binding-of-a-type-parameter-in-a-union.md`.

Problem, measured at `b0dbc7b4` with the release CLI, `tsc`, and
`node`. `mustn<T>(a: T | null): T` throws on `null`; `must` is
the `undefined` twin.

| Form | `b0dbc7b4` | `tsc` | `node` |
|---|---|---|---|
| `const b: A \| null = mustn(gn());` | S011, `A \| null \| null` | accepts | runs |
| `const b: A \| undefined = must(gu());` | S011 | accepts | runs |
| `h.g = mustn(gn());`, `take(mustn(gn()))`, `b = mustn(gn());` | S011 | accepts | runs |
| `const b: A \| null = orn(gn(), new A());` for `orn<T>(a: T \| null, d: T): T` | S011 | accepts | runs |
| `new Box<A \| null>(null)` for `constructor(public v: T \| null)` | S011 | accepts | runs |
| `mustn<A \| null>(gn())` | S011 | accepts | runs |

The type parameter `T` has the binding `A | null`: from the
contextual type (§212.1 rule 1), or from a type argument. The
resolver then reads `T | null` as a union of two absences. In
TypeScript the union `(A | null) | null` is `A | null`.

### 457.1 Rules

1. **The flat union.** A type `T | s` resolves to `X | s` if the
   type parameter `T` has the binding `X | s` with the same
   spelling `s`. The binding can come from a type argument, from
   inference, from a contextual candidate during inference, and
   from the type arguments of a generic class.
2. The rule holds in each position where the resolver reads the
   type: a parameter, a result, a field, a local, the context of
   an argument, and a type inside a generic body.
3. A union of the two spellings stays rejected (S011, §195.1
   rule 3): `T | null` with the binding `X | undefined`, and the
   reverse.
4. No other rule of inference changes. The candidates and their
   order are those of §212.1 and §197 rule 3.
5. No program that the pin accepts changes its verdict, its
   output, or its emitted C (§212.1 rule 6).
6. A binding with the `undefined` spelling follows §195.1 rule 6
   as before: where the inferred type argument is
   `A | undefined`, the call stays S012.
7. The rule is a check-time step. No HIR node kind, no LIR
   instruction, no runtime function, and no layout changes.

### 457.2 Acceptance

- Accept entry `a645-flat-nullable-type-argument`,
  `js-comparable`. It has each row of the problem table, a
  generic class with a field `T | null` and the type argument
  `A | null`, a generic method, and a result `T | null` with the
  binding `A | null` (`first<T>(xs: T[]): T | null` with
  `xs: (A | null)[]`). Each line of the golden comes from a
  value that the program computes, for a present and for an
  absent value.
- Reject entry `r770-flat-union-keeps-the-absence`:
  `const b: A = mustn<A | null>(gn());` is S005; `tsc` gives
  TS2322. The pin gives S011.
- Reject entry `r771-flat-union-two-spellings`:
  `const b: A | null = must(gu());` is S011; `tsc` accepts.
- Unit tests: rule 1 for each source of a binding; rule 2 for
  each position; rule 3 with a control; rule 6 with its `null`
  twin as the control.
- Rule 5: the emitted C of each accept entry is equal to the
  pin.
- The three tiers give the golden of `a645`.
- `check` of the corpus costs the same as at the pin, inside the
  noise of the measurement.

### 457.3 Open

1. Rule 6: 1,538 programs of the matrix of M114 are S012 where
   the `null` twin is accepted.
2. Rule 3: `const b: A | null = must(gu());`. `tsc` infers `A`
   from the argument.
