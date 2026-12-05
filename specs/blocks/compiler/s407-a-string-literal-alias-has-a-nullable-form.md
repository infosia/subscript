<!-- §407 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 407. A string-literal alias has a nullable form

*(Added 2026-12-06.)* Origin: a downstream request of 2026-12-06, with
probes run at `525f516d`.

Problem, measured at `525f516d` with the debug CLI.

1. **`A | null` is S011 for a string-literal alias `A`.** With
   `type Depth = "depth24plus" | "depth32float";`, a field
   `readonly depth: Depth | null` gives "unions are limited to
   `Ref | null`; `Depth | null` is not a reference type union". A
   parameter gives the same text. §218 rule 10 keeps this rejection.
2. **No other form holds the absence.** The members of an alias of
   another module are fixed, so a member that means "none" is not
   possible. A `string | null` field loses the type, and no conversion
   from `string` to an alias exists. The form that stays is a `boolean`
   beside a member that has no meaning. The downstream type is the
   texture format of a render pass, which can have no depth attachment.
3. **`tsc` 5.9.2 on the forms of the rules** (measured). It accepts a
   field, a parameter, a local, and a result of type `Depth | null`,
   `d === null`, `d == null`, `d === e` with two nullable operands,
   `d === "depth24plus"`, `d ?? "depth32float"`, `d ??= "depth32float"`,
   `` `${d}` `` with no test, `(Depth | null)[]`, a type argument
   inferred as `Depth | null`, and a `switch` on the value. It rejects a
   `Depth | null` argument for a `Depth` parameter (TS2345) and
   `const g: Depth = d` (TS2322) with no test. It accepts `d === null`
   for `d: Depth`.
4. **`node` 24.22.1** prints `null` for `` `${d}` `` with a null `d`,
   and gives `true` for `null === null`.

An alias value is an `i32` discriminant (§24), and each alias has a
reserved discriminant outside its member set (§43, §52.1). So the null
of an alias needs no new storage, and the layout of a field stays the
C layout of an `i32` (invariant 1). An integer has no such value, so
`u64 | null` stays rejected (§406).

### 407.1 Rules

1. **The form.** `A | null` is legal for a string-literal alias `A`
   (§24), plain or wire-mapped (§52). The positions are: a field and a
   static field of a class, a parameter property, a module variable, a
   local, a parameter of a function declaration, a method, a
   constructor, a lambda, and a function type, and the declared result
   of each of these except a constructor. A getter result and a setter
   parameter are a result and a parameter. A type `T | null` of a
   generic declaration is such a position when `T` is `A`. A `null`
   under `as A | null` is a null value of the alias. An inline
   union of literals with `null` stays rejected (§24.1).
2. **The null value.** `null` converts to `A | null`, and a value of
   `A` or a member literal converts to `A | null`. A value of
   `A | null` does not convert to `A`, to `string`, or to another
   alias.
3. **The null test.** `x === null`, `x !== null`, `x == null`, and
   `x != null` are null tests, with `null` on either side. A test, a
   non-null initializer, and a non-null assignment narrow the place to
   `A`, by the rules of a class type `C | null` (§159, §162, and the
   sections on the null fact). `x === null` for `x: A` stays rejected.
4. **Equality.** `===`, `!==`, `==`, and `!=` are legal between
   `A | null` and one of `A | null`, `A`, and a member literal of `A`.
   A null value equals a null value only. A comparison with `string`
   or with another alias stays rejected (§24.1).
5. **`??` and `??=`.** `x ?? d` is legal for `x: A | null` and a `d`
   that converts to `A | null`. If `d` has the type `A` or is a member
   literal of `A`, the result has the type `A`. If `d` has the type
   `A | null` or is `null`, the result has the type `A | null`.
   `x ??= d` is legal for the same `d`, and narrows `x` if the result
   type is `A`.
6. **Places that need a test first.** A template operand, a string
   operand (§299), a conversion to `string` (§259), `x as string`,
   `print`, and a `switch` discriminant reject `A | null`. The
   diagnostic states the fix: a null test first gives an `A`. `tsc`
   accepts a template operand, `+`, `+=`, `x as string`, and a
   `switch`, so each of these has a "TypeScript accepts" block. `tsc`
   rejects `print(x)` (TS2345) and `const s: string = x` (TS2322).
7. **Nested positions stay rejected.** `A | null` is not legal as an
   array element, as a type argument (explicit or inferred), as a
   `Map` key or value, as a `Set` element, as a `FixedArray` element,
   as the result of an async function or a generator, or in a tuple
   form. The diagnostic is S011 at the declaration or at the
   expression that makes the type, and it names the position. One
   declaration gives one diagnostic: a later read of the binding gives
   none. A `Map` key and a `Set` element keep the S014 of a key kind,
   and a tuple keeps its S100. The accumulator of `reduce` and
   `reduceRight` is a parameter and a result of the callback, so
   `A | null` is legal there, with a type argument that is explicit or
   inferred.
