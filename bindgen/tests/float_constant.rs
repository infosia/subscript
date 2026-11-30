//! `bind` emits a `float` or a `double` constant and a floating macro
//! (`specs/blocks/compiler.md` §368 rules 7–10). Each header has a control
//! constant: a `static const` of a plain sized integer type that is in the
//! mirror in each case (§364 rule 10).

use subscript_bindgen::generate;

/// The mirror of `header`. `bind` exits 0 for each header of this file.
fn mirror(header: &str) -> String {
    generate(header).expect("the header binds")
}

/// The text `V` of the line `declare const NAME: T & V;`, with the type
/// `T`.
fn constant<'m>(mirror: &'m str, name: &str) -> Option<(&'m str, &'m str)> {
    let prefix = format!("declare const {name}: ");
    let line = mirror.lines().find_map(|line| line.strip_prefix(&prefix))?;
    let (ty, value) = line.strip_suffix(';')?.split_once(" & ")?;
    Some((ty, value))
}

/// compiler.md §368 rule 7: a file-scope constant of `float`, of `double`,
/// and of an alias of `float` is in the block of the plain constants or of
/// its alias, in source order.
#[test]
fn a_float_and_a_double_constant_are_in_the_mirror() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         typedef float Real;\n\
         static const float SCALE = 0.5f;\n\
         static const double TOLERANCE = 0.001;\n\
         static const Real QUARTER = 0.25f;\n\
         static const uint32_t AFTER = 2;\n",
    );
    let expect = "declare const CONTROL: u32 & 1;\n\
                  declare const SCALE: f32 & 0.5;\n\
                  declare const TOLERANCE: f64 & 0.001;\n\
                  declare const AFTER: u32 & 2;\n";
    assert!(m.ends_with(expect), "{m}");
    assert!(
        m.contains("type Real = f32;\ndeclare const QUARTER: Real & 0.25;"),
        "{m}"
    );
}

/// compiler.md §368 rule 8: an object-like macro whose replacement is a
/// floating constant expression is in the macro block. clang gives the
/// type: a literal with the suffix `f` is `float`, and an expression of
/// two macros has the type of the expression.
#[test]
fn a_floating_macro_is_in_the_mirror() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         #define HALF 0.5f\n\
         #define PI 3.14159265358979323846\n\
         #define TWO_PI (PI * 2)\n\
         #define RATIO (HALF * 3)\n\
         #define WIDE ((double)HALF / 4)\n\
         #define GOOD 7\n",
    );
    for (name, ty, value) in [
        ("CONTROL", "u32", "1"),
        ("HALF", "f32", "0.5"),
        ("PI", "f64", "3.141592653589793"),
        ("TWO_PI", "f64", "6.283185307179586"),
        ("RATIO", "f32", "1.5"),
        ("WIDE", "f64", "0.125"),
        ("GOOD", "i32", "7"),
    ] {
        assert_eq!(constant(&m, name), Some((ty, value)), "{name} in:\n{m}");
    }
}

/// compiler.md §368 rule 9: `V` is the shortest decimal text that reads
/// back to the same value of the type, with no exponent. Each text reads
/// back to the bits of the C value.
#[test]
fn the_value_is_the_shortest_text_that_reads_back_to_the_c_value() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         static const float F_TENTH = 0.1f;\n\
         static const double D_TENTH = 0.1;\n\
         static const double D_ONE = 1.0;\n\
         static const double D_SMALL = 1e-7;\n\
         static const double D_LARGE = 1e21;\n\
         static const double D_NEG = -2.5;\n\
         static const float F_THIRD = 1.0f / 3.0f;\n\
         static const double D_THIRD = 1.0 / 3.0;\n\
         static const double D_NEG_ZERO = -0.0;\n",
    );
    assert_eq!(constant(&m, "CONTROL"), Some(("u32", "1")), "{m}");
    for (name, text, bits) in [
        ("F_TENTH", "0.1", u64::from(0.1_f32.to_bits())),
        (
            "F_THIRD",
            "0.33333334",
            u64::from((1.0_f32 / 3.0).to_bits()),
        ),
    ] {
        assert_eq!(constant(&m, name), Some(("f32", text)), "{name} in:\n{m}");
        let read: f32 = text.parse().expect("an f32 text");
        assert_eq!(u64::from(read.to_bits()), bits, "{name}");
    }
    for (name, text, value) in [
        ("D_TENTH", "0.1", 0.1_f64),
        ("D_ONE", "1", 1.0),
        ("D_SMALL", "0.0000001", 1e-7),
        ("D_LARGE", "1000000000000000000000", 1e21),
        ("D_NEG", "-2.5", -2.5),
        ("D_THIRD", "0.3333333333333333", 1.0 / 3.0),
        ("D_NEG_ZERO", "-0", -0.0),
    ] {
        assert_eq!(constant(&m, name), Some(("f64", text)), "{name} in:\n{m}");
        let read: f64 = text.parse().expect("an f64 text");
        assert_eq!(read.to_bits(), value.to_bits(), "{name}");
    }
    let exponents: Vec<&str> = m
        .lines()
        .filter(|line| line.starts_with("declare const "))
        .filter(|line| {
            line.split_once(" & ")
                .is_some_and(|(_, v)| v.contains(['e', 'E']))
        })
        .collect();
    assert!(exponents.is_empty(), "{exponents:?}");
}

/// compiler.md §368 rule 10: a value that is not finite and a constant of
/// `long double` are not in the mirror, and `bind` exits 0. The control is
/// a finite constant of each kind. `INFINITY` and `NAN` of `<math.h>` are
/// `__builtin_inff()` and `__builtin_nanf("")` on each target of
/// libclang, and `bind` has no `<math.h>` of its own.
#[test]
fn a_value_that_is_not_finite_and_a_long_double_are_not_in_the_mirror() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         static const double D_FINITE = 2.0;\n\
         static const double D_INF = 1.0 / 0.0;\n\
         static const float F_BIG = 1e39;\n\
         static const long double L_HALF = 0.5L;\n\
         #define M_FINITE 3.0f\n\
         #define X_INF (1.0 / 0.0)\n\
         #define X_INFINITY __builtin_inff()\n\
         #define X_NAN __builtin_nanf(\"\")\n\
         #define X_LONG 1.5L\n",
    );
    assert_eq!(constant(&m, "CONTROL"), Some(("u32", "1")), "{m}");
    assert_eq!(constant(&m, "D_FINITE"), Some(("f64", "2")), "{m}");
    assert_eq!(constant(&m, "M_FINITE"), Some(("f32", "3")), "{m}");
    for name in [
        "D_INF",
        "F_BIG",
        "L_HALF",
        "X_INF",
        "X_INFINITY",
        "X_NAN",
        "X_LONG",
    ] {
        assert!(!m.contains(name), "`{name}` is in:\n{m}");
    }
}
