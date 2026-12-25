# §415: an optional parameter of a type that is not nullable

The contract pin is `3e4e9e60`. `tsc` is 5.9.2. The host is Darwin
arm64.

## Form

Each type that is not nullable and names no type parameter takes the
path of §406: the hidden presence parameter and the presence fact. A
call passes the `Zero` argument of the HIR and `false` for an omitted
argument. An absent function value has a null code address and a
null environment. No file of `codegen/src/`, `runtime/`, or the HIR
changes.

The gate of the type is `Checker::optional_parameter_type`
(`compiler/src/check/signatures.rs`). `optional_type_parameter`
(`compiler/src/check/optional_parameter.rs`) finds a type parameter
in the declared type before the constraint projection, so the scan
of raw types (`compiler/tests/apparent_type_shapes.rs`) lists it.

Two sites reject a declaration:

- `OptionalParameter`: `name?: T | null`. The message gives
  `name: T | null = null`.
- `OptionalTypeParameter`: a type that names a type parameter. The
  message gives `name: T | null = null` with the written type, in
  parentheses for a function type.

## Measured

| Item | Result |
|---|---|
| `a559` at the pin | 40 errors, 23 of them S012 |
| `tsc` on `a559`, `r640`, `r659` | accepts each |
| `tsc` on `function bad(a?: A): i32 { return a.x; }` | TS18048 |
| `check` of 1,395 `.ts` files of the corpus and the examples, the pin against round 1 | 4 differ: `a559`, `r640`, `r659`, and the explanation text of `r349` |
| The LIR text snapshot | grows by the block of `a559`, 757 lines |
| The checker tests of the section | 21 tests, 0.06 s |
| `codegen/tests/optional_reference_parameter.rs` | two builds and one ship compile, 0.51 s |

The `.expected` of `a559` has nine lines. Each is the value that the
source states: line 1 `0 7 none x -1 2 0 2 0 1` (a class, a `string`,
an array, a function type, and a `Map`, absent and present); line 2
`0 0 7 7 7 7 0 7` (the absence passed on, `undefined`, `??=`, an
assignment, a capture); line 3 `0 7 0 7 0 7` (a constructor, a
method, a static method); line 4 `0 7` (after an `await`); lines 5 to
8 `1`, `0`, `1`, `7` (two generators); line 9 `4000` (2,000 calls
that allocate an array of two elements). `node` gives the same nine
lines.

`r659` has a read in a template literal, which `tsc` accepts, as
`r639` has for a value type. A member read with no fact has the same
site, and `tsc` rejects that form (TS18048).

## Phase Review measurements

- About 65 forms of a read with no fact, and about 90 forms of the
  fact: no form is accepted here and rejected by `tsc`.
- Absent and present parameters of `string`, an array, `string[]`,
  `i32[][]`, a class, a recursive class, `Box<i32>`, `Box<string>`,
  `Map`, `Set`, a function type, `Promise`, `Generator`, `Date`,
  `RegExp`, `Error`, and `FixedArray`, in a function, a method, an
  async method, a static method, a constructor, a generic function,
  an async function across an `await`, a generator across a `yield`,
  and a recursion: dev, ship, and `node` are equal. Most bodies call
  `Context.collect()` with the parameter absent.
- 1,000,000 calls: `a?: A, s?: string` and
  `a: A | null = null, s: string | null = null` have the same peak
  memory (ship 48.9 MB, dev 250.8 MB) and the same time (ship 0.91 s
  and 0.92 s).
- `optional_type_parameter` ends on a recursive class and on a
  generic instance.

Not measured: the interpreter on the review programs (the gate runs
`a559` there), a hot reload that changes the signature, a host other
than Darwin arm64.
