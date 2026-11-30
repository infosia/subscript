//! Emitter hardening, end to end through the libclang frontend
//! (`specs/blocks/compiler.md` §13.2). Raw C builtins map to the sized
//! numerics on the LP64 target; any base spelling that is neither a mapped
//! scalar/builtin nor a registered named type, or a record layout the
//! language cannot reproduce, makes `generate()` return an `Err` naming the
//! offending construct — never a literal in the mirror, never a panic.

use subscript_bindgen::generate;

#[test]
fn raw_c_builtins_map_to_sized_numerics() {
    // A header whose fields are the width-stable raw C builtins (no stdint
    // typedefs). `long`/`unsigned long` are intentionally excluded (LP64 vs
    // LLP64), so a 64-bit int is spelled `long long` here.
    let header = "typedef struct SubRaw { int a; unsigned int b; long long c; \
                  unsigned long long d; float e; double f; } SubRaw;";
    let mirror = generate(header).expect("raw builtins map cleanly");
    for expect in [
        "a: i32;", "b: u32;", "c: i64;", "d: u64;", "e: f32;", "f: f64;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
}

#[test]
fn bare_long_is_target_dependent_and_fails_loud() {
    // `long` is 64-bit on LP64 but 32-bit on LLP64 (Windows): dropped from
    // the builtin map so it cannot mirror a target-dependent width.
    let header = "typedef struct SubHasLong { long n; } SubHasLong;";
    let err = generate(header).expect_err("bare long must fail loud");
    assert!(
        err.to_string().contains("long"),
        "message names long: {err}"
    );
}

#[test]
fn double_pointer_field_fails_loud() {
    let header = "typedef struct T { int x; } T; \
                  typedef struct U { const T **pp; } U;";
    let err = generate(header).expect_err("a double pointer must fail loud");
    assert!(
        err.to_string().contains('T'),
        "message names the type: {err}"
    );
    assert!(
        err.to_string().contains("unmapped"),
        "clean unmapped-type error: {err}"
    );
}

#[test]
fn anonymous_inline_struct_field_fails_loud() {
    let header = "typedef struct V { struct { int x; } inner; } V;";
    let err = generate(header).expect_err("an anonymous struct must fail loud");
    assert!(
        err.to_string().contains("unnamed") || err.to_string().contains("anonymous"),
        "message names the anonymous type: {err}"
    );
}

#[test]
fn narrow_c_scalars_map_but_plain_char_fails_without_an_explicit_target() {
    let header = "#include <stdint.h>\ntypedef struct W { int8_t a; uint8_t b; signed char c; \
                  unsigned char d; int16_t e; uint16_t f; short g; \
                  unsigned short h; char target_char; _Float16 half; } W;";
    let err = generate(header).expect_err("plain char must not follow the host target");
    assert_eq!(
        err.to_string(),
        "bindgen: plain `char` has target-dependent signedness; bindgen does not infer it from the host, so use an explicit `signed char` or `unsigned char` spelling"
    );

    let header = "#include <stdint.h>\ntypedef struct W { int8_t a; uint8_t b; signed char c; \
                  unsigned char d; int16_t e; uint16_t f; short g; \
                  unsigned short h; _Float16 half; } W;";
    let mirror = generate(header).expect("unambiguous narrow scalars map");
    for expected in [
        "a: i8;",
        "b: u8;",
        "c: i8;",
        "d: u8;",
        "e: i16;",
        "f: u16;",
        "g: i16;",
        "h: u16;",
        "half: f16;",
    ] {
        assert!(
            mirror.contains(expected),
            "missing `{expected}` in:\n{mirror}"
        );
    }
}

#[test]
fn typedefed_binary16_float_maps_to_f16() {
    let header = "typedef _Float16 SubHalf; typedef struct W { SubHalf half; } W;";
    let mirror = generate(header).expect("typedefed binary16 maps");
    assert!(mirror.contains("type SubHalf = f16;"), "{mirror}");
    assert!(mirror.contains("half: SubHalf;"), "{mirror}");
}

#[test]
fn bitfield_record_fails_loud() {
    let header = "#include <stdint.h>\ntypedef struct W { uint8_t a : 3; uint8_t b : 5; } W;";
    let err = generate(header).expect_err("bitfields cannot be mirrored");
    assert_eq!(
        err.to_string(),
        "bindgen: record `W` contains bitfield member `a`; the language cannot reproduce bitfield layout"
    );
}

#[test]
fn union_record_fails_loud() {
    let header = "#include <stdint.h>\ntypedef union U { uint8_t a; uint16_t b; } U;";
    let err = generate(header).expect_err("unions cannot be mirrored");
    assert_eq!(
        err.to_string(),
        "bindgen: record `U` is a union; the language cannot reproduce union layout"
    );
}

#[test]
fn packed_record_fails_loud() {
    let header = "#include <stdint.h>\ntypedef struct __attribute__((packed)) P { uint8_t a; _Float16 h; } P;";
    let err = generate(header).expect_err("packed records cannot be mirrored");
    assert_eq!(
        err.to_string(),
        "bindgen: record `P` uses packed layout; the language cannot reproduce its field offsets"
    );
}

#[test]
fn over_aligned_record_fails_loud() {
    let header =
        "#include <stdint.h>\ntypedef struct __attribute__((aligned(16))) A { uint8_t a; } A;";
    let err = generate(header).expect_err("over-aligned records cannot be mirrored");
    assert_eq!(
        err.to_string(),
        "bindgen: record `A` is explicitly aligned to 16 bytes; the language cannot reproduce that alignment"
    );
}

/// compiler.md §364 rule 9: a member of an unsigned alias is
/// `declare const NAME: Alias & V;`, with the unsigned value of the alias
/// width.
#[test]
fn unsigned_alias_members_have_the_alias_type_and_the_unsigned_value() {
    let header = "#include <stdint.h>\n\
                  typedef uint64_t F; static const F F_ALL = ~(uint64_t)0;\n\
                  typedef uint32_t H; static const H H_ALL = ~(uint32_t)0;\n\
                  typedef uint16_t S; static const S S_ALL = (S)-1;\n\
                  typedef uint8_t B; static const B B_ALL = 255; static const B B_ONE = 1;\n";
    let mirror = generate(header).expect("unsigned alias members bind");
    for expect in [
        "type F = u64;\ndeclare const F_ALL: F & 18446744073709551615;",
        "type H = u32;\ndeclare const H_ALL: H & 4294967295;",
        "type S = u16;\ndeclare const S_ALL: S & 65535;",
        "type B = u8;\ndeclare const B_ALL: B & 255;\ndeclare const B_ONE: B & 1;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
}

/// compiler.md §364 rule 9: a member of a signed alias is
/// `declare const NAME: Alias & V;`, with the signed value of the alias
/// width. `bind` does not fail.
#[test]
fn signed_alias_members_have_the_alias_type_and_the_signed_value() {
    let header = "#include <stdint.h>\n\
                  typedef int8_t E; static const E E_MIN = -128;\n\
                  typedef int16_t W; static const W W_NEG = -300;\n\
                  typedef int32_t G; static const G G_NEG = -1; static const G G_ONE = 1;\n\
                  typedef int64_t P; static const P P_MIN = -9223372036854775807LL - 1;\n";
    let mirror = generate(header).expect("signed alias members bind");
    for expect in [
        "type E = i8;\ndeclare const E_MIN: E & -128;",
        "type W = i16;\ndeclare const W_NEG: W & -300;",
        "type G = i32;\ndeclare const G_NEG: G & -1;\ndeclare const G_ONE: G & 1;",
        "type P = i64;\ndeclare const P_MIN: P & -9223372036854775808;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
}

/// compiler.md §364 rule 10: each file-scope constant of a plain sized
/// integer type is `declare const NAME: T & V;`, in source order, as one
/// block after the aliases. `T` is the type of the C type in a function
/// signature, so `int` is `i32` and `size_t` is `u64`.
#[test]
fn plain_integer_constants_have_their_sized_type_in_source_order() {
    let header = "#include <stdint.h>\n#include <stddef.h>\n\
                  typedef uint32_t Flags; static const Flags FLAGS_A = 1;\n\
                  static const uint8_t K_U8 = 200;\n\
                  static const int8_t K_I8 = -5;\n\
                  static const uint16_t K_U16 = 65535;\n\
                  static const int16_t K_I16 = -300;\n\
                  static const uint32_t K_U32 = 64;\n\
                  const int32_t K_I32 = -7;\n\
                  static const uint64_t K_U64 = ~(uint64_t)0;\n\
                  static const int64_t K_I64 = -9223372036854775807LL - 1;\n\
                  static const int K_INT = 8;\n\
                  static const size_t K_SIZE = 3;\n";
    let mirror = generate(header).expect("plain constants bind");
    let expect = "type Flags = u32;\n\
                  declare const FLAGS_A: Flags & 1;\n\
                  \n\
                  declare const K_U8: u8 & 200;\n\
                  declare const K_I8: i8 & -5;\n\
                  declare const K_U16: u16 & 65535;\n\
                  declare const K_I16: i16 & -300;\n\
                  declare const K_U32: u32 & 64;\n\
                  declare const K_I32: i32 & -7;\n\
                  declare const K_U64: u64 & 18446744073709551615;\n\
                  declare const K_I64: i64 & -9223372036854775808;\n\
                  declare const K_INT: i32 & 8;\n\
                  declare const K_SIZE: u64 & 3;\n";
    assert!(
        mirror.ends_with(expect),
        "missing the constant blocks in:\n{mirror}"
    );
}

/// compiler.md §364 rule 11 and §368 rules 7 and 10: a constant whose C
/// type has no sized integer type, `float`, or `double` is not in the
/// mirror, and `bind` does not fail. A control constant of the same
/// header is in the mirror, and so are the `float` and the `double`
/// constants.
#[test]
fn a_constant_with_no_sized_integer_type_is_not_in_the_mirror() {
    let header = "#include <stdint.h>\n#include <stdbool.h>\n\
                  static const float K_FLOAT = 1.5f;\n\
                  static const double K_DOUBLE = 2;\n\
                  static const long double K_LDOUBLE = 2.5L;\n\
                  static const bool K_BOOL = true;\n\
                  static const char *K_TEXT = \"x\";\n\
                  static const char K_CHAR = 'a';\n\
                  typedef float Ratio; static const Ratio K_RATIO = 1;\n\
                  static const uint32_t K_CONTROL = 9;\n";
    let mirror = generate(header).expect("a constant with no sized integer type binds");
    for expect in [
        "declare const K_CONTROL: u32 & 9;",
        "declare const K_FLOAT: f32 & 1.5;",
        "declare const K_DOUBLE: f64 & 2;",
        "declare const K_RATIO: Ratio & 1;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
    for name in ["K_LDOUBLE", "K_BOOL", "K_TEXT", "K_CHAR"] {
        assert!(!mirror.contains(name), "`{name}` is in:\n{mirror}");
    }
}

/// compiler.md §365 rule 3a (amends §364 rules 10 and 11): a plain
/// constant of `long` or `unsigned long` has the sized type of the width
/// of `long` on the host of the test. `long long` has 64 bits on each
/// target. A `long` is 64 bits on `arm64-apple-macos`, `x86_64-linux-gnu`,
/// and `aarch64-linux-gnu`, and 32 bits on `x86_64-windows-msvc`.
#[test]
fn a_plain_long_constant_has_the_type_of_its_width() {
    let header = "#include <stdint.h>\n\
                  static const long K_LONG = -3;\n\
                  static const unsigned long K_ULONG = 4;\n\
                  static const long long K_LLONG = -5;\n\
                  static const unsigned long long K_ULLONG = 6;\n\
                  static const uint32_t K_CONTROL = 9;\n";
    let mirror = generate(header).expect("long constants bind");
    let (long, ulong) = match std::mem::size_of::<std::ffi::c_long>() {
        8 => ("i64", "u64"),
        4 => ("i32", "u32"),
        size => panic!("a C long of {size} bytes"),
    };
    for expect in [
        format!("declare const K_LONG: {long} & -3;"),
        format!("declare const K_ULONG: {ulong} & 4;"),
        "declare const K_LLONG: i64 & -5;".to_string(),
        "declare const K_ULLONG: u64 & 6;".to_string(),
        "declare const K_CONTROL: u32 & 9;".to_string(),
    ] {
        assert!(mirror.contains(&expect), "missing `{expect}` in:\n{mirror}");
    }
}

/// compiler.md §365 rule 5a: a plain constant and a constant of an alias
/// type whose name is a reserved word of TypeScript are not in the mirror.
/// A control constant of each block is in the mirror.
#[test]
fn a_constant_with_a_reserved_name_is_not_in_the_mirror() {
    let header = "#include <stdint.h>\n\
                  typedef uint32_t Flags;\n\
                  static const Flags FLAGS_A = 1;\n\
                  static const Flags yield = 2;\n\
                  static const int32_t let = 3;\n\
                  static const int32_t K_CONTROL = 4;\n";
    let mirror = generate(header).expect("reserved constant names bind");
    for expect in [
        "declare const FLAGS_A: Flags & 1;",
        "declare const K_CONTROL: i32 & 4;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
    for name in ["yield", "let"] {
        assert!(
            !mirror.contains(&format!("declare const {name}:")),
            "`{name}` is in:\n{mirror}"
        );
    }
}

/// compiler.md §364 rule 10: a variable with no `const` qualifier is not a
/// constant and is not in the mirror. The `const` variables of the same
/// header are the control: a flag member, a `const` with no `static`, and
/// a `const` that a typedef carries.
#[test]
fn a_variable_with_no_const_qualifier_is_not_in_the_mirror() {
    let header = "#include <stdint.h>\n\
                  typedef uint32_t Flags; static const Flags FLAGS_A = 1;\n\
                  int mutable_global = 9;\n\
                  static int static_mutable = 10;\n\
                  static Flags mutable_flag = 2;\n\
                  const int32_t K_I32 = -7;\n\
                  typedef const uint32_t Fixed; static Fixed K_FIXED = 4;\n";
    let mirror = generate(header).expect("a header with mutable variables binds");
    for expect in [
        "declare const FLAGS_A: Flags & 1;",
        "declare const K_I32: i32 & -7;",
        "declare const K_FIXED: Fixed & 4;",
    ] {
        assert!(mirror.contains(expect), "missing `{expect}` in:\n{mirror}");
    }
    for name in ["mutable_global", "static_mutable", "mutable_flag"] {
        assert!(!mirror.contains(name), "`{name}` is in:\n{mirror}");
    }
}
