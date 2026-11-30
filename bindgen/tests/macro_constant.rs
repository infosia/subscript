//! `bind` emits an integer macro (`specs/blocks/compiler.md` §365). Each
//! header has a control constant: a `static const` of a plain sized
//! integer type that is in the mirror in each case (§364 rule 10).

use subscript_bindgen::generate;

/// The mirror of `header`. `bind` exits 0 for each header of this file.
fn mirror(header: &str) -> String {
    generate(header).expect("the header binds")
}

/// compiler.md §365 rule 1: an object-like macro whose replacement is an
/// integer constant expression is `declare const NAME: T & V;`.
#[test]
fn a_decimal_macro_is_in_the_mirror() {
    let m = mirror("#include <stdint.h>\nstatic const uint32_t CONTROL = 1;\n#define LIMIT 16\n");
    assert!(m.contains("declare const CONTROL: u32 & 1;"), "{m}");
    assert!(m.contains("declare const LIMIT: i32 & 16;"), "{m}");
}

/// compiler.md §365 rule 2: clang gives the type and the value of
/// `(NAME)`. A macro that names other macros, or an enumerator, has their
/// value.
#[test]
fn clang_gives_the_type_and_the_value_of_each_macro() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         typedef enum Mode { MODE_A = 1, MODE_B = 2 } Mode;\n\
         #define K_DEC 16\n\
         #define K_SHIFT (1u << 3)\n\
         #define K_HEX 0x10\n\
         #define K_NEG -1\n\
         #define K_BIG 0xFFFFFFFFFFull\n\
         #define K_A 0x1u\n\
         #define K_B 0x4u\n\
         #define K_AB K_A | K_B\n\
         #define K_MODE MODE_B\n\
         #define K_U8 ((uint8_t)200)\n\
         #define K_I64 ((int64_t)-5)\n",
    );
    for expect in [
        "declare const CONTROL: u32 & 1;",
        "declare const K_DEC: i32 & 16;",
        "declare const K_SHIFT: u32 & 8;",
        "declare const K_HEX: i32 & 16;",
        "declare const K_NEG: i32 & -1;",
        "declare const K_BIG: u64 & 1099511627775;",
        "declare const K_AB: u32 & 5;",
        "declare const K_MODE: i32 & 2;",
        "declare const K_U8: u8 & 200;",
        "declare const K_I64: i64 & -5;",
    ] {
        assert!(m.contains(expect), "missing `{expect}` in:\n{m}");
    }
}

/// The sized type of a C `long` (`signed`) or `unsigned long` on the host
/// of the test (compiler.md §365 rule 3a).
fn host_long(signed: bool) -> &'static str {
    match (std::mem::size_of::<std::ffi::c_long>(), signed) {
        (8, true) => "i64",
        (8, false) => "u64",
        (4, true) => "i32",
        (4, false) => "u32",
        (size, _) => panic!("a C long of {size} bytes"),
    }
}

/// compiler.md §365 rule 3a: a macro or a plain constant of `long`,
/// `unsigned long`, `long long`, or `unsigned long long` has the sized
/// type of its width and its sign on the target.
///
/// The C type of each expression, measured with `clang -target <t>
/// -ffreestanding -Xclang -ast-dump` of `__auto_type x = <expression>;`:
///
/// | expression     | arm64-apple-macos    | x86_64-linux-gnu, aarch64-linux-gnu | x86_64-windows-msvc  |
/// |----------------|----------------------|-------------------------------------|----------------------|
/// | `UINT64_MAX`   | `unsigned long long` | `unsigned long`                     | `unsigned long long` |
/// | `UINT64_C(5)`  | `unsigned long long` | `unsigned long`                     | `unsigned long long` |
/// | `INT64_MIN`    | `long long`          | `long`                              | `long long`          |
/// | `4294967296`   | `long`               | `long`                              | `long long`          |
/// | `sizeof(int)`  | `unsigned long`      | `unsigned long`                     | `unsigned long long` |
/// | `1L`           | `long`               | `long`                              | `long`               |
///
/// Each 64-bit type gives `u64` or `i64` on each target. `1L`, a `static
/// const long`, and a `static const unsigned long` have the width of
/// `long` on the host of the test.
#[test]
fn a_long_constant_has_the_type_of_its_width() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         static const long K_LONG = -3;\n\
         static const unsigned long K_ULONG = 4;\n\
         #define W_U64_MAX UINT64_MAX\n\
         #define W_U64_C UINT64_C(5)\n\
         #define W_I64_MIN INT64_MIN\n\
         #define W_DECIMAL 4294967296\n\
         #define W_SIZE sizeof(int)\n\
         #define W_LONG 1L\n",
    );
    let long = host_long(true);
    let ulong = host_long(false);
    for expect in [
        "declare const CONTROL: u32 & 1;".to_string(),
        format!("declare const K_LONG: {long} & -3;"),
        format!("declare const K_ULONG: {ulong} & 4;"),
        "declare const W_U64_MAX: u64 & 18446744073709551615;".to_string(),
        "declare const W_U64_C: u64 & 5;".to_string(),
        "declare const W_I64_MIN: i64 & -9223372036854775808;".to_string(),
        "declare const W_DECIMAL: i64 & 4294967296;".to_string(),
        "declare const W_SIZE: u64 & 4;".to_string(),
        format!("declare const W_LONG: {long} & 1;"),
    ] {
        assert!(m.contains(&expect), "missing `{expect}` in:\n{m}");
    }
}

