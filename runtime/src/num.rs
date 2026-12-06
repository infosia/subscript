//! Deterministic `Number` and parsing operations (Q25/Q26).
//!
//! These functions implement the accepted ECMA surface once in Rust;
//! the dev-JIT and ship-C tiers both reach them through opaque
//! `subscript_rt_num_*` symbols. Parsing never coerces non-strings. Numeric
//! formatting uses `ryu-js` or exact integer arithmetic, so it does not
//! inherit a host libc's formatting or rounding.

use num_bigint::BigUint;
use num_traits::ToPrimitive;

const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// ECMA `Number.isNaN`.
#[must_use]
pub fn is_nan(value: f64) -> bool {
    value.is_nan()
}

/// ECMA `Number.isFinite`.
#[must_use]
pub fn is_finite(value: f64) -> bool {
    value.is_finite()
}

/// ECMA `Number.isInteger`.
#[must_use]
pub fn is_integer(value: f64) -> bool {
    value.is_finite() && value.trunc() == value
}

/// ECMA `Number.isSafeInteger`.
#[must_use]
pub fn is_safe_integer(value: f64) -> bool {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    is_integer(value) && value.abs() <= MAX_SAFE_INTEGER
}

fn trim_start_ecma(value: &str) -> &str {
    value.trim_start_matches(crate::strops::is_ecma_whitespace)
}

fn digit_value(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'Z' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

/// ECMA `parseInt` with an already-validated explicit radix.
///
/// Leading ECMA whitespace and an optional sign are consumed, followed
/// by the longest valid digit prefix. Radix 16 accepts the standard
/// optional `0x` prefix. No consumed digit yields `NaN`.
#[must_use]
pub fn parse_int(value: &str, radix: u32) -> f64 {
    let trimmed = trim_start_ecma(value);
    let (negative, mut rest) = match trimmed.as_bytes().first() {
        Some(b'+') => (false, &trimmed[1..]),
        Some(b'-') => (true, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if radix == 16 && (rest.starts_with("0x") || rest.starts_with("0X")) {
        rest = &rest[2..];
    }

    let mut integer = BigUint::from(0u8);
    let mut consumed = false;
    for byte in rest.bytes() {
        let Some(digit) = digit_value(byte).filter(|digit| *digit < radix) else {
            break;
        };
        integer *= radix;
        integer += digit;
        consumed = true;
    }
    if !consumed {
        return f64::NAN;
    }
    let magnitude = integer.to_f64().unwrap_or(f64::INFINITY);
    if negative {
        -magnitude
    } else {
        magnitude
    }
}

fn decimal_prefix_len(value: &str) -> usize {
    let bytes = value.as_bytes();
    let mut at = usize::from(matches!(bytes.first(), Some(b'+') | Some(b'-')));
    if value[at..].starts_with("Infinity") {
        return at + "Infinity".len();
    }

    let before = at;
    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
        at += 1;
    }
    let mut digits = at - before;
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        let fraction = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        digits += at - fraction;
    }
    if digits == 0 {
        return 0;
    }

    if matches!(bytes.get(at), Some(b'e') | Some(b'E')) {
        let exponent_start = at;
        at += 1;
        if matches!(bytes.get(at), Some(b'+') | Some(b'-')) {
            at += 1;
        }
        let exponent_digits = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at == exponent_digits {
            at = exponent_start;
        }
    }
    at
}

/// ECMA `parseFloat`: leading whitespace, longest decimal prefix,
/// `Infinity`, and `NaN` when no prefix parses.
#[must_use]
pub fn parse_float(value: &str) -> f64 {
    let trimmed = trim_start_ecma(value);
    let len = decimal_prefix_len(trimmed);
    if len == 0 {
        return f64::NAN;
    }
    let prefix = &trimmed[..len];
    match prefix {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => prefix.parse::<f64>().unwrap_or(f64::NAN),
    }
}

/// ECMA `Number::toFixed` for a validated `digits` count (0–100).
///
/// Values with magnitude at least `1e21` use Q14 `Number::toString`,
/// as do non-finite values. Negative zero has no sign; a negative
/// nonzero value retains its sign even when it rounds to zero.
#[must_use]
pub fn to_fixed(value: f64, digits: u32) -> String {
    let digits = u8::try_from(digits).unwrap_or(100);
    ryu_js::Buffer::new()
        .format_to_fixed(value, digits)
        .to_owned()
}

fn next_after_up(value: f64) -> f64 {
    if value.is_nan() || value == f64::INFINITY {
        value
    } else if value == 0.0 {
        f64::from_bits(1)
    } else if value.is_sign_positive() {
        f64::from_bits(value.to_bits() + 1)
    } else {
        f64::from_bits(value.to_bits() - 1)
    }
}

fn finite_to_string_radix(mut value: f64, radix: u32) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let negative = value.is_sign_negative();
    if negative {
        value = -value;
    }

    // Adapted from Boa's V8-derived implementation:
    // <https://github.com/boa-dev/boa>,
    // core/engine/src/builtins/number/mod.rs (`to_js_string_radix`).
    // The error interval determines when the generated prefix uniquely
    // identifies the input double.
    let mut integer = value.floor();
    let mut fraction = value - integer;
    let mut delta = 0.5 * (next_after_up(value) - value);
    delta = f64::from_bits(1).max(delta);
    let mut fraction_digits = Vec::new();
    let mut carry_integer = false;

    if fraction >= delta {
        loop {
            fraction *= f64::from(radix);
            delta *= f64::from(radix);
            let digit = fraction as u32;
            fraction_digits.push(digit as u8);
            fraction -= f64::from(digit);

            if fraction + delta > 1.0
                && (fraction > 0.5 || ((fraction - 0.5).abs() < f64::EPSILON && digit & 1 != 0))
            {
                while let Some(previous) = fraction_digits.pop() {
                    if u32::from(previous) + 1 < radix {
                        fraction_digits.push(previous + 1);
                        break;
                    }
                }
                if fraction_digits.is_empty() {
                    carry_integer = true;
                }
                break;
            }
            if fraction < delta {
                break;
            }
        }
    }

    if carry_integer {
        integer += 1.0;
    }
    let radix_f64 = f64::from(radix);
    let mut reverse_integer_digits = Vec::new();
    while finite_parts(integer / radix_f64).1 > 0 {
        integer /= radix_f64;
        reverse_integer_digits.push(0);
    }
    loop {
        let remainder = integer % radix_f64;
        reverse_integer_digits.push(remainder as u8);
        integer = (integer - remainder) / radix_f64;
        if integer <= 0.0 {
            break;
        }
    }
    let mut result = String::with_capacity(reverse_integer_digits.len());
    result.extend(
        reverse_integer_digits
            .into_iter()
            .rev()
            .map(|digit| char::from(DIGITS[usize::from(digit)])),
    );
    if !fraction_digits.is_empty() {
        result.push('.');
        result.extend(
            fraction_digits
                .into_iter()
                .map(|digit| char::from(DIGITS[usize::from(digit)])),
        );
    }
    if negative {
        result.insert(0, '-');
    }
    result
}

