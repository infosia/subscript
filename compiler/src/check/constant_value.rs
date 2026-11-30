//! The value of an operation of a numeric type on constant values
//! (compiler.md §370 rule 3). The checker reads it for a numeric literal
//! `const` whose initializer is an operation (§370 rule 1).
//!
//! The function gives the value that the three tiers give: an integer
//! operation wraps to its type, a division goes to zero, and a shift count
//! has the mask of the type. A float operation of `f32` is an operation in
//! `f32` arithmetic, and one of `f64` in `f64` arithmetic.

use crate::hir::{BinOp, UnOp};
use crate::types::Type;

/// A constant value of a numeric type.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ConstantValue {
    /// A value of an integer type, in the range of the type.
    Integer(i128),
    /// A value of `f32` or `f64`. A value of `f32` is exact in `f32`.
    Float(f64),
}

/// An operation of a numeric type on constant values.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ConstantOperation {
    /// A binary operation on two values of the type.
    Binary(BinOp, ConstantValue, ConstantValue),
    /// A unary operation on one value of the type.
    Unary(UnOp, ConstantValue),
}

/// The value of `operation` in the numeric type `ty` (compiler.md §370
/// rule 3). `ty` is a sized integer type, `f32`, or `f64`.
///
/// The result is `None` for an integer division or remainder by zero,
/// where each tier stops the program with a trap. It is also `None` for an
/// operator that the type does not have (a bitwise operator, a shift, or
/// `~` of a float type), for an operand that is not a value of the type,
/// and for each other type. A float result that is not finite is a value.
#[must_use]
pub fn constant_operation_value(ty: &Type, operation: ConstantOperation) -> Option<ConstantValue> {
    match ty {
        Type::F32 => float_operation(operation, true),
        Type::F64 => float_operation(operation, false),
        _ => integer_operation(ty, operation),
    }
}

/// The bit width of `ty` and true for a signed type.
fn integer_shape(ty: &Type) -> Option<(u32, bool)> {
    Some(match ty {
        Type::I8 => (8, true),
        Type::U8 => (8, false),
        Type::I16 => (16, true),
        Type::U16 => (16, false),
        Type::I32 => (32, true),
        Type::U32 => (32, false),
        Type::I64 => (64, true),
        Type::U64 => (64, false),
        _ => return None,
    })
}

/// The low `bits` bits of `value`.
fn mask(value: u64, bits: u32) -> u64 {
    if bits >= 64 {
        value
    } else {
        value & ((1_u64 << bits) - 1)
    }
}

/// The low `bits` bits of `value` read as a signed value.
fn sign_extend(value: u64, bits: u32) -> i64 {
    let shift = 64 - bits;
    ((value << shift) as i64) >> shift
}

/// The bit pattern of an integer value of the type.
fn integer_bits(value: ConstantValue, ty: &Type) -> Option<u64> {
    let ConstantValue::Integer(value) = value else {
        return None;
    };
    let (lo, hi) = ty.int_bounds()?;
    (value >= lo && value <= hi).then_some(value as u64)
}

/// The value of the bit pattern `value` in a type of `bits` bits.
fn integer_value(value: u64, bits: u32, signed: bool) -> ConstantValue {
    let value = mask(value, bits);
    ConstantValue::Integer(if signed {
        i128::from(sign_extend(value, bits))
    } else {
        i128::from(value)
    })
}

fn integer_operation(ty: &Type, operation: ConstantOperation) -> Option<ConstantValue> {
    let (bits, signed) = integer_shape(ty)?;
    let value = match operation {
        ConstantOperation::Unary(op, operand) => {
            let a = integer_bits(operand, ty)?;
            match op {
                UnOp::Neg => a.wrapping_neg(),
                UnOp::BitNot => !a,
                UnOp::Not => return None,
            }
        }
        ConstantOperation::Binary(op, left, right) => {
            let a = integer_bits(left, ty)?;
            let b = integer_bits(right, ty)?;
            let shift = (b & u64::from(bits - 1)) as u32;
            match op {
                BinOp::Add => a.wrapping_add(b),
                BinOp::Sub => a.wrapping_sub(b),
                BinOp::Mul => a.wrapping_mul(b),
                BinOp::Div | BinOp::Rem if mask(b, bits) == 0 => return None,
                BinOp::Div if signed => {
                    sign_extend(a, bits).wrapping_div(sign_extend(b, bits)) as u64
                }
                BinOp::Div => mask(a, bits) / mask(b, bits),
                BinOp::Rem if signed => {
                    sign_extend(a, bits).wrapping_rem(sign_extend(b, bits)) as u64
                }
                BinOp::Rem => mask(a, bits) % mask(b, bits),
                BinOp::BitAnd => a & b,
                BinOp::BitOr => a | b,
                BinOp::BitXor => a ^ b,
                BinOp::Shl => a.wrapping_shl(shift),
                BinOp::Shr if signed => (sign_extend(a, bits) >> shift) as u64,
                BinOp::Shr | BinOp::UShr => mask(a, bits) >> shift,
                _ => return None,
            }
        }
    };
    Some(integer_value(value, bits, signed))
}

