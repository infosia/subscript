<!-- §406 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 406. An optional parameter of a value type is absent or a value

*(Added 2026-12-05.)* Origin: a downstream request of 2026-12-05, with
probes run at `b714788d`.

Problem, measured at `b714788d` with the debug CLI.

1. **A function cannot tell an omitted argument of a value type from a
   passed one.** `w(data: u8[], dataOffset?: u64, size?: u64)` is S012
   at each `?`. `w(data: u8[], size: u64 | null = null)` is S011. `tsc`
   accepts each form.
2. **The form that stays is a default with a reserved value**, such as
   `size: u64 = <largest u64>`. A call that passes the reserved value
   gets the meaning of an omitted argument. The downstream API has this
   form for `writeBuffer(buffer, bufferOffset, data, dataOffset?, size?)`,
   where a `size` of 0 is a valid write. Four more members of the same
   API have an optional numeric argument.
3. **The S012 message names a form that S011 rejects.** The message is
   "use a default value or `T | null`", and `u64 | null` is S011 (§103).
4. **In `node`, `null` is not an omitted argument.** With
   `function f(a, s = 5) { return s }`, `f(1, null)` gives `null`, and
   `f(1, undefined)` and `f(1)` give `5`. With
   `function g(a, s) { return s === undefined }`, `g(1)` gives `true`
   and `g(1, 0)` gives `false`.
5. **`tsc` on the forms of the rules** (measured, with the prelude):
   it accepts a presence test `size === undefined`, a read after the
   test, `size = 4`, a call that passes `undefined`, a call that passes
   an optional parameter with no test, `size === null`, and
   `` `${size}` `` with no test. It rejects `const s: u64 = size` with
   no test (TS2322), a required parameter after an optional one
   (TS1016), and `?` with an initializer (TS1015).

The absence of a value type has the `?` spelling and the `undefined`
test in one place today, the member of §43. A type `u64 | null` has no
such limit: a local, a field, and a result can name it, and a field of
that type has no C layout that is decided (invariant 1). So the form of
this section is the optional parameter.

### 406.1 Rules

1. **`name?: T` with no initializer declares an optional parameter.**
   `T` is a value type: an integer, a float, `boolean`, an enum, a
   string-literal alias (§24), or a `@ValueType` class. *(Amended by
   §415: `T` is each type that is not nullable and names no type
   parameter.)* The declaration
   is a function declaration, an instance method, a static method, or a
   constructor. The function can be async, a generator, or an instance
   of a generic function, where `T` names no type parameter.
2. **A call can omit the argument.** An optional parameter counts as a
   parameter with a default in the argument count of a call. An omitted
   optional parameter is absent. An argument at its position is a value
   of type `T`, and the parameter is then present. *(Amended by §412:
   an `undefined` argument at an optional parameter position is an
   absence, and an optional parameter with no fact passes its absence
   on.)*
3. **The presence test is a comparison with `undefined`.**
   `name === undefined`, `name !== undefined`, and the `==` and `!=`
   forms (§144) are legal on an optional parameter, in the body of the
   function that declares it and in the default of a later parameter.
   The `undefined` token can be the left operand.
4. **A read needs the presence fact.** `name !== undefined` gives the
   fact on its true arm, and `name === undefined` gives it on its false
   arm. An assignment of a value of type `T` to the parameter gives the
   fact. With the fact, the parameter reads as `T`. The fact follows
   the rules of the non-null fact of a local (§124, §159, §162, §227,
   §315, §372, §376, §377). A read with no fact is rejected, with a
   diagnostic that names the test. A compound assignment and an
   increment are reads. *(Amended by §412: an argument at an optional
   parameter position, `x ?? d`, and `x ??= d` are not such reads.)*
5. **The type of the parameter is `T` in each tier.** The checker does
   not make a type `T | undefined`. An assignment of `undefined` and a
   comparison with `null` stay rejected.
