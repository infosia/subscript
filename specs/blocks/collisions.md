# Semantic collisions — decided rules

Status: Rev 0, 2026-07-22. Resolves every semantic collision between the
TS surface syntax and the language's semantics, and every Q-id in
`specs/blocks/corpus.md` §5 not marked deferred. Each rule names its
accept and reject corpus entries. The design principle applied
throughout: **stock `tsc` accepts a superset; this compiler narrows.** A
construct `tsc` cannot police is policed by this compiler with its own
diagnostic; the `tsc` gate stays trivially green and soundness lives here.

**A retired entry keeps its record.** A corpus name this file no
longer expects to exist is written `retired:<name>`, so the check of
§69 stage 3 skips it by its spelling and not by reading the prose
around it. *(Added 2026-08-27. Three names — `r14-async` twice and
`r104` — were retired in prose, and a check that reads names would
report them as missing for ever. Deleting them would lose why the
entry went; keying the check on the word "retired" in a sentence
would put a check back on prose, which §69 exists to end.)*

## 1. Collision rules

### C1. Structural vs nominal — nominal per declaration

Every `class` (value or reference) is a distinct nominal type. Two
identically-shaped classes are not interchangeable; object literals do not
satisfy class types — with one contextual exception: a literal in a
position expecting a **Q33 `@Descriptor` class** *constructs* that class
(the literal has no standalone type, so nominality is undisturbed).
`tsc` cannot enforce this (TS classes without private
members are structural); this compiler rejects structural substitution.
Accept: `a05`. Reject: `r06-structural-substitution` (passes a same-shaped
class instance where the other nominal type is expected — `tsc`-clean by
design). Class identity stays nominal inside compound types: an array
element and a function parameter or result, at any depth (`compiler.md`
§173 rule 3). Reject: `r391`.

### C2. Value types (Q2) — `@ValueType class`

A class marked with the ambient `@ValueType` decorator (TC39 standard decorator
syntax, TS 5 default; no `experimentalDecorators`) is a value type:
C-layout, copy-on-assign, copy-on-pass, copy-on-index. Rules:

- Value classes may not `extends` anything and may not be extended.
- Field types: sized numerics, `boolean`, other value classes,
  `FixedArray`, enums. Reference-class fields, `string` fields, and
  nullable fields inside value classes are deferred until a corpus program
  needs them (not decided, tracked as open in §3).
- Plain `class` is a reference type: heap, Context-allocated, manual
  lifetime (Q6).
- `const` binding of a value struct blocks rebinding only; field writes
  through it are legal (Q17 — matches `tsc`; C-style `const struct`
  semantics are not imported).
- A traversal of a `FixedArray` reads its place at each step
  (`compiler.md` §220). Two forms differ from `node`. A whole assignment
  to the place in the body changes what later steps read, because an
  assignment copies into the storage. A dynamic array element at any
  depth of the subject keeps its index, and a step traps if a removal makes the
  index invalid.
- A method on a dynamic array element is rejected if it can move an
  array of that element type (`compiler.md` §221). `tsc` accepts the
  call. `this` is an address into the storage. A copy spelled in the
  source is the fix. A traversal runs a `reduce` seed before the first
  element check (§220.1 rule 10a).

- A lambda capture is not a copy that a program can read
  (`compiler.md` §375, C5). An assignment, a pass, an index, and the
  variable of a `for…of` are the copies.

Accept: `a04`, `a21`, `a406`, `a411`, `a415`, `a528` (§375). Trap: `t113`. Reject: `r464`, `r07-value-class-extends` (`@ValueType class`
with an `extends` clause; `tsc`-clean).

### C3. `number` and sized numerics (Q1) — bare `number` rejected

`i32`, `u32`, `i64`, `u64`, `f32`, `f64` are ambient aliases of `number`
(AssemblyScript precedent). They are aliases, not brands: `tsc` sees
`number` everywhere; this compiler tracks the declared sized type and
enforces it. Bare `number` in any declaration is rejected — there is no
default numeric type. Conversions are spelled `x as T` (Q1): under `tsc`
an identity assertion, under this compiler an explicit checked conversion
with C semantics (truncation, wrapping per target type). Implicit numeric
conversions do not exist; mixed-type arithmetic without `as` is rejected.
`as` also spells checked reference narrowing: `x as C`, where `x` is the
boundary-opaque `object | null` (C7 boundary forms), traps (C6 model) on
`null` or on class mismatch, in both tiers.
`null as T | null` is the `null` of a nullable reference type, with
no null fact (C7, `compiler.md` §374 rule 18), in a declaration
and in a store to each place of §378 rule 1.
`i64`/`u64` values are exact 64-bit at runtime in both tiers. An integer
literal reads from its spelling at the target's width, so the full `i64`
and `u64` ranges have surface spellings (R26 evidence; `compiler.md`
§56). The `tsc` view (`number`) rounds such a literal and accepts it:
TS 80008 is a suggestion, not an error (measured, `tsc` exit 0).
Accept: `a02`, `a132`. Reject: `r08-bare-number` (`number` in a
declaration), `r124` (`u64` overflow), `r125` (`i64` underflow).

*Revised 2026-08-28 (§68.7.2):* a float to integer `as` conversion
saturates, and `NaN` converts to `0`. JavaScript has no such
conversion; `as` is a no-op there and the double prints as itself
(`1e10` against `2147483647`). A program that prints such a value
cites C3. Float `%` is the C `fmod`, which equals JavaScript's `%` in
every IEEE case, so it is comparable and cites nothing. Accept adds
`a167` (the conversions; cites C3) and `a165` (float `%` and the empty
template; comparable).

### C4. Integer literals — contextual typing

A suffix-less integer literal adopts the sized type of its context
(initializer annotation, parameter type, field type, array element type).
A literal with a fraction or exponent adopts the contextual float type;
it is an error in an integer context. Out-of-range literals for the
contextual type are rejected at compile time. Context-free integer
literals (e.g. `const x = 3` with no annotation) default to `i32`;
context-free fractional literals default to `f64`.
*(Added 2026-11-30, `compiler.md` §364 and §367.)* A reference to a
`const` with no annotation whose initializer is a numeric literal,
and a reference to a mirror constant, adopt the type of the context
as the literal does. An operation whose operands are all such forms
adopts the context for each operand. With no context the reference
has its declared type.
*(Added 2026-12-01, `compiler.md` §370.)* A `const` with no
annotation whose initializer is such an operation is the literal of
its value. The value is the value of the operation in the declared
type of the `const`.
Accept: `a03`, `a518`, `a519`, `a521`, `a522`. Reject:
`r09-int-literal-overflow` (`const x: i32 = 3000000000`;
`tsc`-clean), `r570`, `r571`.

### C5. Closures (Q10) — const capture; no capture into C

- Function values that capture nothing are function pointers; freely
  passable and storable. A C callback type of a mirror takes only a
  named function or a lambda with no captures (`compiler.md` §274
  rule 7).
- A lambda may capture only immutable (`const`) locals, by value.
  *(Revised 2026-12-01, `compiler.md` §371.)* A parameter, and a
  `let` local with an initializer, that no assignment of its function
  names is immutable in the same way, and a lambda captures it by
  value. A capture of a binding with an assignment stays rejected. A
  lambda that stays in its defining function (called locally, or passed
  down to a parameter that does not keep it) keeps its environment on
  the stack, with no allocation. A lambda that leaves it into managed
  storage owns its environment (`compiler.md` §274). No capturing lambda
  reaches a C callback.
  *(Revised 2026-12-01, `compiler.md` §374.)* A sync lambda literal
  that is the direct callback of a callback built-in (`forEach`,
  `map`, `sort`, and the others of §374 rule 2), or that the program
  calls at once, stays in its function by its syntax. It captures a
  binding with an assignment by reference: it can read it and assign
  it. Each other lambda keeps the rule above. The variable of a
  `for…of` and a binding of a counted type are not captured by
  reference.
  *(Revised 2026-12-01, `compiler.md` §375.)* A binding of a value
  type (C2) with a store to its storage has an assignment for this
  rule: a field store, an element store, or a call of a method that
  stores through `this`. A capture by value of such a binding is a
  copy that the source does not show. A staying lambda captures the
  binding by reference; each other lambda is rejected. `tsc` accepts
  the capture, and `node` sees one object. A copy in a `const`
  before the lambda is the form.
  *(Revised 2026-12-02, `compiler.md` §376.)* The rule reads the
  position of the lambda. A lambda captures by value a binding that
  has no write after the lambda starts: an assignment or a store of
  §375. A write after the lambda, a write in a loop that holds the
  lambda and not the declaration, and a write in a function that can
  run later are such writes, and the capture stays rejected. A
  binding in the head of a `for` is a binding of each turn. A `let`
  with no initializer must have a value on each path to the lambda.
  *(Revised 2026-12-03, `compiler.md` §387.)* A sync lambda in a
  `const` whose each use is the callee of a call stays in its
  function too: it captures a binding with a later write by
  reference. It runs at each call, so a call ends each non-null
  fact of a binding that the lambda writes (`tsc` keeps the fact,
  and `node` stops at the read). A use of the `const` as a value
  keeps the rule of a lambda that can leave. A call in a scope that
  declares the name of a written binding again is rejected.
- C callbacks (plan §4 pattern 4) therefore take the manual form: a
  non-capturing function plus explicit `userdata`.
- *(Added 2026-09-27, `compiler.md` §118.)* The checker enforces
  this by type: every value of a type that can carry a function may
  capture unless it is syntactically clean, a parameter that escapes is
  inferred, and its callers pass clean values.
- *(Added 2026-10-07, `compiler.md` §175.)* A lambda that captures a
  counted binding (`compiler.md` §171 rule 1) stays in the block of that
  binding: a local declared outside the block cannot receive it. The
  exit of the block releases the binding, and the lambda borrows it.
  `tsc` accepts the assignment, and `node` keeps the value alive.
- *(Revised 2026-11-13, `compiler.md` §274.)* A capturing lambda
  whose value can leave its function into managed storage (a
  `return`, a field, an array, a `Map`, or a parameter that stores it)
  owns its environment, as an async lambda does (§181): one allocation
  for each evaluation, and the environment retains each counted
  capture. A lambda that cannot leave keeps the stack environment. A
  capture that reaches a C callback stays rejected: the escape fact of
  a parameter states whether it reaches managed storage or a C
  callback, and a C callback type of a mirror is a type of its own that
  a capturing lambda, or a plain function value, never takes.

Accept: `a13`, `a14`, `a262`, `a345-counted-capture-block`, `a446`,
`a447-retired-capture-escape-shapes` (§274), `a523` (§371), `a526`
(§374), `a527`, `a528` (§375), `a529` (§376), `a536` (§385), `a537`
(§387). Reject:
`r572` (§371), `r574`, `r575`, `r576` (§374), `r579`, `r580`, `r581`
(§375), `r582`, `r583`, `r585` (§376), `r596`, `r597` (§385), `r600`,
`r601`, `r602` (§387),
`r502-a-capturing-lambda-is-not-a-c-callback`, `r503-c-callback-through-field`, `r504-c-callback-through-return`, `r505-c-callback-through-indirect`, `r506-c-callback-through-array`, `r507-c-callback-through-method` (§274),
retired:r10-escaping-capture, retired:r240-parameter-stored-in-field,
retired:r241-parameter-returned,
retired:r242-expression-body-returns-parameter,
retired:r243-capture-passed-to-generator,
retired:r244-capture-passed-to-async, retired:r245-yield-returns-capture,
retired:r246-capture-through-loop-back-edge,
retired:r247-generator-parameter-stored,
retired:r248-capture-through-indirect-call (§274), `r353`, `r354`, `r357`, `r358`, `r604` (a
lambda that captures `this`, §157; a default lambda of a `@ValueType`
method, §390 rule 3; `tsc`-clean),
`r396-counted-capture-direct`, `r396-counted-capture-copy`,
`r396-counted-capture-transitive`, `r396-counted-capture-loop` (§175;
`tsc`-clean), `r546-capture-of-a-for-of-element`,
`r547-capture-of-an-index-copy` (§331; `tsc`-clean: a lambda borrows a
captured array element, and the array can drop that element before the
lambda runs).

### C6. Exceptions (Q9) — `Error`-family only, uncatchable traps

*(Revised 2026-09-26 by `compiler.md` §115, owner decision.)*
`throw`, `try`/`catch`, and `instanceof` narrowing are in the
language. A thrown value is an `Error`, `SyntaxError`, `TypeError`,
`RangeError`, `ReferenceError`, `EvalError`, or `URIError` (the last
four since 2026-09-27, `stdlib.md` §19);
the language has no other thrown type and no user error class. The
catch binding has two legal uses: `instanceof` and `throw`. `finally`
runs on each exit and can replace the prior completion (§180). An exception that leaves an async body completes its
handle, and an `await` of the handle raises it (`compiler.md` §116,
2026-09-26); a `try` block can hold `await` and `yield`. An exception
that leaves a host entry, a generator body, a Worker entry, a
host-called callback, or an async body with no holder becomes the
trap `UncaughtException`. Runtime faults (index out of bounds, failed
narrowing, allocation failure) still trap, and a trap is still not
catchable in-language.

Divergences from JS: `throw` of a non-Error value is rejected
(`tsc`-clean); traps run no finalizer; the `JSON.parse` messages are
this project's, so an entry that prints one is not `js-comparable`.
*(Until 2026-09-26 this entry held "exceptions — out", with fallible
operations returning result values. `a18` keeps that pattern as one
accepted style.)*
Accept: `a18`, `a250`–`a257`, `a267` (stdlib §19). Reject: `r11-throw` (a non-Error
operand), `retired:r233-finally`, `r236`–`r239`. Trap: `t61`–`t67`. Accept adds
`a258`–`a261` (§116). `retired:r234-try-holds-await` and
`retired:r235-try-holds-yield` by §116. Accept adds `a349`, `a350`, and `a351` (§180).
A consumer exit from generator for-of runs its suspended finalizers before the holder release.
A plain drop runs no finalizer. A yield in a close finalizer stops close until the next call.
An exception that leaves a close finalizer traps at its throw (`t109`), while JavaScript propagates it.

### C7. Unions, `null`, `undefined` (Q8) — `T | null` only

In-language, the only union form is `Ref | null` where `Ref` is a
reference class, opaque handle, function type, boundary struct pointer,
an array with no counted element (`compiler.md` §217), or a string
(`compiler.md` §218). A named string-literal alias `A` has the form
`A | null` too: its null is the reserved discriminant of the alias, in
each position where `string | null` is legal, and not in a field of a
value class or at the C boundary (`compiler.md` §407, §433; `a550`,
`a581`–`a597`, `r646`, `r647`, `r650`, `r651`, `r691`–`r693`).
An alias value, and an `A | null` value, is a string where one
is read; a type that holds an alias (`A[]`, `() => A`) is not a
type that holds a string, because the conversion copies each
element (`compiler.md` §437; `a604`–`a609`, `r705`–`r707`).
A value class `V` has the form `V | null`: a box that holds a copy
(`compiler.md` §409, §33.5; `a552`, `a553`, `a554`, `r652`–`r655`).
General unions (`i32 | string`), a scalar with `null`, and each other use of
`undefined` (including optional properties `x?: T`) are rejected. An
optional parameter `x?: T` is legal on a function declaration, a
method, and a constructor, for each type `T` that is not nullable
and is not a type parameter: a call can omit it. For a value type, a
read needs the test `x !== undefined` first (`compiler.md` §406,
§415; `a549`, `a559`, `r639`–`r645`, `r659`). Where `T | null` is a
legal type and `T` is not a value type, the parameter has the type
`T | undefined` and its rules (`compiler.md` §416; `a560`, `r660`).
An optional parameter passes its absence on
to an optional parameter of a callee, `undefined` is an argument at
an optional parameter position, and `x ?? d` and `x ??= d` give the
default (`compiler.md` §412; `a557`, `r641`, `r656`–`r658`). Each
other optional parameter is rejected.

