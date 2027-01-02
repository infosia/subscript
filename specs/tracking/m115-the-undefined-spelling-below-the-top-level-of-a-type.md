# M115: the `undefined` spelling below the top level of a type

*(2027-01-02.)* A measurement round for backlog item 111. It
lands nothing. The prototypes contradict §195.1 rules 5 and 6.

## The pin

Measured at `5aa8255c` with the release CLI and `tsc`. `g()` has
the result `A | undefined`. The `null` twin of each form checks
at the pin. `tsc` accepts each form in the two spellings.

| Form | Here | Rule |
|---|---|---|
| `const a = id(g());` | S012 | 6 |
| `const xs = [g()];` | S012 | 6 |
| `const f = () => g();` | S012 | 6 |
| `ks.map((k: i32) => g())` | S012 | 6 |
| `new Box(g())` | S012 | 6 |
| `id<A \| undefined>(g())`, `new Box<A \| undefined>(g())` | S012 | 5 |
| `const xs: (A \| undefined)[] = [g()];` | S012 | 5 |
| `Map<string, A \| undefined>` | S012 | 5 |
| `(): A \| undefined => g()` | S012 | 5 |
| `(a: A \| undefined): boolean => a === undefined` | S012 | 5 |
| a function type with such a parameter or result | S012 | 5 |

## The prototypes

One binary with a switch. Each prototype keeps the
representation: the nullable pointer, and the managed box of a
value class. Each keeps the S011 of two spellings, the rule of a
string-literal alias (§407), the rule of an optional parameter
(§416), the rule of JSON of a class with such a field (§455),
the rules of a descriptor member (§441, §442), and the rules of
a host and a Worker boundary.

- P1: the positions of rule 6. Each type that inference builds
  can hold the spelling.
- P2: P1, and the written positions of rule 5 that are not an
  alias, a `Promise`, or a generator: a type argument, an array
  element, a `Map` value, a `Set` element, a function type, a
  lambda parameter, an arrow result.
- P3: P2, and a type alias, `Promise<T | undefined>`, and a
  generator result.

The prototype has 49 added and 15 removed lines in six checker
and HIR files. The HIR type visitor gets a position kind for a
lambda signature; a storage position keeps its check. No change
of an HIR value, LIR, a tier, or the runtime.

## Results

The matrix has 6,804 programs: 18 positions, nine element
types, 21 uses, each with the `null` twin. The axes come from
`Type`, the annotation resolver, the container argument rules,
and the HIR type visitor.

| Mode | Accepts | New | New that `tsc` rejects | Differs from `node` | Pin accepts lost or changed |
|---|---:|---:|---:|---:|---:|
| pin | 1,080 | | | | |
| P1 | 1,452 | 372 | 0 | 0 | 0 |
| P2 | 1,944 | 864 | 0 | 0 | 0 |
| P3 | 2,160 | 1,080 | 0 | 0 | 0 |

- Each accepted program of the matrix runs with an absent value.
- Ship tier: 30 programs for each prototype; each equals the dev
  tier.
- The corpus: the emitted C of each accept entry equals the pin
  for each prototype. Six reject entries become accepted with
  P3: `r429`, `r430`, `r431`, `r432`, `r663`, `r743`. No other
  verdict and no output of an accept entry changes.
- `check` and `run` of the corpus and the examples, median of
  five: 11.355 s at the pin, 11.379 s, 11.395 s, and 11.366 s.
- Programs of the matrix that `tsc` accepts and that have S012
  as the first diagnostic: 1,446 with P1, 378 with P2, none
  with P3.

## Forms where the spelling can change an output

| Form | `node`, `null` twin | `node`, `undefined` twin | P3 |
|---|---|---|---|
| `JSON.stringify` of an array with an absent element | `[null]` | `[null]` | equal in each |
| `indexOf` and `includes` of the absence | `0`, `true` | `0`, `true` | equal in each |
| a template with an absent class value, `join`, `String(x)`, `typeof` | differ | differ | rejected in each twin, by rules of their own |
| `===` between an element of each spelling | `false` | `false` | S012 (§195.3) |
| a default parameter that gets the absence | `true` | `false` | the `undefined` twin is S012 |
| `Map.get` with a nullable value type, `find` on a nullable element | | | S014 in each twin (§195.5) |
| `new Array(n)`, a hole | | | S014 in each twin (§105.3) |

The matrix of the coding agent has no program where the
prototype and `node` differ. Two forms outside the matrix do
(the next section).

## Wrong outputs of the prototype

Measured after the round with the prototype binary, `tsc`, and
`node`. `gx(0)` gives the absence and `gx(2)` gives an `A`.

| Program | P3 | `node` | Pin |
|---|---|---|---|
| `print(JSON.stringify(gx(0)));` | `null` | `undefined` | S012 (`r663`) |
| `show(gx(0))` for `show<T>(a: T): string { return JSON.stringify(a); }` | `null` | `undefined` | S012 |
| `[gx(2), gx(0), gx(1)].sort(cmp)`, where `cmp` puts the absence first: is element 0 absent, is element 2 absent | `true false` | `false true` | S012 |

- `JSON.stringify` of `undefined` gives `undefined`, not a
  string. The inferred type argument of the call holds the
  spelling, so rule 6 rejects the call at the pin.
- `sort` puts each `undefined` element last and does not call
  the comparator for it. A `null` element goes to the
  comparator.
- These forms match `node` with P3: `reduce`, `forEach`, `some`,
  `every`, `findIndex`, `concat`, `reverse`, `slice`,
  `lastIndexOf`, `pop`, a spread, and `JSON.stringify` of an
  array with an absent element at each depth.
- Correction (§458.5, review 1): `JSON.parse` to such an array
  was in this list. The probe printed a length only. A test of
  the parsed element gives `true` where `node` gives `false`.
- These forms stay rejected with P3 by a rule of their own: a
  default parameter of a type with the spelling, for a written
  type and for an instance of a generic; a default in a binding
  pattern; `sort()` with no comparator; a `Set` of such an
  element; JSON of a generic class instance whose field gets
  the spelling.

## Findings

1. Rules 5 and 6 protect no representation. They protect two
   measured outputs: `JSON.stringify` of a value whose type has
   the spelling at its top level, and `sort` of an array whose
   element type has it. A section that removes the rules needs
   a rule for each operation where JavaScript gives `undefined`
   a behaviour that `null` does not have. The matrix has no axis
   for that class.
2. The `undefined` token is S012 as an array literal element and
   as an argument of a builtin method with each prototype:
   `[undefined]` and `xs.push(undefined)` for
   `xs: (A | undefined)[]`. An element store
   `xs[0] = undefined`, a constructor argument, and `m.set(k,
   undefined)` check. The `null` twins check at the pin.
3. `Map.get` with the value type `A | undefined` and `find` on
   an `(A | undefined)[]` stay S014. JavaScript gives `undefined`
   for a miss and for a stored absence, so the `undefined` twin
   needs one state. The rule is wider than the representation
   needs for that twin.
4. Not measured: a host boundary, a Worker message, a mirror
   class, and a generic from another module, each with the
   spelling below the top level.
