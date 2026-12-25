# §416: an optional parameter of a reference type is a `T | undefined` value

The contract pin is `83b7da36`. `tsc` is 5.9.2. The host is Darwin
arm64.

## Form

An optional parameter whose type has a legal `T | null`, and is not
a value type of §406 rule 1, gets the declared type `T | undefined`
and a null default in the HIR. It has no presence parameter and no
presence binding. `hir::Param.optional` holds the `?` of the
declaration; the spelling pass (`compiler/src/hir/spelling.rs`) and
the host entry check read it. A call that omits a trailing reference
argument passes `Zero`. No file of `codegen/src/` or `runtime/`
changes.

A value type, a string-literal alias, and a type with no nullable
form (`FixedArray`, `Promise`, `Date`, `RegExp`, a generator) keep
the presence parameter. A parameter whose type is a type parameter,
with or without a constraint, has the site `OptionalTypeParameter`;
the form `x: T | null = null` checks for an unconstrained `T`, for
`T extends HasX`, and for `K extends string`.

The interface comparison takes the declared `T` of such a parameter
(`compiler/src/check/interface.rs`); `type_fits` does not change.

## Measured

| Item | Result |
|---|---|
| `a560` at the pin | S005: 5, S100: 8, S012: 5 |
| `tsc` on `a560`, `r659` | accepts each |
| `tsc` on `r660` | TS2345 at 9:43 |
| `function f(a?: A)` in the emitted C | two source arguments at the pin, one now |
| `f()` in the emitted C | passes `0`, with no helper call; `a: A \| null = null` calls one default function |
| `f()` on `f(n: i32 = 1, a?: A)` | one default function for each omitted parameter, as for `a: A \| null = null` |
| 5,000,000 mixed calls, ship | 0.05 s; 0.08 s for the `null` spelling |
| `check` of 1,397 `.ts` files, the pin against the new CLI | 5 differ: `a560`, `r659`, `r660`, and the message text of `r439` and `r463` |
| The LIR text snapshot | the blocks of `a559` and `a560` |

`a560.expected` has eleven lines; each is the value that the source
states, and `node` prints the same lines. An absent read gives 0,
the generic array length gives -1 when absent and 2 when present,
and a present `A.x` gives 7.

The message of a read with no fact of a `T | undefined` value names
`!== undefined`: "`Job | undefined` may be null here; narrow with
`!== undefined` first" (`r439`), and the S005 text of a value at a
place that expects `T` ends with "; test it with `!== undefined`
first". The `null` spelling keeps its texts.

## Phase Review measurements

- About 230 programs through `check` of this tree, `check` of the
  pin, and `tsc`; each accepted one on dev, ship, and `node`. No
  form reads an absent parameter, but the one of §416.5 item 1,
  which the pin has.
- Signatures that mix the two kinds
  (`n?: i32, a?: A, p?: Promise<i32>, s?: string`), with 12, 9, and
  8 combinations of arguments: dev, ship, and `node` are equal.
- Arguments from `Map.get`, `find`, `findLast`, `pop`, `shift`, a
  function result, and a local; an absence passed on through three
  functions; the `undefined` token; a call through a constraint.
- Each written `p: A | undefined` annotation of a parameter stays
  S012.

Not measured: the interpreter on the review programs (the gate runs
`a559` and `a560` there), a hot reload that changes the signature, a
host other than Darwin arm64.