At the C boundary two additional null forms exist; neither is available
to general declarations:

- `object | null` for `void*` userdata slots. `object` is the
  boundary-opaque reference type — any reference-class instance may cross;
  it returns to a concrete type only through checked `as` narrowing (C3).
- `Struct | null` for zeroable by-value sub-layouts, where `null` lowers
  to the zeroed struct.

Parameters with defaults (`a11`) are legal — the default fills the value;
no `undefined` is observable. In-language `Ref | null` lowers to a
nullable pointer; narrowing is required before member access. A null
check, a non-null initializer, and a non-null assignment narrow a
location; C17 ends the narrowing of a shared location (`compiler.md`
§159). A negation, a loop head and exit, and a lambda follow the
narrowing flow (`compiler.md` §162). A lambda body keeps the fact of
each binding that has no write (§372; `a524`, `r573`). For a binding
with a write, the body keeps the fact if no write can run after the
lambda starts and `tsc` keeps the fact: no function assigns the
binding, and the lambda starts after the statement that holds the
last assignment (§376 rule 9; `a529`, `r584`). In each other case
the body starts without the fact (`r577`). After a staying lambda,
a fact of a binding ends only if the lambda holds a write of the
binding (§377; `a530`). A place has the null fact after a
store of the `null` literal: a local, a field path, a module
global, and a static field. A copy of such a place has it too.
`tsc` does not see a store in a callback or in a call, and a call
does not end the null fact, so a read of a place with the null fact
and a non-null fact together is rejected (§374 rules 16 and 17,
§378; `r578`, `r586`, `r587`, `r588`, `r589`; the form of the
store is in `a531`). A return of the place is accepted if the
narrowed type fits the result type (§383; `a535`, `r593`). A read
that meets a declared type (an equality operand, an argument of a
parameter with no inferred type parameter, an annotated binding, a
store to a field or a declared binding) is accepted, and an equality
with it narrows nothing (§395; `a541`). A template span, and an
operand of `+` whose other operand is a string that `tsc` does not
type as `never`, are accepted too (§452 rule 3a; `a638`, `r751`). A
test in an operand of `&&` or `||` gives the same state as the test
in an `if` (§452; `r744`–`r750`). An inferred `const` copy and a
`switch` subject are accepted, and the copy keeps the state (§453;
`a639`, `r752`–`r757`). A `switch` with such a subject is not
exhaustive by its labels (§453 rule 4a; `r758`). A truth test of
such a value is its written null test, and the branch keeps the
state (§454; `a640`, `r759`–`r761`). Each other inferred read stays
rejected, also where `tsc` accepts it (`r610`). A lambda body
starts with the null fact of a local if the lambda keeps the facts
of the local (§384; `r594`, `r595`). A sync lambda that the
program calls at once gives a null fact to its caller if the fact
holds at each normal exit of its body; a `return` in a `try` with a
`finally` gives none (§386; `r598`, `r599`). The rule holds for the statements at the
top level of a module too (§379; `r590`, `a532`). A whole local keeps its entry fact if
each loop back edge holds it (§315; `a462`, `a463`, `r520`).
Jump edges carry finalizer stores through nested tries (§315 rule 1a;
`r521`, `r522`). A finalizer ends jump facts but never establishes them.
A join retains the cause only if each incoming edge without the fact carries it.
A store or a null check that establishes the fact replaces the cause.
TypeScript accepts the four divergence witnesses below. A null check after the target supplies the accepted form.

| Divergence variant | Rejected form | Accepted form | Entries |
|---|---|---|---|
| `FinallyJumpNarrowing` | A nullable member read, argument, assignment, or call with the finalizer jump cause (§315 rule 1b) | A null check after the target | `r521`, `r522`, `r528`, `r529` |

**Q33 exception (owner, 2026-07-31): defaulted optional members on
descriptor classes.** Inside a `@Descriptor` class (Q33) — and only
there — `name?: T = expr` is legal: `?` requires the initializer, the
initializer requires the `?`, omission in a constructing literal takes
the default, and no `undefined` is observable — C7's parameter-default
rule (`a11`) extended to members. Everywhere else `?` stays rejected.
*Revised 2026-12-29 (`compiler.md` §441):* a read of such a member
is accepted only in a position where `tsc` accepts
`T | undefined`, and `o.name ?? e` is accepted with the value of
the member.

**Q32 exception (owner, 2026-07-31): closed string-literal unions as
named aliases.** `type Name = "a" | "b";` declares a closed,
nominal-by-alias literal set (Q32; `compiler.md` §24). This is far
inside the rejected general-union space — one primitive, literals
only, closed, alias-only: an *inline* literal union in any other
position stays rejected as a general union.

*Revised 2026-08-02 (R14):* a Q32 alias is a legal `switch`
discriminant with `case "member":` arms — integer dispatch, and
closed-set exhaustiveness checked (`compiler.md` §41; accept adds
`a115`, reject adds `r112`–`r114`).
*Revised 2026-08-02 (R16):* inside a `@Descriptor` class, `name?: A`
with no initializer (A a Q32 alias) declares an absence-capable
member — absent is distinct from every value, spellable only by
omission, read through `!== undefined` or `!= undefined` presence
narrowing (and the inverse `===`/`==`, `compiler.md` §144) or with
a `??` fallback (`compiler.md` §442);
that comparison is one of the legal appearances of the `undefined`
token. The others are a result `T | undefined` (`compiler.md` §195)
and a result `void` (`compiler.md` §250). C7 stands everywhere else. `compiler.md` §43; accept adds
`a118`, reject adds `r117`–`r118`.
*Revised 2026-09-02 (R39.5, `compiler.md` §82.3):* `a ?? b` is legal
when `a` has type `Ref | null`; the result is `Ref` or `Ref | null`
by the right operand's type. An optional chain `a?.f`, `a?.m()` is
legal in two positions only: as the left operand of `??`, and as an
expression statement whose last step is a call. Everywhere else the
chain has type `T | undefined` in TypeScript, and this language
gives `T | undefined` only to a function result (`compiler.md` §195),
so the chain fails with S012. A non-nullable left
operand of `??`, or a non-nullable tested receiver, fails with S100
(`tsc` accepts; narrowing). Accept: `a177`. Reject: `r177`, `r178`.
*Revised 2026-12-30 (`compiler.md` §441, §442):* a defaulted
optional member and an absence-capable member of a descriptor
class are legal left operands of `??`.
*Revised 2027-01-01 (`compiler.md` §456):* an optional chain is an
expression of the type `T | undefined` when its last step has a type
`T` of the set of `T | null`, or the type `T | undefined`. A last
step of a number, a `boolean`, an enum, a value class, `void`, a
`Promise`, a string-literal alias, a type parameter, `T | null`, or
a defaulted or absence-capable member of a descriptor class keeps
the S012. Accept: `a644`. Reject: `r768`, `r769`.
*Revised 2027-01-02 (`compiler.md` §457):* a union `T | null` or
`T | undefined` of a type parameter whose binding has the same
absence is the binding. A union of the two absences stays S011.
Accept: `a645`. Reject: `r770`, `r771`.

*Revised 2026-10-26 (`compiler.md` §195):* `T | undefined` is legal
as the result type of a function declaration or a class method, for
the `T` of `T | null`. It has the representation of `T | null`; the
checker keeps the two spellings apart, as `tsc` does. The `undefined`
token is legal in `return undefined;` of such a function and as an
operand of an absence comparison. `===` and `!==` across the two
spellings are rejected: `node` gives `false` there, also when both
values are absent. Each other position of `| undefined` stays
rejected. Accept: `a373`–`a376`. Reject: `r422`–`r427`,
`r433`, `r435`–`r439`.
*Revised 2026-12-31 (`compiler.md` §450):* the `undefined` token is
a value at the right side of `=`, as an operand of `?:`, and as the
right operand of `??`, where the other type is `T | undefined`, or
in `?:` a type `T` with a nullable form. Accept: `a636`. Reject:
`r737`–`r740`.
*Revised 2026-12-31 (`compiler.md` §451):* a `T | undefined`
annotation is legal as the declared type of a local. A `let` local
of the type with no initializer has the absence as its first value.
Accept: `a637`. Reject: `r741`, `r742`.
*Revised 2027-01-01 (`compiler.md` §455):* the type is legal for a
field, a parameter property, a required parameter of a function
declaration, of a method, and of a constructor, and a module
variable. An instance field of the type with no initializer starts
absent. A function with such a parameter can only be called. A
class with such a field has no JSON form: JavaScript omits the key
of an absent field. A lambda parameter, a function type, a type
argument, an array element, and a type alias stay rejected.
Accept: `a641`–`a643`. Reject: `r762`–`r764`, `r766`, `r767`.
*Revised 2027-01-02 (`compiler.md` §458):* the type `T | undefined`
is legal in each position where `T | null` is legal: a type that
inference builds, a type argument, an array element, a `Map` value,
a function type, a lambda parameter, an arrow result, and a type
alias. A function with such a parameter or result is a value.
`JSON.stringify` of a value whose type has the `undefined` spelling
at its top level is rejected: JavaScript gives `undefined`, not a
string. `sort` on an array with such an element type is rejected:
JavaScript puts each `undefined` element last and does not call the
comparator for it. `JSON.parse` to a type that holds the `undefined`
spelling at any depth is rejected: a `null` of the text is `null` in
JavaScript. A default parameter whose type has the spelling at its
top level is rejected, also when the type comes from the
initializer: JavaScript gives the default for an `undefined`
argument. Accept: `a646`. Reject: `r772`–`r776`.
*Revised 2027-01-02 (`compiler.md` §460):* the `undefined` token is
legal as the right operand of `??=`, `||=`, and `&&=` on a place
with the spelling, and as a `case` label of a `switch` on
`string | undefined`. A `case null` on such a subject and a
`case undefined` on a `string | null` subject are rejected. `tsc`
accepts each, and JavaScript never selects the clause; the two
spellings have one representation here, so an accepted label
selects it. Accept: `a648`. Reject: `r777`, `r778`.

Accept: `a17`, `a91` (Q32 aliases). Reject: `r12-general-union`
(`i32 | string` field; `tsc`-clean), `r13-undefined` (`undefined` in
an annotation/expression; `tsc`-clean), `r87`–`r89` (Q32 boundaries), `r349` (an optional parameter in a function type, §155).

### C8. `async` / generators (Q11) — coroutines only

