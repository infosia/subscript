# M70: the nested positions of a nullable string-literal alias

Measurement round of 2026-12-28 at `9ee1f177` (release CLI,
arm64). The prototype landed nothing: the tree was equal to
`9ee1f177` at the end. Origin: backlog item 70; owner decision
of 2026-12-28 that the nested positions start with a
measurement.

## The rule that the prototype contradicts

§407 rule 7: `A | null` of a string-literal alias is not legal
as an array element, a type argument, a `Map` value, a
`FixedArray` element, or the result of an async function or a
generator (S011). §432 rule 1: a nested `A | null` is not a
JSON type (S014). The boundary positions of §407 rule 8 and a
field of a `@ValueType` class were not part of the round.

## A. HEAD

271 generated programs; `tsc` accepts each. Aliases: plain,
wire-mapped, and two aliases with a shared member text.

| Verdict at HEAD | Programs |
|---|---:|
| accepted | 12 |
| S011 | 183 |
| S014 | 57 |
| another code | 19 |

The 12 accepted programs print the output of `node`. They are:
`T | null` with `T = A` by an explicit type argument, a lambda
result in a field, an array literal as a `for…of` subject, and a
`map` of a field as a `for…of` subject. A binding
`const xs = [p(), n(), p()]` is S011: inference is accepted only
where no binding holds the type.

## B. The prototype

Change: the rejection of rule 7 came out of
`compiler/src/check/nullable_alias.rs`,
`check/expr/type_arguments.rs`, and `check/instance_chain.rs`;
the nested rejection came out of `json_serializable`; a key kind
for the alias went into `compiler/src/hir/collections.rs` and
`codegen/src/lir_types.rs`. Six files, 5 lines added, 78 lines
removed. The mapping of §407 rule 10 did not change.

| Tier | Programs | Equal to `node` |
|---|---:|---:|
| dev | 271 | 210 |
| ship | 100 (sample) | 100 |
| interpreter | 50 (sample) | 50 |

No wrong value, no internal error of §407 rule 10, no
diagnostic of §431 rule 4, no LIR verifier failure, and no
stopped build in the last prototype. Three programs trap on an
out-of-bounds read, as the contract states.

The 58 programs that the last prototype rejects (S011: 0):

| Form | Programs | What `string \| null` gives for the same form at HEAD |
|---|---:|---|
| `find` on a nullable element | 6 | S014 "`find` is rejected: On a nullable element, the result needs both `null` and `undefined`" |
| `Map.get` on a nullable value | 6 | S014, the same reason |
| `join` on nullable elements | 6 | S014 "not interpolatable (Q22)" |
| `splice` with inserted elements | 6 | S014 (Q27) |
| a template with no narrowing | 6 | rejected |
| `=== undefined` on a null value | 6 | rejected |
| a `Map` from an array of pairs, `entries()`, a tuple annotation | 12 | not measured for `string \| null` |
| an async handle with no `await` | 3 | rejected for each type |
| a comparison of two different aliases | 1 | rejected |
| other | 6 | not classed in the report |

A `Map` key and a `Set` element of `A | null` ran in the
prototype with the bit hash of an `i32` key. At HEAD
`Set<string | null>` and `Map<string | null, V>` are S014
("not a permitted Map/Set key kind (Q24)").

## C. Cost

- The emitted C of 100 programs that HEAD accepts: byte-equal.
- `check` time of five corpus files, median of 5, HEAD against
  the prototype, in ms: 5.35 / 6.30, 4.54 / 4.40, 37.5 / 37.2,
  16.8 / 16.8, 3.74 / 3.81.
- 1,000,000 elements, ship tier, median of 5, fill / sum loop
  in ms: `(A | null)[]` 6 / 5; `A[]` 5 / 5; `i32[]` 5 / 5. The
  emitted C has an `int32_t` element for each of the three.

## D. The existing corpus under the prototype

`check` and `run` of 1,460 files: seven differ, each a reject
entry of the rules that the prototype took out (`r648`, `r649`,
`r686` to `r690`).

## E. Result

- The rejection of rule 7 has no reason in the representation
  for an array element, a `FixedArray` element, a type
  argument, an async result, a generator result, and the JSON
  forms: the prototype removes checks and adds no mapping.
- Each operation that the prototype still rejects is one that
  `Ref | null` rejects at HEAD for the same reason, where the
  round or the planner measured `string | null` or `C | null`
  (`find`, `get`, `join`, `splice`, a nullable key).
- Limits of the round: 271 programs, a sample of the cross
  product; 11 minutes; no allocation count; one fill ratio.