6. **The cost is one boolean for each optional parameter of a call.**
   The HIR carries the presence as a parameter of type `boolean` that
   the source cannot name. A call passes `true` with a passed argument
   and `false` with an omitted one. An absent parameter runs no code of
   the program and allocates nothing. If a call omits a parameter with
   a default before the optional parameter, the default lowering of
   §256 fills the pair: one call of a default function for each of the
   two HIR parameters. The LIR, the two tiers, and the
   interpreter read no fact about an optional parameter. If a tier
   needs one, the round reports it and stops.
7. **An optional parameter follows each required parameter**, as `tsc`
   requires (TS1016). A parameter with a default can be before or after
   it. The defaults and the evaluation order of §57.1 and §256 do not
   change.
8. **These places keep a rejection, each with a diagnostic that names
   the place:**
   - a `T` that is a reference type, a `string`, an array, a function
     type, or a type parameter. The message gives the form
     `name: T | null = null` where that form is accepted;
     *(Amended by §415: the rejected types are `T | null` and a type
     that names a type parameter.)*
   - a parameter of a lambda, of a function type (§155 rule 5), of an
     interface method, and of a mirror declaration;
   - a parameter property (§198), and the `get` and `set` of an index
     signature;
   - a function that the host calls (§129) and a Worker entry: the C
     ABI has no omitted argument (invariant 4);
   - a function or a static method with an optional parameter, read as
     a value. A lambda that calls it is the accepted form;
   - a presence test in a lambda in the body. A lambda reads the
     parameter where the fact holds in it (§372).
9. **A class method with an optional parameter implements an interface
   member that declares the parameter** (§208). A call through the
   constraint passes the argument. *(Amended by §412: the method can
   have optional parameters after the parameters of the member.)*
10. **The messages agree with the accepted forms.** The S012 message of
    an optional parameter does not name `T | null` for a value type.
    The S011 block of a value type with `null` gives the optional
    parameter as a form for an argument that a call can omit. The
    message of a comparison with `undefined` names the optional
    parameter.

### 406.2 What does not change

- `T | null` for a value type stays S011 in each position.
- `T | undefined` stays a result type only (§195).
- The descriptor member of §43 keeps its rules.
- A program with no optional parameter has the HIR, the LIR, and the
  output of the pin.

### 406.3 Acceptance

Red first, at the pin, for each item that states it.

1. An accept entry `a549`. It has a function, an instance method, a
   static method, a constructor, and an async function, each with an
   optional parameter. The types are `u64`, `f64`, `boolean`, an enum,
   and a `@ValueType` class. One function has two optional parameters
   after a parameter with a default, and the calls pass zero, one, and
   two of them. One call passes `0` and prints that the parameter is
   present. One body assigns the parameter and then reads it. One class
   implements an interface member (rule 9). The output is equal in the
   three tiers and under `node`; `tsc` accepts the entry; the header is
   `js-comparable: yes`. Red at the pin: S012.
2. Reject entries, each with its measured `tsc` header: a read with no
   fact; a `T` that is a class; an `undefined` argument; a function
   with an optional parameter read as a value; a host-called function
   with an optional parameter; a presence test in a lambda; a
   comparison of the parameter with `null`.
3. Unit tests of rule 4: the fact on each arm of the two tests, after
   an assignment, at a join of two arms, at a loop head, and in a
   lambda that reads the parameter. A control with the test removed is
   rejected.
4. A unit test of rule 6 on the HIR: a call with the argument passes
   `true`, and a call without it passes `false`. A test on a program
   with a default and no optional parameter: its LIR has no presence
   parameter. The LIR text snapshot keeps each block of the pin.
5. A test of each place of rule 8 that has no reject entry.
6. The totals of §154 and §311 pass: each changed site has its `tsc`
   class, its witness, and its example, and each example of an
   accepted form checks.
7. `check` of each `.ts` file of the corpus and the examples gives the
   output of the pin binary, except the witnesses of the changed sites.
8. `tools/gate.sh full` passes. `a549` has an async function, so the
   LIR text snapshot grows by its block. No other golden moves.
9. The cost: the count of the instructions of a call does not change
   for a function with no optional parameter (item 4). Each new test
   states its cost.

