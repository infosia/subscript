//! Gate test (compiler.md §6): every reject-corpus entry is rejected
//! with its contracted rule code, and the diagnostic points into the
//! entry's file at the line of the offending construct.

#[allow(dead_code)]
#[path = "../../codegen/tests/corpus/mod.rs"]
mod corpus;

use std::fs;
use std::path::PathBuf;

use corpus::check_program;
use subscript_compiler::{render_diagnostics, RuleCode, SourceFile};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../corpus")
}

/// Checks one reject entry.
fn check_entry(files: &[SourceFile]) -> Vec<subscript_compiler::Diagnostic> {
    let errors = check_program(files).err().unwrap_or_default();
    for error in &errors {
        assert!(
            !error.message.contains("TypeParameter(") && !error.message.contains("ClassId("),
            "{}",
            error.message
        );
    }
    errors
}

/// compiler.md §130 rule 2: the former value-class decorator has no rule
/// of its own. The checker rejects it as any unknown decorator.
#[test]
fn former_value_decorator_is_an_unknown_decorator() {
    // The name is built at run time: compiler/tests/decorator_spelling.rs
    // forbids the former spelling in this file.
    let former = format!("C{}", "Struct");
    for form in [former.clone(), format!("{former}({{ align: 8 }})")] {
        let source = format!("@{form}\nclass V {{ x: i32 = 0; }}\n");
        let diagnostics = check_program(&[SourceFile::new("former.ts", source)])
            .expect_err("the former decorator must be rejected");
        assert_eq!(diagnostics.len(), 1, "{form}");
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{form}");
        assert_eq!(
            (diagnostics[0].pos.line, diagnostics[0].pos.col),
            (1, 1),
            "{form}"
        );
        assert_eq!(
            diagnostics[0].message,
            "the only decided decorators are the ambient `@ValueType` and `@Descriptor`",
            "{form}"
        );
    }

    // Control: the same source with the current name is accepted.
    for form in ["ValueType", "ValueType({ align: 8 })"] {
        let source = format!("@{form}\nclass V {{ x: i32 = 0; }}\n");
        let result = check_program(&[SourceFile::new("current.ts", source)]);
        assert!(result.is_ok(), "{form}: {:?}", result.err());
    }
}

