# M68: Development-tier module build time

## Method

The host uses Darwin arm64 and Rust 1.95.0. The CLI uses the release profile.

Build command: `cargo build --offline --locked --release -p subscript-cli`.
Execution command: `subscript run FILE`.
Each input has N functions and a `main` that calls each one. `cbN`: each function has `a.forEach((v: i32): void => { s += v; })` with a local `s`. `plain400`: a `for…of` loop. `nocap400`: a lambda that captures nothing. `call400`: a capturing lambda that the function calls. Each process has a 60-second timeout.
Each command runs alone. No test suite or gate runs.
Times are wall seconds. Each table row is one observation, unless stated otherwise.
Timers wrap each normal function lowering and each Cranelift definition, including failed definitions.
Counters reset at each module attempt. Nested timer totals overlap.
CLIF counts include wrappers and the failed definition of an incomplete attempt.
LIR instruction counts exclude terminators, as the reservation calculation does.

## CLI measurements

| Input | First measurement, seconds | This round, seconds |
|---|---:|---:|
| cb100.ts | 0.87 | 1.325464 |
| cb200.ts | 3.77 | 3.714088 |
| cb400.ts | 27.10 | 27.091604 |
| plain400.ts | 0.19 | 0.199060 |
| nocap400.ts | 0.25 | 0.262432 |
| call400.ts | 1.20 | 1.207788 |

A second baseline `cb100.ts` run takes 0.873707 seconds. The first observation takes 1.325464 seconds.
The cause of this difference is not measured.
All six baseline processes exit with code zero.

## Module stages

These totals include every reservation attempt. CLIF and module overhead is module lowering minus Cranelift definition and context clearance.
It includes verification, declarations, tables, and function transcription. Those component columns overlap this total.
The function timer includes transcription and definition. The module timer also includes wrappers and setup.

| Input | Builds | Build total | Module lowering | Cranelift define | CLIF and module overhead | Finalize and symbol check | Context clearance |
|---|---:|---:|---:|---:|---:|---:|---:|
| cb100 | 3 | 0.862104 | 0.861352 | 0.823367 | 0.036761 | 0.000418 | 0.001224 |
| cb200 | 4 | 3.653002 | 3.651312 | 3.545207 | 0.101972 | 0.001432 | 0.004133 |
| cb400 | 6 | 26.984564 | 26.978499 | 26.495298 | 0.461629 | 0.005483 | 0.021572 |
| call400 | 3 | 1.102392 | 1.101010 | 1.006809 | 0.091260 | 0.001186 | 0.002941 |

| Input | Verify LIR | Runtime declarations and layouts | Other declarations and tables | Normal function total | Environment layout | Environment classification emission | Frame check |
|---|---:|---:|---:|---:|---:|---:|---:|
| cb100 | 0.004851 | 0.000263 | 0.001601 | 0.849626 | 0.000371 | 0.019038 | 0.000019 |
| cb200 | 0.010995 | 0.000259 | 0.003511 | 3.627771 | 0.001221 | 0.068163 | 0.000032 |
| cb400 | 0.032309 | 0.000390 | 0.010324 | 26.910719 | 0.006206 | 0.363876 | 0.000089 |
| call400 | 0.009201 | 0.000191 | 0.003759 | 1.074624 | 0.004377 | 0.059308 | 0.000046 |

## Lookup timers

A separate instrumented run measures each function-id, signature, and reload-slot lookup.
Each cell gives calls / total seconds across all attempts. Timer overhead is included.
Zero reload-slot calls reflect the non-reload `run` path.
Cranelift internal table accesses remain inside the definition and classification timers.

| Input | Function-id map | Signature table | Reload-slot map |
|---|---:|---:|---:|
| cb100 | 107574 / 0.004478 | 529 / 0.000032 | 0 / 0.000000 |
| cb200 | 389145 / 0.016157 | 977 / 0.000057 | 0 / 0.000000 |
| cb400 | 2088417 / 0.088496 | 2485 / 0.000177 | 0 / 0.000000 |
| call400 | 292490 / 0.012651 | 1843 / 0.000087 | 0 / 0.000000 |

## Reservation attempts

Each row gives the full time of one attempt, including cleanup after exhaustion. Only the last attempt reaches finalization.

| Input | Attempt | Reserved bytes | Build seconds | Cranelift define seconds | Definition calls | CLIF instructions |
|---|---:|---:|---:|---:|---:|---:|
| cb100 | 1 | 465661 | 0.161287 | 0.152039 | 76 | 66603 |
| cb100 | 2 | 931322 | 0.293337 | 0.281050 | 148 | 129639 |
| cb100 | 3 | 1862644 | 0.407480 | 0.390278 | 305 | 176430 |
| cb200 | 1 | 636811 | 0.257941 | 0.247675 | 54 | 87842 |
| cb200 | 2 | 1273622 | 0.501293 | 0.485102 | 106 | 172368 |
| cb200 | 3 | 2547244 | 0.999821 | 0.971403 | 212 | 344671 |
| cb200 | 4 | 5094488 | 1.893947 | 1.841027 | 605 | 652730 |
| cb400 | 1 | 979111 | 0.551614 | 0.535394 | 42 | 131336 |
| cb400 | 2 | 1958222 | 1.067413 | 1.042801 | 82 | 256356 |
| cb400 | 3 | 3916444 | 2.160892 | 2.118552 | 166 | 518898 |
| cb400 | 4 | 7832888 | 4.271980 | 4.195174 | 330 | 1031480 |
| cb400 | 5 | 15665776 | 8.547178 | 8.401727 | 660 | 2062895 |
| cb400 | 6 | 31331552 | 10.385487 | 10.201650 | 1205 | 2505330 |
| call400 | 1 | 892111 | 0.162064 | 0.145909 | 214 | 136169 |
| call400 | 2 | 1784222 | 0.315488 | 0.288078 | 424 | 269729 |
| call400 | 3 | 3568444 | 0.624840 | 0.572822 | 1205 | 513730 |

