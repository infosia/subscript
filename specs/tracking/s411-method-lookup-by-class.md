# §411: a method lookup takes the class of its receiver

Contract: `specs/blocks/compiler/s411-a-method-lookup-takes-the-class-of-its-receiver.md`,
pin `5b090afc`. The Red binary is a debug CLI built at `0c6614ca`.
The contract commit changes no code, so that binary has the code of
the pin.

## Form

- `compiler/src/hir/declared_signatures.rs` holds the lookup. The
  key of a method is the class index and the symbol.
- `compiler/src/hir/value_box.rs` and
  `compiler/src/hir/nullable_alias_flow.rs` call it.
- A static method is in `module.functions` (`check/bodies.rs`), with
  a symbol that names its class. It keeps the function lookup.
- The two consumers differ for a class with no declared constructor.
  `value_box.rs` reads the field types. `nullable_alias_flow.rs` has
  no alias place there, and its call site keeps that rule.

## Red

`run` of `corpus/accept/a556-same-method-name-in-two-classes.ts` with
the Red binary, exit code 2:

```text
subscript: internal lowering error: LIR construction failed: :0:0: produced invalid LIR:
function 11 (`main`): block 0 instruction 5 implicit coercion signature is invalid: kind=Coerce, operands=[Data(Class(ClassId(1)))], result=Some(Data(Nullable(Class(ClassId(1)))))
function 11 (`main`): block 0 instruction 34 implicit coercion signature is invalid: kind=Coerce, operands=[Data(Class(ClassId(1)))], result=Some(Data(Nullable(Class(ClassId(1)))))
function 11 (`main`): block 3 instruction 6 implicit coercion signature is invalid: kind=Coerce, operands=[Data(Class(ClassId(1)))], result=Some(Data(Nullable(Class(ClassId(1)))))
function 11 (`main`): block 0 instruction 20 nullable-to-value conversion requires NarrowNonNull: Coerce
```

Each form of the entry has its own method name, so each form gives
its own error. The alias form gives no error at the pin (§411,
problem item 4).

## Measured

| Item | Result |
|---|---|
| `a556` with the fixed debug CLI | 14 lines, equal to the `.expected` file |
| `a556` under `node` (`js_corpus`) | equal |
| `cargo test -p subscript-compiler hir::` | 41 passed |
| `cargo test -p subscript-compiler --test apparent_type_shapes` | 8 passed |
| `cargo test -p subscript-codegen --test lir` | 100 passed |
| The LIR text snapshot | the block of `a556` arrives; no other line moves |
| `cargo clippy --workspace --all-targets` | no warning in a changed file |
| The five programs of the contract table | correct output |
| `tools/gate.sh full` | `debug 4624/0/10 release 4601/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0` |

The gate ran in the sandbox of the orchestrator session. In the
sandbox of the coding agent, `xcrun` cannot make its cache file, the
build prints a warning, and the gate stops at its build step.