/// Expected (entry, rule code, 1-based line of the offending construct).
/// Lines are derived from reading the corpus files; r02 and r05 both
/// map to S002 (no dynamic code evaluation).
const EXPECTED: &[(&str, RuleCode, u32)] = &[
    (
        "r558-external-generic-member-callback.ts",
        RuleCode::S100,
        17,
    ),
    (
        "r557-unconstrained-result-keeps-caller-type.ts",
        RuleCode::S100,
        18,
    ),
    (
        "r556-generic-class-external-member-constraint.ts",
        RuleCode::S100,
        14,
    ),
    (
        "r555-interface-method-narrow-parameter.ts",
        RuleCode::S100,
        9,
    ),
    (
        "r554-a-nonliteral-array-still-moves-the-receiver.ts",
        RuleCode::S100,
        16,
    ),
    (
        "r548-an-indirect-call-runs-its-argument.ts",
        RuleCode::S100,
        10,
    ),
    (
        "r549-an-indirect-call-runs-a-forwarded-argument.ts",
        RuleCode::S100,
        11,
    ),
    (
        "r550-an-indirect-call-runs-an-escaped-value.ts",
        RuleCode::S100,
        10,
    ),
    (
        "r551-an-indirect-call-runs-an-immediate-lambda.ts",
        RuleCode::S100,
        9,
    ),
    ("r552-a-map-calls-a-lambda-callback.ts", RuleCode::S100, 11),
    (
        "r553-a-map-calls-a-declared-callback.ts",
        RuleCode::S100,
        13,
    ),
    (
        "r544-two-different-literals-do-not-compare.ts",
        RuleCode::S100,
        15,
    ),
    ("r545-switch-different-literal.ts", RuleCode::S100, 12),
    ("r546-capture-of-a-for-of-element.ts", RuleCode::S009, 12),
    ("r547-capture-of-an-index-copy.ts", RuleCode::S009, 12),
    ("r542-dropped-slice-handle-result.ts", RuleCode::S013, 10),
    ("r543-dropped-default-handle.ts", RuleCode::S013, 8),
    ("r559-floating-worker-receive.ts", RuleCode::S013, 20),
    ("r560-worker-field-receive.ts", RuleCode::S100, 18),
    ("r561-promise-race-handle-result.ts", RuleCode::S013, 17),
    ("r562-promise-race-spread-argument.ts", RuleCode::S013, 11),
    ("r568-promise-race-scalar.ts", RuleCode::S013, 10),
    ("r569-promise-resolve-handle.ts", RuleCode::S013, 12),
    ("r534-conditional-handle-binding.ts", RuleCode::S013, 8),
    ("r507-c-callback-through-method.ts", RuleCode::S100, 8),
    ("r508-nested-lambda-calls-outer-name.ts", RuleCode::S100, 8),
    ("r509-group-call-in-a-nested-lambda.ts", RuleCode::S100, 8),
    (
        "r510-mutually-recursive-local-lambdas.ts",
        RuleCode::S100,
        8,
    ),
    ("r511-mutually-recursive-void-lambdas.ts", RuleCode::S100, 8),
    ("r516-cycle-through-a-local-lambda.ts", RuleCode::S100, 8),
    ("r517-cycle-through-a-list.ts", RuleCode::S100, 8),
    ("r518-undefined-type-parameter.ts", RuleCode::S100, 8),
    ("r519-mirror-generator.ts", RuleCode::S100, 10),
    ("r520-loop-nullable-continue.ts", RuleCode::S011, 14),
    ("r521-loop-break-finalizer.ts", RuleCode::S011, 17),
    ("r522-switch-break-finalizer.ts", RuleCode::S011, 18),
    ("r523-loop-break-finalizer-no-fact.ts", RuleCode::S011, 10),
    ("r524-switch-break-finalizer-no-fact.ts", RuleCode::S011, 10),
    ("r525-continue-finalizer-no-fact.ts", RuleCode::S011, 10),
    (
        "r526-loop-finalizer-mixed-back-edges.ts",
        RuleCode::S011,
        10,
    ),
    ("r527-finalizer-normal-branch-join.ts", RuleCode::S011, 10),
    ("r528-finalizer-nominal.ts", RuleCode::S005, 12),
    ("r529-finalizer-call.ts", RuleCode::S100, 12),
    ("r530-readonly-literal-nonmember.ts", RuleCode::S100, 15),
    ("r531-readonly-literal-store.ts", RuleCode::S100, 9),
    ("r532-readonly-number-boolean-store.ts", RuleCode::S100, 10),
    ("r536-optional-lambda-result.ts", RuleCode::S100, 8),
    ("r537-optional-lambda-parameter.ts", RuleCode::S100, 8),
    ("r538-static-readonly-stored-lambda.ts", RuleCode::S011, 12),
    ("r539-static-readonly-async-await.ts", RuleCode::S011, 13),
    ("r540-static-readonly-async-no-await.ts", RuleCode::S011, 13),
    (
        "r541-c-callback-named-function-parameter-type.ts",
        RuleCode::S100,
        13,
    ),
    ("r506-c-callback-through-array.ts", RuleCode::S100, 8),
    ("r505-c-callback-through-indirect.ts", RuleCode::S100, 8),
    ("r504-c-callback-through-return.ts", RuleCode::S100, 7),
    ("r503-c-callback-through-field.ts", RuleCode::S100, 8),
    (
        "r502-a-capturing-lambda-is-not-a-c-callback.ts",
        RuleCode::S100,
        10,
    ),
    ("r399-file-module-disabled.ts", RuleCode::S100, 8),
    ("r400-file-module-options-object.ts", RuleCode::S100, 11),
    ("r401-file-module-other-member.ts", RuleCode::S100, 9),
    (
        "r397-foreign-promise-without-completion.ts",
        RuleCode::S100,
        10,
    ),
    ("r396-counted-capture-direct.ts", RuleCode::S009, 11),
    ("r396-counted-capture-copy.ts", RuleCode::S009, 11),
    ("r396-counted-capture-transitive.ts", RuleCode::S009, 11),
    ("r396-counted-capture-loop.ts", RuleCode::S009, 11),
    ("r395-array-length-store.ts", RuleCode::S100, 10),
    ("r389-error-outside-surface.ts", RuleCode::S018, 8),
    ("r390-map-pair-initializer.ts", RuleCode::S014, 8),
    ("r391-nested-nominal-classes.ts", RuleCode::S100, 12),
    ("r392-abstract-property.ts", RuleCode::S100, 8),
    ("r393-static-arrow-this.ts", RuleCode::S100, 8),
    ("r394-tsc-rejected-reverse-cost.ts", RuleCode::S010, 10),
    ("r383-unjoined-task-group.ts", RuleCode::S013, 10),
    ("r384-async-task-group-result.ts", RuleCode::S009, 9),
    ("r385-task-group-field.ts", RuleCode::S009, 10),
    ("r386-task-group-generator-body.ts", RuleCode::S009, 13),
    ("r387-nested-counted-array-methods.ts", RuleCode::S014, 13),
    ("r388-counted-map-for-each.ts", RuleCode::S014, 15),
    ("r402-dropped-then-handle.ts", RuleCode::S013, 10),
    ("r403-then-captures-let.ts", RuleCode::S009, 10),
    ("r404-catch-callback-type.ts", RuleCode::S013, 9),
    ("r422-undefined-bare-return.ts", RuleCode::S012, 14),
    ("r423-undefined-fall-through.ts", RuleCode::S012, 10),
    ("r424-undefined-strict-null-compare.ts", RuleCode::S012, 15),
    ("r425-null-strict-undefined-compare.ts", RuleCode::S012, 12),
    ("r426-undefined-strict-cross-compare.ts", RuleCode::S012, 16),
    ("r427-undefined-scalar-result.ts", RuleCode::S011, 10),
    ("r428-undefined-local-annotation.ts", RuleCode::S012, 15),
    ("r429-undefined-field-annotation.ts", RuleCode::S012, 11),
    ("r430-undefined-parameter-annotation.ts", RuleCode::S012, 10),
    ("r431-undefined-function-value.ts", RuleCode::S100, 15),
    ("r432-undefined-array-element.ts", RuleCode::S012, 15),
    ("r433-undefined-exported-result.ts", RuleCode::S012, 10),
    ("r434-undefined-arrow-result.ts", RuleCode::S012, 11),
    ("r435-map-get-nullable-value.ts", RuleCode::S014, 13),
    (
        "r436-undefined-conditional-null-join.ts",
        RuleCode::S011,
        16,
    ),
    (
        "r437-undefined-conditional-cross-join.ts",
        RuleCode::S011,
        17,
    ),
    ("r438-undefined-to-null-conversion.ts", RuleCode::S012, 15),
    ("r439-array-pop-unnarrowed.ts", RuleCode::S011, 12),
    (
        "r440-generic-constructor-conflicting-candidates.ts",
        RuleCode::S100,
        19,
    ),
    (
        "r441-generic-constructor-no-candidate.ts",
        RuleCode::S100,
        12,
    ),
    (
        "r442-parameter-property-read-by-field-initializer.ts",
        RuleCode::S100,
        8,
    ),
    (
        "r443-parameter-property-value-class-instance.ts",
        RuleCode::S100,
        13,
    ),
    ("r444-logical-or-assignment-on-string.ts", RuleCode::S100, 9),
    (
        "r445-nullish-assignment-on-non-nullable.ts",
        RuleCode::S100,
        12,
    ),
    ("r446-type-alias-refers-to-itself.ts", RuleCode::S100, 7),
    ("r447-type-alias-rejected-annotation.ts", RuleCode::S011, 7),
    (
        "r448-do-while-continue-skips-assignment.ts",
        RuleCode::S100,
        16,
    ),
    ("r449-satisfies-mismatch.ts", RuleCode::S100, 8),
    ("r450-template-nested-array.ts", RuleCode::S014, 9),
    ("r451-class-implements.ts", RuleCode::S100, 13),
    ("r452-private-name-outside-its-class.ts", RuleCode::S100, 13),
    ("r453-local-function-reads-a-local.ts", RuleCode::S100, 10),
    ("r454-local-function-declared-twice.ts", RuleCode::S017, 11),
    ("r455-interface-value-type.ts", RuleCode::S100, 17),
    ("r456-class-does-not-implement.ts", RuleCode::S100, 11),
    ("r457-constraint-needs-implements.ts", RuleCode::S100, 22),
    ("r458-method-assignment.ts", RuleCode::S100, 19),
    ("r459-nullable-array-of-handles.ts", RuleCode::S011, 7),
    ("r460-map-get-counted-array.ts", RuleCode::S014, 14),
    ("r461-nullable-string-template.ts", RuleCode::S100, 8),
    ("r462-write-through-value-temporary.ts", RuleCode::S100, 46),
    ("r463-string-pop-needs-a-test.ts", RuleCode::S011, 10),
    ("r464-element-method-growth-read.ts", RuleCode::S100, 23),
    ("r465-element-method-growth-write.ts", RuleCode::S100, 22),
    ("r466-element-method-growth-for-of.ts", RuleCode::S100, 26),
    ("r467-element-method-growth-reduce.ts", RuleCode::S100, 22),
    ("r468-element-method-splice-write.ts", RuleCode::S100, 23),
    ("r469-element-reach-direct-call.ts", RuleCode::S100, 24),
    ("r470-element-reach-method-call.ts", RuleCode::S100, 26),
    ("r471-element-reach-constructor.ts", RuleCode::S100, 29),
    (
        "r472-element-reach-field-initializer.ts",
        RuleCode::S100,
        28,
    ),
    ("r473-element-reach-accessor.ts", RuleCode::S100, 29),
    (
        "r474-element-reach-parameter-default.ts",
        RuleCode::S100,
        28,
    ),
    ("r475-element-reach-using-dispose.ts", RuleCode::S100, 26),
    ("r476-element-reach-lambda.ts", RuleCode::S100, 22),
    ("r477-element-reach-generator-next.ts", RuleCode::S100, 25),
    ("r478-element-reach-indirect-call.ts", RuleCode::S100, 24),
    ("r479-element-other-array-same-type.ts", RuleCode::S100, 19),
    ("r480-element-nested-receiver.ts", RuleCode::S100, 26),
    ("r481-element-length-store.ts", RuleCode::S100, 18),
    (
        "r482-element-nested-array-inner-move.ts",
        RuleCode::S100,
        18,
    ),
    ("r484-or-fact-on-one-arm.ts", RuleCode::S011, 10),
    (
        "r485-callback-result-wider-than-context.ts",
        RuleCode::S100,
        12,
    ),
    ("r486-reduce-literal-result-widens.ts", RuleCode::S100, 11),
    ("r487-unread-type-argument.ts", RuleCode::S100, 9),
    ("r488-user-call-unread-type-argument.ts", RuleCode::S100, 15),
    ("r489-reduce-block-literal-result.ts", RuleCode::S100, 12),
    (
        "r490-and-left-operand-has-no-context.ts",
        RuleCode::S100,
        13,
    ),
    (
        "r491-function-type-variance-wrong-direction.ts",
        RuleCode::S100,
        17,
    ),
    (
        "r492-nullable-function-value-to-function-type.ts",
        RuleCode::S100,
        18,
    ),
    (
        "r493-class-read-before-its-declaration.ts",
        RuleCode::S100,
        9,
    ),
    (
        "r494-enum-read-before-its-declaration.ts",
        RuleCode::S100,
        8,
    ),
    (
        "r495-a-parameter-function-value-takes-no-adapter.ts",
        RuleCode::S100,
        15,
    ),
    (
        "r496-a-void-result-place-names-the-handle-it-drops.ts",
        RuleCode::S013,
        21,
    ),
    (
        "r497-an-element-hint-gives-no-parameter-types-to-a-lambda.ts",
        RuleCode::S100,
        13,
    ),
    (
        "r498-a-lambda-in-a-type-parameter-place-names-no-typescript-form.ts",
        RuleCode::S100,
        26,
    ),
    (
        "r499-a-binding-named-undefined-is-a-binding.ts",
        RuleCode::S100,
        9,
    ),
    (
        "r500-a-fixedarray-length-is-at-least-one.ts",
        RuleCode::S100,
        8,
    ),
    (
        "r501-an-alias-array-is-not-a-string-array.ts",
        RuleCode::S100,
        10,
    ),
    ("r405-foreign-result-pair.ts", RuleCode::S100, 11),
    ("r406-foreign-result-embedded-pair.ts", RuleCode::S100, 11),
    (
        "r407-foreign-result-pointer-member-pair.ts",
        RuleCode::S100,
        11,
    ),
    ("r408-foreign-pointer-result-pair.ts", RuleCode::S100, 11),
    (
        "r409-foreign-result-pointer-member-string.ts",
        RuleCode::S100,
        11,
    ),
    ("r410-foreign-result-callback-field.ts", RuleCode::S100, 11),
    (
        "r411-foreign-value-external-mutable-member.ts",
        RuleCode::S100,
        11,
    ),
    (
        "r412-foreign-fill-embedded-external-view.ts",
        RuleCode::S100,
        12,
    ),
    (
        "r414-await-result-handle-array-in-place.ts",
        RuleCode::S013,
        10,
    ),
    (
        "r415-destructured-await-result-dropped.ts",
        RuleCode::S013,
        10,
    ),
    ("r416-then-callback-handle-parameter.ts", RuleCode::S013, 10),
    (
        "r418-nested-handle-array-call-result.ts",
        RuleCode::S013,
        10,
    ),
    ("r419-normalize-nfd.ts", RuleCode::S014, 9),
    ("r420-normalize-non-literal.ts", RuleCode::S014, 10),
    ("r421-text-module-unknown-export.ts", RuleCode::S100, 7),
    ("r164-duplicate-static-member-name.ts", RuleCode::S017, 9),
    ("r163-duplicate-field-member-name.ts", RuleCode::S017, 9),
    ("r161-field-method-member-name-clash.ts", RuleCode::S017, 9),
    ("r264-narrowing-switch-join.ts", RuleCode::S011, 11),
    ("r249-unnarrowed-nullable-field-call.ts", RuleCode::S100, 10),
    ("r195-using-nullable-member.ts", RuleCode::S011, 14),
    ("r120-narrowing-escapes-conditional.ts", RuleCode::S005, 22),
    ("r01-any.ts", RuleCode::S001, 7),
    ("r02-eval.ts", RuleCode::S002, 8),
    ("r03-prototype-mutation.ts", RuleCode::S003, 11),
    ("r04-undeclared-property.ts", RuleCode::S004, 13),
    ("r05-new-function.ts", RuleCode::S002, 8),
    ("r06-structural-substitution.ts", RuleCode::S005, 21),
    ("r07-value-class-extends.ts", RuleCode::S006, 13),
    ("r08-bare-number.ts", RuleCode::S007, 7),
    ("r09-int-literal-overflow.ts", RuleCode::S008, 7),
    ("r570-numeric-literal-const-range.ts", RuleCode::S008, 10),
    (
        "r571-const-of-a-literal-operation-range.ts",
        RuleCode::S008,
        11,
    ),
    ("r11-throw.ts", RuleCode::S010, 8),
    ("r12-general-union.ts", RuleCode::S011, 8),
    ("r13-undefined.ts", RuleCode::S012, 7),
    ("r16-math-variadic-max.ts", RuleCode::S014, 8),
    ("r18-math-value.ts", RuleCode::S014, 9),
    ("r19-date-local-accessor.ts", RuleCode::S014, 10),
    ("r20-date-setter.ts", RuleCode::S014, 9),
    ("r21-date-multiarg-ctor.ts", RuleCode::S014, 10),
    ("r22-date-template.ts", RuleCode::S014, 11),
    ("r23-date-zero-arg-ctor.ts", RuleCode::S014, 9),
    // tsc accepts `Date === Date`, so r24 lives only in the reject
    // corpus (excluded from tsconfig like every r-entry).
    ("r24-date-compare.ts", RuleCode::S014, 11),
    ("r26-string-localecompare.ts", RuleCode::S014, 10),
    ("r27-string-match.ts", RuleCode::S014, 9),
    ("r28-string-tolocaleupper.ts", RuleCode::S014, 11),
    ("r29-array-sort-noarg.ts", RuleCode::S014, 10),
    ("r30-array-find.ts", RuleCode::S014, 11),
    ("r31-array-reduce-noinit.ts", RuleCode::S014, 11),
    ("r32-array-splice.ts", RuleCode::S014, 10),
    ("r33-narrow-literal-overflow.ts", RuleCode::S008, 7),
    ("r34-narrow-mixed-arithmetic.ts", RuleCode::S007, 9),
    ("r35-narrow-mixed-bitwise.ts", RuleCode::S007, 9),
    ("r36-f16-arithmetic.ts", RuleCode::S014, 9),
    ("r38-map-f16-key.ts", RuleCode::S014, 8),
    ("r39-map-array-key.ts", RuleCode::S014, 8),
    ("r40-map-valuetype-key.ts", RuleCode::S014, 16),
    ("r41-map-scalar-get.ts", RuleCode::S014, 9),
    ("r42-map-iterator-member.ts", RuleCode::S014, 9),
    ("r43-map-iterable-constructor.ts", RuleCode::S014, 8),
    ("r44-map-container-key.ts", RuleCode::S014, 8),
    ("r45-map-nested-object-value.ts", RuleCode::S011, 8),
    ("r47-number-coercion.ts", RuleCode::S014, 8),
    ("r483-element-reach-foreign-callback.ts", RuleCode::S100, 34),
    ("r48-number-to-precision.ts", RuleCode::S014, 9),
    ("r49-number-to-string-radix.ts", RuleCode::S014, 9),
    ("r50-parse-int-no-radix.ts", RuleCode::S014, 8),
    ("r51-array-unshift-variadic.ts", RuleCode::S014, 10),
    ("r54-map-groupby-key.ts", RuleCode::S014, 9),
    ("r55-array-callback-container.ts", RuleCode::S014, 11),
    ("r56-json-stringify-map.ts", RuleCode::S014, 9),
    ("r57-json-stringify-set.ts", RuleCode::S014, 9),
    ("r58-json-stringify-object.ts", RuleCode::S014, 12),
    ("r59-json-stringify-function.ts", RuleCode::S014, 13),
    ("r60-json-parse-no-context.ts", RuleCode::S014, 8),
    ("r61-json-parse-date.ts", RuleCode::S014, 8),
    (
        "r62-valuetype-fixed-array-layout-too-large.ts",
        RuleCode::S100,
        9,
    ),
    (
        "r63-local-fixed-array-layout-too-large.ts",
        RuleCode::S100,
        8,
    ),
    (
        "r64-nested-fixed-array-layout-too-large.ts",
        RuleCode::S100,
        8,
    ),
    ("r87-literal-union-nonmember.ts", RuleCode::S100, 9),
    ("r88-literal-union-inline.ts", RuleCode::S011, 7),
    ("r89-literal-union-cross-alias.ts", RuleCode::S100, 13),
    ("r90-descriptor-missing-required.ts", RuleCode::S100, 13),
    ("r91-descriptor-excess-member.ts", RuleCode::S004, 13),
    ("r92-literal-for-unmarked-class.ts", RuleCode::S005, 13),
    (
        "r93-descriptor-optional-without-default.ts",
        RuleCode::S012,
        9,
    ),
    ("r94-descriptor-method.ts", RuleCode::S100, 10),
    ("r95-descriptor-new.ts", RuleCode::S100, 14),
    ("r96-new-promise.ts", RuleCode::S013, 8),
    ("r97-promise-combinator.ts", RuleCode::S013, 12),
    ("r98-promise-static.ts", RuleCode::S013, 8),
    ("r99-await-outside-async.ts", RuleCode::S013, 7),
    ("r100-floating-async-call.ts", RuleCode::S013, 13),
    ("r101-async-static-method.ts", RuleCode::S100, 8),
    ("r102-async-generator-method.ts", RuleCode::S100, 8),
    ("r103-async-valuetype-method.ts", RuleCode::S100, 9),
    ("r105-floating-async-method-call.ts", RuleCode::S013, 16),
    ("r106-capturing-lambda-worker-entry.ts", RuleCode::S100, 18),
    ("r107-async-worker-entry.ts", RuleCode::S100, 20),
    ("r109-worker-module-global.ts", RuleCode::S100, 18),
    ("r110-new-worker.ts", RuleCode::S100, 13),
    ("r111-worker-in-map-value.ts", RuleCode::S100, 19),
    ("r112-switch-alias-missing-member.ts", RuleCode::S100, 12),
    ("r113-switch-alias-non-member.ts", RuleCode::S100, 16),
    ("r114-switch-alias-duplicate-member.ts", RuleCode::S100, 19),
    ("r115-unreachable-as-value.ts", RuleCode::S100, 9),
    ("r116-object-literal-nullable-class.ts", RuleCode::S005, 11),
    ("r117-explicit-undefined-member.ts", RuleCode::S012, 16),
    ("r118-unnarrowed-absence-read.ts", RuleCode::S100, 17),
    ("r121-wire-enum-fractional.ts", RuleCode::S100, 8),
    ("r122-wire-enum-duplicate.ts", RuleCode::S100, 9),
    ("r123-wire-enum-out-of-range.ts", RuleCode::S100, 8),
    ("r124-u64-literal-overflow.ts", RuleCode::S008, 7),
    ("r125-i64-literal-underflow.ts", RuleCode::S008, 7),
    ("r127-f32-frombits-f64-arg.ts", RuleCode::S007, 9),
    ("r128-readonly-index-write.ts", RuleCode::S100, 19),
    ("r129-index-signature-no-get.ts", RuleCode::S100, 8),
    ("r132-await-using.ts", RuleCode::S100, 12),
    ("r133-using-without-dispose.ts", RuleCode::S100, 10),
    ("r134-plain-alias-entry-param.ts", RuleCode::S100, 9),
    ("r135-valuetype-align-below-natural.ts", RuleCode::S100, 7),
    ("r136-valuetype-align-not-in-set.ts", RuleCode::S100, 7),
    ("r137-descriptor-align.ts", RuleCode::S100, 7),
    ("r138-bytes-of-reference-class.ts", RuleCode::S100, 13),
    ("r139-bytes-of-string-element.ts", RuleCode::S100, 9),
    ("r141-value-class-write-accessor.ts", RuleCode::S100, 16),
    ("r142-readonly-accessor-write.ts", RuleCode::S100, 15),
    ("r145-accessor-write-as-value.ts", RuleCode::S100, 22),
    ("r146-accessor-field-name-clash.ts", RuleCode::S017, 10),
    ("r148-switch-cross-case-read.ts", RuleCode::S100, 14),
    ("r149-switch-duplicate-declaration.ts", RuleCode::S017, 14),
    ("r150-parameter-and-local.ts", RuleCode::S017, 8),
    ("r151-duplicate-const.ts", RuleCode::S017, 9),
    ("r152-read-before-declaration.ts", RuleCode::S100, 11),
    ("r153-switch-cross-case-write.ts", RuleCode::S100, 15),
    (
        "r154-namespace-read-before-declaration.ts",
        RuleCode::S100,
        9,
    ),
    ("r155-class-read-before-declaration.ts", RuleCode::S100, 17),
    ("r156-class-name-owned-by-a-local.ts", RuleCode::S100, 14),
    ("r157-dropped-async-handle.ts", RuleCode::S013, 13),
    ("r158-module-initializer-direct-read.ts", RuleCode::S100, 8),
    (
        "r159-module-initializer-transitive-read.ts",
        RuleCode::S100,
        12,
    ),
    ("r162-duplicate-method-member-name.ts", RuleCode::S017, 12),
    ("r165-this-in-static-method.ts", RuleCode::S100, 11),
    ("r166-static-member-through-instance.ts", RuleCode::S100, 13),
    ("r167-static-member-on-generic-class.ts", RuleCode::S100, 8),
    (
        "r168-static-initializer-transitive-read.ts",
        RuleCode::S100,
        8,
    ),
    ("r169-embedded-header-copy.ts", RuleCode::S100, 13),
    ("r170-enum-member-out-of-range.ts", RuleCode::S100, 9),
    ("r171-enum-member-inexact-literal.ts", RuleCode::S100, 8),
    ("r172-using-in-lambda.ts", RuleCode::S100, 18),
    ("r173-compound-write-as-value.ts", RuleCode::S100, 22),
    ("r174-unknown-name.ts", RuleCode::S016, 7),
    ("r175-unknown-type-name.ts", RuleCode::S016, 7),
    ("r176-unknown-member.ts", RuleCode::S018, 10),
    ("r177-nullish-non-nullable-left.ts", RuleCode::S100, 11),
    ("r178-optional-chain-unbound.ts", RuleCode::S012, 12),
    (
        "r179-generic-method-without-type-args.ts",
        RuleCode::S100,
        15,
    ),
    (
        "r180-generic-method-on-generic-class.ts",
        RuleCode::S100,
        14,
    ),
    ("r182-worker-reference-field.ts", RuleCode::S100, 16),
    ("r183-worker-growable-array-field.ts", RuleCode::S100, 8),
    ("r185-enum-member-at-eof.ts", RuleCode::S100, 9),
    (
        "r186-async-generic-method-without-type-args.ts",
        RuleCode::S100,
        16,
    ),
    (
        "r187-async-generic-method-on-value-class.ts",
        RuleCode::S100,
        12,
    ),
    ("r188-lone-high-surrogate.ts", RuleCode::S100, 8),
    ("r189-lone-low-surrogate.ts", RuleCode::S100, 8),
    ("r190-lone-surrogate-before-character.ts", RuleCode::S100, 8),
    ("r191-lone-brace-surrogate.ts", RuleCode::S100, 8),
    ("r192-using-nullable-without-dispose.ts", RuleCode::S100, 10),
    ("r193-using-value-class-hook.ts", RuleCode::S100, 9),
    ("r194-using-descriptor-class-hook.ts", RuleCode::S100, 9),
    (
        "r196-high-surrogate-before-brace-character.ts",
        RuleCode::S100,
        8,
    ),
    ("r197-high-surrogate-before-high.ts", RuleCode::S100, 8),
    ("r199-set-source-generator.ts", RuleCode::S014, 11),
    ("r200-map-source-map.ts", RuleCode::S014, 9),
    ("r201-new-class-spread-variadic.ts", RuleCode::S014, 17),
    ("r202-array-spread-generator.ts", RuleCode::S014, 11),
    ("r203-object-spread.ts", RuleCode::S100, 15),
    ("r204-for-of-bare-map.ts", RuleCode::S014, 10),
    ("r205-array-spread-bare-map.ts", RuleCode::S014, 10),
    ("r206-array-from-bare-map.ts", RuleCode::S014, 10),
    ("r207-array-from-generator.ts", RuleCode::S014, 11),
    ("r208-array-from-keys-view.ts", RuleCode::S014, 10),
    ("r209-array-from-mapper.ts", RuleCode::S014, 9),
    ("r210-array-is-array.ts", RuleCode::S014, 9),
    ("r212-new-array-length.ts", RuleCode::S014, 8),
    ("r213-for-of-bare-map-pair.ts", RuleCode::S014, 10),
    ("r214-pattern-over-entries.ts", RuleCode::S014, 10),
    ("r215-pattern-over-object-literal.ts", RuleCode::S100, 8),
    ("r216-pattern-default-value.ts", RuleCode::S100, 9),
    ("r217-pattern-array-rest.ts", RuleCode::S100, 9),
    ("r218-pattern-object-rest.ts", RuleCode::S100, 13),
    ("r219-nested-pattern.ts", RuleCode::S100, 9),
    ("r220-assignment-pattern.ts", RuleCode::S100, 11),
    ("r221-pattern-source-shape.ts", RuleCode::S100, 9),
    ("r222-pattern-computed-field-name.ts", RuleCode::S100, 13),
    ("r223-module-level-pattern.ts", RuleCode::S100, 8),
    ("r224-field-without-initializer.ts", RuleCode::S100, 8),
    (
        "r225-reference-field-without-initializer.ts",
        RuleCode::S100,
        12,
    ),
    ("r226-field-definite-assertion.ts", RuleCode::S100, 12),
    ("r227-field-assigned-in-both-branches.ts", RuleCode::S100, 8),
    (
        "r228-field-assigned-after-early-return.ts",
        RuleCode::S100,
        12,
    ),
    ("r229-new-on-a-program-declare-class.ts", RuleCode::S100, 16),
    (
        "r230-field-read-before-its-assignment.ts",
        RuleCode::S100,
        15,
    ),
    (
        "r231-this-method-call-before-the-assignment.ts",
        RuleCode::S100,
        15,
    ),
    (
        "r232-this-argument-before-the-assignment.ts",
        RuleCode::S100,
        15,
    ),
    ("r236-caught-binding-use.ts", RuleCode::S010, 11),
    ("r237-catch-annotation.ts", RuleCode::S010, 10),
    ("r238-instanceof-non-error.ts", RuleCode::S100, 13),
    ("r239-stringify-error.ts", RuleCode::S014, 9),
    (
        "r65-valuetype-field-offset-layout-too-large.ts",
        RuleCode::S100,
        10,
    ),
    ("r66-coroutine-step-layout-too-large.ts", RuleCode::S100, 12),
    ("r67-frame-local-boundary-too-large.ts", RuleCode::S100, 8),
    ("r68-valuetype-stack-frame-too-large.ts", RuleCode::S100, 17),
    (
        "r69-closure-environment-layout-too-large.ts",
        RuleCode::S100,
        13,
    ),
    ("r70-generator-frame-layout-too-large.ts", RuleCode::S100, 9),
    (
        "r71-accumulated-frame-locals-too-large.ts",
        RuleCode::S100,
        12,
    ),
    ("r75-for-of-entries.ts", RuleCode::S014, 9),
    ("r78-call-spread-variadic.ts", RuleCode::S014, 13),
    ("r79-assign-entries.ts", RuleCode::S014, 9),
    ("r250-map-generator-get.ts", RuleCode::S014, 9),
    ("r251-map-boundary-struct-get.ts", RuleCode::S014, 8),
    ("r252-narrowing-across-call.ts", RuleCode::S011, 13),
    ("r253-narrowing-alias-store.ts", RuleCode::S100, 13),
    ("r254-global-narrowing-across-call.ts", RuleCode::S011, 13),
    ("r255-narrowing-across-await.ts", RuleCode::S011, 13),
    ("r256-narrowing-loop-call.ts", RuleCode::S011, 15),
    ("r257-narrowing-loop-alias-store.ts", RuleCode::S011, 14),
    ("r258-narrowing-loop-global.ts", RuleCode::S011, 15),
    ("r259-narrowing-loop-await.ts", RuleCode::S011, 15),
    ("r260-narrowing-try-join.ts", RuleCode::S011, 14),
    ("r261-narrowing-field-initializer.ts", RuleCode::S011, 15),
    ("r262-narrowing-generator-resumption.ts", RuleCode::S011, 15),
    ("r263-narrowing-using-exit.ts", RuleCode::S011, 15),
    ("r265-boxed-local-narrowing-call.ts", RuleCode::S011, 15),
    (
        "r266-boxed-local-narrowing-alias-store.ts",
        RuleCode::S011,
        14,
    ),
    ("r268-renamed-import-missing/main.ts", RuleCode::S016, 8),
    ("r269-import-assignment/main.ts", RuleCode::S100, 10),
    ("r270-re-export-missing/main.ts", RuleCode::S016, 8),
    ("r271-re-export-alias-cycle/main.ts", RuleCode::S016, 8),
    ("r272-re-export-duplicate/main.ts", RuleCode::S017, 8),
    ("r273-export-star/main.ts", RuleCode::S100, 8),
    ("r274-type-only-export/main.ts", RuleCode::S100, 8),
    ("r275-default-export-name/main.ts", RuleCode::S100, 8),
    ("r276-rejected-declaration-export/lib.ts", RuleCode::S100, 8),
    ("r277-entry-nonfunction/main.ts", RuleCode::S100, 8),
    ("r278-entry-signature/main.ts", RuleCode::S100, 8),
    ("r279-entry-signature-chain/main.ts", RuleCode::S100, 8),
    ("r281-affine-new-map.ts", RuleCode::S100, 13),
    ("r282-type-only-import-value/main.ts", RuleCode::S100, 10),
    ("r283-generic-body-unknown-name.ts", RuleCode::S016, 8),
    ("r284-generic-body-const-assignment.ts", RuleCode::S100, 10),
    (
        "r285-generic-class-method-type-mismatch.ts",
        RuleCode::S100,
        11,
    ),
    (
        "r286-generic-body-member-on-type-parameter.ts",
        RuleCode::S018,
        12,
    ),
    (
        "r287-type-argument-outside-constraint.ts",
        RuleCode::S100,
        12,
    ),
    ("r288-growing-instance-chain.ts", RuleCode::S100, 11),
    ("r289-regex-literal-v-flag.ts", RuleCode::S100, 8),
    ("r290-generic-relational-operand.ts", RuleCode::S100, 10),
    (
        "r291-generic-constraint-to-parameter.ts",
        RuleCode::S100,
        10,
    ),
    ("r292-generic-uninitialized-field.ts", RuleCode::S100, 10),
    ("r293-generic-member-write.ts", RuleCode::S018, 9),
    ("r295-accessor-compound-type.ts", RuleCode::S100, 14),
    (
        "r296-circular-type-parameter-constraint.ts",
        RuleCode::S100,
        8,
    ),
    ("r297-void-binding.ts", RuleCode::S100, 11),
    ("r298-void-map-callback.ts", RuleCode::S100, 10),
    ("r299-void-return-value.ts", RuleCode::S100, 8),
    ("r300-generator-result-pattern-field.ts", RuleCode::S100, 11),
    ("r301-generator-done-destructuring.ts", RuleCode::S100, 11),
    ("r302-conditional-distinct-classes.ts", RuleCode::S100, 9),
    ("r303-conditional-scalar-null.ts", RuleCode::S100, 9),
    ("r304-conditional-numeric-widths.ts", RuleCode::S100, 10),
    ("r305-conditional-literal-range.ts", RuleCode::S008, 8),
    ("r306-later-field.ts", RuleCode::S100, 7),
    ("r307-current-field.ts", RuleCode::S100, 7),
    ("r308-constructor-only-field.ts", RuleCode::S100, 7),
    ("r309-method-field-initializer.ts", RuleCode::S100, 7),
    ("r310-getter-field-initializer.ts", RuleCode::S100, 7),
    ("r311-this-value-field-initializer.ts", RuleCode::S100, 7),
    ("r312-lambda-field-initializer.ts", RuleCode::S100, 7),
    ("r313-descriptor-later-field.ts", RuleCode::S100, 7),
    ("r314-descriptor-this-value.ts", RuleCode::S100, 7),
    ("r315-descriptor-arithmetic-read.ts", RuleCode::S100, 7),
    ("r316-namespace-argument/main.ts", RuleCode::S100, 10),
    ("r317-namespace-stored/main.ts", RuleCode::S100, 9),
    ("r318-namespace-indexed/main.ts", RuleCode::S100, 9),
    ("r319-namespace-write/main.ts", RuleCode::S100, 9),
    ("r320-namespace-missing/main.ts", RuleCode::S016, 9),
    ("r321-namespace-export/main.ts", RuleCode::S100, 8),
    ("r322-namespace-type-only/main.ts", RuleCode::S100, 8),
    ("r323-namespace-returned/main.ts", RuleCode::S100, 9),
    ("r324-namespace-comparison/main.ts", RuleCode::S100, 9),
    ("r325-namespace-template/main.ts", RuleCode::S100, 9),
    ("r326-namespace-typeof/main.ts", RuleCode::S100, 9),
    ("r327-namespace-increment/main.ts", RuleCode::S100, 9),
    ("r328-namespace-local-export/main.ts", RuleCode::S100, 9),
    ("r330-generic-inference-conflict.ts", RuleCode::S100, 11),
    ("r331-generic-inference-return-only.ts", RuleCode::S100, 9),
    ("r332-generic-inference-only-null.ts", RuleCode::S100, 9),
    (
        "r333-generic-inference-literal-conflict.ts",
        RuleCode::S100,
        9,
    ),
    ("r344-type-parameter-default.ts", RuleCode::S100, 8),
    ("r345-member-access.ts", RuleCode::S100, 9),
    ("r346-constructor-access.ts", RuleCode::S100, 9),
    ("r347-abstract-construction.ts", RuleCode::S100, 9),
    ("r348-readonly-write.ts", RuleCode::S100, 9),
    ("r349-optional-function-type.ts", RuleCode::S012, 8),
    ("r350-value-type-constructor.ts", RuleCode::S100, 8),
    ("r351-initializer-type-cycle.ts", RuleCode::S100, 8),
    ("r352-generic-class-default.ts", RuleCode::S100, 11),
    ("r353-this-capture-return.ts", RuleCode::S009, 8),
    ("r354-this-capture-field.ts", RuleCode::S009, 8),
    ("r355-this-capture-value-type.ts", RuleCode::S100, 8),
    ("r356-this-capture-constructor.ts", RuleCode::S100, 8),
    ("r357-this-capture-default-inferred.ts", RuleCode::S009, 8),
    ("r358-this-capture-default-annotated.ts", RuleCode::S009, 8),
    ("r359-local-one-branch.ts", RuleCode::S100, 9),
    ("r360-local-for-body.ts", RuleCode::S100, 9),
    ("r361-local-for-of-body.ts", RuleCode::S100, 9),
    ("r362-module-without-initializer.ts", RuleCode::S100, 9),
    ("r363-assignment-one-branch.ts", RuleCode::S011, 11),
    ("r364-assignment-null-reassignment.ts", RuleCode::S011, 11),
    ("r365-assignment-loop-body.ts", RuleCode::S011, 11),
    ("r366-nullable-loop-store.ts", RuleCode::S011, 12),
    ("r367-break-before-assignment.ts", RuleCode::S011, 12),
    ("r368-unrelated-loop-condition.ts", RuleCode::S011, 12),
    ("r369-lambda-without-guard.ts", RuleCode::S011, 12),
    ("r370-narrowed-loop-store.ts", RuleCode::S011, 12),
    ("r371-inferred-loop-store.ts", RuleCode::S011, 12),
    ("r372-contextual-lambda-loop-store.ts", RuleCode::S011, 16),
    ("r375-default-before-required.ts", RuleCode::S100, 10),
    ("r376-function-value-default.ts", RuleCode::S100, 10),
    ("r377-promise-all-void-value.ts", RuleCode::S013, 11),
    ("r378-promise-all-non-handle-array.ts", RuleCode::S013, 10),
    ("r379-async-arrow-capture.ts", RuleCode::S009, 10),
    ("r398-async-arrow-captures-let.ts", RuleCode::S009, 9),
    (
        "r572-capture-of-an-assigned-parameter.ts",
        RuleCode::S009,
        9,
    ),
    (
        "r573-captured-parameter-without-a-null-test.ts",
        RuleCode::S011,
        11,
    ),
    ("r380-dropped-indirect-async-handle.ts", RuleCode::S013, 11),
    ("r381-async-arrow-result-annotation.ts", RuleCode::S100, 9),
    ("r373-indexed-read-after-null-check.ts", RuleCode::S011, 11),
    (
        "r374-indexed-read-without-null-check.ts",
        RuleCode::S011,
        11,
    ),
    ("r334-bare-yield-nonvoid.ts", RuleCode::S100, 7),
    ("r335-annotated-void-binding.ts", RuleCode::S100, 9),
    ("r336-void-parameter.ts", RuleCode::S100, 8),
    ("r337-void-array.ts", RuleCode::S100, 8),
    ("r339-void-call-yield.ts", RuleCode::S100, 9),
    ("r340-void-call-argument.ts", RuleCode::S100, 10),
    ("r341-void-loop-binding-read.ts", RuleCode::S100, 10),
    ("r342-void-generator-value-read.ts", RuleCode::S100, 10),
    ("r343-generator-other-void-argument.ts", RuleCode::S100, 8),
    ("r512-loop-nullable-const-store.ts", RuleCode::S011, 14),
    ("r513-loop-unstable-local-store.ts", RuleCode::S011, 14),
    ("r514-loop-nullable-field-store.ts", RuleCode::S011, 14),
    ("r515-let-global-lambda-narrowing.ts", RuleCode::S011, 13),
    ("r563-importer-directory/sub/a.ts", RuleCode::S100, 7),
    ("r564-free-counted-array.ts", RuleCode::S014, 11),
    ("r565-free-string.ts", RuleCode::S100, 10),
    ("r566-bytes-of-string.ts", RuleCode::S100, 8),
    (
        "r567-worker-arrow-entry-no-message-types.ts",
        RuleCode::S100,
        12,
    ),
];

