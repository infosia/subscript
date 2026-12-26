# M59: top-level flow before bodies

Commit: `a1c1d4169a1006501e2a9681b13608ac5cf77849`.

This measurement round contradicts §156 rule 3 and the existing phase order in `check/pipeline.rs`.
The prototype decides an inferred global with the facts at its declaration, unless an earlier demand decides it.
No production change remains. The saved patch and raw measurements reside in a work directory outside the tree.

## Form

| Stage | Prototype behavior |
|---|---|
| Flow | Visit `initializer_files` in dependency order. Each file carries one `TopLevelFacts` through statements, globals, and static initializers. |
| Decision | Give the declaration's facts to `decide_global`. Recursive demands use a fresh context without facts. Reuse each cached initializer. |
| Deferred work | Complete `Arguments` in the flow. Keep an uncalled `Lambda` until after the flow. |
| Bodies | Check ordinary functions, instance members, generic templates, instances, and descriptor defaults after the flow. |
| Generic calls | Queue generic instance and function bodies during the flow. |
| Generators | Check a non-generic generator at its declaration in the flow. Reuse its body in the body pass. |

The prototype does not fully implement the required lambda exception. The failures below show the missing behavior.

## A. Seven probes

These results come from the release CLI. The pin CLI came from a clean tree before the prototype edits.

| Probe | Pin | Prototype | Required result |
|---|---|---|---|
| t1 | S011 | Accept | Accept |
| t2 | Accept | S011, §378 rule 9 null-store diagnostic | Reject |
| t3 | S011 | Accept; `p` has `Type::Class`, the class `A` | Accept; `p: A` |
| t4 | S011 | S011, C17 note | S011 |
| t5 | S011 | Accept | Accept |
| t6 | S011 | S011, unsupported `i32 \| null` | No target in handoff |
| t7 | S011 | Accept | Accept |

A temporary integration test independently reads the decided type of `p` from the checked module.
Both temporary measurement tests pass.

## B. Initializer diagnostics

| Measurement | Result |
|---|---|
| `let gt: A \| null = mk(); const v = gt.x;`, without a fact | One S011 at `gt.x`, for both CLIs |
| `compiler/tests/initializer_inference.rs` | 39 pass, 0 fail |
| `diagnostics_follow_top_level_declaration_order` | Pass |
| Deferred slot and whole-direct-initializer tests | Pass |
| Global lambda defaults in `local_lambda_self_call.rs` | Two tests fail; each receives one extra argument-count diagnostic |

The simple initializer is checked once. The lambda-default defects prevent a general claim that all diagnostics occur once.

## C. Compiler tests

Command: `cargo test --offline --locked -p subscript-compiler --no-fail-fast`.
The extra flag measures every test target after a failure.
Result: 2139 pass, 5 fail, 1 ignored, across 153 targets. The pass count includes two temporary measurement tests.

| Failed test | Cause |
|---|---|
| `check::init_effects::tests::named_lambda_defaults_follow_module_initialization_routes` | Prototype defect: a deferred named lambda supplies zero HIR parameters; the argument-count error replaces the expected default-read diagnostic. |
| `check::rejection_total::every_subset_rejection_carries_its_divergence` | Phase-order change: the earlier ordinary function body sees the generator's decided yield type; the old rejection disappears. |
| `a_capture_error_in_a_global_lambda_default_reports_once` | Prototype defect: the unfinished lambda adds a zero-parameter argument-count error after the capture diagnostic. |
| `a_global_lambda_default_reports_each_error_once` | Prototype defect: the unfinished lambda adds a zero-parameter argument-count error after the default-type diagnostic. |
| `symbol_bearing_error_paths_render_source_names` | Phase-order change: an earlier ordinary function can call a later generator after its yield type becomes known. |

## D. CLI comparison

Each `.ts` file runs through `check` separately. Comparison includes the exit code, stdout, and stderr without normalization.

| Directory | Files | Different results or diagnostic text |
|---|---:|---:|
| `corpus/accept` | 599 | 0 |
| `corpus/reject` | 636 | 0 |
| `examples` | 28 | 0 |
| Total | 1263 | 0 |

There are no changed file names.

## E. LIR text

Command: `cargo test --offline --locked -p subscript-codegen --test lir`.
Result: 99 pass, 1 fail. Only `coroutine_and_measurement_lir_text_matches_goldens` fails.
The snapshot has 166 corpus blocks. Exactly 25 blocks differ.
The actual text contains 10,515,440 bytes. The pin snapshot contains 10,515,422 bytes.
The first difference occurs at line 4107. The tracked snapshot remains unchanged.
A second run with `SUBSCRIPT_CAPTURE_LIR_GOLDENS=1` captures the actual text outside the tree.

