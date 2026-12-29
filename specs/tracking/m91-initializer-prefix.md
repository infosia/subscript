# M91: a stored operand in an initializer

Measurement round of 2026-12-29 at `2e687af6` (arm64). The
prototype landed nothing. Origin: backlog item 91; the review
of §438.

The rule that the prototype contradicts: `compiler.md` §82.1
rule 3 and §438.2. An initializer rejects an operand that the
checker stores before the owning statement.

## A. The problem at HEAD

`tsc` accepts each program and `node` runs it. `gns()` gives a
`string | null`.

| Program | subscript |
|---|---|
| `const G: string = gns() ?? "d";` at the top level | S100 |
| `let G: string = arr[0] ?? "o";` at the top level | S100 |
| `const G: string \| null = k?.q() ?? null;` | S100 |
| `class C { v: string = gns() ?? "d"; }`; a static field too | S100 |
| `function f(v: string = gns() ?? "d")`; a method, a constructor, a lambda | S100 |
| `switch (s) { case gns() ?? "d": … }` | S100 |
| `const n: i32 = gx().push(1, 2);`, `const r: boolean = (gb().b \|\|= true);` | S100 |
| The same expressions in a local declaration, a `for` initializer, a `return`, an argument | run |

## B. Where each initializer runs

The two native tiers and the interpreter share the lowering of
HIR to LIR.

| Kind | HIR record | Position in LIR | A statement list there |
|---|---|---|---|
| Module `const` and `let`, static field | `Global.init` | the module initializer | no |
| Instance field, descriptor member | `Field.init` | the construction that `lower_new` makes at the caller | no |
| Parameter default (function, method, constructor, lambda, async, generator) | `Param.default` | one default function for each parameter, called where the argument is absent | no |
| Case label | `SwitchCase.test` | the compare chain, at the label | no |

Eight sites set the owner (`check/initializer.rs` three,
`check/bodies.rs` two, `check/top_level_flow.rs` two,
`check/stmt.rs` one).

## C. The prototype

One HIR expression kind, `Prefix { statements, value }`. An
owner of the kind `Initializer` or `SwitchCase` wraps its
result in the expression where it rejected the prefix. The
lowering runs the statements and then the value. No LIR
instruction and no runtime function is new.

The other form (each of four owner records carries a prefix)
was not built. Read from the code: it needs a placement in
four lowerings and the same scope work in each analysis.

Size: 24 files, 73 lines added and 42 deleted; 29 match arms
over the expression kind and one free-variable collector.

## D. Results

132 programs: 11 expressions (`gns() ?? "d"`, `gk()?.s ?? "d"`,
`k?.q() ?? null`, `arr[0] ?? "o"`, `m.get("a") ?? "d"`,
`getOr`, `push` with two arguments, `||=`, `??=`, a nested
form, a place receiver) and a call of a function, in 11 kinds
of initializer.

| Build | Run | Rejected | Internal error |
|---|---:|---:|---:|
| HEAD | 33 | 103 | 0 |
| Prototype, each of the dev tier, the ship tier, the interpreter | 130 | 2 | 2 |

- Each program that runs has the output of `node` in the
  three tiers. The 12 descriptor programs run and differ from
  `node` by the decided descriptor rule.
- The two rejections are case labels that another rule
  rejects. The two internal errors are `m.get("a") ?? "d"` in
  a lambda default: the LIR verifier refuses a result type
  `Nullable(Str, Undefined)` where the signature has
  `Nullable(Str)`.
- A stored operand runs one time for each evaluation, in
  source order. A default runs at each call that omits the
  argument and not at the others. A generator default runs at
  the call. A case label runs when the chain reaches it. A
  default reads an earlier parameter; a field reads an earlier
  field.
- A read of a later module binding through a function, and of
  a later field through `this`, keep their rejections.
- `corpus/` and `examples/`, 1,506 files: the verdict and the
  output change for `r708` to `r713` only (each runs). The
  emitted C of 515 accept files is equal.
- The check of the 1,506 files: 5.80 s at HEAD and 5.84 s with
  the prototype (median of three, with the start of the CLI).
- Twelve tests of the compiler crate fail; each pins the
  rejection.

## E. Not measured

- The scope of the prefix locals in each analysis that walks
  HIR. One was found: the free-variable collector of a default
  read a prefix local as a capture.
- A prefix with statements other than the ones the checker
  makes today.
- Hot reload of a module with a prefix in an initializer. Read
  from the code: the prefix locals end in the initializer
  function, and no state layout changes.
- An async function, a static method, and a generic instance as
  kinds of their own.

No initializer kind was found where the placement is unsound
or where it adds an evaluation that the source does not show.