`function*` maps to a language coroutine: the host (or script) drives it
with `.next()`; `yield` suspends. `.next()` returns the language-level
value-struct shape `{ done: boolean; value: T }`, with `value`
zero-initialized when `done` — the `undefined`-bearing TS lib
`IteratorResult` is only the `tsc` view (accepted superset; C7's
`undefined` ban applies to the language type, not the lib's spelling). No
event loop exists.

**Revised 2026-07-31 (Q34): `async`/`await` are accepted** as poll-driven
sugar over the same Context-owned frame machinery. *(Revised
2026-09-08 by compiler.md §94, landed 2026-09-09.)* A host-driven
continuation queue schedules async resumes. There is no autonomous event
loop or user-constructible `Promise` object; the lib `Promise<T>` is only the
`tsc` view of an async function's value, exactly as `IteratorResult` is
for coroutines. The model, lifetimes, and the retired entry
`retired:r14-async` are Q34's; `Promise` construction and combinators stay rejected, except `Promise.all` and `Promise.race` over `Promise<T>[]` (`compiler.md` §166, §350), `Promise.resolve` (§366), and `then`, `catch`, and `finally` on a handle (§186). A race over an empty array traps; node does not settle it (§350 rule 7). Host
async C APIs still surface as C-style callbacks plus poll functions
(plan §4 pattern 4); `await` consumes them through script-level polling.
Accept: `a20`, `a93`–`a95`, `a312`, `a313` (a finished generator's zero, §145), `a335` (`Promise.all`, §166), `a507`, `a508` (`Promise.race`, §350). Reject: `r377`, `r378` (`Promise.all` boundaries, §166; trap `t83`), `r561`, `r562` (`Promise.race` boundaries, §350; trap `t120`), `r96`–`r100` (Q34 boundaries;
`retired:r14-async` by Q34 — the construct it pinned is now legal).
*Revised 2026-08-02 (R13):* async instance methods on plain,
non-generic reference classes join the surface —
`await recv.m(...)` as a third direct-await form (`compiler.md`
§37). Accept adds `a110`–`a111`; reject adds `r101`–`r105`. *Revised 2026-08-23 (R36):* the class can be generic, and
a generic async function with explicit type arguments is awaitable
(`compiler.md` §64). Accept adds `a143`; reject adds `retired:r140-async-lambda`;
`retired:r104`. *Revised 2026-08-27 (§70):* the result of an async
call is a reference-counted handle that can be held, stored, passed,
and awaited later; dropping one without an await stays rejected
(`r100`, `r105` rewritten to that form). Accept adds `a154`–`a155`;
reject adds `r157`. *Revised 2026-09-08 (§92):* an async call runs
the callee to its first suspension, or to its return, at the call —
JavaScript's timing. A callee that never suspends completes at the
call. Measured before the revision: `node` printed
`start1 start2 end1 end2` where this language printed
`start1 end1 start2 end2`. Accept adds `a184`.
*Revised 2026-09-26 (§115):* a `try` block that holds `await` or
`yield` is rejected (`retired:r234-try-holds-await`,
`retired:r235-try-holds-yield`). An exception that leaves an async body
or a generator body traps with `UncaughtException`; the awaiting
caller observes a trap, not an exception (`t63`, `t64`). Accept adds
`a256`. *Revised 2026-09-26 (§116):* the `try` rejection
retires. An exception that leaves an async body completes its handle,
and the `await` raises it; a generator body still traps. Divergence:
when an exception exit releases a handle that holds an unobserved
exception, this language traps at once; `node` lets a `catch` take
the propagating exception first and reports the unhandled rejection
after it (§116.1 rule 4b).
*Revised 2026-10-06 (§167):* a named async function is a value, and
an async arrow that captures nothing is accepted. A call through either
value has the semantics of a direct call (C24 row 36). Accept adds
`a336`; reject adds `r380`, `r381`; `retired:r140-async-lambda`.
*Revised 2026-11-07 (§236):* an async return adopts a handle.
`retired:r382-async-arrow-handle-body`; its form is in `a423`.
*Revised 2026-10-06 (§170):* `TaskGroup` is a language class with no
JavaScript counterpart. A group joins its tasks and reports a dropped
group that holds unfinished or failed work. Its corpus entries are not
`js-comparable`, and cite C8. Accept adds `a337`; reject adds
`r383`–`r386`; trap adds `t84`–`t86`.
*Revised 2026-10-09 (§186):* `then`, `catch`, and `finally` on a
receiver whose apparent type is `Promise<T>` are accepted. Each call
has the meaning of a call of a compiler-supplied async function, with
`node`'s turn order, and S013 applies to its handle. A `catch`
callback returns `T`; `tsc` gives `Promise<T | U>`, so another result
type is rejected with a divergence. A `void` `catch` callback gives
`Promise<void>` as the operand of an `await` statement only
(`compiler.md` §289). Other combinators and the
adoption of a thenable stay rejected; a class's own `then` method is
an ordinary method. Accept adds `a357`–`a361`; reject adds
`r402`–`r404`; `r97` is rewritten to `then(null, r)`.
*Revised 2026-10-11 (§188):* a value of a type that holds a handle (an
`await` result, a call result, a lambda or constructor parameter, a
pattern binding) is an S013 origin, and a store into a field or a
module global discharges it. Accept adds `a364`–`a367`; reject adds
`r414`–`r416`, `retired:r417-constructor-handle-parameter`, and
`r418`.
*Revised 2026-11-16 (§317):* a conditional value discharges a selected
origin only when each operand reads it. A parameter default does not
discharge an earlier parameter. Accept adds `a465`; reject adds
`retired:r533-default-reads-earlier-handle`, `r534`, and
`retired:r535-conditional-handle-value`.
*Revised 2026-11-18 (§329):* a parameter borrows its value and is not
an origin, except the parameter of a lambda written as a `then`,
`catch`, or `finally` callback. A `yield` discharges, and a `slice` or
`concat` result carries its receiver's origins.
The three retired entries of the §188 and §317 revisions are deleted;
their forms are in `a480`.
Accept adds `a480-a-parameter-borrows-its-handle`; reject adds
`r542-dropped-slice-handle-result` and `r543-dropped-default-handle`.

### C9. Field initializers — every construction, earlier fields through `this`

*(A field with no initializer and no unconditional constructor
assignment is rejected since 2026-09-12: `compiler.md` §108. An
ambient `declare class`, an R16/R17 Descriptor member, and a static
field are outside that rule, each for its own reason. `new` on a
program-file `declare class`, and `this` before the constructor's
assignment prefix ends, are rejected since 2026-09-12: §108.4.)*

*(R27, 2026-08-15; `compiler.md` §57.)* A declared field
initializer runs on every construction, in declaration order, with
or without a declared constructor. Constructor arguments evaluate
before the initializers; the constructor body runs after them.
This is the TS order (measured under `node`, exit 0). A parameter
default of an absent argument evaluates after the initializers,
with `this` bound to the instance (`compiler.md` §57.1 step 4;
measured under `node` 2026-09-12: `5 5`).

A field initializer reads `this.f` only when `f` is an earlier
instance field of the same class with an initializer (`compiler.md`
§147). Every other `this` in a field initializer is rejected with S100:
a method call, a getter or setter, a write, `this` as a value, and
`this` in a lambda. Stock `tsc` accepts those four forms, so this is a
narrowing; each one can expose the partial instance. A read of a later
field, of the field itself, or of a field with no initializer is
rejected by both (`tsc` TS2729). A call of an earlier function field
(`this.cb()`) is a read and a call. A `@Descriptor` member default reads
no `this` (§147 rule 3a).

Accept: `a133`, `a134`, `a316`, `a317`. Reject: `r306`–`r315`;
`retired:r126-this-in-field-init`.

### C10. Class index signatures — accessor sugar

*(R29, 2026-08-15; `compiler.md` §58.)* A reference class can
declare one index signature, `[index: I]: T` or
`readonly [index: I]: T`, with `I` = `i32` or `u32`. The class
must declare `get(index: I): T`, and, when the signature is not
`readonly`, `set(index: I, value: T): void`. A read `a[i]` checks
to the same HIR as `a.get(i)`; a statement write `a[i] = v` checks
to the same HIR as `a.set(i, v)`.

The divergence from JS: an index signature in TS types numeric
property access, and JS reads the property. subscript has no
dynamic properties, so the same spelling calls the declared
accessor. Stock `tsc` accepts every accepted program through the
declared signature. Narrowings on top of `tsc`: a write through a
`readonly` signature, the write used as a value, and an index
signature on a value class all fail at check time. *(Revised
2026-09-02, R39.3, `compiler.md` §82.1: `a[i] op= v`, `a[i]++`, and
`a[i]--` rewrite to `a[i] = a[i] op v`; `r130` retired.)*

Accept: `a136`, `a176`, `a649` (a value type with the `undefined`
spelling, `compiler.md` §460). Reject: `r128-readonly-index-write`,
`r129-index-signature-no-get`, `r173-compound-write-as-value`,
retired:r130.

### C11. `using` declarations — no null binding, no dispose on trap

*(R31, 2026-08-16; `compiler.md` §60.)* `using x = expr` binds an
immutable reference to a class that declares
`[Symbol.dispose](): void`, and the hook runs at every scope exit
in reverse declaration order. The exit-order semantics are the TS
semantics (measured under `node` v24.18.0, exit 0): the return
expression evaluates first, a loop disposes per iteration, and an
`async` frame that suspended disposes at completion.

Two divergences from JS, both narrowings or subtractions:

- *(Retired 2026-09-09 by `compiler.md` §97.)* JS skips disposal for
  a `null` binding and so does this language: a nullable `using`
  binding is accepted, and its hook runs only when it holds a value.
  The entry rejected a nullable initializer from 2026-08-16 to that
  date. `undefined` is absent from the language for its own reasons
  (C1), not this one.
- JS runs disposal during throw-unwind, and so does this language
  (`compiler.md` §115.5, 2026-09-26). If a hook raises while another
  exception propagates, JS builds a `SuppressedError`; this language
  traps with `DisposeRaisedDuringExit`. A trap does not run dispose
  (§18.1b, no rollback; owner decision, 2026-08-16).

`await using` is rejected (S100). The explicit spelling
`x[Symbol.dispose]()` stays rejected; the manual cleanup call is
an ordinary method the class declares.

Accept: `a138`, `a139`. Reject: `r132-await-using`,
`r133-using-without-dispose`, retired:r131-using-nullable-init.
*(Retired 2026-09-09 by `compiler.md` §97, which accepts a nullable
binding and guards the hook call.)*

### C12. Named accessors — method sugar

*(R37, 2026-08-25; `compiler.md` §65.)* A class declares
`get name(): T { ... }` and `set name(value: T) { ... }`, both with
a body. A read accessor is legal on a reference class and on a
`@ValueType` value class; a write accessor is legal on a reference
class only. A read `x.name` checks to the same HIR as a call of the
read accessor; a statement write `x.name = v` checks to the same
HIR as a call of the write accessor. The pair records as the
methods `name` and `name=`, and it owns the name in the class
member namespace. A read accessor that returns a value class
returns a copy, so a write into that copy is dropped, exactly as a
write into the result of the spelled method call is dropped (C2). A call of a
method whose one effect is a write of `this`, on such a result, is
rejected (`compiler.md` §444).

The divergence from JS: JS runs an accessor function on property
access, and the property is dynamic. subscript has no dynamic
properties, so the same spelling calls the declared method. Stock
`tsc` accepts every accepted program. Narrowings on top of `tsc`:
a write through a read-only accessor, the write used as a value,
and a write accessor on a value class fail at check time. *(Revised
2026-09-02, R39.3 and R39.8, `compiler.md` §82.1 and §82.5:
`x.name op= v`, `x.name++`, and `x.name--` rewrite to `x.name =
x.name op v`; a static accessor, read-only included, is legal;
`r143`, `r144`, `r147` retired.)*

Accept: `a144`, `a176`, `a179`. Reject: `r141-value-class-write-accessor`,
`r142-readonly-accessor-write`, `r145-accessor-write-as-value`,
`r146-accessor-field-name-clash`, `r173-compound-write-as-value`,
retired:r143, retired:r144, retired:r147.

### C13. Iteration over a container that changes — a fixed entry bound

**Retired 2026-08-29 (owner decision).** The
divergence bought nothing: `IteratorHasNext` already read the
container's current element count every step to shorten on a removal,
so the fixed bound saved no work. ECMA's own rules are now the
language's, and they differ by spelling: `for...of` over an array, a
string, a `Map`, or a `Set` observes the live container, so an append
during the loop is visited; `Map.prototype.forEach` and
`Set.prototype.forEach` visit entries added during the call;
`Array.prototype.forEach` fixes its range before the first call, and an
element appended after the call begins is not visited. Every spelling
now matches `node`, `a80` becomes `js-comparable: yes`, and its golden
moves by this decision. `retired:C13` is kept below as the record of
what was decided before.


`for...of` and `forEach` fix the entry bound when the traversal starts.
**An append does not extend the traversal, and a removal shortens it.**
JavaScript re-reads the length each step for an array, and a `Map` or a
`Set` iterator observes an entry appended during iteration.

*(Added 2026-08-27 by §69 stage 2, which measured the divergence and
had no id to cite. The behaviour was decided before this entry:
`corpus/accept/a80-for-of-foreach-mutation` states it in its own header
and pins it. This entry records the decision; it does not make one.)*

Measured on `a80`, `node` v24.18.0 against the committed golden:

    subscript   mut-map:1  mut-map:3
    node        mut-map:1  mut-map:3  mut-map:4

**The array half is matchable at a cost; the `Map` half is not.**
Matching an array needs the length re-read and, under §68.2 item 9, the
base address re-materialized every step, on the loop `a22` measures.
Matching a `Map` needs the traversal to observe an entry appended after
it started. This language's `Map` is flat insertion-ordered storage, so
an append can rehash and no position survives it. A cursor stable across
a rehash is an iterator object, and `stdlib.md` §14.3 rules that out:
"an iterator held as a value would be stateful and outlive the call that
produced it — the first escaping temporary in the language, and a
memory-model change (invariant 2) rather than a syntax addition."

So this is a decided divergence, forced by §14.3's fused index loop and
by the `Map`'s storage, not a gap to close later.

Accept: `a80`. Reject: none — the shape is legal and its value differs.

### C14. Declaration scope and order — this compiler rejects where it would diverge

Where this compiler and TypeScript disagree about which declaration a
name resolves to, **this compiler rejects. It never accepts a program
and gives it a different value.** A `switch` body is one scope, as
TypeScript has it; two declarations of one name in one scope are
rejected, a parameter and a body local included; a block-scoped
declaration owns its name for the whole block, against an ambient
namespace and a class name as well as a local.

*(Added 2026-08-27 by §69 stage 2. `compiler.md` §67.1 decided the rule
and its nine reject entries; the collision table carried none of it. The
table's granularity is a collision class, not one id per reject entry —
twelve ids covered 151 rejects before this — so this entry is the class,
not the temporal dead zone alone.)*

The temporal dead zone is the instance §66 measurement 6i recorded:
`node` resolved the name as `4` and this compiler as `3`. Under this
rule the shape is now rejected instead, so no program is accepted with
a different value.

**Matching TypeScript here is not available.** To match, this compiler
would accept the programs §66 and §67 measured, and those are the
programs whose two tiers printed different numbers with no diagnostic.

Each module has its own top-level names (`compiler.md` §125), as
TypeScript gives an ES module: two modules can declare one name, and
each keeps its own declaration and value. The host entries are the
functions the entry module exports (§129), so they share the entry
module's one export namespace and no program-wide rule is needed.

Accept: `a147`, `a148`, `a278`–`a286`, `a293`. Reject: `r148`–`r156`,
`retired:r267-duplicate-host-entry`.

### C15. String literal length — a ship-tier limit

A string literal, or one static part of a template literal, whose
decoded UTF-8 length exceeds 65,000 bytes is rejected with S019. TypeScript
has no limit. The C compilers the ship tier targets do: MSVC accepts
at most 65,535 bytes in one concatenated literal *(docs)*, and the
downstream measured `error C2026` on a 32,768-character literal
(`compiler.md` §89). A string built at run time is not a literal and
is not limited.

**Retired 2026-09-09 by `compiler.md` §99.** The array form is
available and both supported compilers build it. Measured: MSVC `cl`
19.44.35222 x64 and Apple clang 21.0.0 each compile, link and run a
1 MiB constant, exit 0, in 1.02 s and 0.50 s. MSVC never reaches
C2026, because the emitter switches form above 65,000 decoded bytes.
The 65,535-byte figure this entry cited was documentation, not a
measurement.

The 2026-09-06 decision chose a diagnostic over the array form
without measuring the array form. The measurement is recorded in
`specs/tracking/s-c0-long-strings.md`.

Accept: `a183`. Reject: retired:r184-string-literal-too-long.

### C16. An `await` of a completed handle does not yield

**Retired 2026-09-08 by contract, landed 2026-09-09 (§94).**
Every await now suspends under that contract, including completed
handles. A host checkpoint executes FIFO continuations. B1 and B2
measured the supported settled-await shapes against Node v24.18.0.
The prototype matched those shapes on both production tiers.

C8 still defines the restricted Promise surface and explicit host
boundary. This retirement does not claim full JS Promise compatibility.
a185 is JS-comparable. The title remains for
existing links; the entry is historical, not an active divergence.

No diagnostic reports this.

Accept: `a184`, `a185`, `a188`. Reject: none — these shapes are legal.

### C17. A narrowing of a shared location ends where other code can run

`tsc` keeps a null-check narrowing across a call and across an `await`,
so it accepts a read of a field or module global that the call set to
`null`. This compiler ends the narrowing of a shared location (a module
`let` global, a static field that is not `readonly`, or a field of an
object that another name can reach, including a boundary box) at every point where other code
can run, and at a store of a value that can be null to the same field
through any receiver (`compiler.md` §124, §304 rule 2). A store of a
non-null value does not end it. A module `const` global and a static
readonly field are not shared: no code can store them after
initialization, so they keep their narrowing as a `const` local does
(§304 rule 3, §322). The statements at the top level of a module are
one flow with the same rules: a fact of a global goes from one
statement to the next and ends at a call (§380; `a533`, `r591`). A global with no annotation gets its type at its declaration in that flow (§418; `a561`, `r661`). A local binding keeps its narrowing: a lambda
captures only `const` locals and bindings with no assignment (§371), by value. A field of a boundary box that a
local holds is shared, because another name can hold the same box. The program narrows again after the call
or copies the value to a `const` local first.

The diagnostic is the one for an unnarrowed use: S011 for a member
read, S100 for a call of a nullable function value.

A read through a narrowed shared location also carries a runtime
check (§124.1 rule 3d). Where the static rule does not see the code
that clears the location (for example a getter that the checker calls
inside a compound assignment), the program traps `null-narrowing` at
the read. `node` reads `undefined` there and continues, so these trap
entries are not JS-comparable: `t68`, `t69`, `t70`, `t71`, `t72`,
`t73`, `t74`.

Measured before the rule landed: 1 of 350 corpus sources and examples
(`a137`, a module global read twice across a method call) became
rejected. The owner chose on 2026-09-28 to keep the rule and copy the
global to a `const` local in `a137`.

Accept: `a274`, `a137`, `a460`, `a472`. Reject: `r252`, `r253`, `r254`,
`r255`, `r256`, `r257`, `r258`, `r259`, `r260`, `r261`, `r262`,
`r263`, `r265`, `r266`, `r514`, `r515`.

### C18. The module surface is named exports, named imports, and namespace imports

A module imports by a named import or by a namespace import
(`import * as ns from "./m"`, `compiler.md` §148). A namespace is a
static qualifier with no runtime value: `ns.x` resolves at check time
to the declaration a named import of `x` binds, and `ns` alone, `ns[k]`,
`typeof ns`, and a write through `ns` are rejected with S100. `tsc`
accepts `ns` stored, indexed, compared, interpolated, and under
`typeof`, so these are narrowings; it rejects `ns` as an argument or a
return value of a declared type (TS2345, TS2322) and a write (TS2540). `import type * as ns` and a default
import stay outside the surface.

A module exports a name only by an `export` declaration or a named
export list (`export { a as b }`, `export { a as b } from "./m"`,
`compiler.md` §128). `tsc` also accepts `export * from`,
`export * as ns from`, `export default`, the export name `default` in
a named list (`export { a as default }`, `export { default } from`),
and type-only export forms (`export type { T }`, `export { type T }`,
with or without `from`, and a plain `export { T }` of a name that an
`import type` binds, `compiler.md` §134 rule 5); this compiler rejects
them with S100. A named list keeps each module's public surface
explicit: a reader, the checker, and the host entry rules (§129) see
every exported name at one place, and no wildcard resolution rule
exists. Measured with `tsc` 5.9.2: `export * from "./m"` alone is
accepted; two `export *` of distinct declarations named `x` give
TS2308.

The entry module is the host API (§129): it exports functions only,
and each exported function must be a valid host entry (§59). `tsc`
accepts an exported class, enum, module global, or string alias in any
module, and an exported function of any signature; this compiler
rejects them in the entry module with S100. A host sees the entry
module's exports as C symbols, so each one must have a C form.

**Initialization order.** This compiler loads the entry module and
every module it reaches through an import or a re-export, a type-only
import included. It runs module initializers in `node`'s ESM evaluation
order, dependency post-order (`compiler.md` §137 rule 1), with one
divergence: every loaded module runs, a module that only `import type`
reaches included (§137 rule 3). `tsc` erases `import type`, so that
module never runs in `node`. Here a class type from a type-only import
reaches a value without a constructor call (`JSON.parse<A>`), and its
methods read the globals of its module, so the module must run.
Measured: `main.ts` with `import type { A } from "./a"` and
`import { vb } from "./b"`, where each module's initializer prints,
prints `a init / b init / 2` here and `b init / 2` in `node`. A module
reached through an import that `tsc`'s `transpileModule` elides (an
import whose names the file uses only as types, or not at all) also
runs here and in native ESM, but not under the corpus runner. A
`js-comparable` entry does not print from the initializer of a module
that `node` or the corpus runner does not run.

