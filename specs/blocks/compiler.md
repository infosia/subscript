# Compiler and runtime — contract

Status: the current contract. The revision log (Rev 0–25, 2026-07-22 to
2026-07-27) and every resolved or superseded section are in
`compiler-history.md`, under their original section numbers; a stub with
the same number stays here. Since Rev 25 a change is a dated section
or a dated note inside one (`*(Owner decision …)*`, `*(Amended …)*`),
and the tracking note of the arc records the commits. A section
lists the plan phase or the request it decides (`specs/subscript-project-plan.md`
§6; `HANDOFF-Rnn`). Evidence lands in `specs/tracking/<topic>.md`.

Layout *(2026-09-12)*: this file holds the index only. Each section
is one file under `specs/blocks/compiler/`, named `s<NNN>-<title>.md`
(`s068-one-ordered-ir-between-the-checker-and-the-two-tiers.md`). A
citation stays `compiler.md §N`; the table below resolves it to the
file. A new section is a new file and a new row here. The rule for
the file layout is §5.y.

## 0. Section index

The stages of the current form and the sections that hold their rules:

| Stage | Sections |
|---|---|
| parse and check (SWC, the checker, HIR) | §6, §67, §69, §72, §74, §76, §79, §82, §83, §87, §115, §116, §118, §195, §196, §197, §198, §199, §200, §201, §202, §203, §204, §205, §206, §207, §208, §209, §212, §215, §216, §217, §218, §219, §221, §227, §228, §229, §230, §231, §232, §233, §234, §235, §236, §237, §238, §239, §240, §241, §242, §243, §244, §245, §246, §247, §248, §249, §250, §251, §252, §253, §254, §360 |
| HIR→LIR lowering, the LIR form, the verifier | §20, §68, §73, §75, §220, §255, §256, §359 |
| dev tier (Cranelift JIT, hot reload) | §7, §8, §12.3a, §70, §117, §119 |
| ship tier (C emission, the platform C compiler) | §11, §11b, §11c, §66, §86, §89, §210, §214, §254 |
| reference interpreter | §68.7 |
| runtime Context, allocation, traps, collection | §18, §19 (history), §21, §22, §80, §84, §223, §224, §342, §344, §345, §346, §347, §348, §351, §352, §353, §355, §356, §357, §358 |
| interop and bindgen (C headers, boundary structs, handles) | §12, §13, §14, §23, §33, §44, §52, §56–§65, §136, §364, §365, §368, §369 |
| workers | §38–§40, §84, §152, §349, §362 |
| the gate, the corpus, the inventory | §2, §3, §8.3, §85, §88, §100, §213, §222, §225, §226, §276, §361, §363 |

Every section, with its status:

