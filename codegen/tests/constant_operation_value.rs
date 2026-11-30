//! The value function of the checker gives the value that the interpreter
//! gives (compiler.md §370 rule 3, acceptance item 5).
//!
//! The cases are derived. For each numeric type, the operators are the
//! operators of §367 rule 6 that the checker accepts on two parameters of
//! the type. The operands are the limits of the type, zero, one, -1 (the
//! maximum for an unsigned type), and shift counts at and above the
//! width. The interpreter runs each operation on two parameters, so the
//! checker cannot fold it. An integer division or remainder by zero stops
//! the program, so the interpreter does not run it, and the function must
//! give no value for it.
//!
//! Cost: one process; 130 checks of a one-line function derive the
//! operators, and 10 programs of the interpreter, one for each type, run
//! 8,188 cases. Of these, 144 are a division or a remainder by zero.
//! Warm debug test execution 1.05 s on arm64.

use subscript_codegen::interpreter::interpret;
use subscript_codegen::lir::lower_module;
use subscript_compiler::hir::{BinOp, UnOp};
use subscript_compiler::{
    check_program, constant_operation_value, ConstantOperation, ConstantValue, SourceFile, Type,
};

/// The binary operators of §367 rule 6.
const BINARY: [(&str, BinOp); 11] = [
    ("+", BinOp::Add),
    ("-", BinOp::Sub),
    ("*", BinOp::Mul),
    ("/", BinOp::Div),
    ("%", BinOp::Rem),
    ("|", BinOp::BitOr),
    ("&", BinOp::BitAnd),
    ("^", BinOp::BitXor),
    ("<<", BinOp::Shl),
    (">>", BinOp::Shr),
    (">>>", BinOp::UShr),
];

/// The unary operators of §367 rule 6.
const UNARY: [(&str, UnOp); 2] = [("-", UnOp::Neg), ("~", UnOp::BitNot)];

/// The numeric types with arithmetic: the sized integers, `f32`, and `f64`.
const TYPES: [(&str, Type); 10] = [
    ("i8", Type::I8),
    ("u8", Type::U8),
    ("i16", Type::I16),
    ("u16", Type::U16),
    ("i32", Type::I32),
    ("u32", Type::U32),
    ("i64", Type::I64),
    ("u64", Type::U64),
    ("f32", Type::F32),
    ("f64", Type::F64),
];

/// True if the checker accepts `body` as the result of a function of two
/// parameters `a` and `b` of the type `name`.
fn operator_is_in_the_type(name: &str, body: &str) -> bool {
    let source = format!(
        "function f(a: {name}, b: {name}): {name} {{ return {body}; }}\n\
         export function main(): void {{ print(`${{f(1, 1)}}`); }}"
    );
    check_program(&[SourceFile::entry("main.ts", source)]).is_ok()
}

/// The operands of an integer type of `bits` bits: the limits, zero, one,
/// -1, small values, and the shift counts at and above the width.
fn integer_operands(ty: &Type) -> Vec<i128> {
    let (lo, hi) = ty.int_bounds().expect("an integer type");
    let bits = i128::from(ty.bit_width().expect("an integer type"));
    let mut operands: Vec<i128> = [lo, -1, 0, 1, 2, 3, bits - 1, bits, bits + 1, hi]
        .into_iter()
        .filter(|value| *value >= lo && *value <= hi)
        .collect();
    operands.sort_unstable();
    operands.dedup();
    operands
}

/// The operands of a float type: the limits, zero with both signs, one,
/// -1, a fraction, and the smallest normal value. A value of `f32` is
/// exact in `f32`.
fn float_operands(single: bool) -> Vec<f64> {
    if single {
        [
            f32::MIN,
            -1.0,
            -0.0,
            0.0,
            0.1,
            1.0,
            3.0,
            f32::MIN_POSITIVE,
            f32::MAX,
        ]
        .into_iter()
        .map(f64::from)
        .collect()
    } else {
        vec![
            f64::MIN,
            -1.0,
            -0.0,
            0.0,
            0.1,
            1.0,
            3.0,
            f64::MIN_POSITIVE,
            f64::MAX,
        ]
    }
}

/// The literal of an operand in a place of its type.
fn spelling(value: ConstantValue) -> String {
    match value {
        ConstantValue::Integer(value) => value.to_string(),
        ConstantValue::Float(value) if value == 0.0 && value.is_sign_negative() => "-0".into(),
        ConstantValue::Float(value) => format!("{value:?}"),
        other => panic!("{other:?}"),
    }
}

/// One case: the text of the operation and the value of the function.
struct Case {
    text: String,
    call: String,
    expected: Option<ConstantValue>,
}