/// compiler.md §365 rule 3a: the constant rule does not change a function
/// signature. A `long` parameter still fails loud.
#[test]
fn a_long_parameter_still_has_no_sized_type() {
    let err =
        subscript_bindgen::generate("static const long K_LONG = 1;\nvoid takeLong(long n);\n")
            .expect_err("a long parameter fails loud");
    assert!(err.to_string().contains("long"), "{err}");
}

/// compiler.md §369 rules 2 and 3: [`subscript_bindgen::Constant::canonical_scalar`]
/// carries the scalar of the width and the sign that clang gives on the
/// host. Plain `char` gives `None`.
#[test]
fn a_constant_records_the_scalar_of_its_canonical_type() {
    let parsed = subscript_bindgen::parse(
        "static const long A = 1;\nstatic const unsigned long long B = 2;\nstatic const int C = 3;\n\
         static const char D = 'd';\n",
    )
    .expect("the header parses");
    let scalar = |name: &str| {
        parsed
            .constants
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.canonical_scalar)
    };
    let long_scalar = if std::mem::size_of::<std::ffi::c_long>() == 8 {
        "i64"
    } else {
        "i32"
    };
    assert_eq!(scalar("A"), Some(Some(long_scalar)));
    assert_eq!(scalar("B"), Some(Some("u64")));
    assert_eq!(scalar("C"), Some(Some("i32")));
    assert_eq!(scalar("D"), Some(None));
}

/// compiler.md §365 rule 5a: a macro whose name is a reserved word of
/// TypeScript is not in the mirror. A bool shim is the common case. The
/// control macro of the same header is in the mirror.
#[test]
fn a_reserved_macro_name_is_not_in_the_mirror() {
    let m = mirror(
        "#include <stdint.h>\n\
         #ifndef __cplusplus\n\
         #define true 1\n\
         #define false 0\n\
         #endif\n\
         #define null 0\n\
         #define let 3\n\
         #define SHIM_CONTROL 2\n",
    );
    assert!(m.contains("declare const SHIM_CONTROL: i32 & 2;"), "{m}");
    for name in ["true", "false", "null", "let"] {
        assert!(
            !m.contains(&format!("declare const {name}:")),
            "`{name}` is in:\n{m}"
        );
    }
}

/// compiler.md §365 rule 3: a macro whose C type is a scalar alias of the
/// mirror has that alias as `T`, as a function signature gives it.
#[test]
fn a_macro_of_an_alias_type_has_the_alias() {
    let m = mirror(
        "#include <stdint.h>\n\
         typedef uint32_t Flags; static const Flags FLAGS_A = 1;\n\
         #define FLAGS_ALL ((Flags)0xFFFFFFFFu)\n\
         #define FLAGS_AB (FLAGS_A | (Flags)2)\n",
    );
    // clang gives `|` of two `Flags` operands the type `Flags`.
    for expect in [
        "declare const FLAGS_A: Flags & 1;",
        "declare const FLAGS_ALL: Flags & 4294967295;",
        "declare const FLAGS_AB: Flags & 3;",
    ] {
        assert!(m.contains(expect), "missing `{expect}` in:\n{m}");
    }
}

