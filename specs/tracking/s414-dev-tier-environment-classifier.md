# Development-tier environment classifier

## Form

`ModLower.environment_classifier` holds an optional private function id for each module build.
The first classification site declares the function with local linkage.
The module defines its body after its other private helpers.
The body uses the `define_worker_init` pattern: a module context, a function builder, and `define_context`.
Its signature uses the module calling convention, takes an `i64` code address, and returns an `i8`.
It compares each synchronous function with a `Capture` parameter once and returns the OR of those comparisons.

Each site branches before the call. A null environment returns zero without a call (compiler.md §414 rule 2).
The classifier has no function slot, host entry, or LIR function.
Each reload build starts with an empty classifier id. The reload test passes a capturing lambda to an async function that calls it after a suspension. It prints `24`, then `45` after the body edit.
With a classifier that returns 0 for each address, that test fails: the output is not `24`.
No reload, symbol, LIR verifier, interpreter, or ship-tier change is required.

The private body is in `codegen/src/lower/func/classifier.rs` to keep each Rust file below 2,001 lines.
The CLIF tests are in `codegen/src/lower/func/classifier_tests.rs`.
They use the existing test-only function-text capture.

## Comparison count

The test checks source with eight capturing `forEach` callbacks and a `main` that calls all eight functions.
It counts `icmp eq` instructions with a `func_addr` result operand across all module functions.
The count at the contract pin is **192**. The test fails against the expected eight.
The count with the classifier is **8**. The same test passes.
The focused Red test takes 0.18 seconds. The focused classifier tests take 0.13 seconds together.
A module with no function value defines no classifier. The module of the count test defines exactly one.

## Release CLI measurements

Build command: `cargo build --offline --locked --release -p subscript-cli` (exit 0).
Each input runs once on a temporary copy with `/usr/bin/time -p target/release/subscript run INPUT`.
Runs are sequential. Each run exits 0.

| Input | Real seconds | Output lines |
|---|---:|---|
| cb100.ts | 0.52 | `5550` |
| cb200.ts | 0.14 | `21100` |
| cb400.ts | 0.30 | `82200` |
| plain400.ts | 0.20 | `82200` |
| nocap400.ts | 0.26 | `1`, `2`, `3`, repeated 400 times; then `79800` |
| call400.ts | 0.20 | `82200` |

`cb100.ts` takes 0.07 s in a second measurement of two runs. The cause of the 0.52 s of the first run is not measured.

## Phase Review measurements

Release CLI, `run`, N functions with one capturing `forEach` callback each. Two runs of each agree within 0.1 s.

| N | This tree, seconds | Contract pin, seconds |
|---:|---:|---:|
| 100 | 0.07 | 0.87 |
| 200 | 0.14 | 3.70 |
| 400 | 0.29 | 27.1 |
| 800 | 0.63 | not run |

The N = 400 module has a first reservation of 975,484 bytes and takes one build.
With a first reservation of 16,384 bytes it takes six builds, and each build defines the classifier again.

Run time of one classification site in a loop. The loop calls a function that takes a capturing lambda as a parameter.

| Program | This tree, seconds | Contract pin, seconds |
|---|---:|---:|
| 400 other capturing lambdas, no loop | 0.29 | 27.28 |
| 400 other capturing lambdas, 20,000,000 iterations | 2.60 | 29.62 |
| One lambda in the module, 20,000,000 iterations | 0.14 | 0.12 |

With 400 lambdas, one iteration takes about 116 ns on this tree and about 119 ns at the pin.
With one lambda, the call adds about 1 ns for each iteration.

A reload session of three generations with a stored lambda, a lambda in a field, a named function, and a local capturing lambda prints the same four lines with this tree and with the lowering of the pin.
A lambda of an earlier generation has an owned environment. Its code address is in no list of a later generation, so the result is 0, as at the pin.

Not measured: a host other than Darwin arm64, peak memory, and the time of each Cranelift pass.