| § | Title | Status | File |
|---|---|---|---|
| §1 | Architecture | active | [`s001-architecture.md`](compiler/s001-architecture.md) |
| §2 | Oracle: golden corpus outputs | active | [`s002-oracle-golden-corpus-outputs.md`](compiler/s002-oracle-golden-corpus-outputs.md) |
| §3 | Pre-registered criteria | active | [`s003-pre-registered-criteria.md`](compiler/s003-pre-registered-criteria.md) |
| §4 | Milestones and gates | active | [`s004-milestones-and-gates.md`](compiler/s004-milestones-and-gates.md) |
| §5 | Conventions | active | [`s005-conventions.md`](compiler/s005-conventions.md) |
| §6 | P1 checker contract | active | [`s006-p1-checker-contract.md`](compiler/s006-p1-checker-contract.md) |
| §7 | P2 runtime and JIT contract | active | [`s007-p2-runtime-and-jit-contract.md`](compiler/s007-p2-runtime-and-jit-contract.md) |
| §8 | P3 AOT, hot reload, and the standing gate | active; §8.2 amended by §118 and §119 | [`s008-p3-aot-hot-reload-and-the-standing-gate.md`](compiler/s008-p3-aot-hot-reload-and-the-standing-gate.md) |
| §9 | P4 measurement methodology | active | [`s009-p4-measurement-methodology.md`](compiler/s009-p4-measurement-methodology.md) |
| §10 | P4.1 lowering optimization and re-measurement | active | [`s010-p4-1-lowering-optimization-and-re-measurement.md`](compiler/s010-p4-1-lowering-optimization-and-re-measurement.md) |
| §10a | Emitted-C growable-array element access is inlined | active | [`s010a-emitted-c-growable-array-element-access-is-inlined.md`](compiler/s010a-emitted-c-growable-array-element-access-is-inlined.md) |
| §11 | P4.3 ship tier — C emission (LLVM) | active | [`s011-p4-3-ship-tier-c-emission-llvm.md`](compiler/s011-p4-3-ship-tier-c-emission-llvm.md) |
| §11a | C toolchain selection is target-portable (crate build) | active | [`s011a-c-toolchain-selection-is-target-portable-crate-build.md`](compiler/s011a-c-toolchain-selection-is-target-portable-crate-build.md) |
| §11b | C toolchain at runtime is clang, located portably | active; its Windows clang choice is superseded by §11c | [`s011b-c-toolchain-at-runtime-is-clang-located-portably.md`](compiler/s011b-c-toolchain-at-runtime-is-clang-located-portably.md) |
| §11c | C toolchain on Windows is MSVC `cl` (supersedes §11b's Windows clang) | active | [`s011c-c-toolchain-on-windows-is-msvc-cl-supersedes-11b-s-windows-c.md`](compiler/s011c-c-toolchain-on-windows-is-msvc-cl-supersedes-11b-s-windows-c.md) |
| §12 | P5 C-header binding vertical slice | active | [`s012-p5-c-header-binding-vertical-slice.md`](compiler/s012-p5-c-header-binding-vertical-slice.md) |
| §11d | No emitted type has an empty member list | active | [`s011d-no-emitted-type-has-an-empty-member-list.md`](compiler/s011d-no-emitted-type-has-an-empty-member-list.md) |
| §11e | A label is followed by a statement | active | [`s011e-a-label-is-followed-by-a-statement.md`](compiler/s011e-a-label-is-followed-by-a-statement.md) |
| §13 | P6 — production-C-header interop (host-agnostic) | active | [`s013-p6-production-c-header-interop-host-agnostic.md`](compiler/s013-p6-production-c-header-interop-host-agnostic.md) |
| §14 | P7 — async/Future model and remaining production shapes | active | [`s014-p7-async-future-model-and-remaining-production-shapes.md`](compiler/s014-p7-async-future-model-and-remaining-production-shapes.md) |
| §15 | P9 — standard library (`Math`, `Date`) | active | [`s015-p9-standard-library-math-date.md`](compiler/s015-p9-standard-library-math-date.md) |
| §16 | P14 — narrow numerics (`i8`/`u8`/`i16`/`u16`/`f16`) | active | [`s016-p14-narrow-numerics-i8-u8-i16-u16-f16.md`](compiler/s016-p14-narrow-numerics-i8-u8-i16-u16-f16.md) |
| §17 | P16 — generated API reference | active | [`s017-p16-generated-api-reference.md`](compiler/s017-p16-generated-api-reference.md) |
| §18 | The host Context C API, and the trap observer | active; 18.2e is history (superseded by §21.2) | [`s018-the-host-context-c-api-and-the-trap-observer.md`](compiler/s018-the-host-context-c-api-and-the-trap-observer.md) |
| §19 | P19 — trap unwind parity (CRITICAL) — RESOLVED 2026-07-26 | history — `compiler-history.md` §19 (resolved 2026-07-26) | [`s019-p19-trap-unwind-parity-critical-resolved-2026-07-26.md`](compiler/s019-p19-trap-unwind-parity-critical-resolved-2026-07-26.md) |
| §20 | P20 — the trap-site IR | active | [`s020-p20-the-trap-site-ir.md`](compiler/s020-p20-the-trap-site-ir.md) |
| §21 | P21 — the allocation path: fault injection and per-allocation attribution | active | [`s021-p21-the-allocation-path-fault-injection-and-per-allocation-a.md`](compiler/s021-p21-the-allocation-path-fault-injection-and-per-allocation-a.md) |
| §22 | P24 — two monotonic costs under invariant 2 | active | [`s022-p24-two-monotonic-costs-under-invariant-2.md`](compiler/s022-p24-two-monotonic-costs-under-invariant-2.md) |
| §23 | P25 — no header is privileged | active | [`s023-p25-no-header-is-privileged.md`](compiler/s023-p25-no-header-is-privileged.md) |
| §24 | Q32 — string-literal union aliases | active | [`s024-q32-string-literal-union-aliases.md`](compiler/s024-q32-string-literal-union-aliases.md) |
| §25 | Q33 — literal-constructible descriptor classes | active | [`s025-q33-literal-constructible-descriptor-classes.md`](compiler/s025-q33-literal-constructible-descriptor-classes.md) |
| §26 | Q34 — async/await, poll-driven | active | [`s026-q34-async-await-poll-driven.md`](compiler/s026-q34-async-await-poll-driven.md) |
| §27 | R5 — scalar array-pairs at parameter position | active | [`s027-r5-scalar-array-pairs-at-parameter-position.md`](compiler/s027-r5-scalar-array-pairs-at-parameter-position.md) |
| §28 | R6 — string-view fields in boundary structs | active | [`s028-r6-string-view-fields-in-boundary-structs.md`](compiler/s028-r6-string-view-fields-in-boundary-structs.md) |
| §29 | AI-facing generated reference | active | [`s029-ai-facing-generated-reference.md`](compiler/s029-ai-facing-generated-reference.md) |
| §30 | R7 — nested aggregates beside string fields; struct-level scalar/enum pairs | active | [`s030-r7-nested-aggregates-beside-string-fields-struct-level-scala.md`](compiler/s030-r7-nested-aggregates-beside-string-fields-struct-level-scala.md) |
| §31 | R8 — opaque handles in aggregate positions | active | [`s031-r8-opaque-handles-in-aggregate-positions.md`](compiler/s031-r8-opaque-handles-in-aggregate-positions.md) |
| §32 | R9 — recursive lowering at embedded positions | active | [`s032-r9-recursive-lowering-at-embedded-positions.md`](compiler/s032-r9-recursive-lowering-at-embedded-positions.md) |
| §33 | R10 — lowering through struct-pointer members | active | [`s033-r10-lowering-through-struct-pointer-members.md`](compiler/s033-r10-lowering-through-struct-pointer-members.md) |
| §34 | R11 — parameter-position handle-element pairs | active | [`s034-r11-parameter-position-handle-element-pairs.md`](compiler/s034-r11-parameter-position-handle-element-pairs.md) |
| §35 | R12 — `_Nullable` handle parameters | active | [`s035-r12-nullable-handle-parameters.md`](compiler/s035-r12-nullable-handle-parameters.md) |
| §36 | OBS-1 — emitted C names every referenced boundary typedef | active | [`s036-obs-1-emitted-c-names-every-referenced-boundary-typedef.md`](compiler/s036-obs-1-emitted-c-names-every-referenced-boundary-typedef.md) |
| §37 | R13 — async instance methods on reference classes | active | [`s037-r13-async-instance-methods-on-reference-classes.md`](compiler/s037-r13-async-instance-methods-on-reference-classes.md) |
| §38 | Workers round 1 — module state is Context state in both tiers | active | [`s038-workers-round-1-module-state-is-context-state-in-both-tiers.md`](compiler/s038-workers-round-1-module-state-is-context-state-in-both-tiers.md) |
| §39 | Workers round 2 — runtime threads, channels, worker lifecycle | active | [`s039-workers-round-2-runtime-threads-channels-worker-lifecycle.md`](compiler/s039-workers-round-2-runtime-threads-channels-worker-lifecycle.md) |
| §40 | Workers round 3 — the language surface (Q35) | active; §40.1 amended by §339 and §362 | [`s040-workers-round-3-the-language-surface-q35.md`](compiler/s040-workers-round-3-the-language-surface-q35.md) |
| §41 | R14 — `switch` over Q32 literal-union aliases | active | [`s041-r14-switch-over-q32-literal-union-aliases.md`](compiler/s041-r14-switch-over-q32-literal-union-aliases.md) |
| §42 | R15 — divergence flow: exhaustive switches and `unreachable()` | active | [`s042-r15-divergence-flow-exhaustive-switches-and-unreachable.md`](compiler/s042-r15-divergence-flow-exhaustive-switches-and-unreachable.md) |
| §43 | R16 — absence-capable Q32-alias descriptor members | active | [`s043-r16-absence-capable-q32-alias-descriptor-members.md`](compiler/s043-r16-absence-capable-q32-alias-descriptor-members.md) |
| §44 | OBS-3 — scalar handle fields beside arrays in scratch-lowered structs | active | [`s044-obs-3-scalar-handle-fields-beside-arrays-in-scratch-lowered.md`](compiler/s044-obs-3-scalar-handle-fields-beside-arrays-in-scratch-lowered.md) |
| §45 | R18 — contextual typing for conditional expressions | active; 45.2 no-context rule replaced by §146 | [`s045-r18-contextual-typing-for-conditional-expressions.md`](compiler/s045-r18-contextual-typing-for-conditional-expressions.md) |
| §46 | R19 — narrowing flows into conditional arms | active | [`s046-r19-narrowing-flows-into-conditional-arms.md`](compiler/s046-r19-narrowing-flows-into-conditional-arms.md) |
| §47 | OBS-4 — AAPCS64 packs eightbytes, not fields (CRITICAL) | active | [`s047-obs-4-aapcs64-packs-eightbytes-not-fields-critical.md`](compiler/s047-obs-4-aapcs64-packs-eightbytes-not-fields-critical.md) |
| §48 | R20 — external types in a generated mirror | active | [`s048-r20-external-types-in-a-generated-mirror.md`](compiler/s048-r20-external-types-in-a-generated-mirror.md) |
| §49 | R21 — a host-driven ship-tier form | active | [`s049-r21-a-host-driven-ship-tier-form.md`](compiler/s049-r21-a-host-driven-ship-tier-form.md) |
| §50 | R23 — wire-mapped literal-union aliases (`CEnum`) | active | [`s050-r23-wire-mapped-literal-union-aliases-cenum.md`](compiler/s050-r23-wire-mapped-literal-union-aliases-cenum.md) |
| §51 | R24 — `subscript bind` emits CEnum references (`@subscript-cenum`) | active | [`s051-r24-subscript-bind-emits-cenum-references-subscript-cenum.md`](compiler/s051-r24-subscript-bind-emits-cenum-references-subscript-cenum.md) |
| §52 | Wire-mapped aliases in boundary structs | active | [`s052-wire-mapped-aliases-in-boundary-structs.md`](compiler/s052-wire-mapped-aliases-in-boundary-structs.md) |
| §53 | R25 — entry-less dev sessions | active | [`s053-r25-entry-less-dev-sessions.md`](compiler/s053-r25-entry-less-dev-sessions.md) |
| §54 | Caller link inputs follow the translation units | active | [`s054-caller-link-inputs-follow-the-translation-units.md`](compiler/s054-caller-link-inputs-follow-the-translation-units.md) |
| §55 | A Cranelift frame probes the stack | active | [`s055-a-cranelift-frame-probes-the-stack.md`](compiler/s055-a-cranelift-frame-probes-the-stack.md) |
| §56 | R26 — integer literals read at the target's width | active | [`s056-r26-integer-literals-read-at-the-target-s-width.md`](compiler/s056-r26-integer-literals-read-at-the-target-s-width.md) |
| §57 | R27 — field initializers run on every construction | active | [`s057-r27-field-initializers-run-on-every-construction.md`](compiler/s057-r27-field-initializers-run-on-every-construction.md) |
| §58 | R29 — a class index signature is accessor sugar | active | [`s058-r29-a-class-index-signature-is-accessor-sugar.md`](compiler/s058-r29-a-class-index-signature-is-accessor-sugar.md) |
| §59 | R30 — host-called entries take handle and scalar parameters | active | [`s059-r30-host-called-entries-take-handle-and-scalar-parameters.md`](compiler/s059-r30-host-called-entries-take-handle-and-scalar-parameters.md) |
| §60 | R31 — `using` declarations: deterministic scope-exit dispose | active; rule 8 retired by §115 | [`s060-r31-using-declarations-deterministic-scope-exit-dispose.md`](compiler/s060-r31-using-declarations-deterministic-scope-exit-dispose.md) |
| §61 | R32 — a wire-mapped alias in an entry signature | active | [`s061-r32-a-wire-mapped-alias-in-an-entry-signature.md`](compiler/s061-r32-a-wire-mapped-alias-in-an-entry-signature.md) |
| §62 | R33 — an alignment override on `@ValueType` value classes | active | [`s062-r33-an-alignment-override-on-valuetype-value-classes.md`](compiler/s062-r33-an-alignment-override-on-valuetype-value-classes.md) |
| §63 | R35 — a discovery check for one unresolved import | active | [`s063-r35-a-discovery-check-for-one-unresolved-import.md`](compiler/s063-r35-a-discovery-check-for-one-unresolved-import.md) |
| §64 | R36 — async methods on generic classes, generic async functions | active | [`s064-r36-async-methods-on-generic-classes-generic-async-functions.md`](compiler/s064-r36-async-methods-on-generic-classes-generic-async-functions.md) |
| §65 | R37 — a named accessor is method sugar | active | [`s065-r37-a-named-accessor-is-method-sugar.md`](compiler/s065-r37-a-named-accessor-is-method-sugar.md) |
| §66 | Emitted C identifiers — two spaces, never one | active | [`s066-emitted-c-identifiers-two-spaces-never-one.md`](compiler/s066-emitted-c-identifiers-two-spaces-never-one.md) |
| §67 | Checker scoping, and state that must survive a suspension | active | [`s067-checker-scoping-and-state-that-must-survive-a-suspension.md`](compiler/s067-checker-scoping-and-state-that-must-survive-a-suspension.md) |
| §68 | One ordered IR between the checker and the two tiers | active | [`s068-one-ordered-ir-between-the-checker-and-the-two-tiers.md`](compiler/s068-one-ordered-ir-between-the-checker-and-the-two-tiers.md) |
| §69 | The language definition, checked instead of asserted | active | [`s069-the-language-definition-checked-instead-of-asserted.md`](compiler/s069-the-language-definition-checked-instead-of-asserted.md) |
| §70 | A held async handle, by reference count | active; rule 4 amended by §116 | [`s070-a-held-async-handle-by-reference-count.md`](compiler/s070-a-held-async-handle-by-reference-count.md) |
| §71 | Static members | active | [`s071-static-members.md`](compiler/s071-static-members.md) |
| §72 | One integer-literal reader, and one HIR walk | active | [`s072-one-integer-literal-reader-and-one-hir-walk.md`](compiler/s072-one-integer-literal-reader-and-one-hir-walk.md) |
| §73 | The LIR terminator walks itself | active | [`s073-the-lir-terminator-walks-itself.md`](compiler/s073-the-lir-terminator-walks-itself.md) |
| §74 | One handle-kind table | active | [`s074-one-handle-kind-table.md`](compiler/s074-one-handle-kind-table.md) |
| §75 | Four LIR facts the form carries once | active | [`s075-four-lir-facts-the-form-carries-once.md`](compiler/s075-four-lir-facts-the-form-carries-once.md) |
| §76 | Three checker facts the HIR carries once | active | [`s076-three-checker-facts-the-hir-carries-once.md`](compiler/s076-three-checker-facts-the-hir-carries-once.md) |
| §77 | Two runtime facts written once | active | [`s077-two-runtime-facts-written-once.md`](compiler/s077-two-runtime-facts-written-once.md) |
| §78 | The MINOR consolidation pass | active | [`s078-the-minor-consolidation-pass.md`](compiler/s078-the-minor-consolidation-pass.md) |
| §79 | A divergence diagnostic shows the TypeScript form and the subscript form | active | [`s079-a-divergence-diagnostic-shows-the-typescript-form-and-the-su.md`](compiler/s079-a-divergence-diagnostic-shows-the-typescript-form-and-the-su.md) |
| §80 | Array data past `len` is zero | active | [`s080-array-data-past-len-is-zero.md`](compiler/s080-array-data-past-len-is-zero.md) |
| §81 | R38 — a write through a `@ValueType` copy that nothing reads | active | [`s081-r38-a-write-through-a-valuetype-copy-that-nothing-reads.md`](compiler/s081-r38-a-write-through-a-valuetype-copy-that-nothing-reads.md) |
| §82 | R39 — six requests decided at `e1c2be1` | active | [`s082-r39-six-requests-decided-at-e1c2be1.md`](compiler/s082-r39-six-requests-decided-at-e1c2be1.md) |
| §83 | The operation-signature table is a total function of the HIR | active | [`s083-the-operation-signature-table-is-a-total-function-of-the-hir.md`](compiler/s083-the-operation-signature-table-is-a-total-function-of-the-hir.md) |
| §84 | Worker messages carry `string` fields by copy | active | [`s084-worker-messages-carry-string-fields-by-copy.md`](compiler/s084-worker-messages-carry-string-fields-by-copy.md) |
| §85 | One gate command, two shapes | active; rule 4a deleted and rule 6 amended by §114; rules 3, 5, and 7 amended by §361 | [`s085-one-gate-command-two-shapes.md`](compiler/s085-one-gate-command-two-shapes.md) |
| §86 | C emission is linear in the function it emits | active | [`s086-c-emission-is-linear-in-the-function-it-emits.md`](compiler/s086-c-emission-is-linear-in-the-function-it-emits.md) |
| §87 | A synthetic owner is one scoped operation | active | [`s087-a-synthetic-owner-is-one-scoped-operation.md`](compiler/s087-a-synthetic-owner-is-one-scoped-operation.md) |
| §88 | The corpus index is the inventory | active | [`s088-the-corpus-index-is-the-inventory.md`](compiler/s088-the-corpus-index-is-the-inventory.md) |
| §89 | R40 — a long string constant is adjacent C literals | active; rule 3 superseded by §99 | [`s089-r40-a-long-string-constant-is-adjacent-c-literals.md`](compiler/s089-r40-a-long-string-constant-is-adjacent-c-literals.md) |
| §90 | No public entry point panics or faults on any input | active; a premise added by §114 | [`s090-no-public-entry-point-panics-or-faults-on-any-input.md`](compiler/s090-no-public-entry-point-panics-or-faults-on-any-input.md) |
| §91 | The tutorials' programs run in the gate | active | [`s091-the-tutorials-programs-run-in-the-gate.md`](compiler/s091-the-tutorials-programs-run-in-the-gate.md) |
| §92 | An async call starts its body at the call | active | [`s092-an-async-call-starts-its-body-at-the-call.md`](compiler/s092-an-async-call-starts-its-body-at-the-call.md) |
| §93 | An async method declares type parameters | active | [`s093-an-async-method-declares-type-parameters.md`](compiler/s093-an-async-method-declares-type-parameters.md) |
| §94 | Host-driven async continuation queue | active | [`s094-host-driven-async-continuation-queue.md`](compiler/s094-host-driven-async-continuation-queue.md) |
| §95 | Three unearned divergences from TypeScript | active | [`s095-three-unearned-divergences-from-typescript.md`](compiler/s095-three-unearned-divergences-from-typescript.md) |
| §96 | A surrogate escape denotes its code point | active | [`s096-a-surrogate-escape-denotes-its-code-point.md`](compiler/s096-a-surrogate-escape-denotes-its-code-point.md) |
| §97 | A `using` binding can be null | active; rule 9 retired by §115 | [`s097-a-using-binding-can-be-null.md`](compiler/s097-a-using-binding-can-be-null.md) |
| §98 | One shift-count rule, whatever the spelling | active | [`s098-one-shift-count-rule-whatever-the-spelling.md`](compiler/s098-one-shift-count-rule-whatever-the-spelling.md) |
| §99 | A long string constant is static C byte data | active | [`s099-a-long-string-constant-is-static-c-byte-data.md`](compiler/s099-a-long-string-constant-is-static-c-byte-data.md) |
| §100 | The Windows host runs the standing gate | active | [`s100-the-windows-host-runs-the-standing-gate.md`](compiler/s100-the-windows-host-runs-the-standing-gate.md) |
| §101 | A disposal is not placed where control cannot arrive | active | [`s101-a-disposal-is-not-placed-where-control-cannot-arrive.md`](compiler/s101-a-disposal-is-not-placed-where-control-cannot-arrive.md) |
| §102 | A test waits on a fact, not on a clock | active | [`s102-a-test-waits-on-a-fact-not-on-a-clock.md`](compiler/s102-a-test-waits-on-a-fact-not-on-a-clock.md) |
| §103 | A rejection reason must fit the form it rejects | active; item 5.3 closed by stdlib §10.9 | [`s103-a-rejection-reason-must-fit-the-form-it-rejects.md`](compiler/s103-a-rejection-reason-must-fit-the-form-it-rejects.md) |
| §104 | A bare `Map` is not an iteration source | active | [`s104-a-bare-map-is-not-an-iteration-source.md`](compiler/s104-a-bare-map-is-not-an-iteration-source.md) |
| §105 | The `Array` namespace, and `Array.from` | active; §105.3 row amended by stdlib §9.11 | [`s105-the-array-namespace-and-array-from.md`](compiler/s105-the-array-namespace-and-array-from.md) |
| §106 | The reference interpreter stores a generator | active | [`s106-the-reference-interpreter-stores-a-generator.md`](compiler/s106-the-reference-interpreter-stores-a-generator.md) |
| §107 | Binding patterns, by source type and position | active | [`s107-binding-patterns-by-source-type-and-position.md`](compiler/s107-binding-patterns-by-source-type-and-position.md) |
| §108 | A field carries a value before a constructor returns | active | [`s108-a-field-carries-a-value-before-a-constructor-returns.md`](compiler/s108-a-field-carries-a-value-before-a-constructor-returns.md) |
| §109 | The sandbox profile — SUPERSEDED 2026-09-21 | history — `compiler-history.md` §109 (superseded by §113) | [`s109-the-sandbox-profile.md`](compiler/s109-the-sandbox-profile.md) |
| §110 | One dev-JIT module is one reservation | active; the problem amended by §114 | [`s110-one-dev-jit-module-is-one-reservation.md`](compiler/s110-one-dev-jit-module-is-one-reservation.md) |
| §111 | A callback registration with an explicit end | active | [`s111-a-callback-registration-with-an-explicit-end.md`](compiler/s111-a-callback-registration-with-an-explicit-end.md) |
| §112 | Position id 0 is "no script site" | active; rule 4 and 112.2 amended by §113 | [`s112-position-id-0-is-no-script-site.md`](compiler/s112-position-id-0-is-no-script-site.md) |
| §113 | The sandbox profile is removed | active; §114 deletes 113.2 rules 1 and 9, and amends rules 2 and 3 | [`s113-the-sandbox-profile-is-removed.md`](compiler/s113-the-sandbox-profile-is-removed.md) |
| §114 | The compile thread is removed | active | [`s114-the-compile-thread-is-removed.md`](compiler/s114-the-compile-thread-is-removed.md) |
| §115 | Recoverable exceptions, and `JSON.parse` returns `T` | active; rule 3.3 and item 4.2 replaced by §116; rule 6.3 amended by §118; rule 1.1 extended by stdlib §19; revises C6, C8, C11, stdlib §13.4, §20.3 | [`s115-recoverable-exceptions-and-a-direct-json-parse.md`](compiler/s115-recoverable-exceptions-and-a-direct-json-parse.md) |
| §116 | An `await` delivers the exception of its handle | active; amends §115, §70, C6, C8 | [`s116-an-await-delivers-the-exception-of-its-handle.md`](compiler/s116-an-await-delivers-the-exception-of-its-handle.md) |
| §117 | An array iterator reads its bound from the header | active | [`s117-an-array-iterator-reads-its-bound-from-the-header.md`](compiler/s117-an-array-iterator-reads-its-bound-from-the-header.md) |
| §118 | A capture never outlives its frame | active; amends C5, §8.2, §116 | [`s118-a-capture-never-outlives-its-frame.md`](compiler/s118-a-capture-never-outlives-its-frame.md) |
| §119 | A synthesized helper has no reload slot | active; amends §8.2 | [`s119-a-synthesized-helper-has-no-reload-slot.md`](compiler/s119-a-synthesized-helper-has-no-reload-slot.md) |
| §120 | A lifetime site names its operand | active; amends §20.2 | [`s120-a-lifetime-site-names-its-operand.md`](compiler/s120-a-lifetime-site-names-its-operand.md) |
| §121 | A reload build gives every call a raise edge | active; closes §119.5 item 1 | [`s121-a-reload-build-gives-every-call-a-raise-edge.md`](compiler/s121-a-reload-build-gives-every-call-a-raise-edge.md) |
| §122 | A nullable function value narrows and joins | active | [`s122-a-nullable-function-value-narrows-and-joins.md`](compiler/s122-a-nullable-function-value-narrows-and-joins.md) |
| §123 | A function value is a reference in `Map.get` and in a field call | active; amends stdlib §10.5 | [`s123-a-function-value-is-a-reference-in-map-get-and-field-calls.md`](compiler/s123-a-function-value-is-a-reference-in-map-get-and-field-calls.md) |
| §124 | A narrowing ends where other code can run | active; adds a collision | [`s124-a-narrowing-ends-where-other-code-can-run.md`](compiler/s124-a-narrowing-ends-where-other-code-can-run.md) |
| §125 | Each module has its own top-level names | active | [`s125-each-module-has-its-own-top-level-names.md`](compiler/s125-each-module-has-its-own-top-level-names.md) |
| §126 | A renamed import binds the imported declaration | active | [`s126-a-renamed-import-binds-the-imported-declaration.md`](compiler/s126-a-renamed-import-binds-the-imported-declaration.md) |
| §127 | An import binding is read-only | active | [`s127-an-import-binding-is-read-only.md`](compiler/s127-an-import-binding-is-read-only.md) |
| §128 | A named re-export is in the surface | active | [`s128-a-named-re-export-is-in-the-surface.md`](compiler/s128-a-named-re-export-is-in-the-surface.md) |
| §129 | The entry module is the host API | active | [`s129-the-entry-module-is-the-host-api.md`](compiler/s129-the-entry-module-is-the-host-api.md) |
| §130 | The value class decorator is `@ValueType` | active | [`s130-the-value-class-decorator-is-valuetype.md`](compiler/s130-the-value-class-decorator-is-valuetype.md) |
| §131 | A declaration symbol is a type | active | [`s131-a-declaration-symbol-is-a-type.md`](compiler/s131-a-declaration-symbol-is-a-type.md) |
| §132 | An affine type is no container argument in any form | active | [`s132-an-affine-type-is-no-container-argument-in-any-form.md`](compiler/s132-an-affine-type-is-no-container-argument-in-any-form.md) |
| §133 | A logical operand sees the narrowing of the operand before it | active | [`s133-a-logical-operand-sees-the-narrowing-of-the-operand-before-it.md`](compiler/s133-a-logical-operand-sees-the-narrowing-of-the-operand-before-it.md) |
| §134 | A type-only import binds a type only | active | [`s134-a-type-only-import-binds-a-type-only.md`](compiler/s134-a-type-only-import-binds-a-type-only.md) |
| §135 | A generic body is checked for every type argument | active; rule 2 replaced and 135.3 retired by §143 | [`s135-a-generic-body-is-checked-for-every-type-argument.md`](compiler/s135-a-generic-body-is-checked-for-every-type-argument.md) |
| §136 | A mirror constant carries its value | active; rules 1 and 1a amended by §364 | [`s136-a-mirror-constant-carries-its-value.md`](compiler/s136-a-mirror-constant-carries-its-value.md) |
| §137 | Modules initialize in dependency post-order | active | [`s137-modules-initialize-in-dependency-post-order.md`](compiler/s137-modules-initialize-in-dependency-post-order.md) |
| §138 | A generic instance body sees every module global | active | [`s138-a-generic-instance-body-sees-every-module-global.md`](compiler/s138-a-generic-instance-body-sees-every-module-global.md) |
| §139 | A `using` in a top-level block disposes at the block exit | active | [`s139-a-using-in-a-top-level-block-disposes.md`](compiler/s139-a-using-in-a-top-level-block-disposes.md) |
| §140 | A generic instance chain that grows without bound is rejected | active | [`s140-a-generic-instance-chain-that-grows-is-rejected.md`](compiler/s140-a-generic-instance-chain-that-grows-is-rejected.md) |
| §141 | A regex literal has no `v` flag | active | [`s141-a-regex-literal-has-no-v-flag.md`](compiler/s141-a-regex-literal-has-no-v-flag.md) |
| §142 | A handle the script keeps is the host's to keep alive | active | [`s142-a-handle-the-script-keeps-is-the-hosts-to-keep-alive.md`](compiler/s142-a-handle-the-script-keeps-is-the-hosts-to-keep-alive.md) |
| §143 | A type parameter is typed as `tsc` types it | active; replaces §135 rule 2 | [`s143-a-type-parameter-is-typed-as-tsc-types-it.md`](compiler/s143-a-type-parameter-is-typed-as-tsc-types-it.md) |
| §144 | Loose equality is strict equality | active; deletes collision C20 | [`s144-loose-equality-is-strict-equality.md`](compiler/s144-loose-equality-is-strict-equality.md) |
| §145 | A finished generator has no reference value | active | [`s145-a-finished-generator-has-no-reference-value.md`](compiler/s145-a-finished-generator-has-no-reference-value.md) |
| §146 | A conditional joins its branch types | active; replaces the §45.2 no-context rule | [`s146-a-conditional-joins-its-branch-types.md`](compiler/s146-a-conditional-joins-its-branch-types.md) |
| §147 | A field initializer reads earlier fields | active; amends C9 | [`s147-a-field-initializer-reads-earlier-fields.md`](compiler/s147-a-field-initializer-reads-earlier-fields.md) |
| §148 | A namespace import is a static qualifier | active; amends C18 | [`s148-a-namespace-import-is-a-static-qualifier.md`](compiler/s148-a-namespace-import-is-a-static-qualifier.md) |
| §149 | A generic call infers its type arguments | active | [`s149-a-generic-call-infers-its-type-arguments.md`](compiler/s149-a-generic-call-infers-its-type-arguments.md) |
| §150 | A postfix update yields the old value | active | [`s150-a-postfix-update-yields-the-old-value.md`](compiler/s150-a-postfix-update-yields-the-old-value.md) |
| §151 | A void generator runs on every tier | active | [`s151-a-void-generator-runs-on-every-tier.md`](compiler/s151-a-void-generator-runs-on-every-tier.md) |
| §152 | A worker trap reports its own site | active | [`s152-a-worker-trap-reports-its-own-site.md`](compiler/s152-a-worker-trap-reports-its-own-site.md) |
| §153 | Every subset rejection carries its divergence | active | [`s153-every-subset-rejection-carries-its-divergence.md`](compiler/s153-every-subset-rejection-carries-its-divergence.md) |
| §154 | Every rejection site states its tsc class | active | [`s154-every-rejection-site-states-its-tsc-class.md`](compiler/s154-every-rejection-site-states-its-tsc-class.md) |
| §155 | Member modifiers are enforced as tsc enforces them | active | [`s155-member-modifiers-are-enforced-as-tsc-enforces-them.md`](compiler/s155-member-modifiers-are-enforced-as-tsc-enforces-them.md) |
| §156 | An initializer types an unannotated declaration | active | [`s156-an-initializer-types-an-unannotated-declaration.md`](compiler/s156-an-initializer-types-an-unannotated-declaration.md) |
| §157 | A lambda captures `this` in a reference-class method | active | [`s157-a-lambda-captures-this-in-a-reference-class-method.md`](compiler/s157-a-lambda-captures-this-in-a-reference-class-method.md) |
| §158 | A local is assigned before it is read | active | [`s158-a-local-is-assigned-before-it-is-read.md`](compiler/s158-a-local-is-assigned-before-it-is-read.md) |
| §159 | An assignment narrows a nullable location | active | [`s159-an-assignment-narrows-a-nullable-location.md`](compiler/s159-an-assignment-narrows-a-nullable-location.md) |
| §160 | Checker cost does not grow with inference | active | [`s160-checker-cost-does-not-grow-with-inference.md`](compiler/s160-checker-cost-does-not-grow-with-inference.md) |
| §161 | Narrowing cost follows the live facts | active | [`s161-narrowing-cost-follows-the-live-facts.md`](compiler/s161-narrowing-cost-follows-the-live-facts.md) |
| §162 | The narrowing flow follows negation, loops, and lambdas | active; rule 4 amended by §372 | [`s162-the-narrowing-flow-follows-negation-loops-and-lambdas.md`](compiler/s162-the-narrowing-flow-follows-negation-loops-and-lambdas.md) |
| §163 | An indexed read is not narrowed | active | [`s163-an-indexed-read-is-not-narrowed.md`](compiler/s163-an-indexed-read-is-not-narrowed.md) |
| §164 | One exit predicate, and the required arguments | active | [`s164-one-exit-predicate-and-the-required-arguments.md`](compiler/s164-one-exit-predicate-and-the-required-arguments.md) |
| §165 | The async documentation states the contract | active | [`s165-the-async-documentation-states-the-contract.md`](compiler/s165-the-async-documentation-states-the-contract.md) |
| §166 | `Promise.all` over an array of handles | active | [`s166-promise-all-over-an-array-of-handles.md`](compiler/s166-promise-all-over-an-array-of-handles.md) |
| §167 | Async function values and non-capturing async arrows | active | [`s167-async-function-values-and-non-capturing-async-arrows.md`](compiler/s167-async-function-values-and-non-capturing-async-arrows.md) |
| §168 | A checkpoint with a dispatch budget | active | [`s168-a-checkpoint-with-a-dispatch-budget.md`](compiler/s168-a-checkpoint-with-a-dispatch-budget.md) |
| §169 | The host reads each async task | active | [`s169-the-host-reads-each-async-task.md`](compiler/s169-the-host-reads-each-async-task.md) |
| §170 | A task group joins its tasks | active | [`s170-a-task-group-joins-its-tasks.md`](compiler/s170-a-task-group-joins-its-tasks.md) |
| §171 | An array owns its counted elements | active; rule 5a amended by §373 | [`s171-an-array-owns-its-counted-elements.md`](compiler/s171-an-array-owns-its-counted-elements.md) |
| §172 | A reference object releases its counted values | active | [`s172-a-reference-object-releases-its-counted-values.md`](compiler/s172-a-reference-object-releases-its-counted-values.md) |
| §173 | Each `TscRejects` site is split on its fact | active | [`s173-each-tsc-rejects-site-is-split-on-its-fact.md`](compiler/s173-each-tsc-rejects-site-is-split-on-its-fact.md) |
| §174 | A zero-length store clears an array | active | [`s174-a-zero-length-store-clears-an-array.md`](compiler/s174-a-zero-length-store-clears-an-array.md) |
| §175 | A counted capture stays in its block | active | [`s175-a-counted-capture-stays-in-its-block.md`](compiler/s175-a-counted-capture-stays-in-its-block.md) |
| §176 | A dropped generator releases its frame | active | [`s176-a-dropped-generator-releases-its-frame.md`](compiler/s176-a-dropped-generator-releases-its-frame.md) |
| §177 | Bookkeeping cost stays linear | active | [`s177-bookkeeping-cost-stays-linear.md`](compiler/s177-bookkeeping-cost-stays-linear.md) |
| §178 | A host operation completes a promise | active | [`s178-a-host-operation-completes-a-promise.md`](compiler/s178-a-host-operation-completes-a-promise.md) |
| §179 | A boundary value has its C ABI form | active | [`s179-a-boundary-value-has-its-c-abi-form.md`](compiler/s179-a-boundary-value-has-its-c-abi-form.md) |
| §180 | A `finally` block runs on each exit | active | [`s180-a-finally-block-runs-on-each-exit.md`](compiler/s180-a-finally-block-runs-on-each-exit.md) |
| §181 | An async arrow owns its captures | active; rule 1 amended by §371; rule 8 deleted by §373 | [`s181-an-async-arrow-owns-its-captures.md`](compiler/s181-an-async-arrow-owns-its-captures.md) |
| §182 | A diagnostic shows the form it rejects | active | [`s182-a-diagnostic-shows-the-form-it-rejects.md`](compiler/s182-a-diagnostic-shows-the-form-it-rejects.md) |
| §183 | A host-facing definition has its declared type | active | [`s183-a-host-facing-definition-has-its-declared-type.md`](compiler/s183-a-host-facing-definition-has-its-declared-type.md) |
| §184 | A completion returns a string or bytes | active | [`s184-a-completion-returns-a-string-or-bytes.md`](compiler/s184-a-completion-returns-a-string-or-bytes.md) |
| §185 | A file module that the host enables | active | [`s185-a-file-module-that-the-host-enables.md`](compiler/s185-a-file-module-that-the-host-enables.md) |
| §186 | `then`, `catch`, and `finally` on a promise | active | [`s186-then-catch-and-finally-on-a-promise.md`](compiler/s186-then-catch-and-finally-on-a-promise.md) |
| §187 | A field with no read lowering is not read | active | [`s187-a-field-with-no-read-lowering-is-not-read.md`](compiler/s187-a-field-with-no-read-lowering-is-not-read.md) |
| §188 | A handle inside a value has an origin | active | [`s188-a-handle-inside-a-value-has-an-origin.md`](compiler/s188-a-handle-inside-a-value-has-an-origin.md) |
| §189 | The `boundary` command shows each crossing | active | [`s189-the-boundary-command-shows-each-crossing.md`](compiler/s189-the-boundary-command-shows-each-crossing.md) |
| §190 | A dev run forks only a single-threaded process | active | [`s190-a-dev-run-forks-only-a-single-threaded-process.md`](compiler/s190-a-dev-run-forks-only-a-single-threaded-process.md) |
| §191 | A padding does not end inside a UTF-8 sequence | active | [`s191-a-padding-does-not-end-inside-a-utf-8-sequence.md`](compiler/s191-a-padding-does-not-end-inside-a-utf-8-sequence.md) |
| §192 | A ship link removes unreferenced code | active | [`s192-a-ship-link-removes-unreferenced-code.md`](compiler/s192-a-ship-link-removes-unreferenced-code.md) |
| §193 | A text module counts graphemes and normalizes to NFC | active | [`s193-a-text-module-counts-graphemes-and-normalizes-to-nfc.md`](compiler/s193-a-text-module-counts-graphemes-and-normalizes-to-nfc.md) |
| §194 | A JSON mismatch names its path | active | [`s194-a-json-mismatch-names-its-path.md`](compiler/s194-a-json-mismatch-names-its-path.md) |
| §195 | A reference result can be `undefined` | active | [`s195-a-reference-result-can-be-undefined.md`](compiler/s195-a-reference-result-can-be-undefined.md) |
| §196 | `pop` and `shift` give `undefined` on an empty array | active | [`s196-pop-and-shift-give-undefined-on-an-empty-array.md`](compiler/s196-pop-and-shift-give-undefined-on-an-empty-array.md) |
| §197 | A generic constructor and a generic method infer their type arguments | active | [`s197-a-generic-constructor-and-method-infer-their-type-arguments.md`](compiler/s197-a-generic-constructor-and-method-infer-their-type-arguments.md) |
| §198 | A constructor parameter property declares a field | active | [`s198-a-constructor-parameter-property-declares-a-field.md`](compiler/s198-a-constructor-parameter-property-declares-a-field.md) |
| §199 | Logical assignment is a tested assignment | active | [`s199-logical-assignment-is-a-tested-assignment.md`](compiler/s199-logical-assignment-is-a-tested-assignment.md) |
| §200 | A switch over every enum member ends the flow | active | [`s200-a-switch-over-every-enum-member-ends-the-flow.md`](compiler/s200-a-switch-over-every-enum-member-ends-the-flow.md) |
| §201 | `push`, `Math.max`, `Math.min`, and `Array.of` take any argument count | active | [`s201-push-max-min-and-array-of-take-any-argument-count.md`](compiler/s201-push-max-min-and-array-of-take-any-argument-count.md) |
| §202 | A type alias names its aliased type | active | [`s202-a-type-alias-names-its-aliased-type.md`](compiler/s202-a-type-alias-names-its-aliased-type.md) |
| §203 | `do…while` runs its body before its test | active | [`s203-do-while-runs-its-body-before-its-test.md`](compiler/s203-do-while-runs-its-body-before-its-test.md) |
| §204 | Global `isNaN` and `isFinite`, an array in a template, `satisfies`, and `debugger` | active | [`s204-four-forms-that-erase.md`](compiler/s204-four-forms-that-erase.md) |
| §205 | A class cannot declare `implements` | active | [`s205-a-class-cannot-declare-implements.md`](compiler/s205-a-class-cannot-declare-implements.md) |
| §206 | A private name is a private member | active | [`s206-a-private-name-is-a-private-member.md`](compiler/s206-a-private-name-is-a-private-member.md) |
| §207 | A static method and a local function are function values | active | [`s207-a-static-method-and-a-local-function-are-function-values.md`](compiler/s207-a-static-method-and-a-local-function-are-function-values.md) |
| §208 | An interface is a constraint | active | [`s208-an-interface-is-a-constraint.md`](compiler/s208-an-interface-is-a-constraint.md) |
| §209 | An assignment to a method names the method | active | [`s209-an-assignment-to-a-method-names-the-method.md`](compiler/s209-an-assignment-to-a-method-names-the-method.md) |
| §210 | A store to a shadow root reaches the MSVC output | active | [`s210-a-store-to-a-shadow-root-reaches-msvc-output.md`](compiler/s210-a-store-to-a-shadow-root-reaches-msvc-output.md) |
| §211 | A `switch` with no case test is a branch | active | [`s211-a-switch-with-no-case-test-is-a-branch.md`](compiler/s211-a-switch-with-no-case-test-is-a-branch.md) |
| §212 | A generic call infers from its contextual result type | active | [`s212-a-generic-call-infers-from-its-contextual-result-type.md`](compiler/s212-a-generic-call-infers-from-its-contextual-result-type.md) |
| §213 | A gate run compares the fastest runs | active | [`s213-a-gate-run-compares-the-fastest-runs.md`](compiler/s213-a-gate-run-compares-the-fastest-runs.md) |
| §214 | The runtime archive builds under the pinned toolchain | active | [`s214-the-runtime-archive-builds-under-the-pinned-toolchain.md`](compiler/s214-the-runtime-archive-builds-under-the-pinned-toolchain.md) |
| §215 | Inference reads `Promise<T>` and `Array<T>` | active | [`s215-inference-reads-promise-and-array-forms.md`](compiler/s215-inference-reads-promise-and-array-forms.md) |
| §216 | `join` formats a string-literal alias | active | [`s216-join-formats-a-string-literal-alias.md`](compiler/s216-join-formats-a-string-literal-alias.md) |
| §217 | A nullable array | active | [`s217-a-nullable-array.md`](compiler/s217-a-nullable-array.md) |
| §218 | A nullable string | active | [`s218-a-nullable-string.md`](compiler/s218-a-nullable-string.md) |
| §219 | A string result can be `undefined`, and equality narrows | active | [`s219-a-string-result-can-be-undefined.md`](compiler/s219-a-string-result-can-be-undefined.md) |
| §220 | A `FixedArray` traversal reads its place | active | [`s220-a-fixed-array-traversal-reads-its-place.md`](compiler/s220-a-fixed-array-traversal-reads-its-place.md) |
| §221 | A method that moves its array is rejected on an element | active | [`s221-a-method-that-moves-its-array-is-rejected-on-an-element.md`](compiler/s221-a-method-that-moves-its-array-is-rejected-on-an-element.md) |
| §222 | The `collect` limits follow the measurement | active | [`s222-the-collect-limits-follow-the-measurement.md`](compiler/s222-the-collect-limits-follow-the-measurement.md) |
| §223 | A host entry during a host entry traps | active | [`s223-a-host-entry-during-a-host-entry-traps.md`](compiler/s223-a-host-entry-during-a-host-entry-traps.md) |
| §224 | A callback outside a host entry is a host entry | active | [`s224-a-callback-outside-a-host-entry-is-a-host-entry.md`](compiler/s224-a-callback-outside-a-host-entry-is-a-host-entry.md) |
| §225 | A benchmark compiles with the ship C compiler | active | [`s225-a-benchmark-compiles-with-the-ship-c-compiler.md`](compiler/s225-a-benchmark-compiles-with-the-ship-c-compiler.md) |
| §226 | The x86-64 and Windows limits follow the measurement | active | [`s226-the-x86-64-and-windows-limits-follow-the-measurement.md`](compiler/s226-the-x86-64-and-windows-limits-follow-the-measurement.md) |
| §227 | A fact on both arms of `\|\|` narrows | active | [`s227-a-fact-on-both-arms-of-or-narrows.md`](compiler/s227-a-fact-on-both-arms-of-or-narrows.md) |
| §228 | Two nullable references compare by identity | active | [`s228-two-nullable-references-compare-by-identity.md`](compiler/s228-two-nullable-references-compare-by-identity.md) |
| §229 | A callback result takes the context of the call | active | [`s229-a-callback-result-takes-the-context-of-the-call.md`](compiler/s229-a-callback-result-takes-the-context-of-the-call.md) |
| §230 | A built-in call is accepted only where `tsc` accepts it | active | [`s230-a-built-in-call-is-accepted-only-where-tsc-accepts-it.md`](compiler/s230-a-built-in-call-is-accepted-only-where-tsc-accepts-it.md) |
| §231 | Each call reads its type arguments | active | [`s231-each-call-reads-its-type-arguments.md`](compiler/s231-each-call-reads-its-type-arguments.md) |
| §232 | An operand takes the context of its expression | active | [`s232-an-operand-takes-the-context-of-its-expression.md`](compiler/s232-an-operand-takes-the-context-of-its-expression.md) |
| §233 | A `then` callback result takes the context of the call | active | [`s233-a-then-callback-result-takes-the-context-of-the-call.md`](compiler/s233-a-then-callback-result-takes-the-context-of-the-call.md) |
| §234 | `await` reads the handle of a synchronous call | active | [`s234-await-reads-the-handle-of-a-synchronous-call.md`](compiler/s234-await-reads-the-handle-of-a-synchronous-call.md) |
| §235 | A function type takes a nullable handle variance | active | [`s235-a-function-type-takes-a-nullable-handle-variance.md`](compiler/s235-a-function-type-takes-a-nullable-handle-variance.md) |
| §236 | An async return adopts a handle | active | [`s236-an-async-return-adopts-a-handle.md`](compiler/s236-an-async-return-adopts-a-handle.md) |
| §237 | A `void` function returns a `void` operand | active | [`s237-a-void-function-returns-a-void-operand.md`](compiler/s237-a-void-function-returns-a-void-operand.md) |
| §238 | A lambda with no value result is `void` | active | [`s238-a-lambda-with-no-value-result-is-void.md`](compiler/s238-a-lambda-with-no-value-result-is-void.md) |
| §239 | A recursive `void` lambda decides its type from its syntax | active | [`s239-a-recursive-void-lambda-decides-its-type-from-its-syntax.md`](compiler/s239-a-recursive-void-lambda-decides-its-type-from-its-syntax.md) |
| §240 | A named function takes a `void` result place | active | [`s240-a-named-function-takes-a-void-result-place.md`](compiler/s240-a-named-function-takes-a-void-result-place.md) |
| §241 | A class read before its declaration is rejected | active | [`s241-a-class-read-before-its-declaration-is-rejected.md`](compiler/s241-a-class-read-before-its-declaration-is-rejected.md) |
| §242 | A value lambda and a conditional take a `void` result place | active | [`s242-a-value-lambda-and-a-conditional-take-a-void-result-place.md`](compiler/s242-a-value-lambda-and-a-conditional-take-a-void-result-place.md) |
| §243 | A function with fewer parameters takes a function type | active | [`s243-a-function-with-fewer-parameters-takes-a-function-type.md`](compiler/s243-a-function-with-fewer-parameters-takes-a-function-type.md) |
| §244 | A built-in callback takes a function with fewer parameters | active | [`s244-a-built-in-callback-takes-a-function-with-fewer-parameters.md`](compiler/s244-a-built-in-callback-takes-a-function-with-fewer-parameters.md) |
| §245 | A nested `then` takes the context of its adoption | active | [`s245-a-nested-then-takes-the-context-of-its-adoption.md`](compiler/s245-a-nested-then-takes-the-context-of-its-adoption.md) |
| §246 | A const local function value takes an adapter that captures it | active | [`s246-a-const-local-function-value-takes-an-adapter-that-captures-it.md`](compiler/s246-a-const-local-function-value-takes-an-adapter-that-captures-it.md) |
| §247 | A `void` result place names the handle that it drops | active | [`s247-a-void-result-place-names-the-handle-it-drops.md`](compiler/s247-a-void-result-place-names-the-handle-it-drops.md) |
| §248 | A context-free list of functions takes the type that each fits | active | [`s248-a-context-free-list-of-functions-takes-the-type-that-each-fits.md`](compiler/s248-a-context-free-list-of-functions-takes-the-type-that-each-fits.md) |
| §249 | An element hint gives no parameter types to a lambda | active | [`s249-an-element-hint-gives-no-parameter-types-to-a-lambda.md`](compiler/s249-an-element-hint-gives-no-parameter-types-to-a-lambda.md) |
| §250 | A `void` function returns `undefined` | active | [`s250-a-void-function-returns-undefined.md`](compiler/s250-a-void-function-returns-undefined.md) |
| §251 | A nullable function type gives a lambda its parameter types | active | [`s251-a-nullable-function-type-gives-a-lambda-its-parameter-types.md`](compiler/s251-a-nullable-function-type-gives-a-lambda-its-parameter-types.md) |
| §252 | A lambda in a type parameter place names no TypeScript form | active | [`s252-a-lambda-in-a-type-parameter-place-names-no-typescript-form.md`](compiler/s252-a-lambda-in-a-type-parameter-place-names-no-typescript-form.md) |
| §253 | A binding named `undefined` is a binding | active | [`s253-a-binding-named-undefined-is-a-binding.md`](compiler/s253-a-binding-named-undefined-is-a-binding.md) |
| §254 | Each `FixedArray` type has a C form | active | [`s254-each-fixedarray-type-has-a-c-form.md`](compiler/s254-each-fixedarray-type-has-a-c-form.md) |
| §255 | An operand hold is a release owner | active | [`s255-an-operand-hold-is-a-release-owner.md`](compiler/s255-an-operand-hold-is-a-release-owner.md) |
| §256 | A default call takes its own count of each argument | active | [`s256-a-default-call-takes-its-own-count-of-each-argument.md`](compiler/s256-a-default-call-takes-its-own-count-of-each-argument.md) |
| §257 | A parameter default discharges its handle | active | [`s257-a-parameter-default-discharges-its-handle.md`](compiler/s257-a-parameter-default-discharges-its-handle.md) |
| §258 | A conditional in a statement place takes `void` leaves | active | [`s258-a-conditional-in-a-statement-place-takes-void-leaves.md`](compiler/s258-a-conditional-in-a-statement-place-takes-void-leaves.md) |
| §259 | A string-literal alias converts to `string` | active | [`s259-a-string-literal-alias-converts-to-string.md`](compiler/s259-a-string-literal-alias-converts-to-string.md) |
| §260 | The downstream script keeps a changed lockfile | active | [`s260-the-downstream-script-keeps-a-changed-lockfile.md`](compiler/s260-the-downstream-script-keeps-a-changed-lockfile.md) |
| §261 | The reload fingerprint holds each layout input | active | [`s261-the-reload-fingerprint-holds-each-layout-input.md`](compiler/s261-the-reload-fingerprint-holds-each-layout-input.md) |
| §262 | A runtime build writes where its reader reads | active | [`s262-a-runtime-build-writes-where-its-reader-reads.md`](compiler/s262-a-runtime-build-writes-where-its-reader-reads.md) |
| §263 | A raw registration is `unsafe` | active | [`s263-a-raw-registration-is-unsafe.md`](compiler/s263-a-raw-registration-is-unsafe.md) |
| §264 | A foreign call releases its scratch before the trap check | active | [`s264-a-foreign-call-releases-its-scratch-before-the-trap-check.md`](compiler/s264-a-foreign-call-releases-its-scratch-before-the-trap-check.md) |
| §265 | A header binds with its own directory | active | [`s265-a-header-binds-with-its-own-directory.md`](compiler/s265-a-header-binds-with-its-own-directory.md) |
| §266 | A failed load watches each file it tried | active | [`s266-a-failed-load-watches-each-file-it-tried.md`](compiler/s266-a-failed-load-watches-each-file-it-tried.md) |
| §267 | Two modules cannot share a stem | active | [`s267-two-modules-cannot-share-a-stem.md`](compiler/s267-two-modules-cannot-share-a-stem.md) |
| §268 | A retained-output write error fails the run | active | [`s268-a-retained-output-write-error-fails-the-run.md`](compiler/s268-a-retained-output-write-error-fails-the-run.md) |
| §269 | A boundary graph walk visits each struct once | active | [`s269-a-boundary-graph-walk-visits-each-struct-once.md`](compiler/s269-a-boundary-graph-walk-visits-each-struct-once.md) |
| §270 | The interop device ends its registrations when it is freed | active | [`s270-the-interop-device-ends-its-registrations-when-it-is-freed.md`](compiler/s270-the-interop-device-ends-its-registrations-when-it-is-freed.md) |
| §271 | A Map or Set iteration ends with its owner | active | [`s271-a-map-or-set-iteration-ends-with-its-owner.md`](compiler/s271-a-map-or-set-iteration-ends-with-its-owner.md) |
| §272 | A session with a failed initializer runs no entry | active | [`s272-a-session-with-a-failed-initializer-runs-no-entry.md`](compiler/s272-a-session-with-a-failed-initializer-runs-no-entry.md) |
| §273 | The suspension live-in analysis reaches a fixed point | active | [`s273-the-suspension-live-in-analysis-reaches-a-fixed-point.md`](compiler/s273-the-suspension-live-in-analysis-reaches-a-fixed-point.md) |
| §274 | A capturing lambda that escapes owns its environment | active | [`s274-a-capturing-lambda-that-escapes-owns-its-environment.md`](compiler/s274-a-capturing-lambda-that-escapes-owns-its-environment.md) |
| §275 | A Worker Context spawns no Worker | active | [`s275-a-worker-context-spawns-no-worker.md`](compiler/s275-a-worker-context-spawns-no-worker.md) |
| §276 | The gate script tests run once, with a hygiene stub | active; rules 4 and 6 amended by §361 | [`s276-the-gate-script-tests-run-once-with-a-hygiene-stub.md`](compiler/s276-the-gate-script-tests-run-once-with-a-hygiene-stub.md) |
| §277 | The interpreter runs a small matrix witness, not the a22 benchmark | active | [`s277-the-interpreter-runs-a-small-matrix-witness.md`](compiler/s277-the-interpreter-runs-a-small-matrix-witness.md) |
| §278 | The golden sweep runs each entry once | active | [`s278-the-golden-sweep-runs-each-entry-once.md`](compiler/s278-the-golden-sweep-runs-each-entry-once.md) |
| §279 | The frame-root corpus check runs its entries on a pool | active | [`s279-the-frame-root-corpus-check-runs-its-entries-on-a-pool.md`](compiler/s279-the-frame-root-corpus-check-runs-its-entries-on-a-pool.md) |
| §280 | The example host tests use the CLI that cargo built for the test | active | [`s280-the-example-host-tests-use-the-cli-that-cargo-built.md`](compiler/s280-the-example-host-tests-use-the-cli-that-cargo-built.md) |
| §281 | The generic matrix checks each control and each record once | active | [`s281-the-generic-matrix-checks-each-control-and-record-once.md`](compiler/s281-the-generic-matrix-checks-each-control-and-record-once.md) |
| §282 | The mutation sweep runs its inputs on a pool | active | [`s282-the-mutation-sweep-runs-its-inputs-on-a-pool.md`](compiler/s282-the-mutation-sweep-runs-its-inputs-on-a-pool.md) |
| §283 | Three test assertions that cannot fail are replaced | active | [`s283-three-test-assertions-that-cannot-fail-are-replaced.md`](compiler/s283-three-test-assertions-that-cannot-fail-are-replaced.md) |
| §284 | A local lambda calls itself | active | [`s284-a-local-lambda-calls-itself.md`](compiler/s284-a-local-lambda-calls-itself.md) |
| §285 | A local lambda takes its self-call type from the `const` annotation | active | [`s285-a-local-lambda-takes-its-self-call-type-from-the-const-annotation.md`](compiler/s285-a-local-lambda-takes-its-self-call-type-from-the-const-annotation.md) |
| §286 | A `return` of a `void` operand keeps a lambda `void` | active | [`s286-a-return-of-a-void-operand-keeps-a-lambda-void.md`](compiler/s286-a-return-of-a-void-operand-keeps-a-lambda-void.md) |
| §287 | An async `void` lambda returns a `Promise<void>` | active | [`s287-an-async-void-lambda-returns-a-promise-of-void.md`](compiler/s287-an-async-void-lambda-returns-a-promise-of-void.md) |
| §288 | A call of a `const` lambda by its name takes its defaults | active | [`s288-a-call-of-a-const-lambda-by-its-name-takes-its-defaults.md`](compiler/s288-a-call-of-a-const-lambda-by-its-name-takes-its-defaults.md) |
| §289 | A `void` `catch` callback gives a `Promise<void>` | active | [`s289-a-void-catch-callback-gives-a-promise-of-void.md`](compiler/s289-a-void-catch-callback-gives-a-promise-of-void.md) |
| §290 | A `void` result inference rejects a cycle | active | [`s290-a-void-result-inference-rejects-a-cycle.md`](compiler/s290-a-void-result-inference-rejects-a-cycle.md) |
| §291 | A default reads a captured local, and an async default fails the handle | active | [`s291-a-default-reads-a-captured-local-and-an-async-default-fails-the-handle.md`](compiler/s291-a-default-reads-a-captured-local-and-an-async-default-fails-the-handle.md) |
| §292 | An async `void` `catch` callback gives a `Promise<void>` | active | [`s292-an-async-void-catch-callback-gives-a-promise-of-void.md`](compiler/s292-an-async-void-catch-callback-gives-a-promise-of-void.md) |
| §293 | Local lambdas in a group share one environment | active | [`s293-local-lambdas-in-a-group-share-one-environment.md`](compiler/s293-local-lambdas-in-a-group-share-one-environment.md) |
| §294 | The reload fingerprint holds the absence of a field | active | [`s294-the-reload-fingerprint-holds-the-absence-of-a-field.md`](compiler/s294-the-reload-fingerprint-holds-the-absence-of-a-field.md) |
| §295 | An operand that can raise holds the operands before it | active | [`s295-an-operand-that-can-raise-holds-the-operands-before-it.md`](compiler/s295-an-operand-that-can-raise-holds-the-operands-before-it.md) |
| §296 | A foreign call releases its scratch on each exit | active | [`s296-a-foreign-call-releases-its-scratch-on-each-exit.md`](compiler/s296-a-foreign-call-releases-its-scratch-on-each-exit.md) |
| §297 | An invalidation list names only values that dominate it | active | [`s297-an-invalidation-list-names-only-values-that-dominate-it.md`](compiler/s297-an-invalidation-list-names-only-values-that-dominate-it.md) |
| §298 | The ship tier asserts the string view of a bound callback | active | [`s298-the-ship-tier-asserts-the-string-view-of-a-bound-callback.md`](compiler/s298-the-ship-tier-asserts-the-string-view-of-a-bound-callback.md) |
| §299 | A string-literal alias is a `string` operand | active | [`s299-a-string-literal-alias-is-a-string-operand.md`](compiler/s299-a-string-literal-alias-is-a-string-operand.md) |
| §300 | A statement place drops each value leaf | active | [`s300-a-statement-place-drops-each-value-leaf.md`](compiler/s300-a-statement-place-drops-each-value-leaf.md) |
| §301 | A type argument is inferred from the narrowed argument | withdrawn 2026-11-15; no rule landed | [`s301-a-type-argument-is-inferred-from-the-narrowed-argument.md`](compiler/s301-a-type-argument-is-inferred-from-the-narrowed-argument.md) |
| §302 | Test and tooling fixes from open lists | active | [`s302-test-and-tooling-fixes-from-open-lists.md`](compiler/s302-test-and-tooling-fixes-from-open-lists.md) |
| §303 | Diagnostic text fixes from open lists | active | [`s303-diagnostic-text-fixes-from-open-lists.md`](compiler/s303-diagnostic-text-fixes-from-open-lists.md) |
| §304 | A non-null store and a `const` global keep narrowing | active | [`s304-a-non-null-store-and-a-const-global-keep-narrowing.md`](compiler/s304-a-non-null-store-and-a-const-global-keep-narrowing.md) |
| §305 | A conditional or spread element takes part in the list type | active | [`s305-a-conditional-or-spread-element-takes-part-in-the-list-type.md`](compiler/s305-a-conditional-or-spread-element-takes-part-in-the-list-type.md) |
| §306 | Cycles through a local lambda or a list, and the class hash | active | [`s306-cycles-through-a-local-lambda-or-a-list-and-the-class-hash.md`](compiler/s306-cycles-through-a-local-lambda-or-a-list-and-the-class-hash.md) |
| §307 | Each divergence shows an accepted program, or states that none exists | active | [`s307-each-divergence-shows-an-accepted-program-or-states-that-none-exists.md`](compiler/s307-each-divergence-shows-an-accepted-program-or-states-that-none-exists.md) |
| §308 | An approximation rejection names the form to write | active | [`s308-an-approximation-rejection-names-the-form-to-write.md`](compiler/s308-an-approximation-rejection-names-the-form-to-write.md) |
| §309 | A site that only tsc-rejected programs reach claims no tsc acceptance | active | [`s309-a-site-that-only-tsc-rejected-programs-reach-claims-no-tsc-acceptance.md`](compiler/s309-a-site-that-only-tsc-rejected-programs-reach-claims-no-tsc-acceptance.md) |
| §310 | An embedder error carries the rule, the note, and the block | active | [`s310-an-embedder-error-carries-the-rule-the-note-and-the-block.md`](compiler/s310-an-embedder-error-carries-the-rule-the-note-and-the-block.md) |
| §311 | Each rejection site shows an example of its own form | active | [`s311-each-rejection-site-shows-an-example-of-its-own-form.md`](compiler/s311-each-rejection-site-shows-an-example-of-its-own-form.md) |
| §312 | A site that two forms reach splits by form | active | [`s312-a-site-that-two-forms-reach-splits-by-form.md`](compiler/s312-a-site-that-two-forms-reach-splits-by-form.md) |
| §313 | A callback leaf and an asserted lambda get the diagnostic of their form | active | [`s313-a-callback-leaf-and-an-asserted-lambda-get-the-diagnostic-of-their-form.md`](compiler/s313-a-callback-leaf-and-an-asserted-lambda-get-the-diagnostic-of-their-form.md) |
| §315 | A loop keeps a local fact that holds at each back edge | active | [`s315-a-loop-keeps-a-local-fact-that-holds-at-each-back-edge.md`](compiler/s315-a-loop-keeps-a-local-fact-that-holds-at-each-back-edge.md) |
| §316 | A readonly literal field is a literal operand | active | [`s316-a-readonly-literal-field-is-a-literal-operand.md`](compiler/s316-a-readonly-literal-field-is-a-literal-operand.md) |
| §317 | A handle that reaches an await on some paths only is not discharged | active | [`s317-a-handle-that-reaches-an-await-on-some-paths-only-is-not-discharged.md`](compiler/s317-a-handle-that-reaches-an-await-on-some-paths-only-is-not-discharged.md) |
| §318 | An optional context and an optional handle return | active | [`s318-an-optional-context-and-an-optional-handle-return.md`](compiler/s318-an-optional-context-and-an-optional-handle-return.md) |
| §319 | A nullish right operand in a generic body takes the context | active | [`s319-a-nullish-right-operand-in-a-generic-body-takes-the-context.md`](compiler/s319-a-nullish-right-operand-in-a-generic-body-takes-the-context.md) |
| §320 | A function with defaults fits a place with fewer parameters | active | [`s320-a-function-with-defaults-fits-a-place-with-fewer-parameters.md`](compiler/s320-a-function-with-defaults-fits-a-place-with-fewer-parameters.md) |
| §321 | A string case label compares an alias subject as a string | active | [`s321-a-string-case-label-compares-an-alias-subject-as-a-string.md`](compiler/s321-a-string-case-label-compares-an-alias-subject-as-a-string.md) |
| §322 | A static readonly field keeps its narrowing | active | [`s322-a-static-readonly-field-keeps-its-narrowing.md`](compiler/s322-a-static-readonly-field-keeps-its-narrowing.md) |
| §323 | A foreign call keeps the storage it borrows | active | [`s323-a-foreign-call-keeps-the-storage-it-borrows.md`](compiler/s323-a-foreign-call-keeps-the-storage-it-borrows.md) |
| §324 | A C array parameter is a pointer to the script array | active | [`s324-a-c-array-parameter-is-a-pointer-to-the-script-array.md`](compiler/s324-a-c-array-parameter-is-a-pointer-to-the-script-array.md) |
| §325 | A C write that replaces a pointer is received or stops | active | [`s325-a-c-write-that-replaces-a-pointer-is-received-or-stops.md`](compiler/s325-a-c-write-that-replaces-a-pointer-is-received-or-stops.md) |
| §326 | A fixed array of structs in a rebuilt struct is built element by element | active | [`s326-a-fixed-array-of-structs-in-a-rebuilt-struct-is-built-element-by-element.md`](compiler/s326-a-fixed-array-of-structs-in-a-rebuilt-struct-is-built-element-by-element.md) |
| §327 | C bytes become a valid string | active | [`s327-c-bytes-become-a-valid-string.md`](compiler/s327-c-bytes-become-a-valid-string.md) |
| §328 | A function with fewer parameters takes a C callback type | active | [`s328-a-function-with-fewer-parameters-takes-a-c-callback-type.md`](compiler/s328-a-function-with-fewer-parameters-takes-a-c-callback-type.md) |
| §329 | A parameter borrows its handle | active | [`s329-a-parameter-borrows-its-handle.md`](compiler/s329-a-parameter-borrows-its-handle.md) |
| §330 | Two different literals do not compare | active | [`s330-two-different-literals-do-not-compare.md`](compiler/s330-two-different-literals-do-not-compare.md) |
| §331 | A capture of an array element names the array | active | [`s331-a-capture-of-an-array-element-names-the-array.md`](compiler/s331-a-capture-of-an-array-element-names-the-array.md) |
| §332 | An indirect call runs the values that reach it | active | [`s332-an-indirect-call-runs-the-values-that-reach-it.md`](compiler/s332-an-indirect-call-runs-the-values-that-reach-it.md) |
| §333 | A fresh local array does not move the receiver | active | [`s333-a-fresh-local-array-does-not-move-the-receiver.md`](compiler/s333-a-fresh-local-array-does-not-move-the-receiver.md) |
| §334 | An interface method, a spread, and a `then` callback take handle variance | active | [`s334-an-interface-method-a-spread-and-a-then-callback-take-handle-variance.md`](compiler/s334-an-interface-method-a-spread-and-a-then-callback-take-handle-variance.md) |
| §335 | A call through a constraint has the constraint type | active | [`s335-a-call-through-a-constraint-has-the-constraint-type.md`](compiler/s335-a-call-through-a-constraint-has-the-constraint-type.md) |
| §336 | A type argument and a plain template give their literal context | active | [`s336-a-type-argument-and-a-plain-template-give-their-literal-context.md`](compiler/s336-a-type-argument-and-a-plain-template-give-their-literal-context.md) |
| §337 | A test states its cost and does no work twice | active | [`s337-a-test-states-its-cost-and-does-no-work-twice.md`](compiler/s337-a-test-states-its-cost-and-does-no-work-twice.md) |
| §338 | A check can fail and a test can fire | active | [`s338-a-check-can-fail-and-a-test-can-fire.md`](compiler/s338-a-check-can-fail-and-a-test-can-fire.md) |
| §339 | A literal const, a worker entry, and an optional leaf follow `tsc` | active | [`s339-a-literal-const-a-worker-entry-and-an-optional-leaf-follow-tsc.md`](compiler/s339-a-literal-const-a-worker-entry-and-an-optional-leaf-follow-tsc.md) |
| §340 | A file entry runs under `node`, and a gate failure names its cause | active | [`s340-a-file-entry-runs-under-node-and-a-gate-failure-names-its-cause.md`](compiler/s340-a-file-entry-runs-under-node-and-a-gate-failure-names-its-cause.md) |
| §341 | The front end parses with `oxc` | active | [`s341-the-front-end-parses-with-oxc.md`](compiler/s341-the-front-end-parses-with-oxc.md) |
| §342 | A Context collects automatically | active | [`s342-a-context-collects-automatically.md`](compiler/s342-a-context-collects-automatically.md) |
| §343 | W001 is retired | active | [`s343-w001-is-retired.md`](compiler/s343-w001-is-retired.md) |
| §344 | The mark does not read a buffer that holds no handle | active | [`s344-the-mark-does-not-read-a-buffer-that-holds-no-handle.md`](compiler/s344-the-mark-does-not-read-a-buffer-that-holds-no-handle.md) |
| §345 | A runtime operation keeps what it reads after a callback | active | [`s345-a-runtime-operation-keeps-what-it-reads-after-a-callback.md`](compiler/s345-a-runtime-operation-keeps-what-it-reads-after-a-callback.md) |
| §346 | The trigger counts the bytes that the program requests | active | [`s346-the-trigger-counts-the-bytes-that-the-program-requests.md`](compiler/s346-the-trigger-counts-the-bytes-that-the-program-requests.md) |
| §347 | A received array has a test of the mark, and `arrops.rs` is under the file limit | active | [`s347-a-received-array-has-a-test-of-the-mark.md`](compiler/s347-a-received-array-has-a-test-of-the-mark.md) |
| §348 | A collection reclaims a completed task that only unreachable objects hold | active | [`s348-a-collection-reclaims-a-completed-task-that-only-unreachable-objects-hold.md`](compiler/s348-a-collection-reclaims-a-completed-task-that-only-unreachable-objects-hold.md) |
| §349 | A Worker has an awaitable receive | active | [`s349-a-worker-has-an-awaitable-receive.md`](compiler/s349-a-worker-has-an-awaitable-receive.md) |
| §350 | `Promise.race` | active | [`s350-promise-race.md`](compiler/s350-promise-race.md) |
| §351 | A return into a recursion reaches a poll before it allocates | active | [`s351-a-return-into-a-recursion-reaches-a-poll.md`](compiler/s351-a-return-into-a-recursion-reaches-a-poll.md) |
| §352 | A generator resume is a call in the poll graph | active | [`s352-a-generator-resume-is-a-call-in-the-poll-graph.md`](compiler/s352-a-generator-resume-is-a-call-in-the-poll-graph.md) |
| §353 | A host reads the count and the time of collections | active | [`s353-a-host-reads-the-count-and-the-time-of-collections.md`](compiler/s353-a-host-reads-the-count-and-the-time-of-collections.md) |
| §354 | A module is named by its path | active | [`s354-a-module-is-named-by-its-path.md`](compiler/s354-a-module-is-named-by-its-path.md) |
| §355 | A mark finds the block of a word in constant time | active | [`s355-a-mark-finds-the-block-of-a-word-in-constant-time.md`](compiler/s355-a-mark-finds-the-block-of-a-word-in-constant-time.md) |
| §356 | The mark of a collection runs in steps | active | [`s356-the-mark-of-a-collection-runs-in-steps.md`](compiler/s356-the-mark-of-a-collection-runs-in-steps.md) |
| §357 | The sweep of a collection runs in steps | active | [`s357-the-sweep-of-a-collection-runs-in-steps.md`](compiler/s357-the-sweep-of-a-collection-runs-in-steps.md) |
| §358 | `Context.free` releases an array | active | [`s358-context-free-releases-an-array.md`](compiler/s358-context-free-releases-an-array.md) |
| §359 | A `filter` of a new array writes into its buffer | active | [`s359-a-filter-of-a-new-array-writes-into-its-buffer.md`](compiler/s359-a-filter-of-a-new-array-writes-into-its-buffer.md) |
| §360 | A byte conversion accepts a scalar | active | [`s360-a-byte-conversion-accepts-a-scalar.md`](compiler/s360-a-byte-conversion-accepts-a-scalar.md) |
| §361 | The full gate audits the lockfile | active; rules 7 and 11 amended by §363 | [`s361-the-full-gate-audits-the-lockfile.md`](compiler/s361-the-full-gate-audits-the-lockfile.md) |
| §362 | An arrow with no capture is a worker entry, and a scalar argument of a Promise aggregate has the class of `tsc` | active | [`s362-an-arrow-with-no-capture-is-a-worker-entry.md`](compiler/s362-an-arrow-with-no-capture-is-a-worker-entry.md) |
| §363 | The audit step takes no user configuration, and the stress sweep resolves the runtime archive one time | active | [`s363-the-audit-step-takes-no-user-configuration.md`](compiler/s363-the-audit-step-takes-no-user-configuration.md) |
| §364 | A mirror constant has the type of its C declaration | active; rules 10 and 11 amended by §365; rules 1, 3, and 11 amended by §368; rule 10 amended by §369 | [`s364-a-mirror-constant-has-the-type-of-its-c-declaration.md`](compiler/s364-a-mirror-constant-has-the-type-of-its-c-declaration.md) |
| §365 | `bind` emits an integer macro | active; rule 4 amended by §368; rules 3, 3a, and 4 amended by §369 | [`s365-bind-emits-an-integer-macro.md`](compiler/s365-bind-emits-an-integer-macro.md) |
| §366 | `Promise.resolve` | active | [`s366-promise-resolve.md`](compiler/s366-promise-resolve.md) |
| §367 | A numeric literal const is its literal, and an operation on literals has the type of its place | active ; rule 1 amended by §370 | [`s367-a-numeric-literal-const-is-its-literal.md`](compiler/s367-a-numeric-literal-const-is-its-literal.md) |
| §368 | A mirror constant can be a float | active | [`s368-a-mirror-constant-can-be-a-float.md`](compiler/s368-a-mirror-constant-can-be-a-float.md) |
| §369 | A `bind` constant has the scalar of its canonical C type | active | [`s369-a-bind-constant-has-the-scalar-of-its-canonical-c-type.md`](compiler/s369-a-bind-constant-has-the-scalar-of-its-canonical-c-type.md) |
| §370 | A `const` of an operation on literals is the literal of its value | active | [`s370-a-const-of-an-operation-on-literals-is-the-literal-of-its-value.md`](compiler/s370-a-const-of-an-operation-on-literals-is-the-literal-of-its-value.md) |
| §371 | A lambda captures a binding that has no assignment | active; rule 7 amended by §374 and §376; rule 3 amended by §375 | [`s371-a-lambda-captures-a-binding-that-has-no-assignment.md`](compiler/s371-a-lambda-captures-a-binding-that-has-no-assignment.md) |
| §372 | A captured binding keeps its narrowing in the lambda | active; rule 1 amended by §374; rule 2 amended by §376 | [`s372-a-captured-binding-keeps-its-narrowing-in-the-lambda.md`](compiler/s372-a-captured-binding-keeps-its-narrowing-in-the-lambda.md) |
| §373 | `map` carries a handle result | active | [`s373-map-carries-a-handle-result.md`](compiler/s373-map-carries-a-handle-result.md) |
| §374 | A lambda that stays in its function assigns its bindings | active; rule 10 amended by §375; rules 4, 8, and 9 amended by §376; rule 8 amended by §377; rules 16 and 17 amended by §378 | [`s374-a-lambda-that-stays-in-its-function-assigns-its-bindings.md`](compiler/s374-a-lambda-that-stays-in-its-function-assigns-its-bindings.md) |
| §375 | A store to a value type binding is an assignment for a capture | active; rule 11 amended by §376; rule 13 amended by §385 | [`s375-a-store-to-a-value-type-binding-is-an-assignment-for-a-capture.md`](compiler/s375-a-store-to-a-value-type-binding-is-an-assignment-for-a-capture.md) |
| §376 | A lambda captures a binding that has no write after it | active | [`s376-a-lambda-captures-a-binding-that-has-no-write-after-it.md`](compiler/s376-a-lambda-captures-a-binding-that-has-no-write-after-it.md) |
| §377 | A staying lambda that does not write a binding keeps its fact | active | [`s377-a-staying-lambda-that-does-not-write-a-binding-keeps-its-fact.md`](compiler/s377-a-staying-lambda-that-does-not-write-a-binding-keeps-its-fact.md) |
| §378 | The null fact holds for a field path and a global | active | [`s378-the-null-fact-holds-for-a-field-path-and-a-global.md`](compiler/s378-the-null-fact-holds-for-a-field-path-and-a-global.md) |
| §379 | The null fact holds at the top level of a module | active | [`s379-the-null-fact-holds-at-the-top-level-of-a-module.md`](compiler/s379-the-null-fact-holds-at-the-top-level-of-a-module.md) |
| §380 | A non-null fact holds from one top-level statement to the next | active | [`s380-a-non-null-fact-holds-from-one-top-level-statement-to-the-next.md`](compiler/s380-a-non-null-fact-holds-from-one-top-level-statement-to-the-next.md) |
| §381 | A call of a getter calls the value that the getter returns | active | [`s381-a-call-of-a-getter-calls-the-value-that-the-getter-returns.md`](compiler/s381-a-call-of-a-getter-calls-the-value-that-the-getter-returns.md) |
| §382 | A chain of module constants has a linear check | active | [`s382-a-chain-of-module-constants-has-a-linear-check.md`](compiler/s382-a-chain-of-module-constants-has-a-linear-check.md) |
| §383 | A return of a place with the two facts is accepted | active | [`s383-a-return-of-a-place-with-the-two-facts-is-accepted.md`](compiler/s383-a-return-of-a-place-with-the-two-facts-is-accepted.md) |
| §384 | A lambda body starts with the null fact of a stable local | active | [`s384-a-lambda-body-starts-with-the-null-fact-of-a-stable-local.md`](compiler/s384-a-lambda-body-starts-with-the-null-fact-of-a-stable-local.md) |
| §385 | A staying lambda has the receiver of a value class method | active | [`s385-a-staying-lambda-has-the-receiver-of-a-value-class-method.md`](compiler/s385-a-staying-lambda-has-the-receiver-of-a-value-class-method.md) |
| §386 | A null store in a lambda called at once holds after the call | active | [`s386-a-null-store-in-a-lambda-called-at-once-holds-after-the-call.md`](compiler/s386-a-null-store-in-a-lambda-called-at-once-holds-after-the-call.md) |
| §387 | A const lambda that its function only calls stays in the function | active | [`s387-a-const-lambda-that-its-function-only-calls-stays-in-the-function.md`](compiler/s387-a-const-lambda-that-its-function-only-calls-stays-in-the-function.md) |
| §388 | An array of handles holds their await | active | [`s388-an-array-of-handles-holds-their-await.md`](compiler/s388-an-array-of-handles-holds-their-await.md) |
| §389 | A fresh counted call result is counted to each exit | active | [`s389-a-fresh-counted-call-result-is-counted-to-each-exit.md`](compiler/s389-a-fresh-counted-call-result-is-counted-to-each-exit.md) |
| §390 | A default lambda captures `this` of a reference class | active | [`s390-a-default-lambda-captures-this-of-a-reference-class.md`](compiler/s390-a-default-lambda-captures-this-of-a-reference-class.md) |
| §391 | A development session sets and runs its collection | active | [`s391-a-development-session-sets-and-runs-its-collection.md`](compiler/s391-a-development-session-sets-and-runs-its-collection.md) |
| §392 | A collection step reports a failed task at its end | active | [`s392-a-collection-step-reports-a-failed-task-at-its-end.md`](compiler/s392-a-collection-step-reports-a-failed-task-at-its-end.md) |
| §393 | A swap adds a new instance that the compiler makes | active | [`s393-a-swap-adds-a-new-instance-that-the-compiler-makes.md`](compiler/s393-a-swap-adds-a-new-instance-that-the-compiler-makes.md) |
| §394 | A skipped right operand gives no fact | active | [`s394-a-skipped-right-operand-gives-no-fact.md`](compiler/s394-a-skipped-right-operand-gives-no-fact.md) |
| §395 | A read that `tsc` types as `never` meets a declared type | active | [`s395-a-read-that-tsc-types-as-never-meets-a-declared-type.md`](compiler/s395-a-read-that-tsc-types-as-never-meets-a-declared-type.md) |
| §396 | A getter call through a constraint | active | [`s396-a-getter-call-through-a-constraint.md`](compiler/s396-a-getter-call-through-a-constraint.md) |
| §397 | An expression body and a `finally` give their null exit | active | [`s397-an-expression-body-and-a-finally-give-their-null-exit.md`](compiler/s397-an-expression-body-and-a-finally-give-their-null-exit.md) |
| §398 | A cursor that `tsc` types as `null` | active | [`s398-a-cursor-that-tsc-types-as-null.md`](compiler/s398-a-cursor-that-tsc-types-as-null.md) |
| §399 | A called lambda passed to a callback built-in | active | [`s399-a-called-lambda-passed-to-a-callback-built-in.md`](compiler/s399-a-called-lambda-passed-to-a-callback-built-in.md) |
| §400 | Indirect calls in a chain of module constants have a linear check | active | [`s400-indirect-calls-in-a-chain-of-module-constants-have-a-linear-check.md`](compiler/s400-indirect-calls-in-a-chain-of-module-constants-have-a-linear-check.md) |
| §401 | A null store in a `try` with a `finally` holds after the statement | active | [`s401-a-null-store-in-a-try-with-a-finally-holds-after-the-statement.md`](compiler/s401-a-null-store-in-a-try-with-a-finally-holds-after-the-statement.md) |
| §402 | A value that `tsc` types as `never` flows through an expression | active | [`s402-a-value-that-tsc-types-as-never-flows-through-an-expression.md`](compiler/s402-a-value-that-tsc-types-as-never-flows-through-an-expression.md) |
| §403 | A null test gives the null fact | active | [`s403-a-null-test-gives-the-null-fact.md`](compiler/s403-a-null-test-gives-the-null-fact.md) |
| §404 | The reservation of a dev-JIT module comes from its lowered code | active | [`s404-the-reservation-of-a-dev-jit-module-comes-from-its-lowered-code.md`](compiler/s404-the-reservation-of-a-dev-jit-module-comes-from-its-lowered-code.md) |
| §405 | A chain that passes a lambda in each constant has a linear check | active | [`s405-a-chain-that-passes-a-lambda-in-each-constant-has-a-linear-check.md`](compiler/s405-a-chain-that-passes-a-lambda-in-each-constant-has-a-linear-check.md) |
| §406 | An optional parameter of a value type is absent or a value | active | [`s406-an-optional-parameter-of-a-value-type-is-absent-or-a-value.md`](compiler/s406-an-optional-parameter-of-a-value-type-is-absent-or-a-value.md) |
| §407 | A string-literal alias has a nullable form | active | [`s407-a-string-literal-alias-has-a-nullable-form.md`](compiler/s407-a-string-literal-alias-has-a-nullable-form.md) |
| §408 | A fixed-digit number text takes its exponent from the exact value | active | [`s408-a-fixed-digit-number-text-takes-its-exponent-from-the-exact-value.md`](compiler/s408-a-fixed-digit-number-text-takes-its-exponent-from-the-exact-value.md) |
| §409 | A value class has a nullable form | active | [`s409-a-value-class-has-a-nullable-form.md`](compiler/s409-a-value-class-has-a-nullable-form.md) |
| §410 | An array extension copies its range once | active | [`s410-an-array-extension-copies-its-range-once.md`](compiler/s410-an-array-extension-copies-its-range-once.md) |
| §411 | A method lookup takes the class of its receiver | active | [`s411-a-method-lookup-takes-the-class-of-its-receiver.md`](compiler/s411-a-method-lookup-takes-the-class-of-its-receiver.md) |
| §412 | An optional parameter passes its absence on | active | [`s412-an-optional-parameter-passes-its-absence-on.md`](compiler/s412-an-optional-parameter-passes-its-absence-on.md) |
| §413 | A local has the C type that its address points to | active | [`s413-a-local-has-the-c-type-that-its-address-points-to.md`](compiler/s413-a-local-has-the-c-type-that-its-address-points-to.md) |
| §414 | The development tier classifies an environment in one function | active | [`s414-the-development-tier-classifies-an-environment-in-one-function.md`](compiler/s414-the-development-tier-classifies-an-environment-in-one-function.md) |
| §415 | An optional parameter has each type that is not nullable | active | [`s415-an-optional-parameter-has-each-type-that-is-not-nullable.md`](compiler/s415-an-optional-parameter-has-each-type-that-is-not-nullable.md) |
| §416 | An optional parameter of a reference type is a `T | undefined` value | active | [`s416-an-optional-parameter-of-a-reference-type-is-a-t-or-undefined-value.md`](compiler/s416-an-optional-parameter-of-a-reference-type-is-a-t-or-undefined-value.md) |
| §417 | The collection record counts the pauses | active | [`s417-the-collection-record-counts-the-pauses.md`](compiler/s417-the-collection-record-counts-the-pauses.md) |
| §418 | The top-level flow runs before the bodies | active | [`s418-the-top-level-flow-runs-before-the-bodies.md`](compiler/s418-the-top-level-flow-runs-before-the-bodies.md) |
| §419 | A reader that meets a field in progress names the annotation | active | [`s419-a-reader-that-meets-a-field-in-progress-names-the-annotation.md`](compiler/s419-a-reader-that-meets-a-field-in-progress-names-the-annotation.md) |
| §420 | The accessor of a field type decides the field | active | [`s420-the-accessor-of-a-field-type-decides-the-field.md`](compiler/s420-the-accessor-of-a-field-type-decides-the-field.md) |
| §421 | A string expression makes one block | active | [`s421-a-string-expression-makes-one-block.md`](compiler/s421-a-string-expression-makes-one-block.md) |
| §422 | The ship tier keeps a question mark in string data | active | [`s422-the-ship-tier-keeps-a-question-mark-in-string-data.md`](compiler/s422-the-ship-tier-keeps-a-question-mark-in-string-data.md) |
| §423 | `Context.free` releases a closure environment and a regex value | active | [`s423-context-free-releases-a-closure-environment-and-a-regex-value.md`](compiler/s423-context-free-releases-a-closure-environment-and-a-regex-value.md) |
| §424 | An analysis finds a function by a keyed table | active | [`s424-an-analysis-finds-a-function-by-a-keyed-table.md`](compiler/s424-an-analysis-finds-a-function-by-a-keyed-table.md) |
| §425 | A method call finds its method by a keyed table | active | [`s425-a-method-call-finds-its-method-by-a-keyed-table.md`](compiler/s425-a-method-call-finds-its-method-by-a-keyed-table.md) |
| §426 | A JSON helper takes the position of its call | active | [`s426-a-json-helper-takes-the-position-of-its-call.md`](compiler/s426-a-json-helper-takes-the-position-of-its-call.md) |
| §427 | JSON takes a nullable value class | active | [`s427-json-takes-a-nullable-value-class.md`](compiler/s427-json-takes-a-nullable-value-class.md) |
| §428 | A `switch` takes a nullable discriminant | active | [`s428-a-switch-takes-a-nullable-discriminant.md`](compiler/s428-a-switch-takes-a-nullable-discriminant.md) |
| §429 | An optional alias parameter shows its absence | active | [`s429-an-optional-alias-parameter-shows-its-absence.md`](compiler/s429-an-optional-alias-parameter-shows-its-absence.md) |
| §430 | A constructor parameter default is checked against its type | active | [`s430-a-constructor-parameter-default-is-checked-against-its-type.md`](compiler/s430-a-constructor-parameter-default-is-checked-against-its-type.md) |
| §431 | An assignment of `null` to an alias place is a value | active | [`s431-an-assignment-of-null-to-an-alias-place-is-a-value.md`](compiler/s431-an-assignment-of-null-to-an-alias-place-is-a-value.md) |
| §432 | JSON takes a string-literal alias | active | [`s432-json-takes-a-string-literal-alias.md`](compiler/s432-json-takes-a-string-literal-alias.md) |
| §433 | A nullable alias is legal in the nested positions | active | [`s433-a-nullable-alias-is-legal-in-nested-positions.md`](compiler/s433-a-nullable-alias-is-legal-in-nested-positions.md) |
| §434 | A spread reads its source at its position | active | [`s434-a-spread-reads-its-source-at-its-position.md`](compiler/s434-a-spread-reads-its-source-at-its-position.md) |
| §435 | A pattern argument takes a string-literal alias | active | [`s435-a-pattern-argument-takes-a-string-literal-alias.md`](compiler/s435-a-pattern-argument-takes-a-string-literal-alias.md) |
| §436 | Two forms that `tsc` rejects are rejected | active | [`s436-two-forms-that-tsc-rejects.md`](compiler/s436-two-forms-that-tsc-rejects.md) |
| §437 | An alias is a string in each value position | active | [`s437-an-alias-is-a-string-in-each-value-position.md`](compiler/s437-an-alias-is-a-string-in-each-value-position.md) |
| §438 | A lambda parameter default is an initializer | active; rules 1 and 2 superseded by §439 | [`s438-a-lambda-parameter-default-is-an-initializer.md`](compiler/s438-a-lambda-parameter-default-is-an-initializer.md) |
| §439 | An initializer holds a stored operand | active | [`s439-an-initializer-holds-a-stored-operand.md`](compiler/s439-an-initializer-holds-a-stored-operand.md) |
| §440 | Two stops of the build in a lambda default | active | [`s440-two-stops-of-the-build-in-a-lambda-default.md`](compiler/s440-two-stops-of-the-build-in-a-lambda-default.md) |
| §441 | A read of a defaulted optional descriptor member | active | [`s441-a-read-of-a-defaulted-optional-descriptor-member.md`](compiler/s441-a-read-of-a-defaulted-optional-descriptor-member.md) |
| §442 | An absent descriptor member in JSON and in a fallback | active | [`s442-an-absent-descriptor-member-in-json-and-in-a-fallback.md`](compiler/s442-an-absent-descriptor-member-in-json-and-in-a-fallback.md) |
| §443 | A lambda default with no annotation reads an earlier local | active | [`s443-a-lambda-default-with-no-annotation-reads-an-earlier-local.md`](compiler/s443-a-lambda-default-with-no-annotation-reads-an-earlier-local.md) |
| §444 | A method that writes `this` is rejected on a value that no place holds | active | [`s444-a-method-that-writes-this-is-rejected-on-a-value-that-no-place-holds.md`](compiler/s444-a-method-that-writes-this-is-rejected-on-a-value-that-no-place-holds.md) |
| §445 | A capture and a declaration of a lambda can have one name | active | [`s445-a-capture-and-a-declaration-of-a-lambda-can-have-one-name.md`](compiler/s445-a-capture-and-a-declaration-of-a-lambda-can-have-one-name.md) |
| §446 | The early step of a lambda default is an independent body | active | [`s446-the-early-step-of-a-lambda-default-is-an-independent-body.md`](compiler/s446-the-early-step-of-a-lambda-default-is-an-independent-body.md) |
| §447 | A truth test of a nullable value with no false value | active | [`s447-a-truth-test-of-a-nullable-value-with-no-false-value.md`](compiler/s447-a-truth-test-of-a-nullable-value-with-no-false-value.md) |
| §448 | A defaulted descriptor member as a test in a statement place | active | [`s448-a-defaulted-descriptor-member-as-a-test-in-a-statement-place.md`](compiler/s448-a-defaulted-descriptor-member-as-a-test-in-a-statement-place.md) |
| §449 | Logical assignment of a nullable value with no false value | active | [`s449-logical-assignment-of-a-nullable-value-with-no-false-value.md`](compiler/s449-logical-assignment-of-a-nullable-value-with-no-false-value.md) |
| §450 | The `undefined` token as a value of a `T \| undefined` type | active | [`s450-the-undefined-token-as-a-value-of-an-undefined-type.md`](compiler/s450-the-undefined-token-as-a-value-of-an-undefined-type.md) |
| §451 | A written `T \| undefined` annotation of a local | active | [`s451-a-written-undefined-annotation-of-a-local.md`](compiler/s451-a-written-undefined-annotation-of-a-local.md) |
| §452 | A test in a logical operand keeps the null fact | active | [`s452-a-test-in-a-logical-operand-keeps-the-null-fact.md`](compiler/s452-a-test-in-a-logical-operand-keeps-the-null-fact.md) |
| §453 | An inferred copy and a `switch` subject of a `never` value | active | [`s453-an-inferred-copy-and-a-switch-subject-of-a-never-value.md`](compiler/s453-an-inferred-copy-and-a-switch-subject-of-a-never-value.md) |
| §454 | A truth test of a `never` value | active | [`s454-a-truth-test-of-a-never-value.md`](compiler/s454-a-truth-test-of-a-never-value.md) |
| §455 | A `T \| undefined` annotation of a field, a parameter, and a module variable | active | [`s455-a-t-undefined-annotation-of-a-field-a-parameter-and-a-module-variable.md`](compiler/s455-a-t-undefined-annotation-of-a-field-a-parameter-and-a-module-variable.md) |
| §456 | An optional chain is a value | active | [`s456-an-optional-chain-is-a-value.md`](compiler/s456-an-optional-chain-is-a-value.md) |
| §457 | A union of a type parameter with a nullable binding is flat | active | [`s457-a-union-of-a-type-parameter-with-a-nullable-binding-is-flat.md`](compiler/s457-a-union-of-a-type-parameter-with-a-nullable-binding-is-flat.md) |
| §458 | The `undefined` spelling below the top level of a type | active | [`s458-the-undefined-spelling-below-the-top-level-of-a-type.md`](compiler/s458-the-undefined-spelling-below-the-top-level-of-a-type.md) |
| §459 | A search on elements with the `undefined` spelling | active | [`s459-a-search-on-elements-with-the-undefined-spelling.md`](compiler/s459-a-search-on-elements-with-the-undefined-spelling.md) |
| §460 | The `undefined` spelling in a logical assignment, a switch label, and a class index signature | active | [`s460-the-undefined-spelling-in-a-logical-assignment-a-switch-label-and-a-class-index-signature.md`](compiler/s460-the-undefined-spelling-in-a-logical-assignment-a-switch-label-and-a-class-index-signature.md) |