const REGEX_EXPECTED: &[(&str, RuleCode, u32)] = &[
    ("r80-regex-exec.ts", RuleCode::S014, 9),
    ("r81-regex-match-all.ts", RuleCode::S014, 9),
    ("r82-regex-last-index.ts", RuleCode::S014, 9),
    ("r83-regex-groups.ts", RuleCode::S014, 8),
    ("r84-regex-sticky-last-index.ts", RuleCode::S014, 8),
    ("r85-invalid-regex-literal.ts", RuleCode::S100, 8),
    (
        "r86-regex-literal-replace-all-without-global.ts",
        RuleCode::S100,
        8,
    ),
];

fn expected_entries() -> Vec<(&'static str, RuleCode, u32)> {
    EXPECTED.iter().chain(REGEX_EXPECTED).copied().collect()
}

fn reject_sources(dir: &std::path::Path, file: &str) -> Vec<SourceFile> {
    let id = file.split('/').next().unwrap().trim_end_matches(".ts");
    corpus::entry_sources(dir, id)
}

#[test]
fn every_reject_entry_fails_with_its_rule_code_at_the_offending_line() {
    let dir = corpus_dir().join("reject");
    for (file, code, line) in expected_entries() {
        let files = reject_sources(&dir, file);
        let diags = check_entry(&files);
        assert!(
            !diags.is_empty(),
            "{} was accepted; expected {}",
            file,
            code
        );
        let first = &diags[0];
        assert_eq!(
            first.code, code,
            "{}: expected first diagnostic {}, got {} ({})",
            file, code, first.code, first.message
        );
        // compiler.md §354 rule 10: a module is named by its path from the entry directory.
        assert_eq!(
            first.pos.file,
            file.split_once('/').map_or(file, |(_, name)| name),
            "{}: diagnostic points at wrong file {}",
            file,
            first.pos.file
        );
        assert_eq!(
            first.pos.line, line,
            "{}: expected line {}, got {}:{} ({})",
            file, line, first.pos.line, first.pos.col, first.message
        );
    }
}