`cb400.ts` builds the module six times. Its last build takes 10.385487 seconds.
The first five builds take 16.599077 seconds together. Retry removal alone leaves the last build cost.
The reservation slope reads LIR instructions. It does not account for the expanded CLIF comparison chains.
See `codegen/src/jit/memory.rs:35` and `codegen/src/jit/compile.rs:103`.

## Cause and counts

`codegen/src/lower/func/value.rs:84` scans all LIR functions at each environment classification site.
Its filter selects synchronous functions with a `Capture` parameter.
The loop at line 98 emits a function address, an equality comparison, and an OR for each selected function.
Each iteration also reads the function-id map and the Cranelift function-reference table.
Cranelift compiles these repeated chains at `codegen/src/lower/func.rs:907`.
The measured cost is chiefly that compilation, rather than the Rust scan itself.

The following counts describe the final, complete build. Environment count means static `MakeClosure` instructions and capture-bearing functions.
It does not mean dynamic allocation count.

| Input | LIR functions | LIR instructions | Capture-bearing functions | MakeClosure sites | SynthesizedHelper instances | Classification sites | Scanned functions | Emitted comparisons | CLIF instructions |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| cb100 | 202 | 1609 | 100 | 100 | 0 | 500 | 101000 | 50000 | 176430 |
| cb200 | 402 | 3209 | 200 | 200 | 0 | 1000 | 402000 | 200000 | 652730 |
| cb400 | 802 | 6409 | 400 | 400 | 0 | 2000 | 1604000 | 800000 | 2505330 |
| call400 | 802 | 4809 | 400 | 400 | 0 | 400 | 320800 | 160000 | 513730 |

For the three callback inputs, the scan length is `2N + 2`. The selected list length is `N`.
There are `5N` classification sites. Thus the complete build emits `5N²` comparisons.
For `call400`, there are 400 classification sites. Its complete build emits 160,000 comparisons.
Both 400-function inputs have 802 LIR functions, 400 environments, and zero synthesized helpers.
Their LIR instruction counts differ by 1,600. Their CLIF instruction counts differ by 1,991,600.
The difference comes after LIR construction.

The module environment-layout scan also repeats at `codegen/src/layout.rs:676`.
The complete builds scan 40,804, 161,604, and 643,204 function entries for the three callback inputs.
That scan takes 0.000240, 0.000806, and 0.003357 seconds. It does not explain the main cost.

## Shared-classifier prototype

The prototype caches one private classifier function id per module.
The classifier contains the original comparison loop once. Each former inline site calls that function.
The helper preserves the original non-null test and selected-function predicate.
No source-language rule changes. The helper is a target implementation detail outside the LIR function list.
It does not establish total LIR verification of that new helper.
The prototype does not change the function-value ABI or the C5 stack-environment rule.

| Input | First prototype CLI seconds | Repeat CLI seconds | Repeat build seconds | Builds | Comparisons | CLIF instructions |
|---|---:|---:|---:|---:|---:|---:|
| cb100 | 0.520394 | 0.075280 | 0.048919 | 1 | 100 | 26732 |
| cb200 | 0.141066 | 0.141024 | 0.098053 | 1 | 200 | 53332 |
| cb400 | 0.285699 | 0.285234 | 0.203425 | 1 | 400 | 106532 |

The first prototype `cb100` observation takes 0.520394 seconds; its measured module build takes 0.057041 seconds.
The difference outside the build is not explained by these timers.
The prototype outputs match the baseline outputs for all three callback inputs and `call400`.
`call400` takes 0.199890 seconds with the prototype. Its build takes 0.096655 seconds.

The measured removal form is one classifier body per module, with calls from classification sites.
A cached Rust vector alone leaves the repeated native comparison chains and their compilation cost.
A target helper needs an explicit contract and verification before production use.
An alternative form can carry environment ownership through callable values, so classification does not inspect all module functions.
That alternative is not prototyped or measured.

## Limits

No statistical distribution, peak memory, generated-code byte count, or individual Cranelift pass time is measured.
No dynamic environment allocation count is measured. No general prototype correctness claim follows from four output comparisons.
The `check` time (0.06 s for `cb100`) and the ship emission time (0.33 s for `cb400`) are from one measurement before this round.
No hot reload, other architecture, owned escaping closure, or production performance suite is measured.