/// ECMA `Number::toString(radix)` for a validated radix on an `f32`.
///
/// Radix 10 delegates to Q14's `f32` formatter exactly. Other radixes
/// operate on the exact widened `f32` value.
#[must_use]
pub fn to_string_radix_f32(value: f32, radix: u32) -> String {
    if radix == 10 {
        return crate::fmt::fmt_f32(value);
    }
    to_string_radix_f64(f64::from(value), radix)
}

/// ECMA `Number::toString(radix)` for a validated radix on an `f64`.
///
/// Radix 10 delegates to Q14 exactly. Non-finite values use the Q14
/// spellings; negative zero becomes `0`, as it does in decimal (`compiler.md` §95.2).
#[must_use]
pub fn to_string_radix_f64(value: f64, radix: u32) -> String {
    if radix == 10 {
        return crate::fmt::fmt_f64(value);
    }
    if !value.is_finite() {
        return crate::fmt::fmt_f64(value);
    }
    finite_to_string_radix(value, radix)
}

fn decimal_exponent(value: f64) -> i32 {
    let formatted = crate::fmt::fmt_f64(value);
    if let Some((_, exponent)) = formatted.split_once('e') {
        return exponent.parse::<i32>().unwrap_or(0);
    }
    let bytes = formatted.as_bytes();
    let dot = bytes.iter().position(|byte| *byte == b'.');
    let integer_len = dot.unwrap_or(bytes.len());
    if bytes[..integer_len].iter().any(|byte| *byte != b'0') {
        return integer_len as i32 - 1;
    }
    bytes
        .iter()
        .position(|byte| byte.is_ascii_digit() && *byte != b'0')
        .map_or(0, |first| integer_len as i32 - first as i32)
}