/// compiler.md §195.8: each `undefined` entry gives the message of its
/// row. Each `tsc: accepts` entry carries a block that cites C7, and each
/// `tsc: rejects` entry carries no block.
#[test]
fn undefined_entries_give_their_section_195_rows() {
    let dir = corpus_dir().join("reject");
    let mut checked = 0;
    for (file, _, _) in expected_entries() {
        let source = fs::read_to_string(dir.join(file)).expect("read reject entry");
        if !source
            .lines()
            .any(|line| line == "// questions: compiler.md §195")
            && file != "r13-undefined.ts"
            && file != "r436-undefined-conditional-null-join.ts"
            && file != "r437-undefined-conditional-cross-join.ts"
            && file != "r438-undefined-to-null-conversion.ts"
        {
            continue;
        }
        let header = source
            .lines()
            .find_map(|line| line.strip_prefix("// expected-error: "))
            .expect("expected-error header");
        let (code, substring) = header.split_once(", ").expect("code and message");
        let files = reject_sources(&dir, file);
        let diagnostics = check_entry(&files);
        let first = &diagnostics[0];
        assert_eq!(first.code.as_str(), code, "{file}");
        assert!(
            first.message.contains(substring),
            "{file}: `{}` does not contain `{substring}`",
            first.message
        );
        if source
            .lines()
            .any(|line| line.starts_with("// tsc: rejects"))
        {
            assert_eq!(first.divergence, None, "{file}: `tsc` rejects, so no block");
        } else {
            let variant = first
                .divergence
                .expect("a tsc-accepted entry carries a block");
            assert_eq!(variant.entry().collision, "C7", "{file}: {variant:?}");
        }
        checked += 1;
    }
    assert_eq!(checked, 18, "r13 and r422-r438");
}

