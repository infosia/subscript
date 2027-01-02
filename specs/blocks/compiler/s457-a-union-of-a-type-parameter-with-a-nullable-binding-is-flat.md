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
  `js-comparable`. It has each row of the problem table in the
  two spellings, a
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
   the `null` twin is accepted. *(Closed by §458.)*
2. Rule 3: `const b: A | null = must(gu());`. `tsc` infers `A`
   from the argument.
3. A recursive generic with the argument `T | null` is S100:
   `return f<T | null>(x, n - 1);` in `f<T>(x: T | null, n: i32)`,
   and a field `next: L<T | null> | null` of `class L<T>`. The
   text says that the chain of instances grows without bound.
   With rule 1 the chain is finite. The pin gives S011. `tsc`
   accepts. Contrived.
4. A callback with no parameter annotation beside a nullable
   argument is S100:
   `const b: A | null = f(gn(), (a) => a);` for
   `f<T>(x: T, g: (a: T) => T | null): T | null`. The text names
   `(A | null) => A | null` against `(A) => A | null`. The pin
   gives S011. `tsc` accepts. An explicit type argument, an
   annotated callback, and a declaration with no annotation
   check. Rule 4 keeps the candidates. Realistic, rare.
5. The context is not a candidate for a type argument of a
   class result: `const b: B<A | null> = bx(gn());` for
   `bx<T>(a: T | null): B<T>` is S005. The pin gives S011. `tsc`
   accepts. `bx<A | null>(gn())` checks.
6. A union through a concrete alias and a nested written union
   stay S011: `type N = A | null;` with `x: N | null`, and
   `(T | null) | null`. The pin is equal. `tsc` accepts. Rule 1
   names a type parameter only.
7. An array element annotation `(A | undefined)[]` is S012
   (§455.3 item 11), so `first<T>(xs: T[]): T | undefined` has
   no accepted twin of the `null` row. *(Closed by §458.)*
8. No program of the corpus fails if the change of the instance
   substitution goes: `a645` stays accepted. One unit test
   calls the substitution with a nullable result and a nullable
   argument, and fails. The matrix of round 1 has the programs.
9. `r771` gives the same S011 at the pin. It is the control of
   rule 3.

### 457.4 Amended sections

- §195.1 and §212.1: a union of a type parameter with a binding
  of the same spelling is the binding (rule 1).
- §455.3 item 1 is closed.
- C7 names the entries.

### 457.5 Phase Review

*(Added 2027-01-02.)* Two rounds and one review by a fresh
reviewer, on the tree against `20594feb`.

- Round 1: rule 1 in the annotation resolver and in the
  substitution of instances; 44 lines in two production files.
  No change of inference, HIR, LIR, or the runtime. The matrix
  of M114 again (16,575 programs) and 720 more programs: no
  accepted program that `tsc` rejects, no pin accept lost, no
  output or emitted C that differs among programs that the two
  compilers accept, each new accept equal to `node`. Each of the
  632 accept entries of the pin emits the C of the pin. `check`
  of the corpus, median of five: 5.143 s at the pin, 5.146 s.
- The matrix has 67 programs that the pin accepts and that stop
  at a read of an empty array where `node` prints a line. The
  pin and the new compiler are equal on each.
- Review, on the tree of round 1: CRITICAL 0, MAJOR 1, MINOR 5.
  About 265 programs on the pin, the new compiler, `tsc`, and
  `node`; two equal on the ship tier. None accepted that `tsc`
  rejects; no pin accept changed. MAJOR: no test accepted the
  `undefined` spelling, so the resolver check of that spelling
  had no guard. The MINOR findings are items 3 to 6 and 9.
- Round 2, tests only: four rows of the `undefined` spelling in
  `a645` and in the unit test, and a unit test of the
  substitution. With each of the two resolver checks removed,
  the unit test and `a645` fail. With the substitution change
  removed, only the unit test fails (item 8).
- The unit tests cost 0.02 s.
- Gate, on the tree of round 1:
  `gate full 20594feb7e97516abf82b057c33ce24f00cb839b dirty:10 debug 4968/0/10 release 4945/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
- Gate, on the tree of round 2:
  `gate full 20594feb7e97516abf82b057c33ce24f00cb839b dirty:10 debug 4969/0/10 release 4946/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
- Not measured: the interpreter as a separate run, an async
  generic at run time, a Worker, a generic from another module,
  the Linux and Windows hosts.
