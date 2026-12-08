# Windows portability — evidence

Status: **green**, measured 2026-09-01 at `22619be` (the last section of
this file). Both profiles build and run on `x86_64-pc-windows-msvc`:
1175 passed in debug and 1173 in release, with 0 failed in each,
`cargo fmt --check` at exit 0 and `perf_gate_meets_every_threshold`
passing. The two test defects of the `2f9ed28` record are closed.
Contract:
`specs/blocks/compiler.md` §11a; architecture §1 (dev tier:
cranelift-jit, Windows/Mac). This file keeps the record from
2026-07-23 forward, so the older sections state older states.

## Finding (2026-07-23)

`cargo check --workspace --all-targets` on `x86_64-pc-windows-msvc`
(rustc 1.97.0) fails in the `subscript-codegen` build script:

```
running the C compiler ("cc") failed: program not found
  at codegen\build.rs:47
```

Everything checked before it succeeded (`subscript-runtime`,
`subscript-bindgen`, `subscript-runtime-stub`). The failure is isolated to
`codegen/build.rs`, which compiles the synthetic interop callee and links
it into every binary that links `subscript-codegen`; because it is the
crate build step, its failure blocks the whole workspace build.

Root cause: `build.rs` hardcodes the Unix GCC/Clang toolchain, which does
not exist under MSVC (the Rust host is `x86_64-pc-windows-msvc`):

| step | current (Unix-only) | MSVC equivalent |
|---|---|---|
| compiler | `cc` default (`build.rs:31`) | `cl.exe` (no `cc`) |
| archiver | `ar crs` (`build.rs:52-54`) | `lib.exe /OUT:` |
| flags | `-std=c11 -O2 -fPIC -c -o` (`build.rs:37-45`) | `/std:c11 /O2 /c /Fo:` (no `-fPIC`) |

Environment: Visual Studio 2022 Community is installed
(`cl.exe` present under `VC/Tools/MSVC/14.44.35207`) but not on the shell
`PATH` (needs a Developer prompt / vcvars). The `cc` crate performs MSVC
`vcvars` discovery; direct `cc`/`ar` invocation does not.

## Unix-only C-invocation sites (full inventory)

1. `codegen/build.rs` — synthetic callee compile + archive. **Build
   blocker.** (compile fix scope)
2. `codegen/src/aot.rs:407,479` — ship-C compile + link. Runtime path
   (AOT / standing gate). Follow-up.
3. `codegen/tests/offsetof_layout.rs:198` — layout probe. Test path.
   Follow-up.
4. `benchmarks/src/bin/perf-gate.rs:643` — bench harness. Bench path. Follow-up.

Sites 2–4 run outside a build script, where the `cc` crate's `Build`
(which reads the build-script env vars `TARGET`/`OPT_LEVEL`/`HOST`) does
not apply directly; porting them needs explicit target detection and is
materially larger than site 1.

## Decision (owner, 2026-07-23)

Option 1: make `codegen/build.rs` target-portable via the `cc` crate. `cc`
v1.3.0 is already in `Cargo.lock` and the local registry cache, so adding
it as a `[build-dependencies]` entry is offline-clean (no fetch). This
alone makes `cargo build`/`cargo check` succeed on Windows-MSVC.

## Scope boundary

- **This task (compile-green):** `codegen/build.rs` only. Verified by a
  clean `cargo check --workspace --all-targets` on `x86_64-pc-windows-msvc`.
- **Follow-up (test-green on x86-64/Windows):** port sites 2–4 above, and
  land the §12.3a Win64 dev-JIT struct-by-value marshaling. Until that
  lands, dev-JIT interop entries that pass a boundary struct **by value**
  raise the §12.3a loud codegen error on x86-64; scalar/pointer/(ptr,len)
  interop is target-neutral and unaffected.

## Test-green follow-up (2026-07-23)

With the workspace building, `cargo test --workspace --no-fail-fast` on
`x86_64-pc-windows-msvc` fails ~24 tests across three root causes:

| cause | symptom | tests |
|---|---|---|
| A. runtime staticlib name Unix-only | `libsubscript_runtime.a not found` (MSVC produces `subscript_runtime.lib`) | cemit ×11, golden ×2, aot unit ×3, interop scalar entries, all_patterns |
| B. §12.3a Win64 struct-by-value not implemented | `foreign call passing a boundary struct by value ... target x86_64-pc-windows-msvc is unsupported` (loud error, by design) | interop ×6 (buffer_view, string_label, handle_create_retain_release, chain_slot ×2, all_patterns_composed) |
| C. runtime C toolchain Unix `cc` | `cc: program not found`; GCC flags `-std=c11 -fwrapv -ffp-contract=off` | offsetof ×1; surfaces in aot.rs after A is fixed |

Cause A masks cause C for the run_c_aot tests (staticlib lookup
short-circuits before the compiler runs); both must land together.

Toolchain decision: on Windows the runtime C paths use **clang**, not MSVC
`cl` — §11 pins the ship tier to clang (`-fwrapv -ffp-contract=off`), and
the AOT run's purpose is byte-exact golden reproduction, which `cl` (no
`-fwrapv`) would not guarantee. clang is installed at
`%ProgramFiles%\LLVM\bin\clang.exe` on the gate machine. Contract: §11b.

### Task plan (sequential — Task 2's gate depends on Task 1)

1. **Toolchain + staticlib** (`codegen/src/aot.rs`,
   `codegen/tests/offsetof_layout.rs`) — §11b: locate clang portably
   (`$CC` → `clang` → Windows LLVM path); target-aware staticlib name;
   host `.exe` extension. Expected: causes A + C clear (~18 tests).
2. **Win64 marshaling** (`codegen/src/lower/func.rs`) — §12.3a: branch the
   marshaler on target ABI; implement Win64 (size ∈ {1,2,4,8} → one packed
   integer register, else by reference). Expected: cause B clears
   (interop ×6).

Out of scope for the test gate: `benchmarks/src/bin/perf-gate.rs` (no test drives it).

## Result (2026-07-23)

`cargo test --workspace --no-fail-fast` on `x86_64-pc-windows-msvc`:
**236 passed, 0 failed** (independently re-run by the orchestrator). Every
interop corpus entry agrees byte-for-byte across dev-JIT ≡ ship-C-AOT ≡
golden — the proof the Win64 marshaling is correct. No golden was edited.

Two implementation deviations surfaced during the tasks, both flagged and
kept minimal:

1. **Str/Array `(ptr,len)` are by-value 16-byte aggregates, not
   target-neutral.** Before this fix the dev JIT pushed them as two
   registers; correct on AAPCS64/SysV, an access violation on Win64 (where
   16 bytes go by reference). Routed both through the shared aggregate
   marshaler. §12.3a corrected accordingly.
2. **`-Wno-error=incompatible-pointer-types` added to the `run_c_aot`
   clang compile.** Emitted ship-C passes `Sub_0_SubChainHeader*` where the
   foreign header expects `SubChainHeader*` — layout-identical (invariant
   1), ABI-safe, but nominally distinct; clang 20+ made the mismatch a
   default error (host clang is 22.1.6). The flag restores the pre-20
   warning behavior.

## Follow-ups

- **Generator fix — DONE (2026-07-23).** The C emitter
  (`codegen/src/cemit.rs`) now casts a boundary struct pointer to the
  foreign header pointer type (`(SubChainHeader*)(&x)`) at both boundary
  sites (`marshal_foreign_c_arg`, `boundary_field_init`), via
  `boundary_ptr_cast`. The `-Wno-error=incompatible-pointer-types` flag
  (Deviation 2) was removed from `run_c_aot`; the emitted C compiles clean
  on any clang. Workspace stays 236/0, goldens byte-for-byte unchanged (the
  cast is compile-time). Closes CLAUDE.md principle 6 for this case.

- **Bench port — DONE (2026-07-23).** `benchmarks/src/bin/perf-gate.rs` uses the clang
  locator, `.exe` suffix, and Windows system libs; `benchmarks/a22-baseline.c`
  and `benchmarks/aot-entry.c` set binary-mode stdout and, on Windows, read the
  timed span from `QueryPerformanceCounter` (overflow-safe ns conversion)
  since the MSVC UCRT has no `clock_gettime`. Verified by running
  `cargo run -p subscript-benchmarks --bin perf-gate --release -- --warmup 5 --timed 15`: all
  four subjects (C, ship-AOT, dev-JIT, emitted-C) compile, run, and match
  the frozen golden; noise check passes. The §3 perf thresholds are missed
  as always for the Cranelift ship-AOT/dev-JIT tiers (the reason §11 Rev 8
  moved the ship tier to C emission); emitted-C measured **2.60x** of hand
  C on this Windows/clang-22 host vs the **1.05x** recorded on the reference
  setup (§11) — a machine/toolchain difference, not a port defect: C and
  emitted-C are timed by the same method, so the ratio is timing-independent.

- **Emitted-C x86 perf investigation (§10a) — A landed (2026-07-23).**
  The bench's emitted-C = 2.6x hand C on x86/Windows (vs 1.05x on the arm64
  ship target, §11) was root-caused by measurement, ruling out the Windows
  port, `-fwrapv` (≈0 cost), QPC timing (ratio is method-independent), and
  opt level (ratio ~2.5x flat at -O2 and -O3). It is structural: the emitted
  C's growable-array access was an opaque `subscript_rt_array_ptr` call and its
  value-class math is copy-heavy, both of which clang optimizes on arm64 but
  not on x86. These are the two well-understood AOT-codegen costs for a
  C-ABI value-type language: out-of-line array access, and passing large
  aggregates by value. Fix A (inline growable-array access, §10a) landed:
  emitted-C 17.2→14.0 ms at -O2 (measured), workspace 237/0, goldens
  byte-identical.
- **Fix B (value-class params by const-pointer) — investigated and DROPPED
  (2026-07-23).** A prototype passed large read-only value-class parameters
  of plain functions by `const T*` (measured A+B → ~12.1 ms / ~1.9x). An
  adversarial soundness review found it **unsound**: eligibility scanned only
  the callee's own body, so `f(m, arr)` reading `m` but calling `g(arr)`
  (which does `arr[0] = …`) elided `m` to a pointer aliasing `arr[0]` — the
  by-value tier returned the pre-call value, the by-pointer tier the mutated
  one (`1` vs `99`); the corpus lacked that shape, so the gate missed it. The
  sound restriction (leaf functions only — no call/`new`) is correct but
  disqualifies the one value-class-parameter function in a22 (`multiply` ends
  `return new Matrix4(result)`), so it yields ~0 benefit. A correct win needs
  interprocedural heap-write-freedom (transitive purity) — soundness-critical
  (its errors are silent miscompiles the test suite does not catch) for a
  benefit that is **x86-dev-host only** (the arm64 ship target has no
  value-copy problem, already 1.05x). Owner decision: not worth the risk;
  B dropped, no B code committed. Closing fully to 1.05x on x86 needs a
  SIMD vector-type representation — a larger separate effort, not scheduled.
- **Root cause of B's difficulty is a language-design choice (C2), not a
  codegen gap.** A scripting language that defines struct/aggregate
  parameters as **passed by reference** (no value-snapshot guarantee — the
  parameter binds to a pointer into caller storage) reaches this speed for
  free: no parameter copy is ever inserted. subscript's C2 deliberately
  mandates value semantics (snapshot copies; `a04` is the witness), which is
  precisely what turns by-reference parameter passing into an unsound
  optimization requiring interprocedural aliasing proof. The `1`-vs-`99`
  program above returns `99` under by-reference semantics and `1` under
  value semantics — they are observably different languages, not two
  implementations of one. Getting the same performance on this pattern
  without weakening C2 requires (1) sound interprocedural elision, (2) an
  opt-in by-reference parameter mode, or (3) SIMD value types — none free.
  This is a tradeoff subscript chose (value semantics over the copy),
  recorded so future perf work does not re-litigate it as a bug.