fn finite_parts(value: f64) -> (BigUint, i32) {
    let bits = value.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    if raw_exp == 0 {
        (BigUint::from(fraction), -1074)
    } else {
        (BigUint::from((1_u64 << 52) | fraction), raw_exp - 1023 - 52)
    }
}

/// The exact value of `value * 10^scale` as a fraction. The value is
/// finite and positive.
fn scaled_fraction(value: f64, scale: i32) -> (BigUint, BigUint) {
    let (mut numerator, binary_exponent) = finite_parts(value);
    let mut denominator = BigUint::from(1_u8);
    if binary_exponent >= 0 {
        numerator <<= binary_exponent as usize;
    } else {
        denominator <<= binary_exponent.unsigned_abs() as usize;
    }
    let power = BigUint::from(10_u8).pow(scale.unsigned_abs());
    if scale >= 0 {
        numerator *= power;
    } else {
        denominator *= power;
    }
    (numerator, denominator)
}

/// The decimal exponent of the exact value (`compiler.md` §408.1 rule
/// 1): the integer `e` with `10^e <= value < 10^(e+1)`. The value is
/// finite and positive.
///
/// The shortest round-trip text does not give this exponent. The double
/// `1e-7` is below `10^-7`, and its shortest text is `1e-7`.
fn exact_decimal_exponent(value: f64) -> i32 {
    let (mantissa, binary_exponent) = finite_parts(value);
    if mantissa.bits() == 0 {
        // Zero has no exponent, and the loop below does not end for it.
        return 0;
    }
    // `2^top <= value < 2^(top+1)`.
    let top = mantissa.bits() as i32 - 1 + binary_exponent;
    // 1233 / 4096 is below log10(2) by less than 0.00001, so the
    // estimate is the exponent or one from it. The loop makes it exact
    // with integer comparisons: one branch goes down, one goes up.
    let mut exponent = (top * 1233) >> 12;
    loop {
        let (numerator, denominator) = scaled_fraction(value, -exponent);
        if numerator < denominator {
            exponent -= 1;
        } else if numerator >= denominator * 10_u8 {
            exponent += 1;
        } else {
            return exponent;
        }
    }
}

/// The `precision` significant digits of a finite, positive value and
/// its decimal exponent (`compiler.md` §408.1 rules 1, 2, and 4).
///
/// The exponent is that of the exact value, so the quotient has exactly
/// `precision` digits before the rounding. A tie rounds up. If the
/// rounding carries to one more digit, the exponent goes up by one.
fn rounded_significand(value: f64, precision: u32) -> (String, i32) {
    let mut exponent = exact_decimal_exponent(value);
    let (numerator, denominator) = scaled_fraction(value, precision as i32 - 1 - exponent);
    let mut rounded = &numerator / &denominator;
    let remainder = numerator % &denominator;
    if (remainder << 1_usize) >= denominator {
        rounded += 1_u8;
    }
    let mut digits = rounded.to_str_radix(10);
    let precision = precision as usize;
    if digits.len() > precision {
        // The carry: the digits are a 1 and zeros.
        exponent += 1;
        digits.truncate(precision);
    }
    (digits, exponent)
}

fn exponent_suffix(exponent: i32) -> String {
    if exponent >= 0 {
        format!("e+{exponent}")
    } else {
        format!("e{exponent}")
    }
}

fn shortest_exponential(value: f64) -> String {
    if value == 0.0 {
        return "0e+0".to_string();
    }
    let negative = value.is_sign_negative();
    let magnitude = value.abs();
    let formatted = crate::fmt::fmt_f64(magnitude);
    let exponent = decimal_exponent(magnitude);
    let mantissa = formatted
        .split_once('e')
        .map_or(formatted.as_str(), |(mantissa, _)| mantissa);
    let mut digits: String = mantissa.chars().filter(|ch| *ch != '.').collect();
    while digits.starts_with('0') {
        digits.remove(0);
    }
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }

    let mut result = String::new();
    if negative {
        result.push('-');
    }
    result.push(digits.as_bytes()[0] as char);
    if digits.len() > 1 {
        result.push('.');
        result.push_str(&digits[1..]);
    }
    result.push_str(&exponent_suffix(exponent));
    result
}

