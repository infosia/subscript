# §413: a local has the C type that its address points to

Contract: `specs/blocks/compiler/s413-a-local-has-the-c-type-that-its-address-points-to.md`,
pin `07b01165`.

## Form

- `EmissionIndex` (`codegen/src/cemit.rs`) holds the set of the
  addressed locals of a function.
- `local_storage_ctype` (`codegen/src/cemit/emitter.rs`) gives an
  addressed local the C type of its type. The declarations of a
  function and of a frame call it.
- `convert_local` (`codegen/src/cemit/body.rs`) converts a load to
  the value type and a store to the storage type. `LoadLocal`,
  `StoreLocal`, and the folded `LoadAddress` and `StoreAddress` call
  it.
- `verify_local_address` compares the storage type with the pointee
  type of the instruction result at each address of a local.
- `promoted_local_values` (`codegen/src/cemit/analysis.rs`) does not
  promote an addressed `boolean` local.

## Red

`a558`, built for the ship tier with a debug CLI of the pin, against
the dev tier:

| Form | dev | ship at the pin |
|---|---|---|
| `b3(false)` | `dirty 1` | `clean` |
| `b3(true)`, the parameter, the toggle, `forEach` | equal | equal |
| an optional parameter, then `x ?? 6` | `5 5` | `6 5` |
| an optional parameter, then `x ??= 6` | `5 5` | `6 5` |
| an optional parameter, then the presence test | `5 5` | `0 5` |

## Frames and globals

- An async frame and a generator frame had `int32_t l0;` for a
  `boolean` local with an address of type `bool*`. The frame
  declaration now calls `local_storage_ctype`: the emitted C has
  `frame->l0 = (bool)(0);`, `v0 = &frame->l0;`, and a load
  `(int32_t)(frame->l0)`.
- A global `let globalFlag = false` that a lambda assigns has the
  field `bool g0;` and the address
  `bool* v0 = &subscript_globals(ctx)->g0;`. The two types are equal.
  A unit test asserts both lines.

## Measured

| Item | Result |
|---|---|
| `a558` | dev, ship, interpreter, and `node` equal the golden |
| `cargo test -p subscript-codegen --lib` | 506 passed |
| `cargo test -p subscript-codegen --test golden` | 3 passed |
| `cargo test -p subscript-codegen --test lir` | 100 passed; the snapshot does not move |
| `cargo clippy --workspace --all-targets` | no warning in a changed file |
| Emission with a set for each function, debug CLI, user time | N = 2,000: 1.18 s, 1.37 s, 1.29 s; N = 8,000: 4.80 s, 4.56 s, 3.87 s |
| Emission with a scan for each access | N = 2,000: 2.40 s, 2.63 s, 2.63 s; N = 8,000: 19.88 s, 23.29 s, 16.90 s |
| `tools/gate.sh full` | `debug 4640/0/10 release 4617/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0` |