Accept: `a288`, `a289`, `a290`, `a291`, `a292`, `a299`, `a300`, `a301`, `a318`–`a322`. Reject: `r273`,
`r274`, `r275`, `r277`, `r278`, `r279`, `r316`–`r328`.

### C19. A generic instance chain that grows without bound is rejected

`tsc` accepts polymorphic recursion and erases type arguments.
This compiler makes one instance per distinct type argument list (`compiler.md` §140).
Each request records edges from the requesting instance's parameter positions to its argument positions before substitution.
An edge is plain for the parameter itself and expanding for a type that contains the parameter.
The checker composes these edges along the active instance chain.
If an expanding path returns to the same position of the same template, the request reports S100.
The diagnostic names the template, both instances, and the growing argument.
Such a chain has no finite compiled form.
Every other request stays accepted, including plain recursion, swaps, constant arguments, and growth from a position that becomes constant.
The check applies to functions, methods, classes, and the signature pass.
The opaque check checks each root body and resolves the signatures and shapes of nested instances with opaque arguments.
Program instances report growth through another template body (`compiler.md` §140 rule 4a).
An S011 inside a growing argument takes precedence.

Measured with `tsc` 5.9.2: `r288` is accepted; `node` prints `3`.

Accept: `a304`. Reject: `r288`.

C20 is deleted by `compiler.md` §144: `==` and `!=` are `===` and
`!==`. `retired:r294-loose-equality`.

### C21. `void` is a return type, not a value

A `void` value is never an operand (`compiler.md` §151 rule 5). An
expression of type `void` is accepted only as an expression statement,
and `void` as a type only as a return type, as the element type of
`Generator<void>`, and as the result of `Promise<void>`. Every other use
is rejected with S100: a binding of type `void` (annotated or inferred),
a `void` parameter, `void[]`, `yield f()` with a `void` operand, a
`void` argument, a `map` callback that returns `void`, and a read of a
`void` loop binding or of a `void` `value`. `tsc` accepts these forms.

Measured with `tsc` 5.9.2 (`specs/tracking/s143-type-parameter-typing.md`):
`function f(): void {} const a = f();` and
`xs.map((v: i32): void => {})` give no `tsc` error.

Reject: `r297`, `r298`, `r299`, `r335`–`r337`, `r339`–`r343`.

*Revised 2026-11-07 (§237):* a function with a `void` result accepts
`return e` with a `void` operand, as `e; return;`. An async function
with the result `Promise<void>` adopts a returned `Promise<void>`
handle. A lambda that is not async and has no result annotation, whose
result is `void` from its context, accepts a value operand and discards
it. Accept adds `a424`;
`retired:r338-void-call-return`.

*Revised 2026-11-12 (§258):* in an expression statement, and in the
expression body of a lambda with a `void` context, a conditional with
a `void` branch and `a && b` or `a || b` with a `void` right operand
are accepted, as an `if`. A lambda with no context accepts a
conditional whose branches are each `void`. Accept adds `a442`.

*Revised 2026-11-15 (§300):* in a statement place, each conditional
branch and the right operand of `&&` or `||` drops its value even with
no `void` leaf. The branches need no common type; truth tests still
require `boolean`, and dropped async handles keep S013. Accept adds `a459`.

### C22. A JavaScript `undefined` is `null` here

Where `node` gives `undefined` for a value that a checked program holds
as a `T | null` reference, both tiers give `null`. So `x === null` is
true here and false under `node`, and `x == null` is true in both
(`compiler.md` §144). Teaching material tests such a value with
`== null`.

Measured with `node` (2026-10-02), for the source below `x == null`
prints `true` and `x === null` prints `false`:

- the `value` of a finished generator of `Box | null` (C8).

*Revised 2026-10-26 (`compiler.md` §195.5), and 2026-10-31 (§219, a
`string` element):* a miss of `Map.get`,
`find`, or `findLast` on a reference element has the `undefined`
spelling. `x === undefined` agrees with `node`, and `x === null` is
rejected (C7).

*Revised 2027-01-02 (`compiler.md` §459):* on an element with the
`undefined` spelling the result of `Map.get`, `find`, and `findLast`
is the element type, and `pop` and `shift` give the absence on an
empty array. The `null` spelling keeps its rejection and its trap.

Accept: `a308`, `a309`, `a647`.

### C23. A finished generator's value traps when its zero is not a value

A read of the `value` of a finished generator traps
(`generator-done-value`) when the zero of `T` is not a value of `T`: a
non-nullable reference, a `string`, a wire-mapped alias whose members
exclude 0, or an inline component of one (`compiler.md` §145). `node`
reads `undefined` there and throws only at a later use, or never: a
program that stores the value and never uses it prints its output under
`node` and traps here.

Measured at `de41409f` (before §145): `const b: Box = r.value; print(\`${b.v}\`)`
gives `TypeError: Cannot read properties of undefined` under `node`;
storing `b` in a `Box[]` and printing its length prints `1`.

Trap: `t75`–`t78`, `t80`, `t81`; `retired:t79-generator-done-destructuring`. Reject: `r301`.

### C24. Forms outside the subset

`tsc` accepts every form below, and this checker rejects it with a
divergence block (`compiler.md` §154). A row states the reason. Where
no reason holds for every rejected program, the row says "no lowering
is decided"; such a row is a decision, and `compiler.md` §154.3 lists
it as a candidate to accept.

| # | Form | Rule | Write instead |
|---|---|---|---|
| 1 | A truth test (`if`, `while`, `for`, `?:`, `!`, `&&`, `\|\|`) on a value that is not `boolean` | The language has no implicit conversion (C3). A truth test hides which value is false: `0`, `NaN`, `""`, or `null`. A comparison states it. A nullable value of a type with no false value (a class, an array, a `Map`, a `Set`, a function) is accepted: only its absence is false, so the test is its null test (`compiler.md` §447). A `string \| null` and a numeric optional parameter stay rejected. | `n !== 0`, `s !== ""`, `x !== null` |
| 2 | `var` | `var` binds its name for the whole function, with the value `undefined` before its declaration. The language has no `undefined` value outside a function result (C7), and C14 rejects where scope diverges. | `let`, `const` |
| 3 | A module variable with no initializer; a local `let` with neither an annotation nor an initializer | A function can read it before any assignment runs, and `tsc` does not check that read; the value would be `undefined` (C7). A local takes its type from its annotation or its initializer, not from later assignments (`compiler.md` §158 rule 1). A local with an annotation and no initializer is accepted when it is assigned before every read (§158). | an initializer, or an annotation |
| 4 | A parameter with no default, a function or method result, or a block-lambda result, with no type annotation; a default of a generic-class method whose type contains a class type parameter | A signature is the contract of a call, and the host binds it by its declared types. A block result and a generic-class default have no inference that agrees with `tsc` for every program (`compiler.md` §156 rule 6). An initializer types every other declaration (§156). | an annotation |
| 5 | A class, enum, type alias, interface, or namespace declared in a function body | No lowering is decided for a local declaration. A local function that reads no local of its enclosing function is a module function (`compiler.md` §207); one that reads a local is rejected. | a module-level declaration; an arrow for a function |
| 6 | An `interface` in a value type position; an `interface` member form other than a method or a read accessor; an `implements` clause that names a class; a class with the members of `I` but no `implements I` as a type argument; a class member whose types differ from the `I` member (another integer width, an extra default parameter, a sync member for an async one) | An `interface` is a constraint only (`compiler.md` §208): a value of an interface type needs a dispatch on the run-time class. Types are nominal (C1), so a constraint takes only a class that declares `implements` (§205, §208). | a type parameter `T extends I`; `implements I` |
| 7 | A generic alias; a repeated member of a literal union; an alias that reaches itself through an array, a type argument, or a function type (`compiler.md` §202 rule 4) | No lowering is decided for a generic alias or a repeated member. A recursive alias has no finite type. A non-generic alias names its aliased type (§202). | the aliased type; a class with a field |
| 8 | A string-literal enum member name; a constructor parameter property with no type annotation and a default that is not a literal | No lowering is decided for a string-literal member name. A parameter property declares a field (`compiler.md` §198, `a379`, `a380`); its field type comes from its annotation or from a literal default (§198.1 rule 6). | an identifier member; an annotated parameter property |
| 9 | `declare namespace` and `declare module` in a mirror | A mirror declares the C items of a header (§12.2), and C has no namespace. | — |
| 10 | An import of a module that no program file supplies | The program is its files (C18). `node` cannot load such a module. | add the file |
| 11 | `static {}`, an `accessor` field, a `declare` field, an `abstract` member, an instance generator method | No lowering is decided. A `#name` member is a `private` member (`compiler.md` §206). An `abstract` member has no implementation: no subclass can implement it, because the checker rejects class inheritance (`compiler.md` §173 rule 4, `r392`). | `private`; a static generator method |
| 12 | A method read as a value; an assignment to a method or a static method (`compiler.md` §209) | The value loses its receiver. A bound value captures the receiver, and C5 forbids the escape of a capturing value. A method is a C function with no slot, so an assignment cannot replace it. | `(x) => o.m(x)`; a field of a function type |
| 13 | A generator function, a static generator method, a static method of a generic class, an ambient function, or a foreign function read as a value | No first-class value is decided for a direct call target. | a lambda that calls it |
| 14 | A class or an enum as a run-time object: `new (expr)()`, a constructor type, an enum value as an object, an enum member such as `toString` | A class lowers to a C layout, and an enum lowers to integer constants. Neither has a run-time object. | a direct `new C()`; the enum member |
| 15 | `this` in a lambda in a `@ValueType` method; `this` in a static method; a `function` expression | A `@ValueType` receiver captured by a lambda is a copy (C2), so a write does not reach it. A staying lambda in a method or a getter has the address of the receiver and is accepted (`compiler.md` §385; `a536`, `r596`, `r597`). A static method has no instance; it names its class (`ClassName.member`), and an arrow in it follows the same rule (`compiler.md` §173 rule 5, `r393`). A `function` expression binds its own `this`. A lambda in a reference-class method captures `this` (`compiler.md` §157), and so does a lambda in a parameter default of a reference-class method or constructor (§390; `a539`); in a `@ValueType` method that default stays rejected (`r357`, `r358`, `r604`). | a reference class, or a parameter; an arrow |
| 16 | `yield*`; a generator `return()` call; a generator return value; a write to a step result | A generator gives values of one yield type through `next()`, and its finished result carries a zero (C8). For `yield*`, no lowering is decided. | `for (const x of xs) yield x;` |
| 17 | A type annotation that is not a declared or builtin type: a type literal, a literal type, `keyof`, `typeof`, an indexed, mapped, or conditional type, a type predicate, the `this` type, `readonly T[]`, `never`, `unknown`, a qualified name other than a namespace import (§148), an intersection, a constructor type, a rest parameter or a pattern in a function type | An annotation names a declared or builtin type. Types are nominal (C1). | the declared type |
| 18 | `typeof`, `void`, unary `+`, `in`, `**`, `**=`, a comma expression, a tagged template, a class expression, `import.meta`, `new.target`, `<T>x`, `x as const`, an instantiation expression, `x!` | No lowering is decided, except: `in` reads dynamic properties (C10); `void` gives `undefined` (C7); unary `+` converts (Q25). | `Math.pow`; an explicit comparison; a null check |
| 19 | Arithmetic or comparison outside the operand rules: enum arithmetic, `string` with a non-`string` operand, an `as` that is an identity or converts an integer or a `string` to an enum or alias | The language has no implicit conversion (C3), and an `as` does not check membership. | `as` to the integer; a template |
| 20 | An index that is not `i32`; a constant index outside a `FixedArray` length; an index on a `string` | An index is `i32` (C3). A constant index outside the length always traps (Q3). `s[i]` gives `undefined` out of range (C7). | `as i32`; `s.at(i)` |
| 21 | A spread, a quoted key, an accessor, or a method in a descriptor literal | A descriptor literal fills data members by identifier (Q33). | the identifier member |
| 22 | A class or a `FixedArray` in a template interpolation; an array that `join` rejects | Interpolation formats scalars, strings, enums, and literal aliases (Q14). An array is its `join` (`compiler.md` §204). | a method call |
| 23 | An empty array literal with no context | The language has no `any[]` and no evolving array type (C4, S001). | `const xs: i32[] = [];` |
| 24 | A `switch` on `boolean`; `for await` over values that are not handles; a `for…of` head that assigns an existing binding | A `switch` dispatches on integer, enum, string, or alias constants (§41). `for await` reads async iteration (§26.1). No lowering is decided for an assigning head. | `if`; `await` in the body; a `const` head |
| 25 | Instances or function types with other type arguments or parameter types | Types match only when their arguments are identical: no implicit conversion (C3), no structural substitution (C1), and no variance. Exception: a function type takes a nullable handle variance (`compiler.md` §235). | the identical type |
| 26 | (removed by `compiler.md` §159: an assignment narrows a nullable location) | | |
| 27 | A call of an unannotated generator before the checker reads its body | The yield type comes from the body. | a `Generator<T>` result annotation |
| 28 | A type-parameter default (`<T = i32>`) | No lowering is decided. | an explicit type argument |
| 29 | A labeled statement, `for…in` | No lowering is decided, except: `for…in` reads dynamic properties (C10). | a flag for a labeled exit; `for…of` over the keys for `for…in` |
| 30 | A member of `boolean`, of a function value, of an enum value, or of a literal alias outside its operations (`compiler.md` §299 admits string members) | The lib surface is a subset (`stdlib.md` §0 rule 1). A C function pointer has no properties. | an explicit form |
| 31 | `<`, `>`, `<=`, or `>=` on two `string` or two `boolean` operands | No lowering is decided. | a comparison of `charCodeAt` values; an explicit `boolean` test |
| 32 | A null check of an indexed read (`xs[0] !== null`), then a read of the same element | An element is a shared location: another name can hold the array and change the element (C17). `tsc` narrows an element only for a literal or unchanged key, not for a loop key. A `const` copy narrows for every key (`compiler.md` §163). | `const v = xs[i]; if (v !== null) { v.x }` |
| 33 | A call through a function value with fewer arguments than parameters, where `tsc` gives the value optional parameters (`const h = (a: i32, b: i32 = 5): i32 => a + b; h(1)`) | A function type has no optional parameter (C7), so a call through a function value passes every parameter. A default belongs to a declaration (`compiler.md` §164). | every argument; a direct call of the declaration |
| 34 | A use of the `void[]` value of `await Promise.all(jobs)` with `jobs: Promise<void>[]` | The language has no `void[]` value (`compiler.md` §166 rule 2). | an `await` statement of the aggregate |
| 35 | `Promise.all(jobs)` where the result type `T` holds a count: an async handle, or an array of async handles | The aggregate stores each result by a byte copy; a counted result needs the §70.3 store path (`compiler.md` §166 rule 12). | await each input, and build the array |
| 36 | An async arrow that captures a `let` or a parameter with a write that can run after the arrow, a `var`, or `this` | An async arrow owns `const` captures in a reference environment (`compiler.md` §181), and captures of a binding that has no write after the arrow starts (§371, §376; `a529`). A write that can run after the arrow needs a shared cell. `this` stays rejected. Rejects: `r379`, `r398`. Controls: `a336`, `a353`. | copy the value into a `const`; use a class field |
| 37 | A `TaskGroup` outside one `const` local or a synchronous parameter: a field, an array element, a global, a result, a `let`, an async parameter, a generator body, a type argument, a literal, an assignment, a return, a capture | A group checks its tasks when its one holder ends. A count does not reach every last holder, and a field holder ends only at an explicit collection (`compiler.md` §170 rules 2 and 15; `r384`–`r386`). | a `const` local and `join()` in the same scope; a synchronous helper with a `TaskGroup` parameter |
| 38 | `Generator<T>` in a mirror parameter, result, or held type | The C ABI has no generator or frame registration function (`compiler.md` §314 rule 2a). Reject: `r519`. | no equivalent |