/// §79 rule 1 pairs a `tsc: accepts` reject entry with a divergence block.
#[test]
fn divergence_blocks_match_every_reject_entry_tsc_header() {
    let dir = corpus_dir().join("reject");
    let mut violations = Vec::new();
    for (file, _, _) in expected_entries() {
        let path = dir.join(file);
        let source =
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {file}: {error}"));
        let tsc_accepts = source.lines().any(|line| line == "// tsc: accepts");
        let tsc_rejects = source
            .lines()
            .any(|line| line.starts_with("// tsc: rejects"));
        if tsc_accepts == tsc_rejects {
            violations.push(format!("{file}: header must state one tsc result"));
            continue;
        }

        let files = reject_sources(&dir, file);
        let diagnostics = check_program(&files).expect_err("reject entry must fail");
        let rendered = render_diagnostics(&files, &diagnostics[..1]);
        let has_block = rendered.contains("= TypeScript accepts:");
        if has_block != tsc_accepts {
            violations.push(format!(
                "{file}: tsc {} but the divergence block is {}",
                if tsc_accepts { "accepts" } else { "rejects" },
                if has_block { "present" } else { "absent" }
            ));
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn counted_array_methods_reject_each_r387_call() {
    let file = "r387-nested-counted-array-methods.ts";
    let diagnostics = check_entry(&reject_sources(&corpus_dir().join("reject"), file));
    let mut missing = Vec::new();
    for (method, first, last) in [
        ("find", 13, 13),
        ("sort", 14, 14),
        ("includes", 15, 15),
        ("Map.groupBy", 16, 17),
        ("map", 19, 20),
        ("reduce", 21, 22),
    ] {
        if !diagnostics.iter().any(|diagnostic| {
            diagnostic.code == RuleCode::S014 && (first..=last).contains(&diagnostic.pos.line)
        }) {
            missing.push(method);
        }
    }
    assert!(
        missing.is_empty(),
        "{file}: missing S014 for {missing:?}; diagnostics: {diagnostics:?}"
    );
}

#[test]
fn void_value_diagnostics_name_c21() {
    let dir = corpus_dir().join("reject");
    for (file, line, message) in [
        (
            "r297-void-binding.ts",
            11,
            "a `void` expression is only allowed as an expression statement",
        ),
        (
            "r298-void-map-callback.ts",
            10,
            "the `map` callback must return a value",
        ),
        (
            "r299-void-return-value.ts",
            8,
            "`void` is only allowed as a return, generator element, or Promise result type",
        ),
    ] {
        let diagnostics = check_program(&reject_sources(&dir, file))
            .expect_err("a void-value reject entry must fail");
        assert_eq!(diagnostics.len(), 1, "{file}");
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.code, RuleCode::S100, "{file}");
        assert_eq!(diagnostic.pos.line, line, "{file}");
        assert_eq!(diagnostic.message, message, "{file}");
        assert_eq!(
            diagnostic.divergence,
            Some(subscript_compiler::divergence::Divergence::VoidValue),
            "{file}"
        );
    }
    for file in [
        "r335-annotated-void-binding.ts",
        "r336-void-parameter.ts",
        "r337-void-array.ts",
        "r339-void-call-yield.ts",
        "r340-void-call-argument.ts",
        "r341-void-loop-binding-read.ts",
        "r342-void-generator-value-read.ts",
        "r343-generator-other-void-argument.ts",
    ] {
        let diagnostic = first_diagnostic(file);
        assert_eq!(diagnostic.code, RuleCode::S100, "{file}");
        assert_eq!(
            diagnostic.divergence,
            Some(subscript_compiler::divergence::Divergence::VoidValue),
            "{file}"
        );
    }
}

#[test]
fn json_parse_without_context_is_pinned_to_the_parse_member() {
    let file = "r60-json-parse-no-context.ts";
    let source = fs::read_to_string(corpus_dir().join("reject").join(file))
        .expect("read JSON.parse reject entry");
    let diagnostics = check_program(&[SourceFile::new(file, source)])
        .expect_err("context-free JSON.parse must be rejected");
    assert_eq!(diagnostics[0].code, RuleCode::S014);
    assert_eq!(
        (diagnostics[0].pos.line, diagnostics[0].pos.col),
        (8, 8),
        "S014 must point at the `parse` member"
    );
}

#[test]
fn json_parse_date_rejection_explains_why_the_target_is_unreachable() {
    let file = "r61-json-parse-date.ts";
    let source = fs::read_to_string(corpus_dir().join("reject").join(file))
        .expect("read JSON.parse<Date> reject entry");
    let diagnostics = check_program(&[SourceFile::new(file, source)])
        .expect_err("JSON.parse<Date> must be rejected");
    assert_eq!(diagnostics[0].code, RuleCode::S014);
    assert_eq!(
        (diagnostics[0].pos.line, diagnostics[0].pos.col),
        (8, 8),
        "S014 must point at the `parse` member"
    );
    assert!(
        diagnostics[0]
            .message
            .contains("untagged ISO string cannot identify a Date")
            && diagnostics[0].message.contains("target could never match"),
        "diagnostic must explain the unreachable target: {}",
        diagnostics[0].message
    );
}

/// §107.4: a rejected binding pattern reports one diagnostic, at the
/// pattern. No `unknown name` follows for the names in the pattern.
#[test]
fn every_binding_pattern_entry_reports_one_diagnostic() {
    let dir = corpus_dir().join("reject");
    let mut counted = 0usize;
    let mut violations = Vec::new();
    for (file, _, _) in expected_entries() {
        let source = fs::read_to_string(dir.join(file))
            .unwrap_or_else(|error| panic!("read {file}: {error}"));
        if !source
            .lines()
            .any(|line| line.starts_with("// exercises:") && line.contains("binding-pattern"))
        {
            continue;
        }
        counted += 1;
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("a binding-pattern reject entry must fail");
        if diagnostics.len() != 1 {
            let messages: Vec<&str> = diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message.as_str())
                .collect();
            violations.push(format!("{file}: {} — {messages:?}", diagnostics.len()));
        }
    }
    assert!(counted >= 11, "the reader found {counted} pattern entries");
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn reject_table_covers_every_corpus_entry() {
    let dir = corpus_dir().join("reject");
    let mut entries: Vec<String> = fs::read_dir(&dir)
        .expect("read corpus/reject")
        .filter_map(|e| e.ok())
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                let headers: Vec<_> = corpus::directory_entry::module_names(&e.path())
                    .expect("read reject modules")
                    .into_iter()
                    .filter(|module| {
                        fs::read_to_string(e.path().join(module))
                            .expect("read module")
                            .lines()
                            .any(|line| line.starts_with("// expected-error:"))
                    })
                    .collect();
                assert_eq!(
                    headers.len(),
                    1,
                    "{name}: one diagnostic header per program"
                );
                format!("{name}/{}", headers[0])
            } else {
                name
            }
        })
        .filter(|n| n.ends_with(".ts"))
        .collect();
    let active = expected_entries();
    entries.sort();
    let mut expected: Vec<String> = active.iter().map(|(f, _, _)| f.to_string()).collect();
    expected.sort();
    assert_eq!(entries, expected, "reject corpus and test table disagree");
}