/// The cases of the type `name` and the program that prints each result
/// of a case with a value. A zero float result prints `1 / r` too, so the
/// sign of the zero is compared.
fn cases(name: &str, ty: &Type) -> (Vec<Case>, String) {
    let float = matches!(ty, Type::F32 | Type::F64);
    let operands: Vec<ConstantValue> = if float {
        float_operands(*ty == Type::F32)
            .into_iter()
            .map(ConstantValue::Float)
            .collect()
    } else {
        integer_operands(ty)
            .into_iter()
            .map(ConstantValue::Integer)
            .collect()
    };
    let mut functions = String::new();
    let mut cases = Vec::new();
    for (index, (spelled, op)) in BINARY.iter().enumerate() {
        if !operator_is_in_the_type(name, &format!("a {spelled} b")) {
            continue;
        }
        functions.push_str(&format!(
            "function b{index}(a: {name}, b: {name}): {name} {{ return a {spelled} b; }}\n"
        ));
        for left in &operands {
            for right in &operands {
                let (l, r) = (spelling(*left), spelling(*right));
                cases.push(Case {
                    text: format!("{name}: {l} {spelled} {r}"),
                    call: format!("b{index}({l}, {r})"),
                    expected: constant_operation_value(
                        ty,
                        ConstantOperation::Binary(*op, *left, *right),
                    ),
                });
            }
        }
    }
    for (index, (spelled, op)) in UNARY.iter().enumerate() {
        if !operator_is_in_the_type(name, &format!("{spelled}a")) {
            continue;
        }
        functions.push_str(&format!(
            "function u{index}(a: {name}): {name} {{ return {spelled}a; }}\n"
        ));
        for operand in &operands {
            let o = spelling(*operand);
            cases.push(Case {
                text: format!("{name}: {spelled}{o}"),
                call: format!("u{index}({o})"),
                expected: constant_operation_value(ty, ConstantOperation::Unary(*op, *operand)),
            });
        }
    }
    let mut main = String::new();
    for case in &cases {
        let Some(expected) = case.expected else {
            continue;
        };
        let zero = matches!(expected, ConstantValue::Float(value) if value == 0.0);
        if zero {
            main.push_str(&format!(
                "  {{ const r = {}; print(`${{r}} ${{1 / r}}`); }}\n",
                case.call
            ));
        } else {
            main.push_str(&format!("  print(`${{{}}}`);\n", case.call));
        }
    }
    let program = format!("{functions}export function main(): void {{\n{main}}}\n");
    (cases, program)
}

/// The value that the interpreter printed, read in the type `ty`.
fn printed_value(text: &str, ty: &Type) -> ConstantValue {
    let first = text.split(' ').next().expect("a value");
    match ty {
        Type::F32 => ConstantValue::Float(f64::from(first.parse::<f32>().expect("an f32"))),
        Type::F64 => ConstantValue::Float(first.parse::<f64>().expect("an f64")),
        _ => ConstantValue::Integer(first.parse::<i128>().expect("an integer")),
    }
}

/// True if two values are the same value: NaN is equal to NaN, and the
/// sign of a zero counts.
fn same(left: ConstantValue, right: ConstantValue) -> bool {
    match (left, right) {
        (ConstantValue::Float(a), ConstantValue::Float(b)) => {
            (a.is_nan() && b.is_nan()) || (a == b && a.is_sign_negative() == b.is_sign_negative())
        }
        (a, b) => a == b,
    }
}

#[test]
fn the_value_function_gives_the_value_of_the_interpreter() {
    let started = std::time::Instant::now();
    let mut total = 0;
    let mut traps = 0;
    let mut mismatches = Vec::new();
    for (name, ty) in &TYPES {
        let (cases, program) = cases(name, ty);
        assert!(!cases.is_empty(), "{name}: no operator");
        let module = check_program(&[SourceFile::entry("main.ts", program)])
            .unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        let lir = lower_module(&module).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let output = interpret(&lir).unwrap_or_else(|error| panic!("{name}: {error}"));
        let output = String::from_utf8(output).expect("UTF-8 output");
        let mut lines = output.lines();
        for case in &cases {
            total += 1;
            let Some(expected) = case.expected else {
                // Only an integer division or remainder by zero has no value.
                let trap = !matches!(ty, Type::F32 | Type::F64)
                    && (case.call.starts_with("b3(") || case.call.starts_with("b4("))
                    && case.call.ends_with(", 0)");
                if trap {
                    traps += 1;
                } else {
                    mismatches.push(format!("{}: no value", case.text));
                }
                continue;
            };
            let line = lines.next().expect("one line for each case with a value");
            let found = printed_value(line, ty);
            // A zero prints without its sign, so `1 / r` gives the sign.
            let equal = match (expected, found, line.split(' ').nth(1)) {
                (ConstantValue::Float(value), ConstantValue::Float(zero), Some(sign)) => {
                    let infinity = if value.is_sign_negative() {
                        "-Infinity"
                    } else {
                        "Infinity"
                    };
                    zero == 0.0 && sign == infinity
                }
                _ => same(found, expected),
            };
            if !equal {
                mismatches.push(format!(
                    "{}: function {expected:?}, interpreter {line}",
                    case.text
                ));
            }
        }
        assert_eq!(lines.next(), None, "{name}: more output than cases");
    }
    eprintln!(
        "{total} cases, {traps} with no value, {:?}",
        started.elapsed()
    );
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
    // Control: a case with a value and a trap case were both in the set.
    assert!(traps > 0 && total > traps);
}
