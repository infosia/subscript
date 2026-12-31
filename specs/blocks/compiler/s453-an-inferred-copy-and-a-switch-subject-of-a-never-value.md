<!-- §453 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 453. An inferred copy and a `switch` subject of a `never` value

*(Added 2026-12-31.)* Origin: backlog item 113; §452.3 item 1;
`specs/tracking/m113-uses-of-a-never-value.md`.

Problem, measured at `51949389` with the release CLI and `tsc`.
The prelude is `function use(s: string): string { return s; }`
and `W`: `let a: string | null = null;
ns.forEach((v: string): void => { a = v; });`. Each row is in
`if (a !== null) { … }`, where `tsc` types `a` as `never`
(§378 rule 8).

| Statements | Here | `tsc` |
|---|---|---|
| `const s = a; print(use(s));` | S011 | accepts |
| `const v = a ?? "d"; print(v);` | S011 | accepts |
| `switch (a) { case "f": print("F"); break; default: print("d"); }` | S011 | accepts |
| `const s = a; print(`${s.length}`);` | S011 at the copy | TS2339 at the member |
| `print(use(a));` | accepts | accepts |

A nullable `string` that a callback writes is passed on whole:
`tsc` accepts the copy and the `switch`. §395 rule 2 rejects
them because the checker has no type `never` for the binding.
A binding does not need that type: a place with the two facts
of §378 rule 8 is how the checker states `never`.

### 453.1 Rules

1. **An inferred `const` whose initializer is a `never` value
   (§402 rule 1) is a place with the facts of §378 rule 8.**
   Its type is the type that the initializer has at a declared
   type. The read in the initializer is not S011.
2. **A read of that binding is a `never` value.** Each rule
   for such a read holds: §395 rules 1 and 2, §402, §452 rules
   3a and 3b, and this section. A member read, a call, and an
   element read are S011, in a lambda that captures the
   binding too. A second copy `const t = s;` follows rule 1.
3. **An inferred `let` stays S011.** `tsc` gives it the type
   `never`, and a later store is TS2322.
4. **A `switch` subject that is a `never` value is an equality
   operand of §395 rule 1.** The case bodies keep the state of
   the place.
5. **No other verdict changes.** A binding whose initializer
   is not a `never` value has the verdict of the pin. An
   annotated binding has the verdict of the pin (§395 rule 1).

### 453.2 Acceptance

- An accept entry, `js-comparable: yes`, S011 at the pin: a
  copy of a local, of `this.f`, and of a global, both
  spellings; the origins `a ?? d`, `id(a)`, and `c ? a : a`; a
  copy that passes to a parameter, a template span, a return,
  a store to a field, a second copy, a lambda that returns it,
  and a string `+`; a `switch` with literal cases and a
  `default`. The golden is checked by hand and against `node`.
- Reject entries with their measured `tsc` header. The first
  diagnostic of each is at the member read; at the pin it is
  at the copy or at the subject: a member read of a copy, a
  method call of a copy, a member read of a second copy, a
  member read in a lambda that captures the copy, a member
  read in a case body. One entry for the `let` copy; its
  header states that `tsc` accepts the copy and rejects the
  store.
- Unit tests, each row with a stated verdict and a control of
  the same shape: rules 1 to 5; a copy in a nested block, in a
  loop body, and at the top level of a module block; a class
  place and an array place; a copy read after the branch ends
  (the binding is out of scope); a `using` binding and a `for`
  declaration (state the verdict that the pin has; no change
  is required).
- A matrix as programs with `tsc`: none accepted that `tsc`
  rejects. `check` and `run` of `corpus/` and `examples/`
  against the pin: the new entries only.
- The S011 text of a use that `tsc` accepts does not name the
  inferred copy as rejected. Each diagnostic text that names a
  correction gives a form that checks.
- Each other accept entry keeps its golden.
  `tools/gate.sh full` passes.

### 453.3 Open

1. `const s = a; if (s !== null) { … }` is S100: the copy has
   a type with no absence. `tsc` accepts. Contrived.
2. Uses that stay S011 where `tsc` accepts
   (`specs/tracking/m113-uses-of-a-never-value.md`): a truth
   test, an element of an array literal, an element read, a
   destructuring, a spread, a `?:` with a `null` arm, a
   generic call whose result type is not its type parameter.
   The truth test needs the extent of the tested operand; the
   array literal needs one check of each element.
