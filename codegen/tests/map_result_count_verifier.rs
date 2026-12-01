//! compiler.md §373 rule 8: the LIR verifier reports a result array of a
//! counted `map` that keeps a count at an exit of the function.
//!
//! Each test lowers one accepted program, which is its control, and then
//! builds the violating form from it: it adds a count operation or
//! removes one. No test changes a record that the check reads.
//!
//! Cost: two checker and lowering runs and four verifier runs; no native
//! build and no external process.

use subscript_codegen::lir::{lower_module, verify_module};
use subscript_compiler::{check_program, lir as l, SourceFile, Type};

const SOURCE: &str = r#"
async function work(x: i32): Promise<i32> { return x; }
function check(x: i32): i32 { if (x === 2) { throw new Error("two"); } return x; }
function made(xs: i32[]): Promise<i32>[] { return xs.map(work); }
function thrown(xs: i32[]): Promise<i32>[] {
  return xs.map((x: i32): Promise<i32> => work(check(x)));
}
export async function main(): Promise<void> {
  const xs: i32[] = [1, 2];
  await Promise.all(made(xs));
  try { await Promise.all(thrown(xs)); } catch (e) { print("caught"); }
}
"#;

fn lowered() -> l::Module {
    let hir = check_program(&[SourceFile::new("map-result-count.ts", SOURCE)])
        .expect("the control checks");
    let module = lower_module(&hir).expect("the control lowers");
    verify_module(&module).expect("the control verifies");
    module
}

fn function<'a>(module: &'a mut l::Module, name: &str) -> &'a mut l::Function {
    module
        .functions
        .iter_mut()
        .find(|function| function.source_name == name)
        .expect("the function exists")
}

fn counted_array(function: &l::Function, value: l::ValueId) -> bool {
    matches!(
        &function.values[value.0 as usize].ty,
        l::ValueType::Data(Type::Array(element)) if matches!(**element, Type::AsyncHandle(_))
    )
}

fn assert_reports(module: &l::Module, site: &str) {
    let errors = verify_module(module).expect_err("the violating form fails");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("the result array of a counted `map` keeps a count at")
            && error.message.contains(site)),
        "{errors:?}"
    );
}

/// A binding that acquires the result array again leaves one count at
/// the return.
#[test]
fn a_second_acquire_of_the_result_array_is_reported() {
    let mut module = lowered();
    let made = function(&mut module, "made");
    let exit = made
        .blocks
        .iter()
        .position(|block| block.source_name.as_deref() == Some("array-callback.exit"))
        .expect("the map loop has an exit block");
    let result = made.blocks[exit]
        .parameters
        .iter()
        .copied()
        .find(|value| counted_array(made, *value))
        .expect("the exit block receives the result array");
    let pos = made.pos.clone();
    made.blocks[exit].instructions.insert(
        0,
        l::Instruction {
            result: None,
            kind: l::InstructionKind::AsyncHandleArrayRetain,
            count_action: None,
            operands: vec![l::Operand::Value(result)],
            invalidates: Vec::new(),
            traps: vec![l::Trap {
                kind: l::TrapKind::DevOnlyLifetime(0),
                pos: pos.clone(),
            }],
            pos,
        },
    );
    assert_reports(&module, "the return of block");
}

/// A raise that leaves the loop with no release of the result array
/// leaves one count at the exit by the exception.
#[test]
fn a_result_array_with_no_holder_at_a_raise_is_reported() {
    let mut module = lowered();
    let thrown = function(&mut module, "thrown");
    let mut removed = 0;
    for block in &mut thrown.blocks {
        if block.source_name.as_deref() != Some("release.landing") {
            continue;
        }
        let before = block.instructions.len();
        let values = &thrown.values;
        block.instructions.retain(|instruction| {
            !(instruction.kind == l::InstructionKind::AsyncHandleArrayRelease
                && matches!(instruction.operands.first(), Some(l::Operand::Value(value))
                    if matches!(&values[value.0 as usize].ty,
                        l::ValueType::Data(Type::Array(element))
                            if matches!(**element, Type::AsyncHandle(_)))))
        });
        removed += before - block.instructions.len();
    }
    assert_eq!(removed, 1, "the control releases the result array once");
    assert_reports(&module, "the raise of block");
}