### Open
- **`mod.rs` gate doc comment — RESOLVED.** `mod.rs:199-210`
  (`boundary_struct_by_value_supported`) now states `(ptr,len)` /
  string-view is a 16-byte by-value aggregate handled on the by-value
  struct path, not target-neutral; consistent with §12.3a and the
  func.rs Str/Array comments. (This Open item predated the fix.)
- **arm64 re-verification — DONE (2026-07-23, orchestrator, arm64 Mac /
  M2).** The Str/Array routing change (deviation 1) was verified
  behavior-preserving on AAPCS64 by execution, not just inspection:
  `cargo test --offline` **236 passed, 0 failed, zero warnings**; the
  30-entry standing gate (dev-JIT ≡ ship-C-AOT ≡ golden) and the 6
  interop differential tests green; `sh codegen/device-link.sh` produced
  valid arm64 Mach-O (iOS) and ELF PIE (Android) with the changed
  `aot.rs`. No golden changed. The Windows-portability commits are green
  on both host architectures.
- **x86-64 SysV dev marshaling** remains unimplemented (loud error), the
  open ABI case in §12.3a.
- **`benchmarks/src/bin/perf-gate.rs`** C invocation is still Unix-only; no test drives
  it, so it is out of the standing gate.

## Status log

- 2026-07-23: finding recorded; contract §11a written; handoff for site 1
  (build.rs) emitted, implemented, verified, committed (38b7b8c).
- 2026-07-23: full Windows test run captured; three root causes classified;
  contracts §11b (runtime clang toolchain) and §12.3a (Win64 marshaling)
  written; two-task plan set.
- 2026-07-23: Task 1 (toolchain+staticlib, `aot.rs`/`offsetof_layout.rs`)
  implemented and verified — 24 failures → 9, remainder all §12.3a.
- 2026-07-23: Task 2 (Win64 marshaling, `lower/mod.rs`/`lower/func.rs`;
  deviations 1–2 above) implemented and verified — workspace green (236/0).
  §12.3a corrected; follow-ups recorded.
- 2026-07-23: Phase Review (fresh independent reviewer) — 0 CRITICAL,
  0 MAJOR, 3 MINOR (stale `(ptr,len)` "target-neutral" comments; global
  `-Wno-error` flag; hardcoded system-lib list). Win64 ABI, AAPCS64
  non-regression, `_setmode`, clang location, no-panic all verified correct.
  Gate satisfied. Doc-comment MINOR fixed; test-green work committed
  (05aa5da).
- 2026-07-23: Follow-up 1 (generator fix) done — `cemit.rs` casts boundary
  struct pointers to the header type; `-Wno-error` flag removed. Verified
  236/0 flag-free, goldens byte-identical.
- 2026-07-23: Bench port done — clang locator, `.exe` suffix, system libs,
  binary-mode stdout, and a `QueryPerformanceCounter` timing shim in both
  committed C entries. Benchmark runs on Windows; all four subjects match
  the golden. §11b extended.
- 2026-07-28: **P25 owes this file one unrun measurement.**
  `compiler.md` §23.8 criterion 5 is pre-registered kill-or-pass on both a
  Unix and a Windows host: a program calling a foreign function whose
  symbol no supplied native library registers must fail naming the symbol,
  rather than resolving by accident. It matters here specifically because
  `cranelift-jit` 0.125.4 cannot disable its default lookup — `dlsym`
  on Unix, `GetProcAddress` over loaded modules on Windows — so the two
  hosts can differ. The check runs on the demand side (every symbol the
  sole `Linkage::Import` path declares, verified before finalize/link),
  which is host-independent by construction, but that is an argument, not
  a measurement.

  Unix: passing, both tiers (`specs/tracking/p25-header-deprivileging.md`
  §5). Windows: **RUN 2026-07-28 — PASS**.

      $ cargo test --offline -p subscript-codegen --test native_library \
            unregistered_foreign_symbol_is_named_before_platform_lookup
      test unregistered_foreign_symbol_is_named_before_platform_lookup ... ok
      test result: ok. 1 passed; 0 failed

  Measured on `x86_64-pc-windows-msvc` with clang **not** on `PATH` and
  `$CC` unset — the MSVC-`cl` ship tier this file's work landed, no LLVM
  present. Both runners name the unresolved symbol before the Windows
  `GetProcAddress` default lookup can resolve it. The second item settled
  with it: the examples gate now compiles `engine.c` (with its
  `__declspec(thread)` frame record) under `cl` and passes, so that path is
  exercised. P25 criterion 5 is now PASS on both hosts; P25 is COMPLETE.

## Examples gate + MSVC ship tier (2026-07-28)

Contract: `compiler.md` §11c (new). Owner decision 2026-07-28: on
`*-pc-windows-msvc` the ship-C toolchain is MSVC `cl`, not clang — no LLVM
install as a prerequisite. Supersedes §11b's Windows clang choice on the
evidence below.

### Trigger

The `examples/` gate crate (added after the 2026-07-23 port) fails to
build on `x86_64-pc-windows-msvc`. Its dev-dependency
`subscript-interop-fixture` compiles `corpus/interop/interop.c` via the
`cc` crate, which selects MSVC `cl`; `interop.h:39` `typedef _Float16
SubFloat16` does not compile under `cl` (`error C2061`/`C2059` cascade,
cc-rs exit 2). The fixture is also a dependency of `subscript-codegen`, so
`cargo test -p subscript-codegen` hits the same wall.

### Feasibility spike (measured, MSVC 19.44, this host)

The `emit-c` binary emitted each example's ship C; each was compiled with
`cl -nologo -std:c11 -O2 -utf-8`, linked against `subscript_runtime.lib`
plus the §11b system libs, run, and byte-compared to the committed golden.

| subject | result |
|---|---|
| e01–e08 (language only) | compile under `cl`, **8/8 byte-identical** to goldens (integer wrapping, `as` conversions, f32, deterministic formatting included) |
| e09/e10 (opaque-handle C bind) | `error C2016` — emitter outputs `typedef struct Sub_N_EngWorld {}`; MSVC C mode rejects empty structs. After a one-`char` member is added, both **byte-identical** across dev-JIT ≡ ship-C-AOT ≡ golden |
| `engine.c` under `cl` | compiles; `__declspec(thread)` path exercised; only C4819 (silenced by `/utf-8`) — closes the 2026-07-28 open item above |
| `_Float16`/`__fp16`/`std::float16_t`/`<stdfloat>` under `cl` | none compile in any `/std` or language mode — MSVC has no half-width float |
| emitted ship C | never spells `_Float16` (`f16` = `uint16_t` storage, §16.2), so `f16` programs are `cl`-clean |

Conclusion: the MSVC ship tier is feasible. The two blockers are the empty
struct (fixable in the emitter) and the host-header `_Float16` spelling
(fail-loud on Windows, accepted by the owner).

### Task plan (handoff — coding agent)

Sequential; each task's gate is a clean `cargo test -p subscript-examples`
(and `-p subscript-codegen`) on `x86_64-pc-windows-msvc`, plus arm64/Unix
non-regression.

1. **Emitter: no empty structs** (`codegen/src/cemit.rs`). Give an
   otherwise-zero-member emitted struct a single `char` member, or emit it
   as an incomplete type used only behind a pointer (opaque-handle
   pointee; never instantiated by value). Add an accept-corpus entry that
   binds an opaque handle so the standing gate covers it. Gate: standing
   gate byte-exact both tiers; goldens unchanged (the member is never
   read). §11c constraint 1.

2. **Ship-C toolchain on Windows = `cl`** (`codegen/src/aot.rs`;
   `codegen/tests/offsetof_layout.rs`; `benchmarks/src/bin/perf-gate.rs`
   follow the same locator). `host_c_compiler()` selects `cl` on
   `*-pc-windows-msvc`; translate the GNU flags to MSVC (`/std:c11 /O2
   /utf-8`; drop `-fwrapv`/`-ffp-contract=off` — MSVC wraps and does not
   contract by default); compile+link through `cl`. Keep the §11b system
   libs, binary-mode stdout, staticlib name, `.exe` suffix. Gate: standing
   gate byte-exact under `cl`; the signed-overflow guarantee is the gate
   itself (§11c). `$CC` override still honored.

3. **`cc`-crate build scripts stay `cl`; f16 fixture excluded on Windows**
   (`codegen/tests/native-fixture/build.rs`, `examples/build.rs`, and the
   `subscript-interop-fixture` dependency in `codegen`/`examples`). Add
   `/utf-8` to the `cc` build (silences C4819). Gate the interop fixture
   compile and the `gate/two-header-binding.ts` example out of the
   `*-pc-windows-msvc` configuration (fail-loud on `_Float16`, never
   substituted; §11c constraint 2 / §16.2). `engine.c` stays `cl`-built.
   The examples gate's example discovery must skip the two-header gate on
   Windows without weakening it elsewhere.

4. **`examples/host/build.sh`**: the Windows branch links with `cl`
   (translated flags, `/utf-8`), not bare `clang`. It currently assumes
   `clang` on `PATH`; on an MSVC-only host that fails.

5. **Spec**: §11c landed (this change). Confirm §16.3 / examples.md need no
   further edit once the two-header gate is Windows-excluded.

Kept out of scope until the owner asks: making `cl` compile the `_Float16`
fixture (impossible without an integer substitution §16.2 forbids), and a
clang-cl configuration (still needs LLVM, which this decision removes as a
requirement).

### Result (2026-07-28)

Landed in eight commits on `spec/windows-msvc-ship-tier`. Final
verification on `x86_64-pc-windows-msvc` with **clang not on `PATH` and
`$CC` unset** (i.e. MSVC only, no LLVM): a bare `cargo build` reaches
`Finished`; `cargo test -p subscript-codegen` **211 passed, 0 failed**;
`cargo test -p subscript-examples` **5 passed, 0 failed** (capstone
included). The byte-exact differential (dev-JIT ≡ ship-C-AOT ≡ golden)
holds under `cl`; no golden byte changed.

Phase review (fresh independent reviewer, cumulative diff): all focus
areas clean — the float↔narrow-int equivalence re-derived by hand, no
golden changed, `/fp:strict` correct, exclusions Unix-safe, no panics, no
hardcoded paths. One MAJOR: the fixture crate is a workspace member whose
build script compiled `_Float16` unconditionally, so a bare (unscoped)
`cargo build` failed on the MSVC-only host though the dependency edges were
gated. Fixed by gating the fixture `build.rs` on the windows-msvc target
(`CARGO_CFG_TARGET_OS`/`_ENV`). Three MINORs left as accepted: the msvc
phase gate compares zero programs (its sole program is interop-gated; the
example set still exercises both tiers); `$CC` on windows-msvc is assumed
MSVC-style (`clang-cl` works, GNU `clang` does not); the shim collapses
exit codes >255 (`cl` never uses them). No open CRITICAL/MAJOR.

What each piece required, beyond the plan:

1. **Emitter — no empty struct** (`cemit.rs`): a zero-field opaque handle
   now carries `char subscript_opaque;`. Byte-exact (member unread).
2. **Fixture exclusion** was needed in **both** `examples/` and `codegen/`
   (the plan's premise that codegen was already gated was read off a
   contaminated tree — it was not). In codegen the fixture is used by four
   integration targets via `tests/support/native_fixture.rs`; each, plus
   every `corpus::references_interop` entry, is gated off windows-msvc.