/// The float of `value`, which is a value of `f32` if `single` is true.
fn float_operand(value: ConstantValue, single: bool) -> Option<f64> {
    let ConstantValue::Float(value) = value else {
        return None;
    };
    (!single || value.is_nan() || f64::from(value as f32) == value).then_some(value)
}

fn float_operation(operation: ConstantOperation, single: bool) -> Option<ConstantValue> {
    let value = match operation {
        ConstantOperation::Unary(UnOp::Neg, operand) => -float_operand(operand, single)?,
        ConstantOperation::Unary(_, _) => return None,
        ConstantOperation::Binary(op, left, right) => {
            let a = float_operand(left, single)?;
            let b = float_operand(right, single)?;
            if single {
                let (a, b) = (a as f32, b as f32);
                f64::from(match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    BinOp::Rem => a % b,
                    _ => return None,
                })
            } else {
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    BinOp::Rem => a % b,
                    _ => return None,
                }
            }
        }
    };
    Some(ConstantValue::Float(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(ty: Type, op: BinOp, a: i128, b: i128) -> Option<i128> {
        match constant_operation_value(
            &ty,
            ConstantOperation::Binary(op, ConstantValue::Integer(a), ConstantValue::Integer(b)),
        ) {
            Some(ConstantValue::Integer(value)) => Some(value),
            Some(other) => panic!("{other:?}"),
            None => None,
        }
    }

    #[test]
    fn an_integer_operation_wraps_to_its_type() {
        assert_eq!(int(Type::I32, BinOp::Add, 2147483647, 1), Some(-2147483648));
        assert_eq!(int(Type::U8, BinOp::Mul, 200, 2), Some(144));
        assert_eq!(int(Type::I32, BinOp::Shl, 1, 40), Some(256));
        assert_eq!(int(Type::U8, BinOp::Shl, 1, 9), Some(2));
        assert_eq!(
            int(Type::I32, BinOp::Div, -2147483648, -1),
            Some(-2147483648)
        );
        assert_eq!(int(Type::I32, BinOp::Div, -7, 2), Some(-3));
        assert_eq!(int(Type::I32, BinOp::Rem, -7, 3), Some(-1));
        assert_eq!(int(Type::I8, BinOp::Shr, -128, 1), Some(-64));
        assert_eq!(int(Type::I8, BinOp::UShr, -128, 1), Some(64));
        assert_eq!(int(Type::U64, BinOp::Sub, 0, 1), Some(i128::from(u64::MAX)));
    }

    #[test]
    fn a_division_by_zero_and_an_operand_out_of_range_have_no_value() {
        assert_eq!(int(Type::I32, BinOp::Div, 7, 0), None);
        assert_eq!(int(Type::U16, BinOp::Rem, 7, 0), None);
        // Control: the same operation with a divisor that is not zero.
        assert_eq!(int(Type::U16, BinOp::Rem, 7, 4), Some(3));
        assert_eq!(int(Type::U8, BinOp::Add, 256, 0), None);
        assert_eq!(int(Type::I32, BinOp::Lt, 1, 2), None);
    }

    #[test]
    fn a_float_operation_has_the_arithmetic_of_its_type() {
        let scale = f64::from(0.1_f32);
        let single = constant_operation_value(
            &Type::F32,
            ConstantOperation::Binary(
                BinOp::Mul,
                ConstantValue::Float(scale),
                ConstantValue::Float(3.0),
            ),
        );
        assert_eq!(single, Some(ConstantValue::Float(f64::from(0.1_f32 * 3.0))));
        let double = constant_operation_value(
            &Type::F64,
            ConstantOperation::Binary(
                BinOp::Mul,
                ConstantValue::Float(scale),
                ConstantValue::Float(3.0),
            ),
        );
        assert_eq!(double, Some(ConstantValue::Float(scale * 3.0)));
        assert_eq!(
            constant_operation_value(
                &Type::F64,
                ConstantOperation::Binary(
                    BinOp::BitOr,
                    ConstantValue::Float(1.0),
                    ConstantValue::Float(2.0)
                ),
            ),
            None
        );
        assert_eq!(
            constant_operation_value(
                &Type::F64,
                ConstantOperation::Unary(UnOp::BitNot, ConstantValue::Float(1.0)),
            ),
            None
        );
        assert_eq!(
            constant_operation_value(
                &Type::I16,
                ConstantOperation::Unary(UnOp::BitNot, ConstantValue::Integer(0)),
            ),
            Some(ConstantValue::Integer(-1))
        );
    }
}