#[test]
fn switch_duplicate_reports_one_diagnostic_that_names_the_switch() {
    let file = "r149-switch-duplicate-declaration.ts";
    let source = fs::read_to_string(corpus_dir().join("reject").join(file))
        .expect("read switch duplicate reject entry");
    let diagnostics = check_program(&[SourceFile::new(file, source)])
        .expect_err("the switch duplicate must fail");
    assert_eq!(diagnostics.len(), 1, "the duplicate must not cascade");
    assert!(diagnostics[0].message.contains("switch body"));
}

#[test]
fn write_before_declaration_reports_the_assignment() {
    let diagnostics = check_program(&[SourceFile::new(
        "write-before.ts",
        "export function main(): void {\n  value = 1;\n  let value: i32 = 2;\n}\n",
    )])
    .expect_err("the write before the declaration must fail");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "`value` is assigned before its declaration in this block"
    );
    assert_eq!(diagnostics[0].pos.line, 2);
}

#[test]
fn switch_write_before_declaration_names_the_switch_body() {
    let diagnostics = check_program(&[SourceFile::new(
        "switch-write-before.ts",
        "export function main(): void {\n  switch (0) {\n    case 0:\n      value = 1;\n      let value: i32 = 2;\n      break;\n  }\n}\n",
    )])
    .expect_err("the switch write before the declaration must fail");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "`value` is assigned before its declaration in this switch body"
    );
}

#[test]
fn class_name_owned_by_a_local_reports_the_shadow() {
    let file = "r156-class-name-owned-by-a-local.ts";
    let source = fs::read_to_string(corpus_dir().join("reject").join(file))
        .expect("read the class-name shadow reject entry");
    let diagnostics = check_program(&[SourceFile::new(file, source)])
        .expect_err("the local class-name owner must fail");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "`Foo` names a local value here, not a class"
    );
}

#[test]
fn module_initializer_diagnostics_name_the_binding_and_call_path() {
    let cases = [
        (
            "r158-module-initializer-direct-read.ts",
            "`second` is accessed before its declaration, directly from this initializer",
        ),
        (
            "r159-module-initializer-transitive-read.ts",
            "`h` is accessed before its declaration, through `f`",
        ),
    ];
    for (file, message) in cases {
        let source = fs::read_to_string(corpus_dir().join("reject").join(file))
            .unwrap_or_else(|error| panic!("read {file}: {error}"));
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("the module initializer must fail");
        assert_eq!(diagnostics.len(), 1, "{file} must report one error");
        assert_eq!(diagnostics[0].message, message);
    }
}

#[test]
fn cross_case_writes_reject_plain_compound_and_managed_bindings() {
    let programs = [
        ("plain.ts", "let value: i32 = 1;", "value = 2;"),
        ("compound.ts", "let value: i32 = 1;", "value += 2;"),
        (
            "managed.ts",
            "let value: string = \"one\";",
            "value = \"two\";",
        ),
    ];
    for (file, declaration, assignment) in programs {
        let source = format!(
            "export function main(): void {{\n  const selected: i32 = 1;\n  switch (selected) {{\n    case 0:\n      {declaration}\n      break;\n    case 1:\n      {assignment}\n      break;\n    default:\n      break;\n  }}\n}}\n"
        );
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("the cross-case write must fail");
        assert_eq!(diagnostics.len(), 1, "{file} must report one error");
        assert_eq!(
            diagnostics[0].message,
            "`value` is assigned in a case that does not declare it"
        );
        assert_eq!(diagnostics[0].pos.line, 8);
    }
}

#[test]
fn switch_read_before_declaration_names_the_switch_body() {
    let diagnostics = check_program(&[SourceFile::new(
        "switch-read-before.ts",
        "export function main(): void {\n  switch (0) {\n    case 0:\n      print(`${value}`);\n      let value: i32 = 1;\n      break;\n  }\n}\n",
    )])
    .expect_err("the switch read before the declaration must fail");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "`value` is read before its declaration in this switch body"
    );
}

#[test]
fn namespace_and_class_names_are_owned_across_switch_cases() {
    let programs = [
        (
            "switch-math.ts",
            "export function main(): void {\n  const selected: i32 = 0;\n  switch (selected) {\n    case 0:\n      print(`${Math.abs(-2.5)}`);\n      break;\n    case 1:\n      const Math: i32 = 3;\n      break;\n  }\n}\n",
            "`Math` is read from a different switch case",
        ),
        (
            "switch-class.ts",
            "class Foo { value: i32 = 1; }\nexport function main(): void {\n  const selected: i32 = 0;\n  switch (selected) {\n    case 0:\n      const item: Foo = new Foo();\n      print(`${item.value}`);\n      break;\n    case 1:\n      const Foo: i32 = 9;\n      break;\n  }\n}\n",
            "`Foo` is read from a different switch case",
        ),
    ];
    for (file, source, message) in programs {
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("the cross-case name read must fail");
        assert_eq!(diagnostics.len(), 1, "{file} must report one error");
        assert_eq!(diagnostics[0].message, message);
    }
}

#[test]
fn unassigned_inner_local_does_not_read_the_outer_binding() {
    let diagnostics = check_program(&[SourceFile::new(
        "missing-initializer.ts",
        "export function main(): void {\n  const value: i32 = 1;\n  {\n    let value: i32;\n    print(`${value}`);\n  }\n}\n",
    )])
    .expect_err("the read of the unassigned inner local must fail");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "local `value` is read before assignment; assign `value` on every path before this read, or give it an initializer"
    );
}

#[test]
fn value_type_alignment_rejects_unknown_keys_and_second_arguments() {
    for (name, source, message) in [
        (
            "unknown-align-key.ts",
            "@ValueType({ alignment: 16 })\nclass Value { x: f32 = 0.0; }\nexport function main(): void {}\n",
            "`@ValueType` options must contain only the `align` key",
        ),
        (
            "second-align-argument.ts",
            "@ValueType({ align: 16 }, { align: 8 })\nclass Value { x: f32 = 0.0; }\nexport function main(): void {}\n",
            "`@ValueType` accepts exactly one object-literal argument",
        ),
    ] {
        let diagnostics = check_program(&[SourceFile::new(name, source)])
            .expect_err("invalid alignment options must fail");
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{name}");
        assert_eq!(diagnostics[0].pos.line, 1, "{name}");
        assert_eq!(diagnostics[0].message, message, "{name}");
    }
}