/// compiler.md §365 rule 4 and §368 rule 10: each other macro is not in
/// the mirror, and `bind` exits 0. A rejected macro before and after a good macro does not
/// change the good macro. A `long` macro is in the mirror by rule 3a, so
/// it is not here.
#[test]
fn each_other_macro_is_not_in_the_mirror() {
    let m = mirror(
        "#ifndef SUB_GUARD_H\n\
         #define SUB_GUARD_H\n\
         #include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         #define X_OPEN (\n\
         #define X_FUNC(a) ((a) + 1)\n\
         #define X_EMPTY\n\
         #define X_GONE 3\n\
         #undef X_GONE\n\
         #define X_TEXT \"text\"\n\
         #define X_LDOUBLE 1.5L\n\
         #define X_INF (1.0 / 0.0)\n\
         #define X_ATTR __attribute__((visibility(\"default\")))\n\
         #define X_TYPE int\n\
         #define X_CHAR ((char)1)\n\
         #define X_BOOL ((_Bool)1)\n\
         #define X_BRACE {\n\
         #define GOOD 7\n\
         #define X_AFTER (\n\
         #define X_AFTER_TEXT \"after\"\n\
         #endif\n",
    );
    assert!(m.contains("declare const CONTROL: u32 & 1;"), "{m}");
    assert!(m.contains("declare const GOOD: i32 & 7;"), "{m}");
    assert!(!m.contains("X_"), "{m}");
    assert!(!m.contains("SUB_GUARD_H"), "{m}");
}

/// compiler.md §365 rule 5: a macro with the name of another declaration of
/// the mirror is not emitted, and the other declaration stays.
#[test]
fn a_macro_with_the_name_of_a_declaration_is_not_emitted() {
    let m = mirror(
        "#include <stdint.h>\n\
         static const uint32_t CONTROL = 1;\n\
         int32_t subValue(int32_t x);\n\
         #define subValue 3\n\
         #define CONTROL 2\n\
         #define OTHER 4\n",
    );
    assert!(m.contains("declare function subValue(x: i32): i32;"), "{m}");
    assert!(m.contains("declare const CONTROL: u32 & 1;"), "{m}");
    assert!(!m.contains("subValue:"), "{m}");
    assert!(!m.contains("CONTROL: i32"), "{m}");
    assert!(m.contains("declare const OTHER: i32 & 4;"), "{m}");
}

/// compiler.md §365 rule 6: the macros are one block, in source order,
/// after the plain constants. A macro that the header defines again has
/// its last value at the place of its last definition.
#[test]
fn the_macros_are_one_block_in_source_order_after_the_constants() {
    let m = mirror(
        "#include <stdint.h>\n\
         #define M_THIRD 3\n\
         #define M_AGAIN 1\n\
         static const uint32_t CONTROL = 1;\n\
         #define M_FIRST 1\n\
         #undef M_AGAIN\n\
         #define M_AGAIN 9\n\
         #define M_SECOND 2u\n\
         static const int32_t CONTROL_2 = -2;\n",
    );
    let expect = "declare const CONTROL: u32 & 1;\n\
                  declare const CONTROL_2: i32 & -2;\n\
                  \n\
                  declare const M_THIRD: i32 & 3;\n\
                  declare const M_FIRST: i32 & 1;\n\
                  declare const M_AGAIN: i32 & 9;\n\
                  declare const M_SECOND: u32 & 2;\n";
    assert!(m.ends_with(expect), "{m}");
}

/// compiler.md §365 rule 7: a header with an include guard and no other
/// macro gives the mirror of the contract pin. The text is the output of
/// `bind` at the pin.
#[test]
fn a_header_with_an_include_guard_only_keeps_its_mirror() {
    let header = "#ifndef GUARD_ONLY_H\n#define GUARD_ONLY_H\n#include <stdint.h>\n\
                  int32_t guardValue(int32_t x);\n#endif\n";
    let m = subscript_bindgen::generate_for_header(header, "guard.h").expect("the header binds");
    assert_eq!(m, GUARD_ONLY_AT_PIN);
}

/// The output of `bind` at the contract pin for the header of
/// [`a_header_with_an_include_guard_only_keeps_its_mirror`].
const GUARD_ONLY_AT_PIN: &str = r#"// GENERATED FILE — DO NOT EDIT.
//
// Ambient boundary mirror produced by this project's `bindgen` from
// `guard.h`. Hand edits are overwritten; the byte-identical
// regeneration test (specs/blocks/compiler.md §12.2) fails on drift. Fix
// the generator, never this file (CLAUDE.md core principle 6).
//
// Boundary typing follows the Q13 rules (specs/blocks/collisions.md §2):
// opaque handles are branded interfaces; struct pointers and
// value-class-with-null are `X | null`; (pointer,count) descriptors are
// `T[]`; length-carrying string views are `string`; callback userdata
// slots are `object | null`. These declarations are global ambient (no
// import/export), like the language prelude.

// @subscript-c-header include="guard.h"

declare function guardValue(x: i32): i32;
"#;