Reject: `r344`, `r352` (row 4, a generic-class default, §156), `r355`
(row 15, a `@ValueType` receiver, §157), `r362` (row 3, a module variable
with no initializer, §158).

### C25. `node:fs/promises` is a narrowed surface

`import { readFile, writeFile } from "node:fs/promises"` takes four
forms (`compiler.md` §185 rule 1), and the host does the I/O. `node`
differs in four ways:

1. `readFile(path)` gives `u8[]` here and a `Buffer` under `node`.
2. An `Error` from the host carries a message and no `code`
   (`ENOENT` and so on).
3. `readFile(path, "utf8")` of bytes that are not UTF-8 is an `Error`
   here; `node` replaces each invalid sequence with U+FFFD.
4. Another member, another argument form (an options object, another
   encoding), and a default or namespace import are rejected here. A
   path of a string-literal union alias type, and an encoding that
   `tsc` types as the literal `"utf8"`, are accepted (`compiler.md`
   §339 rules 1, 2, 4).

Accept: `a355`, `a356`, `a489`. Reject: `r399`, `r400`, `r401`.

### C26. `subscript:text` is a module that `node` cannot load

`import { graphemeLength, sliceGraphemes } from "subscript:text"`
gives grapheme counts and grapheme slices (`compiler.md` §193). `tsc`
accepts the import through the prelude declaration. `node` has no
module with this specifier, so a program that imports it does not run
under `node`. The hand check is `Intl.Segmenter` with
`{ granularity: "grapheme" }`: it gives the same clusters on every
input of `a369` and `a370` (node v24.18.0, Unicode 17.0). The module
is narrower than the declaration in two ways:

1. Only the named import form is accepted. A default, namespace, or
   bare import, and a re-export, are rejected here and accepted by
   `tsc`.
2. A function of the module is a callee only. Its use as a value is
   rejected here and accepted by `tsc`.

Accept: `a369`, `a370`. Reject: `r421`.

## 2. Q-register resolutions not covered above

- **Q29 (the size limits)** — **two** limits, because two different
  things overflow. *(Revised 2026-07-26 after the P21 Phase Review; the
  first version had one limit and was wrong in both directions — see
  below.)*

  1. **A single aggregate: 2 147 483 647 bytes (`i32::MAX`).** Bounds
     one independently addressable aggregate. Cranelift addresses class
     fields, frame slots and globals with a **signed 32-bit
     displacement**, so an aggregate past this has no valid offset.
  2. **Accumulated Cranelift stack-frame storage: 2 147 483 632 bytes.**
     Derived, not chosen: the AArch64 ABI aligns the frame to 16 bytes,
     so the largest representable aligned frame is
     `floor((2^31 − 1) / 16) × 16 = 2^31 − 16`. Anything larger rounds
     up to at least `2^31`, where the ABI's negation of the offset
     overflows.

  Reference-class fields are subject to (1) but not (2) unless an
  instance actually occupies stack-frame storage — the exposure is
  stack-frame layout, and a large reference-class shape compiles.

  **Enforced by the checker**, with S100 at the responsible position
  and the limit named in the message, for: `FixedArray` layouts
  including nested and class-dependent ones; `@ValueType` value-class
  layouts; reference-class object layouts; `.next` `IterResult<T>`
  layouts; **closure environments**, by the resolved types of captured
  values; **generator frames**, including header, parameters and
  locals; and the accumulated stack-frame storage of (2).

  *(Added 2026-07-26. Before it, a program the checker accepted could
  **panic the compiler** — `@ValueType class Big { data:
  FixedArray<u8, 4294967295>; }` reached `attempt to add with overflow`
  in codegen's layout arithmetic. That violates core principle 5, and
  the shape was reachable from source **by construction** rather than
  by accident: layout multiplies an element size by a length taken from
  a source annotation. Found while checking whether P21's allocation
  fault-injection work could reach the "not representable" raise point
  without new machinery — it could not, but it found this instead.)*

  **The first revision of this entry did not achieve its own stated
  purpose, and the Phase Review measured it.** Two defects:

  - It set the limit at `i32::MAX` and bounded **one aggregate rather
    than the frame**, so `FixedArray<u8, 2147483640>` in a `@ValueType`
    local still panicked — `attempt to negate with overflow` in
    Cranelift's aarch64 ABI. The bisected boundary was 2 147 483 632,
    which is now limit (2). **The value this entry used as its own
    example, `i32::MAX`, was itself a panicking input.** And the
    workspace has no `[profile.release]`, so with `overflow-checks`
    off a release-built compiler would have **wrapped that negation
    instead of panicking, emitting a wrong stack offset silently** —
    the debug panic was the friendly face of it.
  - It **claimed checker enforcement for closure environments and
    generator frames when neither was checked.** They were summed only
    in codegen, so the user got an internal compiler error instead of
    a positioned S100 — and worse, the **ship tier accepted programs
    the dev tier refused to compile**, which the two-tier equivalence
    premise forbids.

  The scalar layout table is now **shared between the checker and
  codegen** rather than duplicated. It was byte-for-byte identical in
  two crates with no test that they agreed, and a drift would move the
  checker's enforced limit off the backend's real bound — which is
  exactly how the first revision failed.

  *(Added 2026-07-26. Before it, a program the checker accepted could
  **panic the compiler** — `@ValueType class Big { data:
  FixedArray<u8, 4294967295>; }` reached `attempt to add with overflow`
  in codegen's layout arithmetic. That violates core principle 5, and
  the shape was reachable from source **by construction** rather than
  by accident: layout multiplies an element size by a length taken from
  a source annotation. Found while checking whether P21's allocation
  fault-injection work could reach the "not representable" raise point
  without new machinery — it could not, but it found this instead.)*

  The check lives in the checker, where every other size rule lives
  (C3's out-of-range literals, C4's contextual typing, the existing
  `FixedArray` length-mismatch check), so the user gets a source
  position. Codegen's layout arithmetic is **also** fully checked and
  returns `Err` rather than panicking, so HIR that reaches it by some
  other route still cannot crash the compiler.

- **Q3 (`FixedArray`)** — ambient
  `interface FixedArray<T, N extends number> { [index: number]: T;
  readonly length: i32; }`. `N` is not used structurally (a plain array
  literal must remain assignable for construction); this compiler reads
  `N` from the annotation and enforces length and element type. Lowers to
  a C array `T[N]` in-place. `N` must be a positive integer literal:
  C has no array with the length zero (`compiler.md` §254, `r500`).
  `tsc` accepts the length 0.
  A type parameter or any other type in `N` is rejected with S100,
  where `tsc` accepts every `number` type there.
- **Q4/Q15 (arrays and slices)** — `T[]` is the language's dynamic array:
  Context-allocated storage, explicit growth via `push`. The permitted
  surface is `length`, indexing, `push`, `pop`; other `Array.prototype`
  members are rejected by this compiler (`tsc` accepts them; no reject
  entry per member — the whitelist is the rule). At a C boundary a `T[]`
  argument lowers to its `(ptr, len)` pair; the callee borrows, the
  caller retains ownership. The array stays reachable until the call
  returns, and a growth past its capacity during the call (from a
  callback) is a runtime error (`compiler.md` §323).