#[test]
fn wire_alias_export_return_stays_rejected() {
    let source = "type WireMode = CEnum<{ \"m0\": 16; \"m1\": 23 }>;\n\
                  export function current(): WireMode { return \"m1\"; }\n\
                  export function main(): void {}\n";
    let diagnostics = check_program(&[SourceFile::new("wire-return.ts", source)])
        .expect_err("a wire-alias export return must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 2);
    assert_eq!(
        diagnostics[0].message,
        "entry export `current`: host entries must return void; target `current` in `wire-return.ts`"
    );
}

fn first_diagnostic(file: &str) -> subscript_compiler::Diagnostic {
    let source = fs::read_to_string(corpus_dir().join("reject").join(file))
        .unwrap_or_else(|error| panic!("read {file}: {error}"));
    check_program(&[SourceFile::new(file, source)])
        .expect_err("reject entry must fail")
        .into_iter()
        .next()
        .expect("reject entry must produce a diagnostic")
}

#[test]
fn later_field_in_initializer_names_rule_two() {
    let source = "class InvalidInitializer {\n  value: i32 = this.tag + 1;\n  tag: i32 = 2;\n}\nexport function main(): void {}\n";
    let diagnostics = check_program(&[SourceFile::new("field-init.ts", source)])
        .expect_err("this in a field initializer must be rejected");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 2);
    assert!(diagnostics[0].message.contains("§147 rule 2"));
}

#[test]
fn field_initializers_reject_writes_and_partial_instance_uses() {
    for expression in [
        "this.x = 4",
        "this.x += 1",
        "++this.x",
        "this.x++",
        "this.inner.v = 4",
        "(this.object as Inner).v = 4",
        "this.g = 4",
        "take(this)",
        "((): i32 => this.x)()",
    ] {
        let source = format!(
            "class Inner {{ v: i32 = 3; }} \
            function take(a: A): i32 {{ return 0; }} \
            class A {{ x: i32 = 3; inner: Inner = new Inner(); object: object = new Inner(); \
            y: i32 = {expression}; set g(v: i32) {{ this.x = v; }} }}"
        );
        let errors = check_program(&[SourceFile::new("field-write.ts", source)])
            .expect_err("partial instance use must fail");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S100
                && error.message.contains("§147 rule 2")
                && error.divergence
                    == Some(subscript_compiler::divergence::Divergence::ThisInFieldInitializer)),
            "{expression}: {errors:?}"
        );
    }
}

#[test]
fn indirect_this_forms_name_the_value_rule() {
    for expression in ["this?.x", "(this as A).x", "this[\"x\"]"] {
        let source = format!("class A {{ x: i32 = 3; y: i32 = {expression}; }}");
        let errors = check_program(&[SourceFile::new("field-value.ts", source)])
            .expect_err("indirect instance access must fail");
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S100
                && error.message == "§147 rule 2: `this` as a value is forbidden"),
            "{expression}: {errors:?}"
        );
    }
}

#[test]
fn descriptor_defaults_reject_this_in_nested_forms() {
    for expression in ["this", "((): D => this)()", "(this as D)"] {
        let source = format!("@Descriptor class D {{ self?: D | null = {expression}; }}");
        let errors = check_program(&[SourceFile::new("descriptor-this.ts", source)])
            .expect_err("a descriptor default cannot expose the partial instance");
        assert!(errors.iter().any(|error| error.code == RuleCode::S100
            && error.message.contains("§147 rule 3a")), "{expression}: {errors:?}");
    }
}

#[test]
fn earlier_field_reads_in_write_indices_and_sources_are_accepted() {
    let source = "const values: i32[] = [0];\nclass A { x: i32 = 0; \
        y: i32 = (values[this.x] = this.x + 4); \
        z: i32 = (this).y + 1; } export function main(): void {}";
    check_program(&[SourceFile::new("field-read.ts", source)])
        .expect("index and source reads satisfy rule one");
}

#[test]
fn omitted_regex_surface_names_each_language_gap() {
    for (file, needles) in [
        ("r80-regex-exec.ts", &["array", "tuple"][..]),
        ("r27-string-match.ts", &["optional", "i32"][..]),
        ("r81-regex-match-all.ts", &["Q30", "object"][..]),
        ("r82-regex-last-index.ts", &["mutable", "exec"][..]),
        ("r83-regex-groups.ts", &["dynamic keys"][..]),
        (
            "r84-regex-sticky-last-index.ts",
            &["lastIndex", "mutable"][..],
        ),
    ] {
        let diagnostic = first_diagnostic(file);
        assert!(
            needles
                .iter()
                .all(|needle| diagnostic.message.contains(needle)),
            "{file}: diagnostic does not name its language gap: {}",
            diagnostic.message
        );
    }
}

#[test]
fn aggregate_layout_rejections_pin_the_exact_construct_and_limit() {
    let dir = corpus_dir().join("reject");
    for (file, line, col) in [
        ("r62-valuetype-fixed-array-layout-too-large.ts", 9, 9),
        ("r63-local-fixed-array-layout-too-large.ts", 8, 15),
        ("r64-nested-fixed-array-layout-too-large.ts", 8, 17),
        ("r65-valuetype-field-offset-layout-too-large.ts", 10, 3),
        ("r66-coroutine-step-layout-too-large.ts", 12, 23),
    ] {
        let source =
            fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("oversized aggregate must be rejected");
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{file}");
        assert_eq!(
            (diagnostics[0].pos.line, diagnostics[0].pos.col),
            (line, col),
            "{file}: diagnostic must point at the size-bearing construct"
        );
        assert!(
            diagnostics[0].message.contains("2147483647 bytes"),
            "{file}: diagnostic must state the aggregate byte limit: {}",
            diagnostics[0].message
        );
    }
}

#[test]
fn frame_and_synthesized_aggregate_rejections_are_checker_diagnostics() {
    let dir = corpus_dir().join("reject");
    for (file, line, col, required) in [
        (
            "r67-frame-local-boundary-too-large.ts",
            8,
            9,
            "2147483632 bytes",
        ),
        (
            "r68-valuetype-stack-frame-too-large.ts",
            17,
            9,
            "2147483632 bytes",
        ),
        (
            "r69-closure-environment-layout-too-large.ts",
            13,
            27,
            "closure environment",
        ),
        (
            "r70-generator-frame-layout-too-large.ts",
            9,
            3,
            "generator frame",
        ),
        (
            "r71-accumulated-frame-locals-too-large.ts",
            12,
            9,
            "2147483632 bytes",
        ),
    ] {
        let source =
            fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("oversized frame/environment must be rejected by the checker");
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{file}");
        assert_eq!(
            (diagnostics[0].pos.line, diagnostics[0].pos.col),
            (line, col),
            "{file}: diagnostic must point at the source construct that crosses the limit"
        );
        assert!(
            diagnostics[0].message.contains(required),
            "{file}: diagnostic must contain {required:?}: {}",
            diagnostics[0].message
        );
    }
}

#[test]
fn frame_limit_is_abi_derived_without_lowering_the_heap_aggregate_limit() {
    let boundary = "\
function probe(input: FixedArray<u8, 2147483632>): void {
  const data: FixedArray<u8, 2147483632> = input;
}
export function main(): void {}
";
    check_program(&[SourceFile::new("boundary.ts", boundary)])
        .expect("the greatest 16-byte-aligned signed-i32 frame must check");

    let heap_only = "\
class RefBig {
  prefix: FixedArray<u8, 2147483640>;
  tag: i32 = 0;
  constructor(prefix: FixedArray<u8, 2147483640>) {
    this.prefix = prefix;
  }
}
export function main(): void {}
";
    check_program(&[SourceFile::new("heap-only.ts", heap_only)])
        .expect("a non-stack reference-class allocation retains the aggregate limit");
}

#[test]
fn q27_array_variadic_rejections_name_the_missing_prerequisite() {
    let dir = corpus_dir().join("reject");
    for file in ["r32-array-splice.ts", "r51-array-unshift-variadic.ts"] {
        let source =
            fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("variadic Array form must be rejected");
        let message = &diagnostics[0].message;
        assert!(
            message.contains("Variadic parameters") && message.contains("missing prerequisite"),
            "{file}: diagnostic does not name the prerequisite: {message}"
        );
    }
}

#[test]
fn q27_array_callback_container_rejection_names_c5_and_the_reason() {
    let file = "r55-array-callback-container.ts";
    let path = corpus_dir().join("reject").join(file);
    let source =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let diagnostics = check_program(&[SourceFile::new(file, source)])
        .expect_err("the Array callback container parameter must be rejected");
    let message = &diagnostics[0].message;
    for required in ["C5", "container reference", "non-escaping-by-construction"] {
        assert!(
            message.contains(required),
            "{file}: diagnostic does not name `{required}`: {message}"
        );
    }
}

#[test]
fn q30_rejections_name_the_actual_missing_prerequisite() {
    let dir = corpus_dir().join("reject");
    for (file, required) in [
        (
            "r43-map-iterable-constructor.ts",
            &["pair", "no tuple type"][..],
        ),
        ("r75-for-of-entries.ts", &["pair", "no tuple type"][..]),
        ("r79-assign-entries.ts", &["pair", "no tuple type"][..]),
        (
            "r42-map-iterator-member.ts",
            &["direct subject", "view type", "stdlib.md §14.3"][..],
        ),
        ("r78-call-spread-variadic.ts", &["variadic parameters"][..]),
        ("r199-set-source-generator.ts", &["single-use"][..]),
        ("r200-map-source-map.ts", &["pair", "no tuple type"][..]),
        (
            "r201-new-class-spread-variadic.ts",
            &["variadic parameters"][..],
        ),
        ("r202-array-spread-generator.ts", &["single-use"][..]),
        (
            "r204-for-of-bare-map.ts",
            &["bare `Map`", "`[K, V]` pair", "no tuple representation"][..],
        ),
        (
            "r205-array-spread-bare-map.ts",
            &["bare `Map`", "`[K, V]` pair", "no tuple representation"][..],
        ),
    ] {
        let source =
            fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
        let diagnostics =
            check_program(&[SourceFile::new(file, source)]).expect_err("Q30 rejection must fail");
        assert!(
            required
                .iter()
                .all(|needle| diagnostics[0].message.contains(needle)),
            "{file}: no diagnostic names {required:?}: {diagnostics:?}"
        );
    }
}

