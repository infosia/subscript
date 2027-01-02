<!-- §455 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 455. A `T | undefined` annotation of a field, a parameter, and a module variable

*(Added 2027-01-01.)* Origin: backlog item 111;
`specs/tracking/m111-undefined-annotation-of-storage.md`. Owner
decision of 2027-01-01: §195.1 rules 5 and 6 and §451.1 rule 7
change for the three positions, and a class with such a field
has no JSON form.

Problem, measured at `4448ecca` with the release CLI, `tsc`, and
`node`. `A` is `class A { x: i32 = 1; }`.

| Form | Here | `tsc` |
|---|---|---|
| `class H { f: A \| undefined; }` | S012 | accepts; the field starts absent |
| `class H { m: Map<string, A> \| undefined; }` | S012 | accepts |
| `class H { static f: A \| undefined = undefined; }` | S012 | accepts |
| `constructor(public f: A \| undefined) {}` | S012 | accepts |
| `function g(a: A \| undefined): i32` | S012 | accepts |
| `let g: A \| undefined = undefined;` at module level | S012 | accepts |
| `class H { f = gu(); }` for `gu(): A \| undefined` | S012 | accepts |
| `class H { f: A \| null = null; }` | runs | accepts |

The two spellings have one representation (§195.1 rule 1). A
local (§451), a result (§195), and an optional parameter (§416)
have the type. The prototype of M111 permits the three
positions with no change of a tier, of the LIR, of the runtime,
or of a layout: of 1,152 programs it accepts 584, `tsc` rejects
none of them, and each has the output of `node`. One consumer
shows the spelling: `JSON.stringify` writes `"f":null` for an
absent field, and `node` writes no key.

### 455.1 Rules

1. **The positions.** The type `T | undefined` is legal as the
   type of:
   - an instance field and a static field of a class;
   - a parameter property of a constructor;
   - a required parameter of a function declaration, of a
     method, of a constructor, and of a method signature of an
     interface;
   - a module variable (`let` and `const`).

   The type is written, or it comes from the initializer of
   the field or of the module variable
   (`class H { f = gu(); }`, `let g = gu();`).
2. **The set of `T`** is the set of §195.1 rule 4. A type
   parameter is in it. `i32 | undefined` and a string-literal
   alias `L | undefined` keep their S011. In each of the
   positions of rule 1 the diagnostic is that S011, with the
   type as its cause: a module variable `let m: i32 | undefined`
   is S011, as a field and a local of the type are.
3. **The type** is the type of §195.1. Each rule for a field,
   a parameter, and a module variable of the type `T | null`
   holds with the other spelling: the facts and the narrowing
   of a field path, the tests of §447, `?.` and `??`, the
   logical assignment of §449, the capture rules, and the
   `never` state of §378 rule 8. The `undefined` token is a
   value in an initializer, in a store, and in an argument of
   these positions (§450 rule 2). A `null` literal and a
   `T | null` value do not convert (§195.1 rule 2).
4. **An instance field with no initializer and no constructor
   store starts absent**, as JavaScript gives it. Its HIR is
   the HIR of the field with the initializer `undefined`. The
   `null` twin keeps its S100, as `tsc` gives TS2564 for it. A
   static field and a module variable with no initializer keep
   their S100 ("require an initializer").
5. **A required parameter needs its argument.** `g()` for
   `function g(a: A | undefined)` is S100 (`tsc`: TS2554). The
   argument is a `T`, a `T | undefined`, or the token.
5a. **A call that infers its type arguments follows the
   `null` twin.** A parameter `a: T | undefined` takes a
   candidate for `T` from a `T` and from a `T | undefined`
   argument. The token as an argument gives no candidate, and
   it is legal where the declared type of the parameter has
   the `undefined` spelling at its top level:
   `new Nd("a", undefined)` for
   `constructor(public v: T, public next: Nd<T> | undefined)`.
   A contextual type does not change the verdict of the
   declaration: `const t: A = must(gu())` checks as
   `const t = must(gu())` does. A contextual type that is
   itself `A | undefined` follows the `null` twin too: the pin
   rejects the twin (§455.3 item 1). *(Added 2027-01-01 after the
   review: the tree of round 2 gave S012 for each of these,
   and `tsc` accepts each.)*
