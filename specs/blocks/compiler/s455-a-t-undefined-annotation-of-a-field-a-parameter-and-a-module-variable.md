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
     method, and of a constructor;
   - a module variable (`let` and `const`).

   The type is written, or it comes from the initializer of
   the field or of the module variable
   (`class H { f = gu(); }`, `let g = gu();`).
2. **The set of `T`** is the set of §195.1 rule 4. A type
   parameter is in it. `i32 | undefined` and a string-literal
   alias `L | undefined` keep their S011.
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
6. **A function with such a parameter can only be called.** A
   read of the function or of the method as a value is S012,
   with the text form of §416 for an optional parameter: it
   names the parameter and the lambda that calls the function.
   A function type holds no `undefined` spelling (rule 8).
7. **A class with a field of the `undefined` spelling has no
   JSON form.** `JSON.stringify` of a value and `JSON.parse`
   to a type are rejected where the type has such a field,
   directly or through a field or an element. The diagnostic
   has the code of a type that JSON does not serialize. It
   names the class and the field, and it shows the form
   `f: T | null = null`. The reason is the output: JavaScript
   omits the key of an absent field, and the helper has one
   form of absence.
8. **Each other position stays rejected** (S012): a lambda
   parameter, a function type, a type argument, a type alias,
   an arrow result, an `async` result, a generator result, an
   array element, an optional property `f?: T`, a getter, a
   setter, a default value `a: T | undefined = undefined`, and
   a field of a `@ValueType` class (S100, as its `null` twin).
   A function that crosses the C boundary keeps its S012: an
   entry export and a `declare function`. A `@Descriptor`
   member keeps the rules of §441.
9. **The text.** Each S012 text that lists the positions of
   the type or of the token names the field, the parameter,
   and the module variable. No text names one of them as
   rejected. Each correction that a text shows checks.
10. **The form.** The resolver permits the spelling for the
   three positions as it permits it for a local. The storage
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
- `r663` and `r13` keep their verdict and their code. *(The
  prototype accepted `r663`.)*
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

*(None at the contract commit.)*

### 455.4 Amended sections

- §195.1 rule 5: a field, a required parameter, and a module
  variable are legal positions.
- §195.1 rule 6: a field and a module variable whose type
  comes from an initializer are legal.
- §451.1 rule 7: the three positions are legal.