### 406.4 Sections this one amends

- `collisions.md` C7: an optional parameter of a value type is in the
  surface.
- §43.1: the presence test of a member is no longer the single place
  of the `undefined` test with a value type.

### 406.5 Open

1. Closed by §412. A call cannot pass an absence on: `g(size)` with
   no fact, and an `undefined` argument, are rejected. `tsc` accepts
   each.
2. An optional parameter of a lambda and of a function type stays
   rejected. *(§415 accepts a reference type.)*
3. Closed by §412. `x ?? d` and `x ??= d` on an optional parameter with no fact are
   rejected with the read diagnostic. `tsc` accepts each. The accepted
   form is `x !== undefined ? x : d`.
4. Closed by §412. A class method `m(a?: u64)` does not implement an interface member
   `m()` with fewer parameters (S100, a type mismatch). `tsc` accepts
   it. The message does not show the `?`.
5. A message for an optional field (`x?: i32` in a class) names
   `T | null` for a value type, which S011 rejects.

### 406.6 Phase Review

Form.

- `compiler/src/check/optional_parameter.rs` holds the rules. Each
  optional parameter `x` has a second HIR parameter `[[present#x]]` of
  type `boolean` directly after it. The value parameter has the default
  `Zero` of `T`, and the presence parameter has the default `false`.
- A call gives `true` after each passed argument. It gives a zero and
  `false` for each omitted optional parameter that directly follows the
  last passed argument. The default lowering of §256 fills each later
  parameter.
- The presence test lowers to a read of `[[present#x]]`. A store to the
  parameter also stores `true` to it. The fact has the path key of the
  parameter, and each read without it is the site
  `OptionalParameterRead`.
- Each place of rule 8 has a site of its own, with the class
  `Diverges(OptionalParameter)` and an example block. `codegen/src/` has
  no change.

Measured.

| Item | Result |
|---|---|
| `a549` at a build of the pin | S012 at the first optional parameter; 25 errors |
| `a549` | equal in the three tiers and under `node`; `tsc` accepts it |
| `writeBuffer(bufferOffset, data, dataOffset?, size?)` as a method, with 0, 1, and 2 optional arguments and with `size` 0 | `1000 103 100 1632` on the dev tier and the ship tier |
| `r639`–`r645` | each `tsc: accepts`, measured; S100 for the read, S012 for the others |
| `check` of 1,371 `.ts` files under `corpus/` and `examples/` against the pin | 11 differ: `a549`, `r639`–`r645`, and the example blocks of `r349`, `r427`, `r459` |
| The LIR text snapshot | grows by the `a549` block (660 lines); no other block moves |
| The LIR control test | 0.03 s |
| The tests of `optional_parameter_tests.rs` | 87 checker calls |

Rounds. Three starts on codex ended in less than eight minutes with no
blocker: two with no change, one at a compile error of its own edit.
The rounds then ran on an Opus subagent: the accepted form, the
rejections and the tables, and the fixes of the review.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 6
MINOR. Each is realistic.

- MAJOR, fixed. The S012 message of an optional parameter of a
  function type gave `x: ((u64, string) => void) | null = null`, and
  `tsc` rejects that form (TS7051). The message now prints the source
  text of the annotation. A test writes the form of each message in a
  program and checks it.
- MINOR, fixed: the second diagnostic of `x ??= d`; the cost lines of
  the tests.
- MINOR, fixed in the contract: rule 3 names the default of a later
  parameter; §406.3 item 4 names the test that exists; §406.4 named
  §103, which holds no such message.
- MINOR, open: items 3 and 4 of §406.5.
- The review found no read of an absent parameter that the checker
  accepts. It did not run the interpreter, a hot reload with a changed
  signature, or a method of a mirror class.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 8a081da332934352f97c2e5d16e9aba4724916f9 dirty:55 debug 4582/0/10 release 4559/0/10 skips 2/0 clippy 5/10/13 goldens-moved 1 exit 0
```

The moved golden is the LIR text snapshot. `tools/hygiene.sh`: exit 0.