6. **A function with such a parameter can only be called.** A
   read of the function or of the method as a value is S012,
   with the text form of §416 for an optional parameter: it
   names the parameter and the lambda that calls the function.
   A function type holds no `undefined` spelling (rule 8).
   *(Replaced by §458.1 rule 2.)*
7. **A class with a field of the `undefined` spelling has no
   JSON form.** `JSON.stringify` of a value and `JSON.parse`
   to a type are rejected where the type has such a field,
   directly or through a field or an element. The diagnostic
   has the code of a type that JSON does not serialize. It
   names the class and the field, and it shows the form
   `f: T | null = null`. The reason is the output: JavaScript
   omits the key of an absent field, and the helper has one
   form of absence. *(Amended by §458.1 rule 4a: `JSON.parse`
   to such a type is S012.)*
8. **Each other position stays rejected** (S012): a lambda
   parameter, a function type, a type argument, a type alias,
   an arrow result, an `async` result, a generator result, an
   array element, an optional property `f?: T`, a getter, a
   setter, a default value `a: T | undefined = undefined`, and
   a field of a `@ValueType` class (S100, as its `null` twin).
   A function that crosses the C boundary keeps its S012: an
   entry export and a `declare function`. A declaration of a
   mirror file (`declare class`) keeps its S012 in each
   position (§195.6 rule 1). A `@Descriptor`
   member keeps the rules of §441. *(Amended by §458.1 rule 1:
   the type positions of this rule are legal. The default
   value, the optional property, the `@ValueType` field, the C
   boundary, and the mirror file keep their rejection.)*
9. **The text.** Each S012 text that lists the positions of
   the type or of the token names the field, the parameter,
   and the module variable. No text names one of them as
   rejected. Each correction that a text shows checks.
10. **The form.** The verdict of an annotation is a fact of
   the annotation, not of the site that resolves it. The
   declaration walk records each annotation that is in a legal
   position, one time. Each resolution of that annotation
   reads the record: the signature, a generic instance, the
   context of an inferred call, and the check of a body give
   one verdict. No caller selects a resolver by its position.
   *(Changed 2027-01-01 after the review: the first form had
   one resolver for a legal position and one for each other
   site, and the inference of a call with a contextual type
   used the second.)* The storage
   slot of a field, of a parameter, and of a module variable
   carries the spelling; no slot records that the annotation
   is written. No tier, LIR, runtime, or layout change. A
   program that `check` accepts builds.
11. `docs/tutorial-typescript.md` states this section in each
   sentence on the positions of `undefined`.
12. No program that `tsc` rejects changes from rejected to
   accepted. The three tiers give the same output.

### 455.2 Acceptance

- An accept entry, `js-comparable: yes`, S012 at the pin: each
  position of rule 1 with a class, an array, a `Map`, a
  `string`, a function type, a generic instance, a value
  class, and a type parameter of a generic class; a field
  that starts absent, a lazy store
  (`if (this.m === undefined) { this.m = new Map(); }`), a
  store of the token, a truth test, `?.`, `??`, `??=`, a
  capture in a lambda that writes the field, a value that
  passes from a field to a parameter and to a result, a
  `readonly` and a `private` field, an `async` function, and a
  method of a generic class. The golden is checked by hand and
  against `node`.
- `r429`, `r430`, and `r743` pin the S012 of the three
  positions. Each of them moves to a form that stays rejected
  under rule 8 (an array element, a lambda parameter, a type
  alias), with its measured `tsc` header, or it is removed if
  another entry has the form.
- Reject entries with their measured `tsc` header: a store of
  `null` to such a field (TS2322); a call with no argument
  (TS2554); a member read of such a field with no test
  (TS18048); the function as a value (rule 6; `tsc` accepts);
  `JSON.stringify` of a class with such a field (rule 7; `tsc`
  accepts), with one diagnostic; a static field with no
  initializer (rule 4; `tsc` accepts).