| Changed corpus block | Cause |
|---|---|
| `a146-scoped-locals` | Function order and function IDs |
| `a149-suspension-state` | Function order and function IDs |
| `a329-initializer-inference` | Function order and function IDs; global order and global IDs |
| `a339-counted-generator-holders` | Function order and function IDs |
| `a346-dropped-generator-frame` | Function order and function IDs |
| `a351-generator-close-runs-finally` | Function order and function IDs |
| `a352-finalizer-walker-controls` | Function order and function IDs |
| `a357-promise-then-chains` | Function order and function IDs |
| `a359-promise-then-captures` | Function order and function IDs |
| `a388-do-while` | Function order and function IDs |
| `a392-static-method-and-local-function-values` | Function order and function IDs |
| `a406-fixed-array-traversal-storage` | Function order and function IDs |
| `a407-fixed-array-traversal-suspension` | Function order and function IDs |
| `a409-fixed-array-traversal-counted-result` | Function order and function IDs |
| `a423-async-return-adopts-a-handle` | Function order and function IDs |
| `a439-an-operand-hold-is-a-release-owner` | Function order and function IDs |
| `a440-a-default-call-takes-its-own-count-of-each-argument` | Function order and function IDs |
| `a444-a-map-or-set-iteration-ends-with-its-owner` | Function order and function IDs |
| `a447-retired-capture-escape-shapes` | Function order and function IDs; callback environment order or IDs |
| `a480-a-parameter-borrows-its-handle` | Function order and function IDs |
| `a490-worker-function-place` | Function order and function IDs |
| `a529-capture-after-the-last-write` | Function order and function IDs; callback environment order or IDs |
| `a537-a-const-lambda-that-its-function-calls` | Function order and function IDs |
| `a559-optional-parameter-of-a-reference-type` | Function order and function IDs |
| `a560-optional-reference-parameter-is-an-undefined-value` | Function order and function IDs |

Generator bodies precede ordinary function bodies. Static members and deferred lambda bodies also change the function order.
The snapshot difference requires review before a landed change. The other 99 LIR tests pass.

## F. Form limits and requirements

| Map blocker | Prototype action and evidence | Requirement for a landed form |
|---|---|---|
| 1. Opaque snapshot restores globals | Flow precedes the opaque snapshot. `decide_declarations` completes remaining signature decisions before that snapshot. | Keep decided globals outside speculative snapshot ownership. |
| 2. Earlier function body demands a global | Ordinary function bodies move after flow. Function contexts still start without facts. | Separate declaration-time flow from deferred body demands. |
| 3. Generic instances run during flow | Three generic dispatch conditions also test `top_flow`; they queue the bodies. | Use an explicit phase for deferred bodies. |
| 4. Unknown generator yield | Generator declarations check their bodies during flow. Two compiler tests expose changed diagnostics in ordinary functions. | Decide whether the old source-order rejection must survive in deferred function bodies. |
| 5. Deferred lambda reads a later global | Uncalled lambda work waits until after flow. A named lambda default consumer still reads its unfinished HIR. | Complete callable metadata before a consumer reads defaults. Force required lambda work during flow. |
| 6. Forward demands | Recursive `decide_global` consumes no declaration-entry facts. Existing `a329` has no CLI difference. | Keep the first decision and checked initializer for each forward demand, including import cycles. |
| 7. File order | Flow uses `initializer_files`; each file starts with empty facts. | Preserve dependency order and separate file facts. |
| 8. Class bodies mix static and instance work | Static properties run during flow. Instance fields, constructors, and methods run later. Static initializer checks receive carried facts. | Separate these owners without the prototype's phase flag. |
| 9. Descriptor defaults | Default checks move after flow. `expr/aggregate.rs` uses `is_defaulted`, not the checked default expression, for omitted members. | Keep field types and default-presence metadata available before literal checks. |
| Additional: named default HIR | `finish_initializer` returns the deferred lambda placeholder to `named_global_lambda_defaults`. Its parameter list is empty. | Store callable signature metadata separately, or force completion for this consumer. |
| Additional: diagnostic cardinality | Two lambda-default tests receive a second diagnostic. The general initializer suite still passes. | Preserve the original error and suppress errors from incomplete placeholder HIR. |

The named default failure has this input:

```typescript
class Cfg { name: string = "cfg"; }
const show = (k: i32, c: Cfg = DEFAULT): string => `${c.name}${k}`;
const banner: string = show(1);
const DEFAULT: Cfg = new Cfg();
export function main(): void { print(banner); }
```

The expected diagnostic reports a read of `DEFAULT` before its declaration through `show (default of c)`.
The prototype instead reports that `show` expects zero arguments.
This input requires the lambda exception in form A, item 5.

A separate deferred-read probe uses `const f = (): i32 => p.x` before `const p = gt`.
After `gt = new A()`, the prototype decides `p` as `A` and accepts the deferred body. The pin reports S011.
A descriptor probe with `@Descriptor class D { x?: i32 = 42; } const d: D = {};` passes both CLIs.

## G. Release CLI time

Each cell lists three wall times in milliseconds. Each run includes process startup and source loading.
The three corpus files have the largest byte sizes across both corpus directories.
Each examples run checks all 28 files through separate CLI processes.
No build or test process runs during this measurement. No warmup run is excluded.

| Input | Bytes or files | Pin, ms | Prototype, ms |
|---|---:|---|---|
| `corpus/accept/a204-static-long-string.ts` | 130516 | 19.226, 4.352, 4.130 | 19.216, 4.081, 4.018 |
| `corpus/accept/a183-long-string-literal.ts` | 20361 | 3.743, 3.501, 3.391 | 3.368, 3.320, 3.478 |
| `corpus/accept/a149-suspension-state.ts` | 19316 | 9.863, 9.297, 9.278 | 9.665, 8.905, 8.959 |
| `examples/` | 28 files | 114.333, 104.955, 106.380 | 107.394, 104.432, 104.889 |

These short runs include startup noise. They do not establish a stable performance change.

## Saved patch and open work

The saved prototype patch contains 6 files, 157 added lines, and 24 removed lines.
Five production files and one temporary measurement test comprise the patch.
All prototype files return to their pin contents. The temporary test is removed.
Only this untracked note remains in `git status --short`. The tracked diff is empty. No commit is created.
No task or process from this round remains active.

A landed form needs complete callable metadata for named lambda default consumers.
It also needs an owner decision for generator source-order diagnostics in ordinary function bodies.
The 25 changed LIR blocks require explicit review. The existing corpus CLI results need no changes in this measurement.