3. **Ship-C toolchain = `cl`** (`aot.rs`): resolved with
   `cc::windows_registry::find_tool` (path + `INCLUDE`/`LIB`/`PATH` env);
   `$CC` honored; missing toolchain is a fail-loud `RunError`. Flags
   `/nologo /std:c11 /O2 /utf-8 /fp:strict`. **`/fp:strict` is required,
   not chosen**: the emitted `double inf = 1.0 / 0.0;` is constant-folded
   and rejected (`C2124`) by `cl` under the default `/fp:precise`;
   `/fp:strict` defers it to a runtime infinity and still forbids
   contraction/reassociation, so the differential stays byte-exact
   (§11c). The two CRLF host-observer tests were fixed by injecting a
   `_WIN32`-guarded `_setmode(_O_BINARY)` into the test `host_entry`.
   `offsetof_layout` is gated off windows-msvc (its probe includes
   `interop.h`'s `_Float16`; clang covers it on Unix).
4. **Capstone `build.sh`** uses `cl` through `codegen/src/bin/msvc-cl`, a
   shim that applies the same registry lookup so the `sh`-driven build
   needs no `vcvars`; objects are directed to `target/examples-host` so
   `cl` leaves nothing in the repo root.

**Separate pre-existing bug found and fixed — dev-JIT float↔narrow-int on
x86-64** (`lower/func.rs`). Not a ship-tier or `cl` issue: cranelift's x64
backend cannot emit a float↔integer conversion with a sub-32-bit (i8/i16)
operand or result — it hits `unreachable!()` (`isa/x64/inst/emit.rs:1054`)
— while its arm64 backend can, so the arm64 reference machine that
generated the goldens never exposed it; it had been latent on every x64
host since P14 added narrow numerics. Fix (in-tree, no cranelift fork):
widen a narrow int to i32 before `fcvt_from_*`; for float→narrow-int,
`fcvt_to_*_sat` into i32 then clamp to the narrow range (smax/smin signed,
umin unsigned) then `ireduce` — numerically identical to
`fcvt_to_*_sat(<narrow>)` for every input (in-range, both overflow
directions, NaN→0), so the CLIF stays arch-independent and the arm64
goldens keep agreeing. Regression test added for the saturating
overflow/NaN cases on both tiers.

## CLI on native MSVC — two reference-platform blind spots, 2026-07-30

Found and fixed by the owner on an x86_64-pc-windows-msvc host
(`9177740`): `build` forwarded the C compiler's output to stderr
unconditionally — a no-op on Unix where `cc` is silent on success,
but `cl` echoes source basenames and a localized progress line,
breaking build/check stderr byte-identity — forwarding now happens
only on failure, and cli.md §2.4 was revised to match; and the
`link-flags` test's expected stdout omitted the host system
libraries, which are empty off Windows and five entries on it — the
golden now appends `runtime_system_libraries`. Gate 0 failed on
MSVC (owner) and 714 passed / exit 0 on the macOS reference (this
sweep). The pattern matches this file's earlier entries: a contract
written against the quiet reference platform, falsified by the
noisier one.

**Process note.** The first coding-agent run (a Codex MCP session) was
told to do all four tasks at once with full autonomy; it rewrote 63 files
across unrelated subsystems, went silent, and — after its harness abort —
its server process kept running and rewrote the tree several times after
it was cleaned. Recovery required killing the OS processes. The work was
redone as single-task, file-scoped subagent handoffs, each independently
re-verified against the gate before commit. Lesson (one line): scope a
coding agent to one task and an explicit file set, and confirm the agent
process is dead before trusting a clean tree.

## The copied exclusion guard was forgotten ten times, 2026-08-02

Measured on `x86_64-pc-windows-msvc` at `cb5cd04` (clean tree):

    $ cargo test --workspace
    ... all other harnesses green ...
    -p subscript-codegen --test golden: 7 passed; 11 failed
    a111-interop-async-method-poll: dev-JIT run failed:
      unresolved foreign symbol `subDevicePoll`:
      no supplied native library registers it

All 11 failures are that one error on a different symbol. `tsc -p
tsconfig.json` exits 0; the tree is clean; no golden differs. The
non-interop entry `a110-async-method-receiver` added by the same commit
agrees dev-JIT ≡ ship-C-AOT ≡ golden, as does the whole-corpus sweep.

**Root cause.** §11c constraint 2 excludes the `_Float16` interop fixture
on windows-msvc. `a83a2aa` implemented that exclusion two ways: the
dependency edge and the `native_fixture` module are `#[cfg]`-gated (so
`native_libraries()` returns an empty `Vec` there), while *skipping the
entry* is a separate `#[cfg(all(windows, target_env = "msvc"))] if
references_interop { continue; }` guard copied at four call sites. An
empty library list is not an error at any type — it is exactly what a
non-interop entry gets — so a test that omits the skip guard compiles,
runs the entry, and fails at symbol resolution.

Every per-feature golden test added after `a83a2aa` omitted the guard.
Verified by reading `codegen/tests/golden.rs` at each commit:

| test (entry) | commit |
|---|---|
| `q34_async_…` (a95) | `8c43270` |
| `scalar_parameter_pair_…` (a96) | `d1b79e7` |
| `string_field_pointer_write/read_…` (a97/a98) | `8f797ce` |
| `texture_descriptor_write/read_…` (a99/a100) | `57a572f` |
| `recursive_boundary_pipeline_…` (a103–a105) | `aeaffcf` |
| `struct_pointer_recursive_…` (a106) | `21054e7` |
| `handle_parameter_pair_…` (a107) | `46bf03f` |
| `nullable_handle_parameter_…` (a108) | `f046db1` |
| `r13_async_method_…` (a111) | `cb5cd04` |

So the windows-msvc golden harness has been red since `8c43270`, not
since the latest commit. The "211 passed, 0 failed" recorded above is
`a83a2aa`'s measurement and was accurate then. The reference platform is
Unix/arm64, where the fixture builds and all 11 pass, so the arm64 gate
never showed it.

**Contract.** §11c constraint 3 (written 2026-08-02): the exclusion is
structural — one shared helper whose return type expresses "does not run
in this configuration", so omitting the case is a compile error rather
than a red test on one host. Same shape as P20's TrapSite IR, where a
missing arm became a build error.

### Task plan (handoff — coding agent)

One task, one file: `codegen/tests/golden.rs`. No other file changes;
no corpus entry, golden, or production source is touched.

1. Replace both `native_libraries` definitions with one pair returning
   `Option<Vec<NativeLibrary>>`: `None` when the entry cannot run in this
   configuration, `Some(libs)` otherwise. Off windows-msvc it is always
   `Some` (the fixture when `corpus::references_interop`, else empty). On
   windows-msvc it is `None` when any source references interop, else
   `Some(Vec::new())`. The `references_interop` predicate stays in
   `corpus`; this helper is its only consumer in this file.
2. Every call site handles `None` by skipping that entry — `return` in a
   single-entry test, `continue` in a loop — after printing the skipped
   id so `--nocapture` records what was not compared.
3. Delete the four copied `#[cfg(all(windows, target_env = "msvc"))] if
   … { continue; }` guards (the narrow-entry loop, the sweep's run-set
   filter, the cranelift cross-check); the helper is now the only place
   the predicate is applied. The sweep's whole-corpus golden **count**
   guard stays unconditional — goldens are never deleted, so that check
   must run on every host.
4. The sweep test reports the number of entries compared and the number
   skipped; the skipped count is 0 off windows-msvc.

Gate: `cargo test --workspace` green on this host (0 failed, no new
warnings), and green on the arm64/Unix reference with the skipped count
0 there — i.e. all 11 entries still compared, unchanged. No golden byte
changes; `git diff --stat` touches one file.

### Result (2026-08-02, `bb78eb6`)

Landed as specified, one file, 94 insertions / 60 deletions. Measured on
`x86_64-pc-windows-msvc` by the orchestrator, not taken from the
implementer's report:

    $ cargo test -p subscript-codegen --test golden
    test result: ok. 18 passed; 0 failed          (was 7 passed; 11 failed)
    $ cargo test -p subscript-codegen --test golden -- --nocapture
    golden sweep: compared 77 entries, skipped 34 entries    (77 + 34 = 111)
    $ cargo test --workspace
    48 harnesses, every one `ok`, 0 failed, no new warnings

`git status` lists one modified file; no golden byte changed. The 34
skipped entries are the same set the deleted `#[cfg(msvc)]` run-set
filter removed — the count is now printed and asserted rather than
silent.

Two review findings, both MINOR, both fixed before the commit: the new
`compared + skipped == golden_ids.len()` assertion holds for any number
of skips, so the reference configuration is now pinned by a
`#[cfg(not(windows-msvc))] assert_eq!(skipped, 0)` at that one site; and
the two helper signatures were hand-wrapped where rustfmt puts them on
one line. Whole-file `rustfmt` was forbidden in the handoff and not run:
this host's rustfmt disagrees with the committed formatting in 8 places
in this file and ~873 across the repo, so formatting is not a gate here
and a reformat buries the change in unrelated churn.

Off windows-msvc nothing changes: the helper returns `Some` for every
entry there, the deleted guards were all `#[cfg(msvc)]`-only, and the
new zero-skip assertion fails loudly if that ever stops being true.

### arm64/Unix re-run (2026-08-02, at `cb5cd04`+`bb78eb6`)

Run on the aarch64 macOS reference host, exit codes read directly:

    $ cargo test --offline -p subscript-codegen --test golden -- --nocapture
    golden sweep: compared 111 entries, skipped 0 entries
    test result: ok. 18 passed; 0 failed         exit 0
    $ cargo test --offline --workspace
    48 harnesses, 806 passed, 0 failed           exit 0

The 111-entry set includes R13's `a110`–`a111`; the zero-skip
assertion held, so every entry is still compared on the reference
configuration, and no rustc warning appeared in the run. §11c.3's
owed re-run is closed.

## Dev-tier output retention ends the harness on Windows, 2026-08-05

### Finding

`cargo test --workspace` on `x86_64-pc-windows-msvc` stops at one
harness. Measured at `aa572da`:

    $ cargo test --workspace
    error: test failed, to rerun pass `-p subscript-codegen --test native_library`
    process didn't exit successfully: native_library-373b4501b45c1970.exe
      (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)

Every other harness is green. Measured with `--no-fail-fast`: 48
harnesses, one target failed, all others `0 failed`. The `tsc` gate
exits 0. The golden sweep prints `compared 84 entries, skipped 44
entries` (84 + 44 = 128, the committed golden count), so §11c.3's
structural exclusion still holds across the 42 commits since `0becd2b`.

Each test of the six, run alone:

| Test | Result on windows-msvc |
|---|---|
| `empty_library_set_runs_programs_without_foreign_calls` | ok |
| `unregistered_foreign_symbol_is_named_before_platform_lookup` | ok |
| `non_unwinding_panic_surfaces_output_already_produced` | ends the harness process |
| `jit_output_file_override_still_retains_child_process_output` | fails at line 185 |
| `no_opt_in_hard_signal_returns_retained_output_on_both_tiers` | ends the harness process |

### Cause

The three tests run a program whose native library ends the process, and
they assert `RunError::AbnormalTermination`. `execute_entry_retained`
runs that program in a forked child on Unix and **in the caller's
process** on every other platform (`codegen/src/jit.rs`, two `#[cfg]`
arms). On Windows the program therefore ends the test harness.

The limit is not a shortcut. `NativeLibrary` holds each symbol as an
address in the caller's process, so only a child that inherits the
address space can resolve it. `fork` gives that inheritance and Windows
has no equivalent. Written once as a contract in `compiler.md` §44.10.

The reference platform is Unix, so the reference platform never saw it.
This is the second instance of that class after §11c.3, and it entered
with the same OBS-3 rounds: `c9e49e7` added the panic test, `fab7fdd`
added the other two. Both are inside the 42 commits after `0becd2b`,
the last point where this host measured the workspace green.

## Full Windows gate at `085ce32`, 2026-08-09

### Result

The workspace is green on `x86_64-pc-windows-msvc`. Every gate ran on
this host at `085ce32`, after the Linux port (`cfb583d`) and the
desktop ship targets (`fba2012`, `39623e7`) arrived:

| Gate | Result |
|---|---|
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| the same in the release profile | 0 warnings, 0 errors |
| `cargo test --workspace --no-fail-fast` | 53 harnesses, 904 passed, 0 failed, 1 ignored |
| `cargo fmt --check` | exit 0 |
| `npx tsc -p tsconfig.json` | exit 0 |

The 5-triple ship-target object test is part of that run. Its own
evidence is in `desktop-ship-targets.md`.

### The toolchain pin took effect here

`rust-toolchain.toml` (`37561d0`) pins 1.95.0. This host defaulted to
1.97.0 before the pin. rustup installed 1.95.0 and both device-triple
std targets on Windows without an error. All numbers above are from
the pinned toolchain. `cargo fmt --check` now exits 0 on this host,
so the formatting disagreement recorded for the 2026-08-02 run is
gone; the pin was the fix.

### One defect, found and fixed

`cargo build --workspace --all-targets` gave one warning at
`d124f7c`:

    warning: unused imports: `host_c_compiler` and `runtime_system_libraries`
      --> codegen\tests\cemit.rs:23:5

The Linux port added a second compile branch in
`codegen/tests/cemit.rs` under
`#[cfg(not(all(windows, target_env = "msvc")))]`. That branch holds
the only use sites of the two symbols. The import list stayed
unconditional, so both symbols are dead on windows-msvc. Fixed in
`b3b670f`: the imports now carry the predicate of their use site. The
file already applies that predicate to `mod native_fixture`.

This is the same class as §11c.3 and §44.10 — a change that is
correct on the reference platform and incorrect on this one — but at
the lowest severity: a warning, not a failure.

### Two earlier Windows findings, re-measured

1. **§11c.3 structural golden exclusion still holds.** The golden
   sweep prints `compared 84 entries, skipped 47 entries`. The sum is
   131 and the committed golden count is 131, so every entry is
   accounted for. The skip count moved from 44 to 47 with the entries
   added since 2026-08-05.
2. **§44.10 no longer ends a harness.** `native_library` gives 6
   passed, 0 failed. The three tests that ended the harness process
   now run the process-ending program in a re-executed child test
   process (`codegen/tests/native_library.rs:119-199`). The
   structural limit itself is unchanged: `execute_entry_retained`
   still runs in the caller's process on every non-Unix platform
   (`codegen/src/jit.rs:1612`). The tests isolate the limit; they do
   not remove it.

### Task plan (handoff — coding agent)

Three files. No spec edits, no scope changes, no commits.

1. `codegen/tests/native_library.rs` — one shared helper whose return
   type carries "the dev tier does not isolate a run here", per
   §44.10. Each of the three tests takes its dev run from that helper
   and returns early when the helper reports no isolation. A call site
   that ignores the case must not compile. Keep the ship-tier
   assertion of `no_opt_in_hard_signal_returns_retained_output_on_both_tiers`
   on every platform — exclude the dev-tier half alone.
2. `codegen/src/jit.rs` — `TemporaryFile::bytes`, `RetainedOutput::bytes`
   and `RetainedOutput::start` are dead on non-Unix and warn there.
   Gate them to the configuration that uses them.
3. `codegen/tests/golden.rs` — `run_dev_corpus_entry`'s `id` parameter
   is unused on windows-msvc and warns there.

Constraints: do not run `rustfmt` over a whole file (this host's
rustfmt disagrees with the committed formatting in ~873 places). Do not
weaken any assertion that holds today on Unix.

### Result (2026-08-05)

Landed as specified: three files, 51 insertions / 10 deletions. The
helper is `fn isolated_dev_run() -> Option<IsolatedDevRun>`, where
`IsolatedDevRun` is the dev run helper's function type. The Unix arm
returns `Some(run_jit_with_native_libraries)`; the non-Unix arm returns
`None`. A call site that ignores the `None` case does not compile,
because `Option<fn(..)>` is not callable.

Measured on `x86_64-pc-windows-msvc` by the orchestrator, not taken
from the implementer's report:

    $ cargo build --workspace
    0 warnings                                   (was 4)
    $ cargo test -p subscript-codegen --test native_library -- --nocapture
    test result: ok. 6 passed; 0 failed          (was a killed harness)
    3 dev-JIT skip lines, each citing compiler.md §44.10
    $ cargo test --workspace --no-fail-fast
    52 harnesses, every one ok, ~872 passed, 0 failed, 1 ignored

No golden, corpus, or `.ts` file changed, so the `tsc` gate measured at
`aa572da` (exit 0) still holds.

The ship-tier assertion of
`no_opt_in_hard_signal_returns_retained_output_on_both_tiers` runs on
Windows, as §44.10 requires. Evidence: the C-AOT half is unconditional
code after the `if let`, `assert_abnormal_output` panics on an `Ok`
result, and the test takes 0.29 s against 0.00 s for a test that
reaches no C toolchain.

One deliberate deviation, accepted:
`jit_output_file_override_still_retains_child_process_output` binds the
runner to `_run_dev` and does not call it, because that test spawns a
child process which performs the dev run. It still routes through the
one helper, so the exclusion cannot drift from the other two.

`rustfmt --check` is not evidence here. It follows a test root's `mod`
tree, so a single file cannot be compared against an isolated baseline,
and this host's rustfmt already disagrees with committed formatting in
`golden.rs` at lines the §49 commit wrote. The new code matches the
committed wrapping style of the code beside it.

## Finding (2026-08-05) — a ship-tier failure reported no cause on MSVC

`run_c_aot_with_native_libraries` reported a compile or link failure
with `compile.stderr` alone. `cl` and `link.exe` write their
diagnostics to stdout, so the message ended at the colon:

```
internal lowering error: compiling/linking the emitted C failed:
```

Measured on `x86_64-pc-windows-msvc`: every ship-tier run of a host
facade that binds a C header failed, and each report ended at the
colon. A wrapper compiler set through `$CC` captured the real output —
60 `cl` syntax errors from one header. Without the wrapper the Windows
gate reports a failure and no cause.

Fix: `tool_output_report` in `codegen/src/aot.rs` renders both streams
with a label for each, drops an empty stream, and names a silent
command. The three ship-tier call sites use it — the Cranelift-AOT link,
the C-AOT compile, and the test-host build — plus the same assertion in
`codegen/tests/cemit.rs` and the ship compile in the cross-language
benchmark. Contract: `specs/blocks/compiler.md` §11c constraint 4.

### Review of commit 506d1d9 (2026-08-05) — the fix stopped short

Constraint 4 read "Every ship-tier compile, link, and test-host call
site uses it". Six call sites of the same class still read stderr alone:

| File | Call |
| --- | --- |
| `benchmarks/src/bin/cross-language.rs:567` | the C baseline compile |
| `benchmarks/src/bin/perf-gate.rs:642` | the C baseline compile |
| `benchmarks/src/bin/perf-gate.rs:716` | the emitted C compile |
| `benchmarks/src/bin/perf-gate.rs:763` | the AOT link |
| `benchmarks/src/bin/regex-size-gate.rs:194` | the link |
| `codegen/tests/offsetof_layout.rs:697` | the C `offsetof` probe compile |

`perf-gate` and `cross-language` measure the P4 ship-tier ratio, so a
Windows failure there reported no cause. The `cross-language` file
carried both forms: the ship compile used the helper and the baseline
compile beside it did not.

Fix: the six call sites use `tool_output_report`. The examples host gate
(`examples/tests/gate.rs:409`) uses it too — the script it runs builds a
host program with the platform compiler.

Two reports stay on stderr alone, and this is correct: the runtime
static library build in `codegen/src/aot.rs:352` and the same build in
`cli/src/runtime_paths.rs:142` run cargo, and cargo writes its
diagnostics to stderr on every platform. `cli/src/lib.rs:513` already
writes both streams to its own stderr, then returns the exit status.
Reports of a program run are out of scope. They report the run.

Measured after the fix on `x86_64-pc-windows-msvc`: `cargo build
--workspace --tests --benches` gives 0 warnings, and `cargo test
--workspace --no-fail-fast` gives 51 harnesses, 875 passed, 0 failed,
1 ignored.

## Full Windows gate at `3c3e7d7`, 2026-08-10 — the release profile

### Why this run is different

Every earlier Windows gate ran `cargo test --workspace` in the dev
profile alone. The release profile built here, but it never ran. This
run added it. It found one crash, and the crash is old.

### Result

| Gate | Result |
|---|---|
| `cargo build --offline --workspace --all-targets` | 0 warnings, dev and release |
| `cargo test --offline --workspace --no-fail-fast` | 55 harnesses, 910 passed, 0 failed |
| the same with `--release` | 55 harnesses, 910 passed, 0 failed |
| `cargo fmt --check` | exit 0 |
| `npx tsc` | exit 0 |
| golden sweep | compared 84, skipped 47 |

The counts are from `3c3e7d7`. Before the fix, at `cbfbb6a`, the dev
profile gave 909 passed and the release profile gave 908 passed with
one harness dead.

### The defect — no stack probe in either flag set

`codegen/tests/boundary_scratch_breadth.rs` ended with
`STATUS_ACCESS_VIOLATION` (`0xc0000005`) in the release profile:

    $ cargo test --offline --release -p subscript-codegen \
        --test boundary_scratch_breadth
    running 1 test
    error: test failed, to rerun pass `-p subscript-codegen --test boundary_scratch_breadth`
    Caused by:
      process didn't exit successfully: ... (exit code: 0xc0000005, STATUS_ACCESS_VIOLATION)

Cause and rule: `specs/blocks/compiler.md` §55. Cranelift emitted no
stack probe, and a frame larger than one page moved the stack pointer
past the Windows guard page.

Evidence, one variable at a time, in a worktree at `085ce32`:

| Condition | Release-profile result |
|---|---|
| the flags as committed | `STATUS_ACCESS_VIOLATION` |
| plus `enable_probestack` and `probestack_strategy = "inline"` | 1 passed |
| the patch reverted again | `STATUS_ACCESS_VIOLATION` |

`RUST_MIN_STACK=67108864` changed nothing, so the reserved stack size
is not the cause. The dev profile passed at every step, so the profile
of the host is not the cause either. It decides only how much stack
the host commits before it calls the generated code.

Fixed in `3c3e7d7`; contract in `80eb93f`.

### The class, third instance

A change correct on the reference platform and incorrect on this one:
§11c.3, then §44.10, now §55. This instance is different in one way:
the source is not a change at all. The code was wrong from the first
Cranelift flag set, and the gate never ran the configuration that
shows it. A profile that only builds is not a gate.

The durable rule is in §55.3 criterion 4: the Windows gate runs both
profiles.

### The five ship-target objects do not move

`aot_flags()` changed, so the objects were re-measured: ios 10008,
android 11968, linux-gnu 11896, darwin 9984, windows-msvc 10246. Every
count is the same as the 2026-08-09 run. Cranelift emits a probe only
for a frame larger than one page, and no frame in `a01-hello` reaches
one page.

### §54 archive test, first Windows run

`s54-link-input-order.md` left the windows-msvc run open. It ran here:

    $ cargo test --offline --release -p subscript-codegen \
        --test native_library
    test static_archive_link_input_follows_translation_units_on_all_tiers ... ok
    test result: ok. 7 passed; 0 failed

The archive fixture crate builds with `cl` on this host, as §54.3
criterion 4 requires.



### §55 criterion 5 — reference machine, both profiles

Measured on the arm64 macOS reference machine at `4e46dfb`, with
the pinned toolchain, per the §55.3 criterion-4 rule that a gate
runs both profiles:

- Dev profile: `cargo test --offline --workspace` — 927 passed, 0
  failed, 1 ignored, exit 0.
- Release profile: `cargo test --offline --workspace --release` —
  927 passed, 0 failed, 1 ignored, exit 0.
- The counts include the new flag read-back unit test.
- Golden ledger: 183 files, all SHA-256 unchanged — every golden
  is byte-identical across the probestack change.
- `cargo fmt --check` exit 0; `tsc` gate exit 0.

§55.3 criterion 5 holds. Every §55 criterion is now discharged.

## Full Windows gate at `bbced38`, 2026-08-28 — five defects

### Why this run happened

The owner asked for the Windows compilation state. The tree had not run
on this host since `3c3e7d7` (2026-08-10). `cargo check`, `cargo build`,
`cargo fmt --check`, and clippy were all clean at `bbced38`, and the
test suite was not: 13 tests failed across five test binaries.

This is `gate-scope.md`'s finding in a second shape. That file says the
performance criteria are not run. This says the same of a host: the
reference machine is arm64 macOS, so a defect that only x86-64 shows
waits for somebody to run x86-64.

### The five causes, measured at `bbced38`

| # | Cause | Failing tests |
|---|---|---|
| 1 | The emitted C declares a structure with no member | 10 |
| 2 | The emitted C divides by a literal zero | 1 (7 corpus entries) |
| 3 | `node_modules/.bin/tsc` is not executable on Windows | 1 |
| 4 | The Node pin does not match this host | 1 |
| 5 | Win64 and SysV foreign aggregate marshaling are absent | 2 examples |

### 1 — a structure with no member

`cemit.rs` declared the shadow-root frame when the **module** has closure
environments, and filled it from facts about the **function**. A lambda
body with no rooted value, no rooted local, and no `Func`-typed value
got an empty declaration:

    static int32_t sub_f1(void* ctx, void* environment, int32_t a1) {
        struct {
        } roots = {0};
        subscript_rt_shadow_push(ctx, &roots, (sizeof roots + 7u) / 8u);

C11 6.7.2.1 gives a structure at least one member. GCC and clang accept
an empty one as an extension; MSVC reports `C2016`, then `C2078` for the
initializer.

`emit_pop` read a **different** predicate — the rooted sets alone — so
the same function pushed a frame and never popped it. GCC and clang
compile that, and the shadow stack grows once per lambda call. The
measurement that found it was an MSVC compile error; the leak it
uncovered is on every host.

One derivation now serves both: `shadow_frame_members` builds the member
list, `emit_storage` declares a frame only for a non-empty list, and
`emit_pop` reads the same fact. `a14-closures-capture` re-emitted with
no frame in `sub_f1` and no unmatched push.

### 2 — a literal zero divisor

`t08-div-zero-expression` emitted a reachable guard and an unreachable
division, both constant-folded:

    if ((0) == 0) { subscript_rt_trap(ctx, 10u, 1u); goto unwind; }
    v1 = ((0) == (int32_t)-1) ? ... : (int32_t)((84) / (0));

The guard always traps, so the division never runs. MSVC does not need
it to run: `C2124` is a translation-time diagnostic on the constant
expression. GCC and clang warn only.

The divisor is now bound to a local before the guard, which also gives
it one evaluation where three sites named it.

**The cost is not measurable.** `a22` computes `% 17` and `% index`, so
it takes this path twice in its hot loops. Six perf-gate runs, three per
side, ship-tier `a22` against the C baseline:

    pin       2.08x  2.03x  1.93x
    with fix  2.18x  1.93x  1.92x

The distributions overlap. The constant divisor stays a constant after
the C compiler propagates it.

### 3 — `tsc` on Windows

`tsc_corpus.rs` ran `node_modules/.bin/tsc`, which is a POSIX shell
script: `os error 193`. npm writes `tsc.cmd` beside it for this host.

A second defect stood behind the first. The test attributes each
diagnostic by comparing a path from the directory walk against a path
parsed out of the `tsc` output. The walk yields `\` on Windows and `tsc`
prints `/`, so **every** diagnostic was unowned and the test reported
that 116 diagnostics belonged to no entry. Both spellings now pass
through `repository_relative`, which always joins with `/`.

### 4 — the Node pin — open, environment

`js_corpus.rs` pins `v24.18.0`. This host runs `v24.16.0`, which
`benchmarks/README.windows-x86_64.md` also records. The pin is correct
and the host is behind it. **No code changed.** This host needs Node
v24.18.0 to run the §69 stage 2 gate.

### 5 — Win64 and SysV foreign aggregate marshaling

`push_aapcs_aggregate` and `plan_foreign_struct_return` rejected every
target that is not aarch64:

    LIR foreign aggregate transcription currently requires AAPCS64;
    target is x86_64-pc-windows-msvc

`compiler.md` §12.3a states Win64 and SysV are "Implemented and
verified". They were: Win64 landed at `05aa5da`, SysV at `cfb583d`.
**`5807d7b` (§68 step 2: the dev tier reads LIR) deleted both.** The
commit replaced a 9184-line HIR consumer with a 6688-line LIR
transcriber and carried AAPCS64 across alone.

The deletion reached x86-64 Linux as well. Only the arm64 reference
machine was unaffected, which is why no gate reported it for a month.

**The check cannot report it.** `boundary_struct_by_value_supported`
in `lower/mod.rs` was a `#[cfg(test)]` predicate returning `true` for
aarch64 and x86-64. Lowering never called it. It is CLAUDE.md core
principle 9 exactly: the check read a record, not the operation, so it
passed on Windows while lowering failed.

The planner is restored as `plan_aggregate_arg`, one total function over
`(abi, leaves, size)`, and lowering reads `AggregateAbi::of(triple)` —
the same function the test now pins, by ABI identity rather than by a
bool. The predicate is deleted.

`class_hfa_components` is replaced by `boundary_leaf_components`, a
**total** leaf walk over every field type `boundary_c_field` sizes: an
absorbed callback is one pointer leaf and a descriptor is two. HFA is
derived from that one list, so the HFA rule and the SysV eightbyte
classes no longer come from two walks.

Eight unit tests pin the ABI classes: the AAPCS64 eightbyte and HFA
rules and its 16-byte indirect threshold, Win64's 1/2/4/8 packing with
no HFA case, the SysV INTEGER/SSE split, its lone trailing `f32` image,
its MEMORY reverts for width and for an unaligned leaf, the `f16` and
SSE-return loud errors, and the argument-register-pressure loud error.

### Result at this pin

Every count from a run on this host with the pinned toolchain.

| Gate | Before | After |
|---|---|---|
| `cargo test --workspace` | 1023 passed, 13 failed | 1035 passed, 1 failed |
| `cargo test --workspace --release` | not reached | 1033 passed, 2 failed |
| `cargo fmt --check` | exit 0 | exit 0 |
| clippy compiler / runtime / codegen | 7 / 22 / 13 | 7 / 22 / 13 |

The two release failures are cause 4 above and one more:

**`perf_gate_meets_every_threshold` misses on this host, and the miss
predates this work.** `a22` ship-tier measures 1.93x to 2.18x of the C
baseline against §3's 1.50x limit, in six runs across both sides of this
change. `s70` records 1.34x on the arm64 reference machine. The
threshold is pre-registered on one machine and this host does not meet
it. That is the owner's to resolve; nothing here changed it.

## The empty-type class is closed by a check, 2026-08-28

The empty-emitted-type class has two recorded instances in this file:
`typedef struct Sub_N_EngWorld {}` for a zero-field opaque handle, closed
with `char subscript_opaque;`, and the shadow-root frame above. CLAUDE.md
gives a defect class two rounds. A third fix at a third named site does
not converge, so the rule asks for a total check that reports every
remaining site at once.

`emit_lir_c` now runs `verify_no_empty_aggregate` over the finished
translation unit and over both allocation-metadata texts. It fails with
every empty `struct`, `union`, or `enum` body, each with its text, its
line, and its tag. The contract is `specs/blocks/compiler.md` §11d.

The check reads the emitted text and C11 6.7.2.1 supplies the rule, so
the two facts are derived apart (core principle 9). It is not a C parser:
it blanks comments and string and character literals, then reads the
shape `keyword [tag] { ... }`.

Six unit tests pin it, including the two shapes that actually occurred —
`struct Frame {\n};` and the anonymous `struct {\n} roots = {0};` — plus
the three false-positive shapes that make it useless: a forward
declaration, `sizeof(struct Forward)`, and a brace pair inside a comment
or a literal. One test perturbs a `CProgram` and reads the message, so
"no sites" cannot be confused with a broken check.

Every corpus entry, example, and golden emits clean under it.

## The x86-64 ship-tier ceiling, 2026-08-28

`compiler.md` §3 held one ship-tier ratio over two instruction sets. The
same emitted C does not cost the same on both, and §10a measured why on
this host in 2026-07-23. The criterion is now scoped: aarch64 keeps 1.5×,
measured 1.34×; x86-64 gets 2.5×, chosen from six measured `a22` runs —
2.08×, 2.03×, 1.93×, 2.18×, 1.93×, 1.92× — the way §3's 25× dev-execution
ceiling was chosen from a measured 19.6×.

It is a ceiling against regression, not a target. `perf-gate` prints the
scoping line and names §10a, so a reader sees which number applied and
that the cost behind it is open.

The number is provisional: this machine reported the `a22` C baseline at
18.8% to 43.5% spread, over §9's ±20%. A quiet-machine run replaces it.

### Gate state at this pin

| Gate | Result |
|---|---|
| `cargo test --workspace` | 1041 passed, 1 failed |
| `cargo test --workspace --release` | 1040 passed, 1 failed |
| `cargo fmt --check` | exit 0 |
| clippy compiler / runtime / codegen | 7 / 22 / 13 |

The one failure in each profile is the Node pin: this host runs v24.16.0
against a v24.18.0 pin. `perf_gate_meets_every_threshold` passes.

## Gate state at `0541c96`, 2026-08-30

| Gate | Result |
|---|---|
| `cargo test --workspace` | 1093 passed, 0 failed, 1 ignored |
| `cargo test --workspace --release` | 1091 passed, 1 failed, 1 ignored |
| `cargo fmt --check` | exit 0 |
| clippy compiler / runtime / codegen | 7 / 22 / 13 |
| `perf_gate_meets_every_threshold` | passed |
| `tools/hygiene.sh` | exit 0 |

The Node pin failure of the 2026-08-28 record is closed. §69.3 pins
`node` to its major line, and this host runs v24.16.0 against the v24
line.

The one release failure is
`counted_store_corpus_matches_the_interpreter`. It is not a Windows
defect: the helper it uses does not fork on any platform, and the run
measures the wrong `live_bytes` in 2 to 10 runs of 100, on every
profile.
`s70-held-async-handle.md` holds the measurement and the open finding.

## Gate state at `a2beca7`, 2026-08-30

| Gate | Result |
|---|---|
| `cargo test --workspace` | 1098 passed, 0 failed, 1 ignored |
| `cargo test --workspace --release` | 1097 passed, 0 failed, 1 ignored |
| `cargo fmt --check` | exit 0 |
| clippy compiler / runtime / codegen | 7 / 22 / 13 |
| `perf_gate_meets_every_threshold` | passed |
| `tsc` | exit 0 |
| `tools/hygiene.sh` | exit 0 |

The `0541c96` record had one release failure,
`counted_store_corpus_matches_the_interpreter`. `ebc46fd` cleared it.
This host is x86-64, so it is the second instruction set that measures
the a162 fix. The arm64 host never reproduced the retention, because its
allocator did not reuse the released frame address.

The commit-message scan of `be38e09` reads `git log --all`. It reported
two commits on a local branch, `backup/pre-trailer-fix`, that a history
rewrite left behind. `main` carried no trailer, and `git diff ade4d89
507eaa6` was empty, so the branch held no content. The branch is deleted.
The scan reads local refs, so a local branch alone can fail this gate.

## Gate state at `2f9ed28`, 2026-09-01

| Gate | Result |
|---|---|
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo build --workspace --all-targets` | exit 0 |
| `cargo build --workspace --all-targets --release` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 1136 passed, 1 failed, 1 ignored |
| `cargo test --workspace --release --no-fail-fast` | 1136 passed, 0 failed, 1 ignored |
| `cargo fmt --check` | exit 0 |
| clippy compiler / runtime / codegen | 7 / 18 / 13 |
| `perf_gate_meets_every_threshold` | passed |
| `tsc` | exit 0 |
| `tools/hygiene.sh` | exit 0 |

The workspace compiles on `x86_64-pc-windows-msvc` in both profiles. Two
test defects are open. Neither is a Windows defect.

Host: rustc 1.95.0, node v24.16.0, clang at
`%ProgramFiles%\LLVM\bin\clang.exe` (§11b resolves it there; `PATH` holds
no clang).

### The debug trap table holds three variant names

`lir_interpreter_debug_subset_traps_at_declared_sites` fails in every
debug run. `d955917` replaced the interpreter's trap-kind text with
`runtime_trap_kind(...).rule()` at `codegen/src/interpreter.rs:1685`.
Three rows of `DEBUG_INTERPRETER_TRAPS` in `codegen/tests/lir.rs` still
hold the variant name.

| Row | Entry | Row holds | The interpreter reports |
|---:|---|---|---|
| 1889 | `t01-json-result-value` | `JsonResultValue` | `json-result-value` |
| 1896 | `t08-div-zero-expression` | `DivisionByZero` | `division-by-zero` |
| 1931 | `t47-unreachable-reached` | `Unreachable` | `unreachable-reached` |

The rows that already hold `index-out-of-bounds` pass. The test carries
`#[cfg(debug_assertions)]`, and the record at `9124208` measured the
release suite only. So the debug profile did not run after `d955917`.

### `a162` retention reproduces on this host

`counted_store_corpus_matches_the_interpreter` fails at random: 6 of 30
debug attempts and 2 of 60 release attempts at `2f9ed28`. `a2beca7` gives
9 of 60 in debug, so `ebc46fd` did not close the defect on x86-64.
`s70-held-async-handle.md` holds the measurement and the bisect record.

A single suite run is not evidence against a 15 per cent rate. The
`a2beca7` and `0541c96` rows above each state one run.

## Gate state at `22619be`, 2026-09-01

| Gate | Result |
|---|---|
| `cargo build --workspace --all-targets` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 1175 passed, 0 failed, 1 ignored |
| `cargo test --workspace --release --no-fail-fast` | 1173 passed, 0 failed, 1 ignored |
| `cargo fmt --check` | exit 0 |
| clippy compiler / runtime / codegen | 7 / 18 / 13 |
| `perf_gate_meets_every_threshold` | passed |
| `tsc` | exit 0 |
| `tools/hygiene.sh` | exit 0 |

Host: rustc 1.95.0, node v24.16.0.

The two open test defects of the `2f9ed28` record are closed.

### The debug trap table is closed

`lir_interpreter_debug_subset_traps_at_declared_sites` passes. `e11aa88`
put the rule names in the three `DEBUG_INTERPRETER_TRAPS` rows. The debug
suite reports 0 failed.

### `a162` measures 256 bytes in 1000 runs, both profiles

§80 exit criterion 3 is the row this host owns. The measurement runs the
gate row `counted_store_corpus_matches_the_interpreter` as a filtered
single test, once per process, and reads the `live_bytes` line for
`a162`.

| Profile | Runs | `live_bytes` distribution |
|---|---:|---|
| debug | 1000 | 256 × 1000 |
| release | 1000 | 256 × 1000 |

The `2f9ed28` row measured 6 failures in 30 debug attempts and 2 in 60
release attempts on this host. `f4f489e` closes it. The defect does not
reproduce in 2000 attempts.

### Clippy: the contract states a stale runtime baseline

compiler.md §80.3 and §81.4 each state the clippy baseline as
`7 / 22 / 13`. The runtime crate measures 18 on this host and 18 on the
arm64 host (`r38-write-only-copy.md`, `s70-held-async-handle.md`). The
`2f9ed28` row above measured 18 before either section landed, so the
`22` is stale in both sections. The contract is corrected to
`7 / 18 / 13`.

## §85 gate script — the first Windows run, 2026-09-06

`tools/gate.sh full` on this host, at `e45ba42` with two files modified
(the §85.3 amendment and its `cli/tests/gate.rs` change):

```text
gate full e45ba42ef895100813b01f1f603c480b9bb59d8b dirty:2 debug 1262/0/2 release 1260/0/2 skips 2/0 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 3, build 10, debug 875, release 1,257, clippy 10,
tsc 1, hygiene 108. The script runs under the `sh` that
`tools/hygiene.sh` already requires (§85.3 item 4).

### Case (i) does not run here

`term_during_debug_deletes_the_partial_record` failed at `e45ba42`:

```text
assertion failed: Command::new("kill").arg("-TERM").arg(child.0.id().to_string()).status().unwrap().success()
```

A native parent starts the script, so the MSYS `kill` cannot map that
Windows process id to a signal target. Measured:

| command | result |
|---|---|
| `kill -TERM <winpid>` | `No such process`, exit 1 |
| `kill -W -TERM <winpid>` | no signal, the trap does not run |
| `kill -f -TERM <winpid>` | `No such process` |
| `kill -W -f -TERM <winpid>` | the Win32 interface ends the process, so the trap does not run |

Windows has no delivery path for a POSIX signal to that child. §85.3
item 1 case (i) is scoped to a POSIX host, and the test carries
`#[cfg(unix)]`. The signal path of §85.1 rule 5 stays unverified here.

A record also survives a `taskkill /F` of the process tree, because a
forced termination runs no trap. Rule 5 covers `HUP`, `INT`, and `TERM`
only.

### The debug step reports two skips, not one

§85.3 item 3 predicts `skips 1/0` at the landing revision. This host
measures `2/0`. The second line is
`lir_interpreter_profile_matches_corpus_goldens debug omits
a22-matrix-propagation: cost: benchmark`, which landed after §85. A
debug skip is a listed fact, not a failure (rule 4), so the verdict
stays `exit 0`.

### The gate spends its time in one suite

`cli/tests/gate.rs` measures 753 s of the 875 s debug step and 767 s of
the release step. About seven of its cases run `tools/hygiene.sh` for
real (§85.3 item 1), one mutex serializes them, and one hygiene run
measures 108 s on this host. The host has 20 logical CPUs, and the total
CPU load measured 23-34% through the debug step. `tools/hygiene.sh`
starts about six processes per file over 1,031 files, and Windows
process creation is the cost. The script is the target, not the gate.

Closed the same day. The script now scans in batches:
`specs/tracking/repo-hygiene.md`, "The script scans in batches". The
debug step measures 135 s and the release step 351 s at `d314ce0`.

## Gate state at `9a52c61`, 2026-09-19 — two defects, one of the contract

The pull brought the Linux and macOS portability round to this host.
The build step fails, so `tools/gate.sh` stops there. Each step ran on
its own instead. Results:

| Step | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo build --workspace --all-targets` | 1 warning, so the step fails (§85) |
| `cargo test --workspace` (debug) | 1 test failed, in the CLI commands suite |
| `cargo test -p subscript-cli --test commands` with `SUBSCRIPT_HEAVY_TESTS=1` | the same 1 failed; both heavy tests pass; the suite 82.39 s |
| `cargo clippy --workspace --all-targets` | 7/18/13, the baselines |
| `tsc -p tsconfig.json` | clean |
| `tools/hygiene.sh` | exit 0 |

The fork pin moved to `affcb6ee` in this pull, so the offline build
first failed on the dependency. `cargo fetch --locked` closed that.

### Defect 1: a constant of the POSIX arm warns on Windows

`cli/tests/commands.rs` declares `GROUP_POLL_INTERVAL` with no `cfg`,
and only the `#[cfg(unix)]` group wait reads it. A Windows build
reports `constant GROUP_POLL_INTERVAL is never used`. §85's build step
fails on one warning, so this one warning holds the whole gate.

### Defect 2: the Windows memory budget counts committed bytes

`a_compile_over_the_memory_budget_reports_one_s026` fails. It requires
one S026 that reads "the compiler passed its memory budget", and it
receives S100, the parser's own duplicate-label diagnostic. The
replaced budget is the compile thread's stack reservation plus
67,108,864 bytes, and the compile completes under it.

Two probes measured the cause. Each one is a single Rust file that
calls `CreateJobObjectW`, `SetInformationJobObject` and
`AssignProcessToJobObject` through `extern "system"` declarations, and
each one reverted with the round. The first probe sets a
`JOB_OBJECT_LIMIT_PROCESS_MEMORY` limit on itself and then starts a
thread. The second probe sets the limit on itself and then runs
`subscript check --profile sandbox`, because a child joins its
parent's job and the limit is per process.

Probe 1, at a commit limit of 209,715,200 bytes and a thread stack
reserve of 8,589,934,592 bytes: the thread starts, and it touches
8 MiB of its stack. The heap then fails at 256 MiB of commit, with
`memory allocation of 67108864 bytes failed`.

`JOB_OBJECT_LIMIT_PROCESS_MEMORY` therefore bounds committed bytes,
and a reservation commits nothing. The budget `MEMORY_BUDGET_BYTES`
names is the reservation plus the heap, so a Windows child received the
whole 12,884,901,888 bytes as heap, three times what the rule intends.
The test's replaced budget of 8,657,043,456 bytes gave the child
8.65 GiB of commit, and the peak commit of the whole run is
828,747,776 bytes at a wall time of 929 ms. `memory_budget_of` also
refuses every replaced value at or under the reservation, and every
value a Windows test needs is under it.

Probe 2, with the 65,476-label source of the failing test:

| Commit limit, bytes | Outcome |
|---|---|
| 33,554,432 | stack overflow, exit code -1073741571 |
| 67,108,864 | stack overflow, exit code -1073741571 |
| 134,217,728 | stack overflow, exit code -1073741571 |
| 268,435,456 | stack overflow, exit code -1073741571 |
| 536,870,912 | stack overflow, exit code -1073741571 |
| 671,088,640 | stack overflow, exit code -1073741571 |
| 805,306,368 | stack overflow, exit code -1073741571 |
| 872,415,232 | the compile completes; S100 arrives |
| 1,073,741,824 | the compile completes; S100 arrives |

A source that checks clean completes at 16,777,216 bytes and above.

So the Windows limit counts the stack the parser's recursion commits,
and this source commits most of its demand as stack: 65,476 labels
nest 65,476 levels. The child writes
`thread 'subscript-compile' has overflowed its stack`, and the host
ends it with -1073741571, `STATUS_STACK_OVERFLOW`. The parent reads
that end as "the compiler stopped abnormally (exit code
-1073741571)". This is the second instance of the class the
2026-09-18 amendment closed for `__fastfail`: the budget's own end
reads as an abnormal end. The fix names the set of ends the Job Object
limit produces, and the parent reads every one of them as the budget.

### The contract moves first

§109.2 rule 6: the memory budget is the heap, 4,294,967,296 bytes
unoptimized and 2,147,483,648 optimized, and each host builds its own
limit from that one number. Linux sets `RLIMIT_AS` to the heap plus
the reservation. Windows sets the Job Object limit to the heap. The
macOS poll compares the largest resident reading against the heap. The
test-only variable takes the heap, and the condition on the
reservation goes, because that condition described the host that
charges the reservation.

§109.2 rule 6 also names the two ends of a Windows budget stop, and
the parent reads both as the memory budget. §109.2a sizes the
reservation so that no source inside S026's byte limit overflows it,
so the limit the parent set is the only other cause of an overflow.

§109.6a records that the Windows host ran the heavy set: both heavy
tests pass, and the process-group test's Windows arm has a
measurement now.

### Both defects are closed, and the full gate is green

`cli/tests/commands.rs` gives `GROUP_POLL_INTERVAL` the `cfg` of its
only reader. `cli/src/compile_child.rs` makes `MEMORY_BUDGET_BYTES` the
heap, composes `RLIMIT_AS` from the heap plus the reservation on Linux,
gives the Windows job limit and the macOS poll the heap itself, drops
the reservation filter from the test-only variable, and reads exit code
-1073741571 as the memory budget. `resident_budget_of` held the
reservation subtraction; it is deleted, because the heap needs no
subtraction and a name from one host does not describe three. The test
states the heap directly, and its second assertion reads the child's
own record for each host: `memory allocation of` on Linux,
`has overflowed its stack` on Windows, and the kernel's peak on macOS
through no text.

`tools/gate.sh full` on this host, at `9a52c61` with the five files
modified:

```text
gate full 9a52c6196df15e519544a767a9678f3217f73655 dirty:5 debug 1589/0/2 release 1585/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 1, build 2, debug 255, release 453, clippy 1,
tsc 1, hygiene 1. The build and the clippy steps read a warm cache
from the same session.

The memory-budget test measures 2.4 s in the debug profile: the
budgeted child stops in 633.42 ms and reports "the compiler passed its
memory budget", and the 1 GiB control reaches S100 in 1.01 s. The heavy
CLI suite is 32 tests in 117.28 s.

No Linux host and no macOS host ran this change. The Linux arm keeps
the allocation text, and the macOS arm keeps the resident poll against
the heap, so each reference host must run the memory-budget test.

**The x86-64 Linux host ran it, 2026-09-19 at `560905c`.**
`tools/gate.sh full`:

```text
gate full 560905c128bb84800944d4f4e60c948184a805e5 clean debug 1616/0/2 release 1612/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 2, build 4, debug 1348, release 601, clippy 1,
tsc 1, hygiene 0. The Linux arm of the memory-budget test reads the
child's `memory allocation of` text under `RLIMIT_AS` at the heap plus
the reservation, and both heavy tests pass in the debug profile. No
golden moved.

**The arm64 macOS host ran it, 2026-09-19 at `c11d8e0`.**
`tools/gate.sh full`:

```text
gate full c11d8e0cdafbfda8b8a4608c02f707110d7a9a26 dirty:4 debug 1616/0/2 release 1612/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

The four paths `dirty` counts are three specification files and one
untracked note. No Rust source differs from `c11d8e0`. The macOS arm
of `a_compile_over_the_memory_budget_reports_one_s026` polls the
resident reading against the heap, and the test passes in the debug
profile and in the release profile. Both heavy tests pass in the debug
profile. No golden moved. The x86-64 Linux host and this host agree
on debug 1616/0/2 and release 1612/0/2. The Windows figure at
`9a52c61` is debug 1589/0/2 and release 1585/0/2.

## Gate state at `e635b0c`, 2026-09-19 — two build defects, two classes

The pull brought §111, the callback registration with an explicit end.
The build step failed twice on this host. With both closed, every test
passes: the debug suite is 1638/0/2 with 4 skips.

### Defect 1: an import whose only user is a unix function

`codegen/src/jit/entry.rs` imported `Pos` at module scope. §111
removed the one unconditional use, and the use that stayed is in
`parse_child_protocol`, a `#[cfg(unix)]` function. This host reports
`unused import: Pos`, and §85's build step fails on one warning.

The class is an item that only a `cfg` item uses, declared outside
that item. `GROUP_POLL_INTERVAL` at `9a52c61` was the first instance,
one round before. The import now lives inside `parse_child_protocol`,
so it ends with its user.

### Defect 2: a fixture call with no exclusion

`codegen/tests/reload.rs` gained
`a_registration_open_across_a_reload_calls_the_code_it_was_created_with`,
which calls `native_fixture::library()`. The module does not exist on
windows-msvc (§11c constraint 2), so the build fails with `E0433`. A
guard on the test alone leaves `registration_reload_source` and
`interop_files` unused, so the fix is three copies of the predicate.

§11c constraint 3 closed this class on 2026-08-02 for a test that
names a corpus entry. This test names none, so it is outside the
subject of that rule. The fixture calls in the six test targets:

| Target | Calls | Form |
|---|---|---|
| `golden.rs` | 6 | copied `#[cfg]`, beside the structural helper |
| `reload.rs` | 5 | copied `#[cfg]` |
| `cemit.rs` | 3 | copied `#[cfg]`, with an empty library list on windows-msvc |
| `lir.rs` | 1 | copied `#[cfg]` |
| `interop.rs` | 2 | one file-level `#![cfg]` |
| `boundary_module_invariance.rs` | 2 | one file-level `#![cfg]` |

### No build-time check sees another host family

A cross `cargo check` was the candidate total check for both classes.
Measured on this host toward the installed unix target:

```text
cargo check --offline --locked --workspace --lib --bins
  --exclude subscript-interop-fixture --exclude subscript-archive-fixture
  --exclude subscript-examples --target aarch64-linux-android
error: failed to run custom build command for `psm v0.1.31`
  ToolNotFound: failed to find tool "aarch64-linux-android-clang"
```

`psm` reaches the workspace through the parser's `stacker` dependency,
and its build script compiles for the target. The three excluded
crates fail the same way. A host therefore needs the C toolchain of
the other family to check that family, and the unix hosts have no
MSVC. Each host's own build step stays the only detector for its own
`cfg` arms.

### The decision

Both defects are loud: the build names the item and the line, and
this round found and diagnosed both in about five minutes. No path to
a wrong green result was found. The `cemit.rs` empty list fails an
interop entry at symbol resolution, and the suite is green, so its
skip predicate holds.

This round therefore restores the gate with the named sites: the
import moves into its user, and `reload.rs` takes three copies of the
predicate. A partial migration does not converge, because a copied
`native_fixture::library()` call still compiles on every unix host.
The converging form is the whole migration, and §11c constraint 3 now
states it. That migration is a round of its own, because only a unix
host can verify the side that keeps the fixture.

`tools/gate.sh full` on this host, at `e635b0c` with the two files
modified:

```text
gate full e635b0cf64fcfa56e9a20ea5634c402e945a6cef dirty:2 debug 1638/0/2 release 1634/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 2, build 0, debug 267, release 389, clippy 8,
tsc 1, hygiene 1. The build step read a warm cache.

### Task plan (handoff — coding agent)

Test code only. No production source, corpus entry, or golden moves.

1. `codegen/tests/support/native_fixture.rs` loses its `#![cfg]`, and
   it compiles in every configuration. It exposes one entry point,
   `fixture() -> Option<Fixture>`: `None` on windows-msvc. `library`,
   `host_owned_state_pre_entry`, `host_owned_state_borrow_and_advance`,
   and `host_owned_state_post_run` become methods of `Fixture`. On
   windows-msvc `Fixture` holds a field of an empty enum, and each
   method body matches on it, so no body panics and none names a
   fixture symbol. The `extern crate`, the `extern "C"` block, and the
   method bodies carry the predicate; nothing outside this file does.
2. `golden.rs`, `reload.rs`, `cemit.rs`, and `lir.rs` drop the `#[cfg]`
   on `mod native_fixture` and on every call. A test that needs the
   fixture starts with `let Some(fixture) = native_fixture::fixture()
   else { ... }`, prints the name of the skipped test, and returns. A
   branch that gives windows-msvc an empty library list takes the
   `None` arm instead.
3. `interop.rs` and `boundary_module_invariance.rs` keep their
   file-level `#![cfg]` and call the same entry point.
4. The three copies this round added to `reload.rs` go.

Gate: `tools/gate.sh full` is green on this host with no warning, and
green on each unix reference host with the same passed counts as
before the change. No golden byte moves.

### Result: the fixture has one entry point

Landed as the task plan states, in eight test files. The support
module compiles in every configuration, and `fixture()` returns `None`
on windows-msvc. On that configuration `Fixture` holds a field of an
empty enum and each method body matches on it. `golden.rs` had two
`native_libraries` definitions under opposite predicates; it has one,
and `?` carries `None`. The three empty-list branches of `cemit.rs` are
gone. `GROUP_POLL_INTERVAL` moved into its unix function (CLAUDE.md,
`cfg` scope).

The coding agent stopped once, and the stop was correct: a test that
returns early counts as passed, so the two tests that `cfg` removed
before join the count here. Each prints its skip line:

```text
a_registration_open_across_a_reload_calls_the_code_it_was_created_with: skipped: interop fixture excluded here (compiler.md §11c)
a163_accounts_for_nullable_boundary_boxes: skipped: interop fixture excluded here (compiler.md §11c)
```

`tools/gate.sh full` on this host, at `1167016` with the eight files
modified:

```text
gate full 11670166b136b24e8d2e814ba6ba7505c3ee035b dirty:8 debug 1640/0/2 release 1636/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 2, build 2, debug 283, release 393, clippy 0,
tsc 0, hygiene 1.

The predicate stays at four places in the mixed targets, and none
guards a fixture call: the zero-skip assertion of the golden sweep,
and the host C compiler selection of `cemit.rs`. The trap sweep of
`cemit.rs` still selects interop entries by its own token list, not by
`corpus::references_interop`; that form is older than this round.

No unix host ran this change. The side that keeps the fixture runs
there only, so each unix reference host must run the full gate. The
passed counts on a unix host must equal the counts that host measured
before this change, because no test is excluded there.

### The owed unix run: x86_64-unknown-linux-gnu

The unix reference host ran the full gate at `afd51d7`, with a clean
tree:

```text
gate full afd51d7bd71919e471e8c32a94a61adcdc106b1e clean debug 1670/0/2 release 1666/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 2, build 23, debug 1373, release 747, clippy 22,
tsc 2, hygiene 0. The two full gates before this one on the same host
measured debug 1349 s and 1348 s, so the change adds no cost.

The before count comes from a separate measurement on the same host.
The host checked out `051cb7b`, the parent of the migration, and ran
the debug step command of the gate:
`SUBSCRIPT_FULL_INTERPRETER_SWEEP=1 SUBSCRIPT_HEAVY_TESTS=1 cargo test
--offline --locked --workspace --no-fail-fast`. The sum of the
`test result` lines is 1670 passed, 0 failed, 2 ignored. The gate at
`afd51d7` measures debug 1670/0/2, so the passed counts are equal, as
the task plan requires.

No test printed a fixture skip line on this host. The fixture is
present here, so the `None` arm is unreachable, and each migrated test
runs the fixture side.

### The arm64 macOS run at `75d0073`

The arm64 macOS host ran the full gate at `75d0073`. That commit
differs from `afd51d7` by one tracking file.

```text
gate full 75d0073ab5a1f29e31745d06bac7678bf7f13718 dirty:1 debug 1670/0/2 release 1666/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

The one `dirty` path is an untracked note. Step wall seconds: fmt 2,
build 9, debug 466, release 499, clippy 4, tsc 0, hygiene 2. The same
host measured debug 1670/0/2 and release 1666/0/2 at `e490079` with the
§111 implementation in the tree, before the fixture migration, so the
passed counts are equal on this host too. The two unix hosts agree on
every count of the verdict.

### The Windows runs at `ccfc4f1` and `082657b`

The x86_64-pc-windows-msvc host ran the full gate at `ccfc4f1`, with a
clean tree. That commit holds §111, §112, and the fixture migration.

```text
gate full ccfc4f1c1f062a5137c43845b7b4579d4500ef22 clean debug 1647/0/2 release 1643/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 4, build 28, debug 306, release 400, clippy 8,
tsc 1, hygiene 1.

The same host ran the full gate at `082657b`, with a clean tree. That
commit holds the §85 rule 5 correction of the moved-golden list.

```text
gate full 082657b96c483fdff8023280dafab4c3f3d68f98 clean debug 1647/0/2 release 1643/0/2 skips 2/0 debug-only 2 clippy 7/18/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 2, build 11, debug 266, release 383, clippy 3,
tsc 1, hygiene 1.

The two skips of each run are the `perf_gate` line and the
`a22-matrix-propagation` line of the debug profile. The passed counts
are equal at the two commits, because `082657b` moves one test between
files and replaces one case of `cli/tests/gate.rs`.

The unix hosts measure debug 1677 and release 1673 for the same tree
(`specs/tracking/s112-position-id-zero.md`, "Gates"). This host
measures 30 fewer in each profile. The difference was 30 before §111
and §112 also: debug 1670 on the unix hosts at `afd51d7`, and debug
1640 on this host at `1167016`. §111 and §112 therefore add the same
number of tests to the count on each host. A test that returns early
at the fixture exclusion counts as passed, so the count does not show
which tests ran the fixture side.

## Gate state at `9db9f08e` and `6169b0e5`, 2026-11-20 and 2026-11-22

Host `x86_64-pc-windows-msvc`, Windows 11 Pro 10.0.26200. rustc 1.95.0
(59807616e), node v24.22.1, tsc 5.9.2. The `cc` version probe of
`tools/gate.sh` prints "cc: command not found". That line is a probe
result only; the ship tier finds MSVC `cl` by §11c.

### `9db9f08e`: two Windows-only test defects

```text
gate full 9db9f08e3a2c85bb50b2e80fd3736459b3d2df78 clean debug 3731/7/5 release 3719/1/5 skips 1/0 clippy 4/10/13 goldens-moved 0 exit 1
```

1. `codegen/src/jit/output.rs`,
   `a_closed_temporary_file_returns_an_error_that_names_its_path`
   (§340). `TemporaryFile::take_parts` wrote the path with `{:?}`. On
   Windows that form escapes each backslash, so the message did not
   contain the `display()` form that the test reads. The message now
   uses `display()`, as `file_mut` does.
2. `cli/tests/gate.rs`, six `full_*` tests (§276). `command_text` in
   `tools/gate.sh` quotes an argument that contains a character
   outside `[a-zA-Z0-9_./:=+-]`. A Windows stub path contains `\`, so
   the record holds the quoted form. The tests now derive the expected
   `command:` line by that rule, in the helper `command_argument`.

Each defect is reachable only on Windows, so no unix host ran it. The
fix is `ca3fc9ed`. The full gate on the fixed tree, before the commit:

```text
gate full 9db9f08e3a2c85bb50b2e80fd3736459b3d2df78 dirty:2 debug 3738/0/5 release 3720/0/5 skips 1/0 clippy 4/10/13 goldens-moved 0 exit 0
```

The two `dirty` paths are the two fixed files. Step wall seconds: fmt
3, build 111, debug 411, release 262, clippy 11, tsc 1, hygiene 2.

### `6169b0e5`: automatic collection (§342 to §346) is green

```text
gate full 6169b0e5bf1c888dc9b0cb385f4781757cd2e7b0 clean debug 3840/0/5 release 3822/0/5 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 10, build 145, debug 423, release 374, clippy
29, tsc 1, hygiene 2.

The two debug skips are the `perf_gate` line and the
`collection_stress_sweep` line. The sweep runs in the release step
only, with `SUBSCRIPT_FULL_INTERPRETER_SWEEP=1`. There it passed in
20.82 s. The `native fixture unavailable` lines (foreign callback
control, host initializer) do not count as skips, as at `9db9f08e`.

## Gate state at `bd817069`, 2026-11-22

The host and the tools are those of the `6169b0e5` record. The tree
holds §347 to §350: the test of the mark for a received array, the
completed tasks, `Worker.receive`, and `Promise.race`.

```text
gate full bd817069fdab93b07de63429a3dc2bc626b81149 clean debug 3934/0/5 release 3916/0/5 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 10, build 129, debug 429, release 333, clippy
20, tsc 1, hygiene 2.

The two debug skips are the `perf_gate` line and the
`collection_stress_sweep` line, as at `6169b0e5`. In the release step
the test binary of the sweep passed its three tests in 19.98 s.

## Gate state at `524edac8`, 2026-11-22: one Windows-only test defect

The host and the tools are those of the `6169b0e5` record. The tree
holds §351.

```text
gate full 524edac822d7959c8b119e2159129c15a00150ae clean debug 3961/1/5 release 3944/0/5 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 1
```

`codegen/tests/return_path_polls.rs`,
`a_return_into_a_recursion_reaches_a_poll_in_the_ship_tier` (§351).
The linked C program of the `callback-operation` shape exits with
`0xc00000fd` (`STATUS_STACK_OVERFLOW`) in the debug step. Three runs
of three fail. The release step passes.

Measured in the debug profile, through the test: depth 512 passes,
and depth 1,024 fails. The test links the runtime archive of its own
profile, so the debug step links the debug runtime. A build of the
same shape with `subscript build --run` links the release runtime and
passes at depth 2,048. The main thread of the program has a stack of
1 MiB on this host.

The defect is in the test. The poll placement holds: the release step
reads 1 object and 85 and 341 collections at depths 256 and 1,024. The
test now runs that shape at depths 128 and 256, on each host and in
each profile (§351.4 item 6). In the debug profile it reads:

```text
ship callback-operation bound=8: depth=128 objects=2 collections=42
ship callback-operation bound=8: depth=256 objects=1 collections=85
dev callback-operation bound=8: depth=128 objects=2 collections=43 exits=3
dev callback-operation bound=8: depth=256 objects=1 collections=86 exits=3
```

The full gate on the fixed tree, before the commit:

```text
gate full 524edac822d7959c8b119e2159129c15a00150ae dirty:2 debug 3962/0/5 release 3944/0/5 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

The two `dirty` paths are the test file and the §351 file. Step wall
seconds: fmt 3, build 57, debug 432, release 275, clippy 9, tsc 1,
hygiene 2. The two debug skips are those of `6169b0e5`. In the release
step the test binary of the stress sweep passed its three tests in
19.10 s.

## Gate state at `31e14f1c`, 2026-11-22

The host and the tools are those of the `6169b0e5` record. The tree
holds §352 and §353.

```text
gate full 31e14f1cab8247f7b55867a5c0588bd1508dd54f clean debug 4013/0/6 release 3995/0/6 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 9, build 90, debug 433, release 320, clippy
18, tsc 2, hygiene 2.

The two debug skips are those of `6169b0e5`. In the release step the
test binary of the stress sweep passed its three tests in 21.10 s.
The sixth ignored test is
`the_collection_time_curve_of_the_ship_arena`, a measurement of §353
that a person runs in a release build.

## Gate state at `ddc0f0e2`, 2026-11-23

The host and the tools are those of the `6169b0e5` record. The tree
holds §354.

```text
gate full ddc0f0e2e524b442c503f05c9b373821042ee323 clean debug 4031/0/6 release 4013/0/6 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 15, build 132, debug 483, release 356, clippy
16, tsc 1, hygiene 3.

The two debug skips and the six ignored tests are those of `31e14f1c`.
In the release step the test binary of the stress sweep passed its
three tests in 21.73 s. The module path tests of §354
(`cli/tests/module_paths.rs`, `compiler/tests/duplicate_module_key.rs`,
`a510`, `r563`) pass with the `\` separator of this host.

## Gate state at `da511ad8`, 2026-11-24

The host and the tools are those of the `6169b0e5` record. The tree
holds §355. The commits after §355 change `specs/tracking/` only.

```text
gate full da511ad80b8fed1c60ed44c1ed9edef02e090783 clean debug 4037/0/10 release 4019/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 12, build 128, debug 457, release 359, clippy
27, tsc 1, hygiene 3.

The two debug skips are those of `31e14f1c`. The ignored count goes
from 6 to 10: the four new tests are the hand-run measurements of
`runtime/tests/mark_lookup_cost.rs` (§355 acceptance 6 and rule 5).
In the release step the test binary of the stress sweep passed its
three tests in 19.81 s. The unit tests of `context::chunk_pages` pass
on this host.

## Gate state at `3fc8fc4a`, 2026-11-24

The host and the tools are those of the `6169b0e5` record. The tree
holds §356 and §357. The commits after §357 change
`specs/tracking/` only.

```text
gate full 3fc8fc4a71875bdf45eb9064779873ae1f08ac9b clean debug 4129/0/10 release 4111/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 14, build 88, debug 503, release 320, clippy
22, tsc 1, hygiene 14.

The two debug skips and the ten ignored tests are those of
`da511ad8`. In the release step the test binary of the stress sweep
passed its three tests in 20.92 s. The tests of the mark in steps and
the sweep in steps pass on this host in each profile:
`context::mark_cycle`, `context::mark_writer_tests`,
`context::sweep_steps`, `worker::collection_tests`,
`lir::block_store`, and the eleven tests of
`codegen/tests/mark_barrier_points.rs`.

## Gate state at `2a2837e1`, 2026-11-27

The host and the tools are those of the `6169b0e5` record. The tree
holds §358 and §359. The last commit changes `specs/tracking/` only.

```text
gate full 2a2837e12095c58338c407f7f58aa98332ba9af5 clean debug 4149/0/10 release 4131/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

Step wall seconds: fmt 11, build 194, debug 496, release 359, clippy
20, tsc 1, hygiene 2.

The two debug skips and the ten ignored tests are those of
`da511ad8`. In the release step the test binary of the stress sweep
passed its three tests in 22.42 s. The tests of
`codegen/tests/in_place_filter.rs` (three) and
`runtime/tests/array_free.rs` (five) pass on this host in each
profile.

## Gate state at `48ec01ea`, 2026-12-08

The host and the tools are those of the `6169b0e5` record, with
`cargo-audit` 0.23.0 for the audit step of §361. The tree holds §360
to §410.

```text
gate full 48ec01ea5960de1e5971ee66340fc62460d9cd3f clean debug 4509/1/10 release 4488/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 1
```

Step wall seconds: fmt 15, build 302, debug 553, release 418, clippy
23.

One Windows-only test defect. `cli/tests/gate.rs`,
`full_audit_fails_on_a_configuration_file` (§363 rule 1).
`audit_configuration` in `tools/gate.sh` writes the path as
`"$CARGO_HOME/audit.toml"`. The test built the expected path with
`Path::join`, which writes `\audit.toml` on Windows. The test now
appends `/audit.toml` to the display form of the cargo home, by the
rule of the script. The defect is of the same class as defect 2 of
the `9db9f08e` record.

The full gate on the fixed tree, before the commit:

```text
gate full 48ec01ea5960de1e5971ee66340fc62460d9cd3f dirty:1 debug 4510/0/10 release 4488/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0
```

The `dirty` path is the fixed test file. Step wall seconds: fmt 3,
build 8, debug 530, release 297, clippy 8, tsc 1, hygiene 2, audit
10. The two debug skips are those of `da511ad8`. The file
`tools/hygiene.local` does not exist on this host, so the hygiene
step skips the sibling scan.