- `r663` keeps its verdict and its code. *(The prototype
  accepted `r663`.)* `r13` (`let maybe: i32 | undefined`) has
  the S011 of rule 2. *(Changed 2027-01-01 after the second
  review: the first text kept the S012 of `r13`, and the text
  of that S012 named the module variable as legal.)*
- Unit tests, each row with a stated verdict and a control of
  the same shape: rules 1 to 9; the `null` twin of each
  accepted row has the verdict of the pin; `JSON.parse`; a
  nested field and an array element of a class for rule 7; an
  inferred field and an inferred module variable; an exported
  `let` of a library module and of an entry module (state the
  verdict of the `null` twin); a class with such a field that
  a Worker message carries, if the `null` twin is legal there:
  the same verdict and output.
- A matrix as programs with `tsc`, each with its `null` twin:
  none accepted that `tsc` rejects. Each accepted program that
  runs equals `node`. Remove each program that fails for
  another cause. `check` and `run` of `corpus/` and
  `examples/` against the pin: the entries above only.
- The corpus twins of M111 that `tsc` accepts: group the
  rejected ones by cause. Each cause is a rule of this
  section, or it is an open item.
- Each test states its cost (core principle 15).

### 455.3 Open

1. A call that infers its type arguments in a context of the
   type `A | undefined` is S011:
   `const b: A | undefined = must(gu());` for
   `must<T>(a: T | undefined): T`, and the same as a store to
   such a field, as a return, and as an argument. The text
   names `A | undefined | undefined`. `tsc` accepts. The `null`
   twin is S011 at the pin. Realistic. *(Closed by §457.)*
2. An optional chain that ends in a field of the type is S012:
   `h.f?.f`, with a text that names `A | undefined | undefined`.
   `tsc` accepts. The pin gives the same text for
   `gu()?.kid()`. `h.g?.f?.x ?? 5` runs. Realistic. *(Closed by
   §456.)*
3. `g &&= undefined` for a `T | undefined` place is S012; `tsc`
   accepts, and the `null` twin runs. The pin rejects it for a
   local. *(Closed by §460.)*
4. `switch (s) { case undefined: … }` for `s: string | undefined`
   is S100; the `null` twin runs. The pin is the same.
   *(Closed by §460.)*
5. The S012 of `b?: A | undefined` shows no correction; `b?: A`
   checks. The block under the text shows the form of a
   nullable optional parameter, which is another case. For
   `b?: T | undefined` the text says that the optional
   parameter "already permits absence", and `b?: T` is S012.
6. A class with no `declare` in a mirror file enters the record
   of rule 10: `class K { f: E | undefined; }` in a `.d.ts` is
   accepted; the pin gives S012 and `tsc` gives TS1046. A
   generated mirror has no such class. Contrived.
7. A function signature with no body,
   `function o(a: A | undefined): void;`, gives S012 and S100;
   the `null` twin gives S100. Contrived.
8. Verdicts that differ from the pin under rule 8: a
   `declare function` with such a result in a source file adds
   S012 to its S100; a getter signature of an interface with
   such a result is S012 (the pin accepts the signature, and
   no class can implement it); `declare let` in a source file
   gives S100 only.
9. Texts: the S012 list of positions does not name the
   interface method signature; the purpose line of `r13`; the
   comment before `resolve_result_type` in
   `compiler/src/check/signatures.rs` names a decision that the
   code there does not make.
10. Tests in `compiler/src/tests/undefined_storage.rs`: the two
   rejecting rows of the token test accept S012 or S100 and
   have no control; the scalar rows and the host-entry row have
   no control in their test; the entry half of the export test
   fails for another cause (`export class`); the mirror rows
   have no method parameter and no result; no row has a
   `const` module variable with a written annotation or an
   inferred static field. The reviewer ran each missing row:
   each has the verdict of this contract.
11. A lambda parameter, a function type, and an array element
   of the type stay S012 (rule 8). `tsc` accepts each. In the
   corpus twins of M111 these are 16 of 75 rejected files; a
   string-literal alias is 26.
