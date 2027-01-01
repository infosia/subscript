# M111: a written `T | undefined` annotation of a field, a parameter, and a module variable

*(2027-01-01.)* A measurement round for backlog item 111. It
lands nothing. The prototype contradicts §195.1 rules 5 and 6
and §451.1 rule 7: each of the three positions is S012.

## The pin

Measured at `4448ecca` with the release CLI, `tsc`, and `node`.
`A` is `class A { x: i32 = 1; }`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `class H { f: A \| undefined; }` | S012 | accepts | the field starts absent |
| `class H { f: A \| undefined = undefined; }` | S012 | accepts | runs |
| `class H { m: Map<string, A> \| undefined; }` | S012 | accepts | runs |
| `class H { s: string \| undefined; }` | S012 | accepts | runs |
| `class H { static f: A \| undefined = undefined; }` | S012 | accepts | runs |
| `constructor(public f: A \| undefined) {}` | S012 | accepts | runs |
| `function g(a: A \| undefined): i32` | S012 | accepts | runs |
| `let g: A \| undefined = undefined;` at module level | S012 | accepts | runs |
| `class H { f: A \| null = null; }` | runs | accepts | runs |
| `class H { f: A \| null; }` | S100 | TS2564 | |

`corpus/accept` and `examples` have 48 fields, 197 parameters,
and 35 module variables with a `T | null` annotation, in 183
files.

## The prototype

The prototype permits the annotation at three positions, each
with its own switch: P1 a field, P2 a parameter, P3 a module
variable. A field with no initializer and no constructor store
starts absent. The diff is 73 added and 20 removed lines in ten
files of `compiler/src/check` and `compiler/src/hir`. No LIR,
tier, runtime, or layout code changes: the two spellings have
one representation (§195.1 rule 1).

## Results

| Measurement | Result |
|---|---|
| Matrix: 10 positions, 8 types, 15 uses, each program with its `null` twin | 1,152 pairs |
| Accepted by the prototype | 584 |
| Accepted by the prototype and rejected by `tsc` | 0 |
| `run` against `node`, each accepted program | 0 differences |
| The ship tier against the dev tier, 30 programs | 0 differences |
| Generic matrix (a type parameter as `T`), 83 pairs: accepted and rejected by `tsc` | 0 |
| Corpus twins: 191 files with each `null` replaced; `tsc` accepts 154 | the prototype accepts 82 |
| `check` and `run` of 1,564 files against the pin | `r429`, `r430`, `r743`, `r663` are accepted; `r13` gives S011 and not S012 |
| `check` over `corpus/accept`, medians of five | 5.384 s at the pin, 5.382 s |
| Unit tests of the compiler | 940 pass; 7 fail, each pins the S012 or a JSON text |

Where `tsc` accepts both twins, the pin accepts the `null`
twin, and the prototype rejects the `undefined` program (170
programs), the causes are:

- a string-literal alias `L | undefined`: not in the set of
  §195.1 rule 4 (87 programs);
- a lambda parameter: the function type of the lambda holds
  the spelling below its top level (75 programs);
- a static field or a parameter property with one switch only
  (8 programs; see the missing facts).

## Findings

1. **`JSON.stringify` differs from `node`.** A class with a
   field `f: A | undefined` that is absent gives
   `{"n":2,"f":null}`. `node` gives `{"n":2}`. The `null` twin
   gives `{"n":2,"f":null}` in both. The JSON helper does not
   read the spelling of the field. Two corpus twins show the
   same difference. A section needs one of these: the helper
   omits the key of an absent field of the `undefined`
   spelling, or `JSON.stringify` and `JSON.parse` reject a
   class that has such a field.
2. **An inferred field and an inferred module variable are
   accepted by the prototype** (`class H { f = gu(); }`,
   `let g = gu();`): the storage slot does not record that the
   annotation is written. `tsc` accepts both, and `node` runs
   both. A rule that permits the whole type of a field and of
   a module variable, written or inferred, needs no such
   record.
3. **Missing facts for a rule with separate positions**: a
   static field is a HIR global with no mark of its origin; a
   parameter property is a HIR parameter with no mark. A rule
   that permits the three positions together needs neither.
4. **A lambda parameter stays S012.** Its function type has
   the spelling in a parameter, and §195.1 rule 6 rejects a
   type that holds the spelling below its top level. The
   prototype did not change function types.
5. A required parameter `a: A | undefined` needs its argument:
   `g()` is S100, and `tsc` gives TS2554. A store of `null`
   and of a `T | null` value is S100 or S012, as `tsc` rejects.
6. An exported module variable of an entry module has the
   verdict of the entry-export rule, with each spelling.
7. An optional property `f?: A` stays S012. The prototype did
   not take it.

## Not measured

- A Worker transfer of a class with such a field, a class of a
  host header, and a `@Descriptor` class.
- The interpreter as a separate run.
- `JSON.parse` into a class with such a field.
- The 72 corpus twins that the prototype rejects were grouped
  by code only (S012 and S011 in 66 of them), not by cause.

## Files

The prototype is not in the repository. The tree is clean
after the round.
