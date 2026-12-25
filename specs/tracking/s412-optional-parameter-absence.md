# §412: an optional parameter passes its absence on

Contract: `specs/blocks/compiler/s412-an-optional-parameter-passes-its-absence-on.md`,
pin `f00feeb7`.

## Form

- `compiler/src/check/optional_parameter.rs` holds rules 1 to 5.
- Rules 1 and 2: the argument loop of `check_args_with_arguments`
  gives each passed argument an explicit presence, or none.
  `presence_arguments` writes the explicit presence, or `true`. The
  presence of an argument is computed one time, where the argument
  is checked; the inference path returns it with the checked
  argument.
- A checker field permits the read of one identifier, the argument
  of rule 1. The identifier check takes it.
- Rule 3: `x ?? d` is a HIR conditional. The test is a read of the
  presence parameter, and `d` is in the absent arm. If `d` is
  rejected, the result has the error type.
- Rule 4: `x ??= d` is a conditional with a plain assignment in the
  absent arm. The store sets the presence parameter and gives the
  fact.
- Rule 5: the implements check of `compiler/src/check/interface.rs`
  accepts the parameters of the interface member followed by
  optional parameters. The constraint call fills each of them with a
  zero and `false`.
- Four sites: `DefaultOptionalArgument` and `AbsentOptionalFallback`
  (`tsc` accepts; each has an alternative), and
  `RequiredUndefinedArgument` and `RequiredOptionalArgument` (`tsc`
  rejects). The last two are raised only for a declared callee with
  a parameter type that names no type parameter. Each other required
  position keeps the site of the pin.
- `codegen/` and `runtime/` have no source change.

## Red

`check` of `a557` with a debug CLI of the pin: 14 S100 and 1 S012.

- 13 S100: a read needs the presence fact (`a`, `b`, `mode`, `span`,
  and nine of `x`).
- 1 S100: class `C` implements `m` of interface `I` with type
  `(u64) => string`; the interface requires `() => string`.
- 1 S012: `undefined` at `forward(undefined, 2)`.

## Measured

| Item | Result |
|---|---|
| `a557` | dev, ship, interpreter, and `node` equal the golden |
| `r641`, `r656` | `tsc` TS2345; S012 and S100 |
| `r657`, `r658` | `tsc` accepts; S100; each alternative checks and `tsc` accepts it |
| `check` of 1,392 `.ts` files under `corpus/` and `examples/` against the pin | 10 differ: `a557`, `r641`, `r656`–`r658`, and five files with the S012 text (`r13`, `r117`, `r429`, `r434`, `r640`) |
| `cargo test -p subscript-compiler` | zero failures; 819 lib tests |
| The tests of `optional_parameter_tests.rs` | 124 checker calls |
| The LIR text snapshot | the block of `a557` arrives; no other line moves |
| `tools/gate.sh full` | `debug 4636/0/10 release 4613/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0` |

Programs of the Phase Review, after the corrections:

| Program | Result |
|---|---|
| `log("size", size, size ??= 64)`, inferred type argument, no argument | `size: none -> 64` (was `size: 0 -> 64`) |
| `x ?? y ?? 1`, two optional parameters | one S100, at `y` (was two) |
| `show(x)` and `show(undefined)` for `show<T>(v: T)` | the block "TypeScript accepts" (the round before printed none) |