12. `JSON.stringify` and `JSON.parse` reject the class (rule 7).
   The form that omits the key of an absent field is not built.

### 455.4 Amended sections

- §195.1 rule 5: a field, a required parameter, and a module
  variable are legal positions.
- §195.1 rule 6: a field and a module variable whose type
  comes from an initializer are legal.
- §451.1 rule 7: the three positions are legal.

### 455.5 Phase Review

*(Added 2027-01-01.)* Four rounds and three reviews, each
review by a fresh reviewer on the tree against `92e10b45`.

- Round 1: the prototype of M111 with no switch, rules 6 and
  7, the texts. Round 2: corpus only; `a641` and `a642` print
  a value for each position and type, and `r429`, `r430`, and
  `r743` have the name of the form that they hold.
- The matrix of the coding agent, each program with its `null`
  twin: 1,246 pairs; none accepted that `tsc` rejects; each
  accepted program that runs equals `node`; 30 equal on the
  ship tier. Where `tsc` accepts both twins and the pin
  accepts the `null` twin, each rejected program has a cause
  in rules 2, 6, 7, or 8.
- Review 1, on the tree of round 2: CRITICAL 0, MAJOR 2, MINOR
  7. 536 programs. None accepted that `tsc` rejects; no output
  differs from `node`; 23 programs equal on the ship tier.
  MAJOR 1: a call that infers its type arguments and has a
  contextual type gave S012 at the declaration
  (`const t: A = must(gu(true))`): the inference resolved the
  annotation with the resolver that has no permit. MAJOR 2:
  the token as an argument of an inferred call was S012
  (`new Nd("a", undefined)`). The contract, the matrix, and
  the entries had explicit type arguments only. Rules 5a and
  10 followed.
- Round 3: the record of rule 10; `resolve_storage_type` and
  the permit of a result and of a local are removed; rule 5a;
  `a643`. The generic matrix with the call axis: 498 pairs,
  none accepted that `tsc` rejects, 244 accepted with the
  output of `node`.
- Review 2, on the tree of round 3: CRITICAL 0, MAJOR 1, MINOR
  7. About 460 programs. No false S012 in a legal position:
  functions, static and instance generic methods, generic
  constructors, interface methods, `async`, generators, nested
  functions, imports and re-exports, and locals of each
  statement, with explicit and inferred calls and five
  contexts. About 45 illegal forms stay rejected; a numeric
  and a string instance of one generic class in one program
  give S011 for the numeric one only; equal offsets in two
  modules do not share a record. MAJOR: the S012 of a module
  variable `boolean | undefined` named the module variable as
  legal; rule 2 and the `r13` item of §455.2 stated two codes.
  Round 4 gave that variable the S011 of rule 2, made a local
  of a module-level block a local again, and removed the
  permit of a mirror `declare class`.
- Review 3, on the tree of round 4: CRITICAL 0, MAJOR 0, MINOR
  7 (§455.3 items 5 to 10). About 265 programs. No verdict and
  no output differs from the tree of round 3 apart from the
  intended changes; 60 programs that mix the positions equal
  `node`; each `| undefined` position of a mirror `declare`
  form is S012.
- `check` and `run` of 1,573 files of `corpus/` and
  `examples/` (coding-agent reports): against the pin, the
  entries of §455.2 and `r13`; texts of the position lists in
  six other reject entries.
- `check` over `corpus/accept`, medians of five after round 1:
  5.157 s at the pin and 5.171 s. No new unit test takes more
  than 0.5 s.
- Not run by a review: the interpreter as a separate run, a
  Worker message (both spellings are S100 there), a
  `@Descriptor` member, the run of a mirror class.
- Gate, on the tree of round 4, with no other process:
  `gate full 92e10b459ea348b4ec6e064bebae971cea018783 dirty:64 debug 4961/0/10 release 4938/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`.
  The golden that moves is the LIR text of the corpus, by the
  blocks of `a641` to `a643`. Linux and Windows: not run.