/// ECMA `Number::toExponential(digits?)`.
///
/// `None` uses the shortest uniquely identifying decimal digits.
/// A supplied, validated digit count is the number of digits after the
/// decimal point.
#[must_use]
pub fn to_exponential(value: f64, digits: Option<u32>) -> String {
    if !value.is_finite() {
        return crate::fmt::fmt_f64(value);
    }
    if digits.is_none() {
        return shortest_exponential(value);
    }
    let precision = digits.unwrap_or(0) + 1;
    let magnitude = value.abs();
    let (significand, exponent) = if magnitude == 0.0 {
        ("0".repeat(precision as usize), 0)
    } else {
        rounded_significand(magnitude, precision)
    };
    let mut result = String::new();
    if value < 0.0 {
        result.push('-');
    }
    result.push(significand.as_bytes()[0] as char);
    if precision > 1 {
        result.push('.');
        result.push_str(&significand[1..]);
    }
    result.push_str(&exponent_suffix(exponent));
    result
}

/// ECMA `Number::toPrecision(digits)` for a validated precision.
#[must_use]
pub fn to_precision(value: f64, precision: u32) -> String {
    if !value.is_finite() {
        return crate::fmt::fmt_f64(value);
    }
    let magnitude = value.abs();
    let (digits, exponent) = if magnitude == 0.0 {
        ("0".repeat(precision as usize), 0)
    } else {
        rounded_significand(magnitude, precision)
    };
    let mut result = String::new();
    if value < 0.0 {
        result.push('-');
    }
    if exponent < -6 || exponent >= precision as i32 {
        result.push(digits.as_bytes()[0] as char);
        if precision > 1 {
            result.push('.');
            result.push_str(&digits[1..]);
        }
        result.push_str(&exponent_suffix(exponent));
    } else if exponent >= 0 {
        let integer_digits = exponent as usize + 1;
        result.push_str(&digits[..integer_digits]);
        if integer_digits < digits.len() {
            result.push('.');
            result.push_str(&digits[integer_digits..]);
        }
    } else {
        result.push_str("0.");
        result.push_str(&"0".repeat((-exponent - 1) as usize));
        result.push_str(&digits);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_predicates_follow_ecma() {
        assert!(is_nan(f64::NAN));
        assert!(!is_nan(f64::INFINITY));
        assert!(is_finite(0.0));
        assert!(!is_finite(f64::INFINITY));
        assert!(is_integer(-0.0));
        assert!(is_integer(1e21));
        assert!(!is_integer(1.5));
        assert!(is_safe_integer(9_007_199_254_740_991.0));
        assert!(!is_safe_integer(9_007_199_254_740_992.0));
    }

    #[test]
    fn parse_int_consumes_the_longest_prefix() {
        assert_eq!(parse_int("  -101tail", 2), -5.0);
        assert_eq!(parse_int("+0x10z", 16), 16.0);
        assert_eq!(parse_int("z!", 36), 35.0);
        assert!(parse_int("2", 2).is_nan());
        assert_eq!(parse_int("\u{FEFF}11", 10), 11.0);
    }

    #[test]
    fn parse_float_consumes_the_longest_prefix() {
        assert_eq!(parse_float("  -1.5e2tail"), -150.0);
        assert_eq!(parse_float("1.5abc"), 1.5);
        assert_eq!(parse_float("1e+"), 1.0);
        assert_eq!(parse_float(".25x"), 0.25);
        assert_eq!(parse_float("+Infinity!"), f64::INFINITY);
        assert!(parse_float("x1").is_nan());
    }

    #[test]
    fn to_fixed_pins_ecma_edges() {
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(-2.5, 0), "-3");
        assert_eq!(to_fixed(-0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.0001, 2), "-0.00");
        assert_eq!(to_fixed(12.34, 4), "12.3400");
        assert_eq!(to_fixed(1e21, 2), "1e+21");
        assert_eq!(to_fixed(f64::NAN, 2), "NaN");
        assert_eq!(to_fixed(f64::INFINITY, 2), "Infinity");
        assert_eq!(to_fixed(f64::NEG_INFINITY, 2), "-Infinity");
    }

    #[test]
    fn to_fixed_zero_digits_matches_default_formatting() {
        for (value, expected) in [
            (1.5, "2"),
            (2.5, "3"),
            (-1.5, "-2"),
            (1234.5, "1235"),
            (0.0, "0"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (f64::NAN, "NaN"),
            (0.5, "1"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(to_fixed(value, 0), expected);
        }
    }

    #[test]
    fn radix_formatting_includes_fractions_and_q14_decimal() {
        assert_eq!(to_string_radix_f64(1234.5678, 36), "ya.kfv9yqdpm");
        assert_eq!(to_string_radix_f64(0.5, 2), "0.1");
        assert_eq!(to_string_radix_f64(-255.0, 16), "-ff");
        assert_eq!(
            to_string_radix_f64(f64::from_bits(0x5a3d_4d43_13f1_0c3d), 36),
            "4batab8o98w00000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            to_string_radix_f64(1234.5678, 10),
            crate::fmt::fmt_f64(1234.5678)
        );
        assert_eq!(to_string_radix_f32(0.1, 10), crate::fmt::fmt_f32(0.1));
        assert_eq!(to_string_radix_f64(f64::NAN, 16), "NaN");
        assert_eq!(to_string_radix_f64(f64::NEG_INFINITY, 2), "-Infinity");
    }

    #[test]
    fn exponential_formatting_has_exact_rounding_and_unpadded_exponents() {
        assert_eq!(to_exponential(123_456.0, None), "1.23456e+5");
        assert_eq!(to_exponential(0.0, Some(2)), "0.00e+0");
        assert_eq!(to_exponential(0.999, Some(0)), "1e+0");
        assert_eq!(to_exponential(-255.0, Some(1)), "-2.6e+2");
        assert_eq!(to_exponential(f64::from_bits(1), Some(1)), "4.9e-324");
        assert_eq!(to_exponential(f64::INFINITY, Some(2)), "Infinity");
    }

    #[test]
    fn precision_formatting_switches_at_the_ecma_boundaries() {
        assert_eq!(to_precision(123.456, 2), "1.2e+2");
        assert_eq!(to_precision(0.000123, 2), "0.00012");
        assert_eq!(to_precision(0.000000123, 2), "1.2e-7");
        assert_eq!(to_precision(0.0, 2), "0.0");
        assert_eq!(to_precision(9.99, 2), "10");
        assert_eq!(to_precision(f64::from_bits(1), 2), "4.9e-324");
        assert_eq!(to_precision(f64::NAN, 2), "NaN");
    }

    #[test]
    fn a_fixed_digit_text_takes_its_exponent_from_the_exact_value() {
        // compiler.md §408: the table.
        assert_eq!(to_exponential(1e-7, Some(20)), "9.99999999999999954748e-8");
        assert_eq!(to_exponential(1e-7, Some(16)), "9.9999999999999995e-8");
        assert_eq!(to_exponential(1e23, Some(15)), "9.999999999999999e+22");
        assert_eq!(to_exponential(1e23, Some(17)), "9.99999999999999916e+22");
        assert_eq!(to_exponential(1e-320, Some(4)), "9.9999e-321");
        assert_eq!(to_precision(1e-7, 21), "9.99999999999999954748e-8");
        assert_eq!(to_precision(1e-6, 21), "9.99999999999999954748e-7");
        assert_eq!(to_precision(1e-7, 17), "9.9999999999999995e-8");
        // compiler.md §408.2 item 2: the controls.
        assert_eq!(to_exponential(1e21, Some(20)), "1.00000000000000000000e+21");
        assert_eq!(to_exponential(1e-7, Some(2)), "1.00e-7");
        assert_eq!(to_precision(1e-7, 2), "1.0e-7");
        assert_eq!(to_precision(123.456, 21), "123.456000000000003070");
        // compiler.md §408.2 item 2: two more values of the class. They
        // are not controls: each one is wrong at the contract pin.
        assert_eq!(to_precision(1e-6, 17), "9.9999999999999995e-7");
        assert_eq!(to_precision(1e23, 16), "9.999999999999999e+22");
        // compiler.md §408.2 item 3: one value of the class at each limit
        // of the range. The texts are exact decimal arithmetic on the
        // exact value of the double.
        assert_eq!(
            to_precision(1e-7, 100),
            "9.999999999999999547481118258862586856139387236908078193664550781250000000000000000000000000000000000e-8"
        );
        assert_eq!(
            to_exponential(1e23, Some(100)),
            "9.9999999999999991611392000000000000000000000000000000000000000000000000000000000000000000000000000000e+22"
        );
        // The smallest subnormal is 4.94065645841246544176568…e-324.
        let least = f64::from_bits(1);
        assert_eq!(to_exponential(least, Some(0)), "5e-324");
        assert_eq!(to_precision(least, 1), "5e-324");
        assert_eq!(
            to_exponential(least, Some(19)),
            "4.9406564584124654418e-324"
        );
        assert_eq!(to_precision(least, 20), "4.9406564584124654418e-324");
    }

    /// The second derivation of the §408.2 item 4 class test: the
    /// significand and the exponent from the full decimal expansion of
    /// the exact value. It decodes the bits itself, it does no division,
    /// and it reads no formatted text of the value.
    fn expanded_significand(value: f64, precision: usize) -> (String, i32) {
        let bits = value.to_bits();
        let raw_exponent = ((bits >> 52) & 0x7ff) as i32;
        let fraction = bits & ((1_u64 << 52) - 1);
        let (mantissa, binary_exponent) = if raw_exponent == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1_u64 << 52), raw_exponent - 1075)
        };
        // m * 2^b is an integer if b >= 0. If b < 0, it is
        // m * 5^(-b) * 10^b, so the digits of m * 5^(-b) are its digits.
        let (expansion, shift) = if binary_exponent >= 0 {
            (BigUint::from(mantissa) << binary_exponent as usize, 0)
        } else {
            let five = BigUint::from(5_u8).pow((-binary_exponent) as u32);
            (BigUint::from(mantissa) * five, binary_exponent)
        };
        let mut digits = expansion.to_str_radix(10).into_bytes();
        let mut exponent = digits.len() as i32 - 1 + shift;
        let round_up = digits.get(precision).is_some_and(|digit| *digit >= b'5');
        digits.resize(precision, b'0');
        if round_up {
            let mut at = precision;
            loop {
                if at == 0 {
                    // Each digit was 9: the text is 1 and zeros.
                    digits[0] = b'1';
                    exponent += 1;
                    break;
                }
                at -= 1;
                if digits[at] == b'9' {
                    digits[at] = b'0';
                } else {
                    digits[at] += 1;
                    break;
                }
            }
        }
        (String::from_utf8(digits).unwrap_or_default(), exponent)
    }

    // compiler.md §408.2 item 4. Cost: 3,159 values and 18,954 pairs.
    // The wall time is 0.7 s in debug and 0.07 s in release, measured
    // on x86_64-unknown-linux-gnu. Each pair needs one exact division,
    // and no pass runs twice.
    #[test]
    fn each_double_next_to_a_power_of_ten_has_the_exact_exponent_and_digits() {
        let mut values = 0_usize;
        let mut pairs = 0_usize;
        let mut failed_values = 0_usize;
        let mut failures = Vec::new();
        for power in -323..=308 {
            let parsed = format!("1e{power}").parse::<f64>().unwrap_or(0.0);
            assert!(parsed > 0.0 && parsed.is_finite(), "1e{power} is a double");
            for step in -2_i64..=2 {
                let value = f64::from_bits(parsed.to_bits().wrapping_add_signed(step));
                if value == 0.0 {
                    // Two steps below 1e-323. Zero has no exponent.
                    continue;
                }
                assert!(value.is_finite(), "a neighbour of 1e{power} is finite");
                values += 1;
                let before = failures.len();
                for precision in [1_u32, 2, 16, 17, 18, 21] {
                    pairs += 1;
                    let actual = rounded_significand(value, precision);
                    let expected = expanded_significand(value, precision as usize);
                    if actual != expected {
                        failures.push(format!(
                            "1e{power} step {step} precision {precision}: {actual:?}, expected {expected:?}"
                        ));
                    }
                }
                failed_values += usize::from(failures.len() > before);
            }
        }
        assert_eq!((values, pairs), (3159, 18954));
        assert!(
            failures.is_empty(),
            "{failed_values} of {values} values and {} of {pairs} pairs differ; the first are:\n{}",
            failures.len(),
            failures[..failures.len().min(12)].join("\n")
        );
    }
}