8. **Boundary positions stay rejected.** A mirror declaration, a
   foreign parameter, a foreign result, a callback signature, a host
   entry, a Worker entry, a Worker message field, a field of a
   `@Descriptor` class, and a field of a `@ValueType` class cannot
   have `A | null`. A value class has the layout of its C struct, and
   a C reader of the field does not know the reserved discriminant. `JSON.stringify` and
   `JSON.parse<D>` reject a class with such a field. The diagnostic
   names the declaration. A plain alias in a mirror signature keeps
   its present text (§24.1). An optional parameter `x?: A | null` and an
   absence-capable member `m?: A | null` stay rejected.
9. **Representation.** The null of `A | null` is the reserved
   discriminant of `A`
   (`StringAliasDef::absence_discriminant`). A null test and an
   equality are one integer comparison. The cost is zero bytes and
   zero allocations beyond a value of `A`.
10. **No tier reads the nullable type.** Each tier maps `Nullable` to
    a pointer today (`cemit` `ctype`, `layout.rs` `Repr`, the
    interpreter default value). So the LIR has no type that holds
    `Nullable` of a string-literal alias, at any depth: the type is
    the alias, a null constant is the reserved discriminant, and a
    null test is an integer comparison. The LIR verifier rejects a
    module that holds such a type. **A `null` reaches an alias place
    only as the reserved discriminant.** The mapping does not find a
    `null` by a list of parent forms alone: after the mapping, one
    total check of the HIR rejects each value of the type `null` that
    is converted to, stored in, passed to, or returned as an alias
    type, with an internal diagnostic at the build. The string table of an alias never
    reads the reserved discriminant, because rule 6 rejects each
    formatted read with no test.
11. **Messages.** The S011 text and its "why" name a string-literal
    alias among the types that have a nullable form. The S011 of a
    nested position (rule 7) names the position. The language
    reference states this section in place of the last sentence of
    the §218 text.

### 407.2 What does not change

- `T | null` for an integer, a float, `boolean`, an enum, and a
  `@ValueType` class stays S011.
- A value of `A` has no null test and no reserved discriminant in a
  read.
- §43 and §406: the `?` forms keep the `undefined` test.
- `codegen/src/cemit/`, `codegen/src/jit/`, and
  `codegen/src/interpreter/` have no change.

### 407.3 Acceptance

1. Red first, at the pin `525f516d`: the accept entry is S011.
2. Accept entry `a550-a-nullable-string-literal-alias`,
   `js-comparable`. It has: a parameter property, a field with a
   `null` initializer, a static field, a module variable, a local, a
   parameter and a result of a function, a method, and a lambda; the
   four null tests with `null` on each side; narrowing by `if`, by an
   early `return`, by `?:`, and by an assignment; equality of two
   nullable values in the four pairs of null and member, and against a
   member literal; `??` and `??=`; a narrowed value in a template and
   as an argument for an `A` parameter; a wire-mapped alias if the
   corpus has the form with no host. Its output is equal in the dev
   tier, the ship tier, the interpreter, and `node`.
3. Reject entries, each with a measured `tsc:` header:
   `r646` an `A | null` argument for an `A` parameter (`tsc` rejects);
   `r647` a template operand with no test (rule 6);
   `r648` an array element `(A | null)[]` (rule 7);
   `r649` a type argument inferred as `A | null` (rule 7);
   `r650` an inline `"a" | "b" | null` (rule 1);
   `r651` a mirror or foreign position (rule 8).
4. Unit tests of the checker, one for each rule 1 to 8 and each form
   of rule 6, 7, and 8. One test shows that the suggested form of each
   new diagnostic checks.
5. A LIR test builds a module with a `Nullable` of a string-literal
   alias in a local, in a field, and in a nested type, and the
   verifier rejects each (rule 10). A LIR test shows that a null test
   of the accept form is an integer comparison with the reserved
   discriminant, for a plain alias and for a wire-mapped alias.
6. The downstream forms run on the dev tier and the ship tier: the
   reproducer of the request prints `none`, and its `depthKey` gives
   `none` and `depth24plus`.
7. `tools/gate.sh full` passes. The LIR text snapshot moves only if
   the accept entry has an async function or a generator; it has
   neither.

### 407.4 Sections this one amends

- §218 rule 10 and the language reference text of §218.
- §24.1: the nullable form of a named alias.
- `collisions.md` C7: the list of `Ref | null` forms.

### 407.5 Open

1. The nested positions of rule 7.
2. The boundary positions of rule 8, a field of a `@ValueType` class,
   and JSON.
3. A `switch` on `A | null` with a `case null`.
4. `Enum | null`. An enum has declared values, so a reserved value is
   not free by construction.