- **Q5 (strings)** — `string` is an immutable UTF-8 byte view
  `(ptr, len)`; no NUL terminator assumed. `length` is the byte length
  (`i32`). `slice(start, end)` takes byte offsets and traps off a UTF-8
  boundary (C6 trap model). **Out-of-range offsets clamp rather than
  trap** (JS's negative/clamp rules) — changed by P18, recorded in
  `stdlib.md` §8 with the reason and the cost. Permitted surface: `length`, `slice`,
  `+`/template-literal concatenation, `===`/`!==` (by content).
- **Q6 (`Context.free`)** — `Context.free(value: object): void` frees a
  reference-class instance, a `Map`, a `Set`, a dynamic array of an
  uncounted element type, a function value, or a `RegExp` immediately.
  An array releases its header and its buffer, and not its elements; a
  string and an array of a counted type are rejected (`compiler.md`
  §358). A function value releases the environment that it owns, and
  each other holder of that environment is then a use after the free;
  a regex literal and a function with no owned environment release
  nothing (`compiler.md` §423). Double free and use-after-free are
  **undefined in both tiers by default** (trusted scripts, invariant 6).
  The development tier can be made to **trap** on them by a host-set,
  per-Context setting that is off by default (`compiler.md` §8.1a-1);
  freeing a pointer the Context never owned is gated by the same setting.
  The setting carries a size threshold (§8.1a-2) and a retention byte
  budget (§8.1a-3, default 1 GiB): the trap is guaranteed only for
  allocations whose
  payload meets the host-set minimum and whose retained records still fit
  the budget — oldest evicted first — and is best-effort otherwise.

  *(Amended 2026-07-29. This clause said the dev tier traps, full stop.
  That became false when retention moved off the default path, and this
  table is the subset's definition — CLAUDE.md — so it cannot lag the
  contract.)*

  *(Renamed from `unsafeDelete` 2026-07-28, owner decision. `free` names
  the C memory model the language advertises, and a reader who writes C
  ABI hosts already pairs it with use-after-free, so the warning survives
  the adjective's removal. `delete` was considered and rejected:
  JavaScript's `delete` is a property-removal operator, and a language
  whose premise is TypeScript syntax over C semantics should not add an
  avoidable entry to this table.*

  *A second argument was given at the time and is **withdrawn**: that
  `unsafe` described the ship tier only, because the dev tier trapped.
  Under the default that premise no longer holds, and the old name would
  now be the more literal one. The rename stands on the C-vocabulary
  argument alone, which never depended on the trap — every C `free` has
  exactly these semantics and none is called `unsafeFree`.)*
- **Q7 (`Context.collect`)** — `Context.collect(): void` — explicitly
  invoked collection of unreachable Context allocations. Also invocable
  host-side.

  *(Amended 2026-11-21, `compiler.md` §342.)* This clause said that a
  collection never runs unbidden. A Context now collects automatically
  at polls and at host boundaries. `Context.collect()` stays as the
  explicit collection: it runs at its call position, and it reports a
  failed unobserved task at that position.

  *(Renamed from the bare global `collect` 2026-07-28, owner decision. A
  top-level `collect()` names no owner and reads as a library helper;
  qualifying it names the object that owns the memory. `Context` is
  already the host's word for it — `subscript_rt_context*` and `subscript_rt_ctx_*` in
  `runtime/include/subscript_runtime.h` — so script and host now say the
  same word for the same object.)*

  *(`Context.gc` was considered and rejected 2026-07-29, owner decision.
  `gc` names a subsystem this language does not have (invariant 2) and
  imports the wrong intuition — `System.gc()`-style calls are advisory
  hints, while `Context.collect()` is deterministic and synchronous.
  `collect` is also the established verb for the explicit act even where
  a GC exists: `GC.Collect()` in C#, `collectgarbage("collect")` in Lua
  (docs).)*

  **Spelling.** `Context` is an ambient namespace, never a class: a script
  cannot construct or hold one. `declare namespace Context { function
  collect(): void; function free(value: object): void; }` is `tsc`-clean.
  Should a future member need a reserved word, the namespace form fails —
  measured 2026-07-28, `declare namespace C { function delete(): void }`
  is TS1359 — and the fallback is the object form, `declare const Context:
  { … }`, which accepts reserved-word members and was verified to accept a
  `delete` member and its call site.

  `print` stays a bare global. It writes to the same Context sink, but it
  is not a memory operation and it is the most-called name in every corpus
  entry and example; the change would cost more than it names.
- **Q12 (entry and host API)** — every `export function` is a
  host-callable entry point. *(Corrected 2026-09-29 by `compiler.md`
  §129: only the functions that the entry module exports are host
  entries; another module's exports are module exports only.)* The corpus runner calls `main(): void`;
  `a23` exports a lifecycle trio (`init`/`update`/`shutdown`) for
  host-driven use, and for the corpus run its own `main` drives them so
  the run set stays headless. Prelude host API for the corpus:
  `print(message: string): void`. (Q16, host-created handles, is deferred
  to P5 — corpus.md §5.)

  **A non-returning export is unrecoverable by design** *(owner,
  2026-07-29 — `specs/tracking/long-run-audit.md` finding 3)*. Exported
  calls are synchronous and nothing can interrupt one: no fuel, no
  watchdog, no cross-thread cancellation. A script that fails to return
  freezes the host's calling thread until the process ends. This is the
  cost of invariant 6 (trusted scripts) and of an execution model with no
  per-iteration overhead; the regex budget stays the one deliberate
  exception, because pathological regex cost is data-driven rather than a
  code bug. Hosts that need isolation against a hung script must supply
  it themselves (a worker thread they can abandon, a process boundary).
- **Q13 (host C-header mirror)** — deferred to P5 (corpus.md §5). Boundary
  typing rules already decided here and binding on the P5 generator:
  opaque handles are branded empty interfaces (nominal enough that handles
  do not cross-assign under `tsc`); struct pointers and zeroable by-value
  sub-layouts are `X | null` (C7 boundary forms); length-carrying string
  views are `string` (Q5 makes the shapes identical); flag sets are `u64`
  aliases combined with `|` (Q18); callback userdata slots are
  `object | null`, narrowed with `as` (C3), with the lifetime rule that
  userdata must outlive the registration that holds it.
  **The binding's cost is bounded by distinct identities, not by
  registrations** *(2026-07-29 — `compiler.md` §14.4a)*: bindings are
  interned by `(code, userdata1, userdata2)`, so re-registering the same
  callback with the same userdata allocates nothing, and the honest bound
  is the astral-intern/pattern-cache one — distinct tuples used.


- **Q14 (numeric formatting)** — template-literal interpolation of sized
  numerics is defined by the language runtime, not the host libc:
  integers in decimal; `f32`/`f64` by shortest round-trip (Ryu class
  algorithm), with integral values in the ordinary range printed without
  a decimal point or exponent (`7`, never `7.0` or `7E0`); `-0`, `NaN`,
  `Infinity` spelled `0`, `NaN`, `Infinity` *(compiler.md §95.2,
  2026-09-09; the spelling was `-0` before)*.
  **Exponent thresholds (owner decision 2026-07-25, correcting the
  original rule):** a magnitude outside `[1e-6, 1e21)` is printed in
  exponential form, exactly as ECMA's `Number::toString` does — `1e-7`,
  `5e-324`, `1e+21`, `1e+300`. The rule as first written said "without
  … exponent" without qualification, which was aimed at `7` rather than
  `7.0`; taken literally it also banned exponents at the extremes, so
  `${5e-324}` produced a **751-character** string and `${1e21}` diverged
  from every JS engine. That was a consequence, not a decision: §0.4 of
  `stdlib.md` makes ECMA the default and no divergence was recorded for
  it. Adopting ECMA's thresholds restores agreement with the surface
  language, removes the pathological output, and makes `toFixed`'s
  ECMA-specified fallback above 1e21 coherent (Q25) instead of
  contradicting the interpolation form for the same value. Consequence:
  one frozen golden moves (`a49`'s f16 subnormal, `0.000…5960464477539063`
  → `5.960464477539063e-8`) under the `compiler.md` §2 golden-change
  procedure.
  **Closed — the decimal-tie divergence no longer exists.** It was
  recorded 2026-07-25 by the P12 review: Rust's shortest-round-trip
  writer broke an exact tie away from zero where ECMA breaks to even,
  339 divergences over 3 010 916 `f64` bit patterns, and the entry
  concluded that matching ECMA "needs a custom shortest-float writer"
  not worth hand-rolling. **That conclusion was wrong**: `ryu-js` — Ryū
  forked for ECMA semantics, the crate Boa uses — does exactly this and
  was already in the local cargo cache. Adopted the same day (`=1.0.3`,
  runtime only, still behind the opaque `subscript_rt_*` symbols per
  `stdlib.md` §0.2). Verified after the change: 200 000 random bit
  patterns, zero divergences from node on either tier; the entry's own
  example now agrees (`2205594957347911.25` prints
  `2205594957347911.2` here and in node). It also removed the
  hand-written exponent thresholds and `toFixed` rounding — net 111
  lines of hand-written float code deleted.
  **No Q14 divergence remains.** §95.2 retired the `-0` spelling on
  2026-09-09: both zero signs format as `0`, and the value keeps its
  sign. The episode produced the standing rule recorded in
  `specs/tracking/js-alignment-audit.md`: a negative claim — "no
  solution exists" — needs investigation most of all.
  Both tiers share one implementation; byte-identical output is a
  standing differential-gate assertion (plan P3).
- **Q17** — decided in C2. **Q18** — `|`, `&`, `^`, `~`, shifts on `i64`/
  `u64` are true 64-bit operations (JS 32-bit truncation is not imported);
  on 32-bit types they match C. Mixed-width bitwise operands require `as`.
  **Shift amount ≥ the operand width (owner decision 2026-07-25):** the
  amount is taken **modulo the operand width** — `x << k` shifts by
  `k & (width − 1)` — for every width including the Q23 narrow types,
  identically on both tiers. C leaves this undefined and the undefined
  behaviour was observed: the ship tier returned different results on
  re-runs of the same `i32` program while the dev tier (Cranelift, which
  masks) was stable, so "match C" has no meaning here and the rule is
  stated explicitly instead. Masking is chosen over trapping because it
  is total, free (both ISAs mask in hardware), already what the dev tier
  does, and what the TypeScript surface leads a reader to expect
  (`1 << 32 === 1`). The ship tier must emit the mask explicitly: C
  promotes a narrow operand to `int` before shifting, so an unmasked
  emission diverges. **The mask has no exception** *(compiler.md §98,
  2026-09-09)*: every accepted shift masks its count, whether the
  count is a literal, a local, a parameter, or a constant expression.
  A literal count at or above the width was rejected from 2026-07-25
  to that date, on the grounds that a constant over-shift is a typo
  and that C4 covers it. Measured, the rejection reached one spelling
  of four — `x << (16 + 16)`, `x << K` and `x << -1` all passed — and
  C4 does not cover it, because the count is representable in its own
  type. Reject: retired:r37-literal-overshift. A literal that does not
  fit its type is still C4's: `x << 300` with `x: u8` stays S008.
- **Q19 (`Math`)** — the checker accepts a deterministic subset of the
  lib's `Math` with `f64` signatures and ECMA result semantics
  (`stdlib.md` §1). **`clz32` accepted** (Q26); **`imul` and `fround`
  accepted** (Q27, implemented 2026-07-26). Both entries were
  previously rejected, and both rejections have now been withdrawn for
  different reasons. `clz32` was rejected as a "JS-number op", which
  never applied to it: counting leading zeros has **no spelling in this
  language at all**. `imul` and `fround` genuinely *are* exact
  duplicates — `a * b` on `i32` and `x as f32` — and were rejected on
  that ground; the owner's rule (2026-07-25) is that a second spelling
  is not grounds for rejection when JS has the name. Variadic
  `max`/`min`/`hypot` stay rejected: the language has no variadic
  parameters, a missing prerequisite rather than a cost.
  *(Amended 2026-10-28 by `compiler.md` §201: `max` and `min` take any
  argument count as a fold. `hypot` beyond two arguments stays
  rejected, because a fold rounds differently from the N-argument
  form.)*
  `Math.random` diverges from JS: Context-seeded deterministic PRNG,
  host-reseedable (`stdlib.md` §2).
- **Q20 (`Date`)** — the checker accepts the UTC-deterministic subset
  only, as an immutable value erasing to `i64` epoch millis
  (`stdlib.md` §3); on that subset semantics equal JS on a UTC host.
  Rejected: local-time accessors, setters, `parse`, `toString`
  family, the multi-argument constructor (lib semantics are local
  time — accepting it as UTC would silently change meaning), the
  zero-argument constructor (nondeterministic current time — write
  `new Date(Date.now())`), `Date` in template literals, and direct
  `Date` comparison (`===`, `<`, … — compare `getTime()` values).
  Out-of-range times trap; there is no Invalid-Date value.
  `toISOString()` and `toJSON()` trap for a year outside 0000–9999,
  where JavaScript writes an extended year (`+010000-01-01T00:00:00.000Z`,
  `-000001-01-01T00:00:00.000Z`; measured on `node` v24.18.0,
  2026-09-27). `toUTCString()` formats every year as JavaScript does
  (`stdlib.md` §3.1).
- **Q21 (`String` methods)** — strings are immutable UTF-8 byte
  strings; every accepted index/length/code-unit measure is a **byte**
  (the standing meaning of `length`/`slice`). ASCII programs behave as
  JS; non-ASCII values diverge from UTF-16 units (recorded, not
  hidden).
  **Case mapping and `trim` whitespace are full Unicode** (revised
  2026-07-25; both were ASCII-only, and the Boa audit —
  `specs/tracking/js-alignment-audit.md` — found the limit unnecessary).
  `toUpperCase`/`toLowerCase` follow the Unicode Default Case
  Conversion, matching JS including the special-casing table
  (`ß`→`SS`, `ﬄ`→`FFL`, final sigma, `ᾀ`→`ἈΙ`): Rust's standard library
  already implements it, which is what Boa's non-locale path uses; ICU
  is needed only for the locale-sensitive `toLocale*` variants, which
  stay rejected. `trim`/`trimStart`/`trimEnd` use ECMA's WhiteSpace +
  LineTerminator set, which is an explicit ~15-codepoint predicate, not
  a table — Rust's own `trim` is **not** equivalent (it uses
  `\p{White_Space}`, which adds U+0085 and omits U+FEFF), so the
  predicate is written out, as Boa writes it out.
  Byte-measured `length`/`slice` are unaffected and still diverge from
  JS's UTF-16 units on non-ASCII input — that is Q5's representation
  choice, not a limit that was lifted here.
  Range and argument errors trap: `charCodeAt` out of range and
  `repeat(-1)`. Measured on node v24.18.0: `"ab".charCodeAt(5)` is
  `NaN`, and the return type carries no NaN; `"ab".repeat(-1)` throws
  a `RangeError`, so both implementations reject it and that is no
  divergence in kind.
  *(Revised 2026-10-11 by compiler.md §191.)* A `padStart` or
  `padEnd` whose last pad copy is cut inside a UTF-8 sequence traps
  with `string-slice` (`t110`, `t111`), because the result is not
  valid UTF-8. Node counts the target in UTF-16 units and pads with
  whole characters there (`"A".padStart(2, "あ")` is `あA`, node
  v24.18.0). A cut on a boundary is unchanged (`a368`).
  *(Revised 2026-09-09 by compiler.md §95. Three more cases trapped
  before it: `split("")`, `replaceAll("", …)`, and an empty `pad`
  above the target. Each gave up a result that ECMA defines, so each
  one now matches JS on ASCII input.)* An empty `pad` returns the
  receiver at every target. `split("")` returns one piece per UTF-8
  code point and `"".split("")` is `[]`. `replaceAll("", r)` inserts
  `r` at every code-point boundary. Under Q5 a supplementary
  character stays one piece: `"😀a".split("")` is `["😀", "a"]` here
  and two lone surrogates then `"a"` under node, so this language
  returns valid UTF-8 where node does not.
  `replace` and `replaceAll` interpret `$` substitution patterns, as
  Q27 reinstated on 2026-07-25. *(Corrected 2026-09-09. Q21 said they
  do not, and the runtime always did: `"a-b".replaceAll("-", "[$&]")`
  is `a[-]b` here and under node.)* Rejected members: `stdlib.md` §8.
- **Q22 (`Array` methods)** — *(Binding patterns over a `T[]`:
  `compiler.md` §107, 2026-09-11.)* *(Revised 2026-09-10 by `compiler.md`
  §105: the **`Array` namespace** resolves, and `Array.from(source)`
  is accepted over §14.4's operand list, returning a fresh `T[]` from
  a source evaluated once. `isArray` and `of` are rejected candidates
  that name their deciding measurement; `new Array(n)` is rejected
  because the language has no array hole. `stdlib.md` §9.0 holds the
  surface.)* The checker accepts the `stdlib.md` §9
  subset on `T[]`. Element equality follows JS `===` per element
  kind (scalars by value, strings by content, `Date` by millis,
  reference classes by identity) for `indexOf`/`lastIndexOf` — which is
  what JS uses there too.
  **`includes` uses SameValueZero** (revised 2026-07-25), so `NaN` is
  found, as in JS. The earlier rule put all three searches on `===` for
  a single equality story; the cost was that `[NaN].includes(NaN)`
  answered `false` where every JS engine answers `true`. That bought
  internal tidiness no program can observe, and paid for it with a
  silently wrong answer. Adopting SameValueZero imports JS's own
  inconsistency — `indexOf` finds no `NaN`, `includes` does, same array
  — and that is the entire cost of the change. SameValueZero differs
  from `===` in exactly one case, `NaN`; `+0`/`-0` compare equal under
  both. Callback arities are fixed (no
  optional index/array parameters); `reduce` requires `init` (the
  lib's arity-overloaded no-init form changes meaning silently);
  `sort` requires a comparator (the lib's default sort coerces to
  strings); `find` is rejected (no miss value for scalar element
  types — use `findIndex`). *(`stdlib.md` §9.10 and `compiler.md` §219
  accept a reference and a `string` element.)* Callbacks are non-escaping (C5) by
  construction; a callback trap aborts the iteration.
- **Q23 (narrow numerics: `i8`/`u8`/`i16`/`u16`/`f16`)** — five further
  ambient aliases of `number`, extending C3's table. They exist because
  real C headers and GPU buffer formats are full of byte and half-width
  fields: without them `bindgen`'s scalar map has no entry for
  `uint8_t`/`uint16_t`/`char`/`short` and fails loud, so a header with a
  single byte field cannot be bound at all.
  - **Storage and interchange, not a new arithmetic domain.** The five
    behave exactly as C3/C4/Q18 already specify for the existing sized
    types: bare `number` still rejected; conversions spelled `x as T`
    with C truncation/wrapping semantics; no implicit conversion; mixed
    width requires `as`; contextual literal typing (C4) with
    out-of-range literals rejected at compile time.
  - **`f16` is storage-only (owner decision 2026-07-25).** `f16`
    declares fields, array elements and boundary parameters, and
    converts to and from `f32`/`f64` with `as`. **Arithmetic on `f16`
    operands is rejected (S014)** — compute via `as f32`. Reason: an
    arithmetic `f16` is a cross-tier determinism hazard of exactly the
    kind §0.2 of `stdlib.md` records for libm — the C tier's `_Float16`
    (arithmetic in half) and `__fp16` (operands promoted to `f32`)
    differ in where rounding happens, and the dev tier's own half
    support is a separate implementation. A rejection can be relaxed
    later on measured evidence; a silently diverging arithmetic cannot
    be un-shipped. Conversion is one runtime implementation behind an
    opaque symbol on both tiers (§0.2's rule), never an emitted
    compiler builtin.
  - **Integer arithmetic on the narrow integer types** follows C3
    unchanged: operands must already share a type, and the result is
    that type with C wrapping — the language does not import C's
    integer promotion (there is no implicit widening to `int` to
    import, since there are no implicit conversions).
  - **`Q18` extends unchanged**: bitwise and shifts on `i8`/`u8`/`i16`/
    `u16` match C at that width; mixed-width operands require `as`.

- **Q24 (`Map`/`Set`)** — accepted per `stdlib.md` §10. They are
  **generic reference classes** monomorphized on first use, so keys and
  values are stored unboxed. **Key kinds are whitelisted** to those Q22
  already defines equality for (sized integers, `boolean`, `enum`,
  `f32`/`f64` by **SameValueZero**, `string` by content, `Date` by
  millis, reference classes by identity); `f16` (Q23 storage-only), `T[]`,
  `FixedArray`, `@ValueType` value classes, `object`, function types and
  `Nullable<T>` are rejected as keys (S014). **Iteration is insertion
  order** and is normative, not incidental — §0.3 determinism and the
  golden corpus both depend on it; overwriting a present key keeps its
  position, deleting and re-inserting appends. `get` returns
  `V | null` only where `V` is nullable-capable; for a scalar `V` it is
  rejected in favour of `has` plus the total `getOr(k, fallback)`,
  because a zeroed miss value is silently wrong for a program that
  stores zero (the same reasoning that rejected `find` in Q22). The
  hash is the runtime's own, deterministic and **seed-free** — a
  per-Context random seed would make iteration order, the goldens and
  replays non-reproducible. The iterator protocol is not in the
  language. **Revised by Q30 (2026-07-27):** `for…of` over a `Map` or
  `Set`, and `keys()`/`values()` as its direct subject, are accepted
  and **fuse into the same traversal `forEach` uses** — so they inherit
  this section's iteration order and its mutation rule rather than
  defining their own. `entries()` and construction from an iterable
  stay rejected, both for the want of a **tuple type**, not for an
  iterator reason.
  - **Float keys use SameValueZero** (revised 2026-07-25), as JS does
    for `Map`/`Set`: a `NaN` key is retrievable. The earlier rule used
    `===`, under which a `NaN` key could be **inserted and then never
    read back** — data loss the language itself manufactured — and it
    forced a compile-time rejection of a literal `NaN` key for the sole
    reason that the entry would be unreachable. **That rejection is
    withdrawn**; its stated reason no longer exists. All `NaN` payloads
    are one key.
  - **A `-0` key normalizes to `+0` on insert**, as ECMA specifies, so
    `forEach` reports `0`. Under the old `===` rule the two compared
    and hashed equal but `-0` was *stored*, which Q14 then spelled
    `-0` where JS prints `0` — a divergence in key traversal that the
    equality rule alone did not remove.

- **Q25 (`Number`, parsing, `toFixed`)** — accepted per `stdlib.md`
  §11. `Number`'s constants and the four `Number.is*` predicates are
  accepted with ECMA semantics; `Number(x)` is rejected (coercion is
  not in this language). The globals `isNaN`/`isFinite` are the
  `Number` forms (`compiler.md` §204): `tsc` accepts only a number
  argument, so they do not coerce. `parseInt` **requires an explicit radix** (2–36; out of
  range traps): ECMA's default is context-dependent, the same
  arity-changes-meaning hazard Q22 rejected for `reduce`/`sort`.
  `parseInt`/`parseFloat` return **`f64` with `NaN` as the failure
  value** — the one place a sentinel is accepted, because parse failure
  is *data* rather than a programmer error, and because `NaN` is
  representable in `f64`, outside the domain of any successful parse,
  and checkable with `Number.isNaN`. That is precisely what was absent
  when Q20 rejected Invalid-Date (`Date` erases to `i64`, which has no
  NaN) and when Q24 rejected a zeroed `get` miss (zero is a legitimate
  stored value).
  **Divergence — `parseInt` is *more* precise than node at radixes
  outside {2,4,8,10,16,32}** (recorded 2026-07-25): over 80 413 cases
  the two differ 8 times, all at radix 3/35/36, and in every one this
  language's result is the correctly-rounded double while node's is 1
  ulp off. ECMA-262 §19.2.5 explicitly permits an implementation
  approximation at exactly those radixes and requires exactness at the
  others, where there are zero divergences. Recorded because
  `stdlib.md` §11.7 requires divergences be recorded rather than
  absorbed — not because anything needs changing.
  `toFixed(digits)` is fixed-decimal and therefore the
  only numeric string that is not Q14's shortest round-trip; its
  half-way, `±0`, `>= 1e21`, `NaN` and infinity cases are pinned by
  golden, and it is one runtime implementation on both tiers rather
  than the host libc, whose rounding is platform-dependent.
  **`(-0).toFixed(d)` follows ECMA and drops the sign** (`0.00`): the
  sign is taken only when `x < 0`, which is false for `-0`. A value that
  merely *rounds* to zero keeps it (`(-0.0001).toFixed(2)` is `-0.00`),
  as in every JS engine. Q14's interpolation spells a negative zero
  `0` as well, under §95.2. *(Revised 2026-09-09. This entry argued
  that `${x}` must keep the sign, because it is the only
  general-purpose number-to-string path and the program has no other
  way to see it. Measured, the program has three: `1.0 / x`,
  `Math.f32ToBits`, and `Math.atan2(x, -1.0)`.)*
  *(An earlier revision of this entry claimed the opposite — that the
  sign is kept — and was wrong: it was written from an assumption about
  a corpus line rather than from the source. The 2026-07-25 Phase Review
  caught the contradiction between the spec and the implementation,
  goldens and unit tests, all of which have always been ECMA's.)*

- **Q26 (radix and precision formatting; `Math.clz32`)** — accepted per
  `stdlib.md` §11.5 and §1: `toString(radix)`, `toExponential`,
  `toPrecision` on `f32`/`f64`, and `Math.clz32`.

  All four were previously rejected, and **the recorded reasons were
  wrong in the same way**: each named a policy ("not in v1", "JS-number
  op") where the real content was cost. Owner rule, 2026-07-25: *a JS
  API that exists and is implementable at realistic cost is
  implemented, regardless of expected demand.* Measured cost for the
  three `Number` methods is about 440 lines with no external
  dependency; `clz32` is one line.

  `toString(radix)` also closed a genuine asymmetry: `parseInt(s, 16)`
  could **read** hexadecimal and nothing could **write** it, the Q14
  template form being base 10 only.

  **The radix and `toPrecision`'s digit count are required arguments**,
  unlike JS, where both have a no-argument form that means something
  else — the arity-changes-meaning hazard Q22 rejected for
  `reduce`/`sort` and Q25 for `parseInt`.

  Two implementation traps are normative, both being cases where the C
  tier's obvious lowering is wrong:
  - **`Math.clz32(0)` is `32`** (verified against node v24.18.0), but
    C's `__builtin_clz(0)` is undefined. This is the live-UB class P14
    hit with over-width shifts. The runtime uses Rust's
    `leading_zeros()`, which is defined at zero, behind an opaque
    symbol; the C tier never emits the builtin.
  - **ECMA does not pad the exponent**: node gives
    `(0).toExponential(2)` as `0.00e+0` where C's `%e` gives
    `0.00e+00`. A second reason for §11.4's standing rule that these
    never reach libc.

  What this rule does **not** reach, and why the boundary is not
  arbitrary:
  - `Number(x)` (Q25) — it **coerces**.
    Adding them adds the unsoundness the language exists to reject, so
    the cost is not the objection.
  - *(Superseded 2026-07-25.)* This bullet listed `Math.imul`/`fround`
    as still rejected, on the ground that the rule was "about APIs
    whose absence costs a capability, and these cost none". The owner
    rejected that reading the same day: **a second spelling of an
    existing operation is not grounds for rejection.** Both are
    accepted under Q27 and implemented. The class the bullet described
    is now empty, and the surviving reasons are the two below.
  - `toLocaleString`, `Date` local-time accessors — locale and timezone
    data the project does not have. `js-alignment-audit.md` records
    that Boa needs the same data, so these are a missing prerequisite,
    not a cost question.

- **Q27 (the rejection sweep — thirteen groups reinstated)** —
  **contract written 2026-07-25; fully implemented 2026-07-26**
  (`stdlib.md` §12, six stages — the sixth added after the Phase
  Review found the `FixedArray` group contracted but unstaged). `docs/generated/api-reference.md` reports the
  checker rather than the contract (`compiler.md` §17.1), so it is the
  present tense wherever the two differ.
  Accepted per `stdlib.md` §1, §8, §9, §10 and §11. The 2026-07-25 sweep
  (`specs/tracking/js-api-sweep.md`) applied the owner's Q26 rule to
  every rejection in the contract. These failed no surviving reason:

  - `Math.imul(a: i32, b: i32): i32`, `Math.fround(x: f64): f64`.
    Duplicate spellings of `a * b` on `i32` and `x as f32`; **being a
    second spelling is not grounds for rejection** (owner, 2026-07-25),
    which is the clarification that reinstated them.
  - `String`: `substring`, `substr`, `charAt`, `concat`,
    `codePointAt`, the position argument of `startsWith`/`endsWith`,
    and `$` substitution in `replace`/`replaceAll`.
  - `Array`: `reduceRight` (with a required `init`), `splice`, `shift`,
    `unshift`, `copyWithin`, the **index parameter on callbacks**, and
    the `every` family on `FixedArray`.
  - `Map`/`Set`: `Map.groupBy` and the ES2024 set algebra.
  - `Number.parseInt`/`parseFloat`.

  **`substring` and `substr` are not duplicates of `slice`.** Measured
  on node v24.18.0: `"hello".substring(-2, 3)` is `"hel"` — negative
  arguments clamp to `0` and a reversed pair is swapped — where
  `slice(-2, 3)` is `""`. They add behaviour, so the rule was not even
  needed for them.

  Three narrowings, each because the wider form hits a reason that
  **does** survive the rule:

  - **The `array` parameter on callbacks stays rejected** while the
    index parameter is accepted. `f(v, i)` is a value and an integer;
    `f(v, i, arr)` hands the callback a reference to the very container
    being iterated. That is the defect class the P15 review found in
    aggregate `Map.forEach` (a raw pointer into live entry storage) and
    it contradicts C5, under which callbacks are non-escaping *by
    construction*.
  - **`splice` is delete-only and `unshift` takes one element.** JS
    makes both variadic (`splice(1, 2, 9, 9, 9)`, `unshift(a, b, c)`)
    and the language has no variadic parameters — the same missing
    prerequisite that keeps `Math.max` at two arguments. The accepted
    forms are `splice(start, deleteCount): T[]` and
    `unshift(x: T): i32`, the latter matching `push`, which is already
    single-element. This is a **recorded subset, not parity**.
  - **`Map.groupBy` only.** `Object.groupBy` returns a null-prototype
    object, which is not a type this language has.

  **`shift` traps when empty**, which is not a new rule: `pop` already
  traps there (Q4/Q15), so the miss-value objection that keeps `find`
  and `at` out does not reach `shift`.
  *(Amended 2026-10-27 by `compiler.md` §196: on an element in the
  `Map.get` set, `pop` and `shift` give `T | undefined` and do not
  trap; every other element keeps the trap.)*
  *(Amended by `compiler.md` §459.1 rule 1a: an element with the
  `undefined` spelling and no counted value gives the absence.)*

  `Set` algebra takes a `Set<K>`, not JS's "set-like" duck type, which
  would need a protocol the language does not have. Result order is
  **normative**, as Q24 requires of all `Map`/`Set` traversal.
  `union`, `difference` and `symmetricDifference` are receiver order
  first, then the argument's contribution; **`intersection` iterates
  the smaller set, ties going to the receiver** — so its output order
  depends on the operands' relative sizes, which is deterministic but
  unlike the other three. *(Corrected 2026-07-26: this entry claimed
  all four were receiver-first, generalized from `{1,2,3}` against
  `{3,4}`, a case where both rules give the same answer. Measured:
  `{5,4,3,2,1}.intersection({1,3})` is `1,3`, not `3,1`.)* Full detail
  and the discriminating cases are in `stdlib.md` §10.4.

  **`$` substitution closes a recorded Q21 divergence** rather than
  opening one. `$$`, `$&`, `` $` `` and `$'` are substituted; `$1`–`$9`
  are **not**, which is ECMA's own behaviour for a string pattern (a
  string has no capture groups) and needs no regex engine — verified:
  `"a-b".replace("-", "[$1]")` is `"a[$1]b"` on node.

  **UTF-8 indexing follows Q5, not JS's UTF-16 units.** `charAt(i)` and
  `codePointAt(i)` take a **byte** offset and read the code point
  starting there, trapping off a code-point boundary exactly as `slice`
  does. `codePointAt` out of range traps where JS returns `undefined`,
  as `charCodeAt` already does; `charAt` out of range is `""`, which is
  JS's own answer and needs no miss value. The UTF-16-versus-byte
  difference is Q5's standing divergence, not a new one.

- **Q28 (`JSON`)** — accepted per `stdlib.md` §13.
  `JSON.stringify<T>(value: T): string` and
  `JSON.parse<T>(text: string): JsonResult<T>`, both monomorphized at
  the call site.

  **No RTTI.** The roadmap had listed layout descriptors as P13's new
  machinery. The language has no inheritance (`extends` is S006 on a
  value class, S100 on a reference class), no `any`, and no
  heterogeneous container (C7 admits `Ref | null` only), so every
  value's static type is its dynamic type and the checked type is
  enough. P13 adds no mechanism the language did not already have.

  **`NaN` and `±Infinity` trap** where JS writes `null`. JS's answer
  loses information silently — `0` comes back where a `NaN` went in —
  and this is the third application of one rule, after Q20 refused
  Invalid-Date and Q24 refused a zeroed `get` miss. **`-0` serializes
  as `0`**, as JS does. Q14's interpolation uses the same spelling
  under §95.2, so the two agree. *(Revised 2026-09-09; this entry
  repeated the reason §95.2 retired.)*

  **`parse` reports failure as data, not as a trap.** `JsonResult<T>`
  is an ambient generic reference class — the machinery Q24 built for
  `Map`/`Set` — carrying `ok` and `value`; the caller releases it with
  `Context.free` (Q6). Trapping was rejected because it contradicts the
  reasoning Q25 committed to: a parse failure is **data**, which is why
  `parseInt` may return `NaN` where Q20 and Q24 could not have a
  sentinel. JSON reaching a script has usually crossed the host
  boundary. The cost is one allocation per parse and a release
  obligation, stated rather than hidden. `ok` is `false` both for
  malformed text and for well-formed text that does not match `T`.

  **Reading `JsonResult.value` when `ok` is `false` traps**
  (`json-result-value`, both tiers). The contract first said only that
  the field "must not be read"; the P13 review measured that a failed
  scalar parse was byte-identical to a successful parse of `0`, and
  that a reference-class read segfaulted — the zeroed-miss pattern this
  register refuses elsewhere, mitigated by a sentence. The trap fires
  on a programmer error, not on data, so failure-as-data stands.
  **Input nesting is capped at 128**; deeper input is an ordinary
  `ok = false`, after the review found unbounded recursion aborting the
  host process on a 20 000-deep document.

  **Integer `parse` targets are converted from the number's text, not
  through `f64`** — an `i64` target given `9007199254740993` yields
  that value, not `…92`. The stage-2 implementation initially routed
  every number through `f64` before consulting the target, returning a
  different integer with `ok = true`; that is the silently-wrong class
  this register refuses elsewhere. `f32`/`f64` targets keep the `f64`
  path, where the inexactness belongs to the type.

  **`Date` is rejected as a `parse` target** (S014) while staying a
  `stringify` output: it serializes to an untagged ISO string that no
  parser can distinguish from a `string` field of the same text, so
  the target is unreachable by construction — the shape this register
  refused for a literal `NaN` `Map` key.

  **`Map`/`Set` are rejected as `stringify` input**, not serialized:
  JS gives `{}` for both, a silently empty result for a container the
  program filled, and any other shape would be a divergence invented
  here.

  Field order is **declaration order**. JS's rule that integer-like
  keys sort numerically first cannot arise — field names are
  identifiers, the checker rejecting computed and non-identifier ones.

  **Cycles cost nothing where they are impossible.** Monomorphization
  lets the checker decide statically whether `T`'s field graph can
  reach a reference class from itself; only then does the emitted
  serializer carry a visited set, and it traps on a revisit where JS
  throws.

- **Q30 (`for…of`, container iteration, array-literal spread)** —
  accepted per `stdlib.md` §14. Owner decision 2026-07-27, after the
  `js-api-sweep.md` audit recorded the iterator protocol as wanted at
  high priority.

  **User-defined iterables are impossible here, and that is forced
  rather than chosen.** JS binds iteration through `Symbol.iterator`;
  `Symbol` is a permanent stdlib non-goal. Any substitute spelling — an
  `iterator()` method, a decorator — leaves the class **not iterable
  under stock `tsc`**, so `for (const x of mine)` would not type-check
  and invariant 5 would be broken. `for…of` is therefore over **built-in
  containers only**: `T[]`, `FixedArray<T, N>`, `Set`, `string`,
  and a `Generator<T>` from a `function*`. *(Revised 2026-09-10 by
  `compiler.md` §104.1. This list held a bare `Map`, which bound `K`.
  TypeScript types a `Map` as `Iterable<[K, V]>`, so a program that
  gave the bound value a type was accepted here and rejected by stock
  `tsc` — a failure of invariant 5, not a divergence. Use `keys()` or
  `values()`.)*

  This is the rare case where the TS-subset invariant *removes* a design
  question instead of constraining one.

  **`keys()`/`values()` are accepted only as the direct subject of a
  `for…of`**, where they fuse into the loop. Elsewhere — assigned to a
  variable, passed, returned — they are S014. **`entries()` is rejected
  everywhere**, `for…of` included. *(Corrected 2026-07-27: this entry
  first listed `entries()` with the other two, contradicting
  `stdlib.md` §14.1 in the same commit. `entries()` yields a pair and
  the language has no tuple type — a type-system gap, not an iterator
  decision, and the same one that keeps `new Map([[k, v]])` out.)*

  The reason is the memory model, not taste. C5 makes callbacks
  non-escaping *by construction*; an iterator held as a value is
  stateful and outlives the call that made it, which would be the first
  escaping temporary in the language. Fusing removes the object
  entirely: **`for…of` lowers to an index loop over the container's
  storage, allocating nothing**, at the same cost as the `forEach` that
  Q24 made the traversal. `Generator<T>` remains the one iterator that
  *is* a value, because C8 already contracted it and it is
  frame-allocated by the coroutine machinery rather than by iteration.

  Iteration order is **Q24's insertion order** for `Map`/`Set`, which
  `for…of` inherits rather than re-decides, through `keys()` and
  `values()` for a `Map`.

  **Spread is accepted in an array literal only** — `[...xs]`,
  `[0, ...xs, 9]` — where the element count is a runtime value the
  literal can grow into. **`f(...xs)` is rejected**: it needs variadic
  parameters, which the language does not have. *(Amended 2026-10-28
  by `compiler.md` §201: a call with a fixed argument list does not
  need one, so `push`, `Math.max`, `Math.min`, and `Array.of` take any
  argument count.)*

  **Construction from an iterable is accepted for `Set` and rejected
  for `Map`.** *(Revised 2026-09-10 by `compiler.md` §103.1. This
  entry said construction from an iterable "stays rejected", and one
  rejection row gave `new Map([[k, v]])`'s tuple gap as the reason for
  both constructors. `new Set<i32>([1, 2, 3])` has no pair element, so
  that reason never fit it.)* `new Set<K>(source)` takes `K[]`,
  `FixedArray<K, N>`, `Set<K>`, or a `string`, per `stdlib.md` §10.4.
  A `Map` source is excluded by **invariant 5** — stock `tsc` answers
  TS2769 — and a `Generator<K>` source by §14.4's single-use rule.
  `new Map([[k, v]])` still needs a **tuple type**, which this
  language has none of: a type-system gap independent of Q30.
  `new Map(otherMap)` needs no user-visible tuple and is **open**,
  not refused (`compiler.md` §103.5).

  **A loop binding can be a pattern** over an array or class element
  (`compiler.md` §107.1, 2026-09-11); a bare `Map` is rejected first.

  **The view rules read the receiver type.** *(Added 2026-09-10 by
  `compiler.md` §103.2.)* The subject-only restriction and the
  `entries()` rejection apply to `T[]`, `FixedArray<T, N>`,
  `Map<K, V>`, and `Set<K>`. On a user class, `keys`, `values`, and
  `entries` are ordinary member names.

  **Mutation during iteration** follows the rule the runtime already
  applies to `forEach` (`stdlib.md` §10.7): appends after entry do not
  extend the visit, removals shorten it. `for…of` fuses into the same
  traversal, so it inherits that rule by construction rather than
  needing its own.

- **Q31 (regular expressions)** —
  accepted per `stdlib.md` §15. Owner decision 2026-07-27. `RegExp` had
  been a **permanent stdlib non-goal**; the reversal follows the shape
  §7 used for `Map`/`Set` — evidence first.

  *(This entry was referenced throughout §15 from the day the contract
  was written and **not actually added to this register until
  2026-07-27**, when the implementer noticed the register ended at Q30.
  Recorded rather than quietly inserted, because a Q-id cited by a
  contract and absent from the register is the drift §17 exists to
  catch, appearing here in prose instead of in a generated table.)*

  **`regress` matches UTF-8 and returns byte offsets**, so the index
  domain is Q5's with no conversion. Its `utf16` feature must stay off:
  it is documented as additive but removes the byte-prefix search on
  the `&str` path, measured 1.4–69× slower.

  **A match position is a byte offset**, agreeing with `indexOf`,
  `slice` and `charAt` and diverging from JS, which counts UTF-16
  units. That divergence is Q5's, already recorded — the alternative
  would have made regex agree with JS and disagree with every other
  string API in this language.

  **Budget exhaustion traps.** `regress` bounds nothing; a pattern with
  a trailing mismatch goes 4.0 ms at 17 bytes to 650 ms at 25. The fork
  adds a budget whose exhaustion is a distinct `Err`, never a miss —
  `test` returning `false` would be Q24's zeroed-`get` objection and
  `search` returning `-1` would be Q20's Invalid-Date objection. The
  budget is a Context field, so it is part of the deterministic state
  §0.3 governs, like the seeded PRNG and the pinned clock.

  The bound converts a pathological pattern from **exponential to
  linear**, not to constant: the prefix scan and a long backreference
  still run inside one charged unit.

  **Unconditional — there is no build switch.** One was contracted and
  then removed the same day: it was argued from binary size, and the
  measurement showed the linker already charges that cost per
  *program*, 80 bytes for one that never calls regex. A switch would
  have made what the compiler accepts depend on a build flag, which
  this project has nowhere else, at the price of a second corpus
  meaning and a doubled gate.

  **`exec`, `match`, `matchAll`, `lastIndex` and `groups` are rejected
  for language gaps, not engine ones.** `exec`, `match` and `matchAll`
  share **one** missing shape: an array with named extra fields. That
  result type is **open, and deferred by the owner on 2026-09-10**
  (`compiler.md` §103.5) — it is not refused.

  *(Corrected 2026-09-10 by `compiler.md` §103.3. This entry called
  `match` "the sharpest", because it "**fails stock `tsc` under
  `strict`**" and "Invariant 5 excludes it; no design choice was
  involved". Measured with TypeScript 5.9.2: the call is `tsc`-clean.
  Only `const i: i32 = m.index` is `TS2322`, because
  `RegExpMatchArray.index` is `index?: number`. `exec` and `matchAll`
  carry a required `index`, so the argument never reached them.)*

- **Q32 (string-literal unions)** — *(Owner, 2026-07-31; requested by
  the downstream WebGPU binding project, whose JS-shaped API needs
  `type GPUIndexFormat = "uint16" | "uint32";`.)* A **type alias of a
  closed union of string literals** is a language type:

  - **Alias-only and nominal-by-alias.** The alias is the type's
    identity: two aliases with identical members are distinct types
    (`tsc` sees them structurally — the accepted-superset rule,
    invariant 5; the language narrows, as with C1 nominality). Inline
    literal unions in any other position remain rejected general
    unions (C7).
  - **Values** are member literals in a context typed by the alias
    (variables, parameters, fields, returns, array elements).
    A non-member literal is a compile error.
  - **Operations**: assignment and `===`/`!==` against member
    literals and same-alias values; template-literal interpolation
    prints the member string. Comparison or assignment with plain
    `string` (or another alias) is rejected.
    *Revised 2026-11-13 (`compiler.md` §259) and 2026-11-15 (§299):*
    an alias value converts to `string` at a place that expects
    `string`, `string | null`, or `string | undefined`, and at the
    string operand places of §299: `===` or `!==` with a string,
    concatenation, a string member, `as string`, a case label of a
    string switch, and an uncontextualized array literal containing
    a non-member string. The text is the member spelling, read from
    the static string table. Same-alias and member-literal equality
    keeps the integer comparison; an array of alias values and member
    literals only keeps the alias element type. A `string` where an
    alias is expected, another alias where an alias is expected, an
    operator between distinct aliases, and `Alias[]` where `string[]`
    is expected stay rejected. Accept: `a443`, `a458`. Reject: `r501`.
  - **Representation**: an `i32` discriminant (declaration order);
    a per-alias static string table used **only** for formatting —
    comparisons lower to integer compares, never string compares.
  - **Boundary**: Q32 aliases may not appear in mirrors or boundary
    signatures (v1); a binding layer lowers them to integer enums
    before its C facade. *Revised 2026-08-08 (R23): an alias declared
    through the prelude `CEnum` generic carries a per-member integer
    wire value and is legal in boundary signatures at parameter and
    return positions (`compiler.md` §50). The checker owns the
    conversion at the crossing; an unknown wire value traps there.
    A plain alias stays barred from boundary signatures.*
    *Revised 2026-08-09 (§52): a wire-mapped alias is also legal as
    a boundary-struct member, as a boundary array-pair element, and
    as a mirror-class constructor parameter; its discriminant is the
    wire value itself (`compiler.md` §52). A read of an alias member
    from a boundary struct validates membership and traps on an
    unknown value.*

  Contract and exit criteria: `compiler.md` §24. Accept: `a91`.
  Reject: `r87` (non-member literal), `r88` (inline literal union;
  S011 as today), `r89` (cross-alias assignment, same members —
  `tsc`-clean, proving the language is strictly narrower here).

- **Q33 (literal-constructible descriptor classes)** — *(Owner,
  2026-07-31; requested by the downstream WebGPU binding project,
  whose JS-shaped API constructs every descriptor as a dictionary
  literal: `device.createBuffer({ size: 256, usage: ... })`.)*

  - **Declaration.** `@Descriptor class` (ambient decorator beside
    `@ValueType` in the prelude) declares a **data-only reference
    class**: no constructor, no methods, no `extends`. Members are
    either **required** — spelled `name!: T`, the definite-assignment
    form stock `tsc` mandates under `strict` for initializer-less
    members (measured 2026-07-31; the `!` is imposed, not chosen) —
    or **defaulted** — `name?: T = expr` per the C7/Q33 exception.
    Member types are those a reference-class field may hold, plus
    nested `@Descriptor` classes, arrays of them, and Q32 aliases.
  - **Construction.** An object literal in a context whose expected
    type is a `@Descriptor` class constructs that class: required
    members must appear, omitted defaulted members take their
    declared default at construction, excess members are rejected
    (C1's closed-property discipline), explicit `undefined` stays
    rejected (C7). Nesting and arrays construct recursively;
    `{}` is legal when every member has a default. Contexts:
    arguments, annotated initializers, fields, array elements,
    nested members.
  - **Runtime.** Sugar only: a literal lowers to a normal
    reference-class allocation plus member stores — Context
    lifetime, `Context.free`/`collect` as usual, no new runtime
    type, no `undefined` representable.
  - **Nominality.** Unchanged (C1): constructed *values* are nominal
    — a `BufferDescriptor` value does not pass where a same-shaped
    other class is expected; the literal itself has no standalone
    type and constructs whatever its context demands. Literals
    against unmarked classes stay rejected.
  - **Boundary.** `@Descriptor` classes are in-language types, not
    mirror/boundary types (v1).

  - **`new` is rejected on descriptor classes** *(added at landing,
    2026-07-31 — the implementer's resolution, adopted: literal
    construction is the only construction, so required members can
    never be left uninitialized).*

  Contract and exit criteria: `compiler.md` §25. Accept: `a92`.
  Reject: `r90`–`r95`.

- **Q34 (async/await — host-driven continuations)** — *(Owner,
  2026-07-31; downstream request R4. Boa v0.21.1 was source-read as
  the design reference for the no-scheduler architecture — see the
  HANDOFF appendix record in `specs/tracking/q34-async.md`.)*

  - **Awaitables are exactly two forms**, and neither is a value:
    `Context.suspend()` — the primitive suspension point, ambient in
    the prelude as `suspend(): Promise<void>`, resumed at the next
    explicit step — and a **direct call of an `async function` in
    await position**. *(Revised 2026-08-27, §70: the result of an
    async call is a handle. A handle can be held, stored, passed,
    and awaited later; a handle dropped without an await is
    rejected — stock `tsc` allows the floating promise, so that
    reject entry is a strictly-narrower pin.)* `new Promise` and
    `Promise.reject` are rejected. `Promise.resolve` is admitted
    (`compiler.md` §366). `Promise.all` and
    `Promise.race` over `Promise<T>[]` are admitted (`compiler.md`
    §166, §350). `.then`,
    `.catch`, and `.finally` on a handle are admitted (§186). The lib
    `Promise<T>` type is the `tsc` view only (C8 precedent).
    *(Revised 2026-08-02, R13: a direct async **method** call in
    await position — `await recv.m(...)` on a plain, non-generic
    reference class — is the third form; `compiler.md` §37. Still
    not a value; the same immediate-await rule applies. R36,
    2026-08-23: the class can be generic, and the named function
    can be a generic instance; `compiler.md` §64.)*
  - **Structure.** *(Revised 2026-09-08 by compiler.md §94.)*
    Async calls start their bodies. Every await suspends and registers
    a continuation. Completion queues waiters in registration order.
    Held children progress independently of their holder's await order.
  - **Driving.** Only the host checkpoint drains continuations.
    It appends pre-existing parked frames after ready jobs, then drains
    FIFO work to empty. New `Context.suspend()` waits for the next
    checkpoint. Calls never pump. §94 defines counts and unbounded drains.
  - **Lifetime and teardown (R4.4).** Suspended frames are
    Context-owned like coroutine frames; releasing the Context drops
    them without running continuations, and **no cleanup construct
    is guaranteed to run** — decided now, revisited only with
    evidence. Hot reload treats a suspended async frame as §8.2
    treats a suspended coroutine: stale, trapping on resume.
  - **Failure (R4.5, C6 stands).** `await` delivers the completed
    value as-is; fallibility lives in the value domain (`T | null`
    or result records — the API layer's policy). A trap during a
    step trap-stops the entry per C6; a trapped Context refuses
    further stepping until the host clears or releases it.
  - **Exports (Q12 kept).** `export async function f(): Promise<void>`
    lowers to the same zero-argument void C symbol; invocation runs
    to the first suspension, completion is observable as the pending
    count reaching zero.

  Contract: `compiler.md` §26. Accept: `a93` (nested chain), `a94`
  (two interleaved roots), `a95` (foreign-poll await — absorbs the
  earlier Q1 corpus request). Reject: `r96` (`new Promise`), `r97`
  (`then(null, r)`, a form that stays rejected; §186), `r98` (`Promise.reject`), `r99` (`await` outside
  `async`), `r100` (a handle dropped without an await; `tsc`-clean;
  rewritten by §70 from the floating-call form). §70 adds accept
  `a154`–`a155` (a held handle, a handle array) and reject `r157`.

- **Q35 (Workers — standard-library threads)** — *(Owner,
  2026-08-02. Two rulings recorded the same day: the "stdlib grows
  in computation only" line is a revisable convention, not a
  principle; and Workers land as standard library, not as a host
  pattern. CLAUDE.md's platform-capability list drops "threads"
  with a dated note.)*
  *(Revised 2026-09-03, `compiler.md` §84: `string` fields are
  transferable by copy. Accept adds `a182`; reject adds `r182`,
  `r183`; retired:r108.)*
  *(Revised 2026-11-22, `compiler.md` §349: the spawning side has
  `receive(): Promise<Out | null>`. It is a pull, delivered at a
  scheduler step; `onmessage` push delivery stays not carried. Accept
  adds `a502` to `a506`; trap adds `t119`; reject adds `r559`,
  `r560`.)*

  - **Model.** A worker is a runtime-owned OS thread running a
    dedicated Context of the same program image; module state is
    per-Context in both tiers (`compiler.md` §38, landed first as
    the isolation prerequisite). Messages are byte copies of
    transferable reference-class payloads, materialized as fresh
    receiver-Context instances; nothing is shared, nothing blocks
    on the spawning side, and the blocking receive exists only on
    the worker's own thread. Surface: `stdlib.md` §16; runtime
    layer: `compiler.md` §39; checker/lowering: §40.
  - **Not carried from TS Workers**, each a consequence of a
    standing invariant, not a gap: `new Worker(url)` dynamic
    loading (AOT — the entry is a named module function),
    `onmessage` push delivery (§14.6 — each worker pumps its own
    Context; receive is `wait`/`poll`), `SharedArrayBuffer`-style
    shared mutable state (copy-only messaging is the contracted
    surface; the C ABI physically permits sharing and
    synchronization is then the host's responsibility — scripts
    are trusted), and structured clone of arbitrary graphs
    (transferable fields only, stdlib §16.2).
  - **Failure.** A worker trap surfaces at the parent's `join` as
    trap kind 22 — loud at the join point, never silent (C6
    precedent).

  Contract: `compiler.md` §38–§40, `stdlib.md` §16. Accept:
  `a112`–`a113`, example `e11`. Reject: `r106`–`r110`.

## 3. Open items carried forward

- Value-class fields of reference/string/nullable types (C2): undecided
  until a corpus program needs them; the field-type whitelist stands.
- Generic constraints/variance beyond monomorphized `a12` shapes: revisit
  with corpus evidence.
- *(Retired: §143 closes the generic-body gap of §135.3; the matrix of
  §143 rule 4 has no failing cell.)*

## 4. Prelude and gate

- `prelude/lang.d.ts` — ambient declarations for §1/§2: sized-numeric
  aliases, `print`, `Context.collect`, `Context.free`, `ValueType` decorator
  (typed against TS 5 standard `ClassDecoratorContext`), `FixedArray`.
- `tsconfig.json` (repo root) — `strict`, `noEmit`, ES2022 target/lib,
  `types: []`; includes `prelude/**/*.d.ts` and `corpus/accept/**/*.ts`
  only. The reject corpus is excluded (corpus.md §2).
- Gate: `tsc -p tsconfig.json` — zero errors, standing.