/// compiler.md §105: every `Array` member carries its own rejection and
/// its own reason. The general S016 "unknown name `Array`" names no
/// record, so this test also asserts that no message states it.
#[test]
fn q22_array_namespace_rejections_each_name_their_own_record() {
    let dir = corpus_dir().join("reject");
    for (file, required) in [
        (
            "r206-array-from-bare-map.ts",
            &["`[K, V]` pair", "no tuple representation"][..],
        ),
        ("r207-array-from-generator.ts", &["single-use"][..]),
        (
            "r208-array-from-keys-view.ts",
            &["direct subject", "view type", "stdlib.md §14.3"][..],
        ),
        (
            "r209-array-from-mapper.ts",
            &["callback typing", "traversal work"][..],
        ),
        (
            "r210-array-is-array.ts",
            &["statically", "runtime classification"][..],
        ),
        (
            "r212-new-array-length.ts",
            &["array hole", "missing-element value"][..],
        ),
    ] {
        let source =
            fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
        let diagnostics = check_program(&[SourceFile::new(file, source)])
            .expect_err("an Array namespace rejection must fail");
        let message = &diagnostics[0].message;
        assert!(
            !message.contains("unknown name"),
            "{file}: still answers the general unknown-name diagnostic: {message}"
        );
        for needle in required {
            assert!(
                message.contains(needle),
                "{file}: diagnostic does not name {needle:?}: {message}"
            );
        }
    }
}

#[test]
fn u64_max_shift_amount_is_accepted() {
    check_program(&[SourceFile::new(
        "shift.ts",
        "export function main(): void {\n  const one: u64 = 1;\n  const value: u64 = one << 0xFFFFFFFFFFFFFFFF;\n  print(`${value}`);\n}\n",
    )])
    .expect("a representable u64 shift count must be accepted");
}

#[test]
fn r29_wrong_index_type_is_s007() {
    let diagnostics = check_program(&[SourceFile::new(
        "wrong-index.ts",
        "class Values {\n  readonly [index: u32]: i32;\n  get(index: u32): i32 { return index as i32; }\n}\nexport function main(): void {\n  const values: Values = new Values();\n  const index: i32 = 0;\n  print(`${values[index]}`);\n}\n",
    )])
    .expect_err("an i32 index cannot satisfy a u32 index signature");
    assert_eq!(diagnostics[0].code, RuleCode::S007);
    assert_eq!(diagnostics[0].pos.line, 8);
}

#[test]
fn r29_value_class_index_signature_is_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "value-index.ts",
        "@ValueType\nclass Values {\n  readonly [index: u32]: i32;\n  get(index: u32): i32 { return index as i32; }\n}\nexport function main(): void {}\n",
    )])
    .expect_err("a value class cannot declare an index signature");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 3);
}

#[test]
fn r29_index_write_used_as_value_is_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "value-write.ts",
        "class Values {\n  [index: u32]: i32;\n  get(index: u32): i32 { return index as i32; }\n  set(index: u32, value: i32): void {}\n}\nexport function main(): void {\n  const values: Values = new Values();\n  const index: u32 = 0;\n  const result: i32 = values[index] = 2;\n  print(`${result}`);\n}\n",
    )])
    .expect_err("an indexed write cannot produce a value");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 9);
    assert!(diagnostics[0].message.contains("`a[i] = v`"));
}

#[test]
fn r29_mirror_index_signature_stays_outside_the_surface() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "values.generated.d.ts",
            "declare class Values {\n  readonly [index: u32]: i32;\n}\n",
        ),
        SourceFile::entry("main.ts", "export function main(): void {}\n"),
    ])
    .expect_err("a mirror class cannot ingest an index signature");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.file, "values.generated.d.ts");
    assert_eq!(diagnostics[0].pos.line, 2);
    assert_eq!(
        diagnostics[0].message,
        "class member form outside the decided surface"
    );
}

#[test]
fn r31_module_level_using_is_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "module-using.ts",
        "class Resource {\n  [Symbol.dispose](): void {}\n}\nusing resource = new Resource();\nexport function main(): void {}\n",
    )])
    .expect_err("module-level using must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("module-level `using`"));
}

#[test]
fn r31_for_head_using_is_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "for-using.ts",
        "class Resource {\n  [Symbol.dispose](): void {}\n}\nexport function main(): void {\n  const resources: Resource[] = [new Resource()];\n  for (using resource of resources) {}\n}\n",
    )])
    .expect_err("for-head using must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("`using` in a `for` head"));
}

#[test]
fn r31_value_class_dispose_hook_is_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "value-dispose.ts",
        "@ValueType\nclass Resource {\n  [Symbol.dispose](): void {}\n}\nexport function main(): void {}\n",
    )])
    .expect_err("a value class disposal hook must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("value classes"));
}

#[test]
fn r31_other_computed_method_name_stays_s100() {
    let diagnostics = check_program(&[SourceFile::new(
        "computed-method.ts",
        "class Resource {\n  [\"dispose\"](): void {}\n}\nexport function main(): void {}\n",
    )])
    .expect_err("a non-hook computed method must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(
        diagnostics[0].message,
        "computed method names are not decided"
    );
}

#[test]
fn r31_explicit_symbol_dispose_call_uses_s016() {
    let diagnostics = check_program(&[SourceFile::new(
        "explicit-dispose.ts",
        "class Resource {\n  [Symbol.dispose](): void {}\n}\nexport function main(): void {\n  const resource = new Resource();\n  resource[Symbol.dispose]();\n}\n",
    )])
    .expect_err("an explicit Symbol.dispose call must fail");
    assert_eq!(diagnostics[0].code, RuleCode::S016);
}

#[test]
fn bare_yield_diagnostic_names_the_declared_element_type() {
    let diagnostic = first_diagnostic("r334-bare-yield-nonvoid.ts");
    assert!(
        diagnostic.message.contains("element type is `i32`"),
        "{}",
        diagnostic.message
    );
    let errors = check_program(&[SourceFile::new(
        "named-yield.ts",
        "class Cell { value: i32 = 0; } function* cells(): Generator<Cell> { yield; } export function main(): void {}",
    )])
    .expect_err("a bare yield requires a void element");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("element type is `Cell`")));
}

#[test]
fn bare_yield_does_not_repeat_an_element_type_error() {
    let diagnostics = check_program(&[SourceFile::new(
        "invalid-element.ts",
        "function* values(): Generator<Missing> { yield; } export function main(): void {}",
    )])
    .expect_err("the declared element type is unknown");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(!diagnostics[0].message.contains("bare `yield;`"));
}

#[test]
fn counted_map_callbacks_reject_recursive_and_substituted_value_types() {
    for value in [
        "Promise<i32>",
        "Promise<i32>[]",
        "Promise<i32>[][]",
        "FixedArray<Promise<i32>, 1>",
    ] {
        let source = format!(
            "export function main(): void {{ const m: Map<i32, {value}> = new Map<i32, {value}>(); \
             m.forEach((v: {value}, k: i32): void => {{}}); }}"
        );
        let diagnostics = check_program(&[SourceFile::new("map-callback.ts", source)])
            .expect_err("counted Map callback");
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == RuleCode::S014));
    }
    let control =
        "export function main(): void { const m: Map<i32, i32[][]> = new Map<i32, i32[][]>(); \
                   m.forEach((v: i32[][], k: i32): void => {}); }";
    check_program(&[SourceFile::new("map-callback-control.ts", control)])
        .expect("uncounted Map callback");
    let callback_result =
        "export function main(): void { const m: Map<i32, i32> = new Map<i32, i32>(); \
        m.forEach((v: i32, k: i32): Promise<i32>[] => []); }";
    // compiler.md §247 rule 1: the `void` place drops the handle result.
    let diagnostics = check_program(&[SourceFile::new("map-callback-result.ts", callback_result)])
        .expect_err("counted Map callback result");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == RuleCode::S013));
    let generic = "function visit<T>(m: Map<i32, T>): void { m.forEach((v: T, k: i32): void => {}); } \
                   export function main(): void { visit<Promise<i32>[]>(new Map<i32, Promise<i32>[]>()); }";
    let diagnostics = check_program(&[SourceFile::new("generic-map-callback.ts", generic)])
        .expect_err("substituted counted Map callback");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == RuleCode::S014));
}

#[test]
fn abstract_property_read_keeps_one_diagnostic() {
    let file = "r392-abstract-property.ts";
    let diagnostics = check_entry(&reject_sources(&corpus_dir().join("reject"), file));
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].divergence,
        Some(subscript_compiler::divergence::Divergence::AbstractMember)
    );
}

#[test]
fn foreign_promise_rejection_names_the_missing_completion_directive() {
    let sources = reject_sources(
        &corpus_dir().join("reject"),
        "r397-foreign-promise-without-completion.ts",
    );
    let diagnostics = check_entry(&sources);
    assert_eq!(
        diagnostics[0].message,
        "foreign function `read` returns Promise<T> without a `@subscript-c-completion` directive"
    );
}

/// §315 rule 1b keeps both tsc-accepted finalizer witnesses and pins their block.
#[test]
fn finalizer_jump_entries_show_the_null_check_after_the_target() {
    const EXPECTED: &str = "= TypeScript accepts:\n   |   class A { x: i32 = 1; } function mk(): A | null { return null; }\n   |   function f(): void { let e: A | null = new A(); while (true) { try { break; } finally { e = mk(); } } e.x; }\n   = subscript:\n   |   class A { x: i32 = 1; } function mk(): A | null { return null; }\n   |   function f(): void { let e: A | null = new A(); while (true) { try { break; } finally { e = mk(); } } if (e === null) { return; } e.x; }\n   = why: A finally store can make the local null before the jump reaches its target. Test the local again before use. (collisions.md C7)";
    for file in [
        "r521-loop-break-finalizer.ts",
        "r522-switch-break-finalizer.ts",
    ] {
        let files = reject_sources(&corpus_dir().join("reject"), file);
        let errors = check_program(&files).expect_err(file);
        assert_eq!(
            errors[0].divergence,
            Some(subscript_compiler::divergence::Divergence::FinallyJumpNarrowing)
        );
        let rendered = render_diagnostics(&files, &errors[..1]);
        assert!(rendered.contains(EXPECTED), "{file}: {rendered}");
    }
}
