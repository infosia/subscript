//! compiler.md §369: a `bind` constant whose C type is a typedef of an
//! included header has the scalar of its canonical C type.
//!
//! Cost: each test writes one small `types.h` to a temporary directory and
//! parses one `lib.h` in memory with libclang. `lib.h` includes `types.h`.
//! Each test does one main parse, and one more parse if `lib.h` has
//! macros. No test starts a child process.

use std::fs;
use std::path::PathBuf;

use subscript_bindgen::generate_for_header;

const TYPES_H: &str = "
#ifndef TYPES_H
#define TYPES_H
typedef float GLfloat;
typedef unsigned int GLuint;
typedef GLuint GLbitfield;
typedef double Real;
typedef int GLint;
typedef unsigned short GLushort;
typedef signed char GLbyte;
typedef unsigned long GLsizeiptr;
typedef char GLchar;
typedef _Bool GLboolean;
typedef enum GLmode { GL_MODE_A, GL_MODE_B } GLmode;
typedef long double GLlongdouble;
#endif
";

/// A directory that holds `types.h` for the duration of the test.
struct Directory(PathBuf);

impl Directory {
    fn new(test: &str) -> Self {
        let directory = Directory(
            std::env::temp_dir().join(format!("subscript-s369-{test}-{}", std::process::id())),
        );
        fs::create_dir_all(&directory.0).expect("create directory");
        fs::write(directory.0.join("types.h"), TYPES_H).expect("write types.h");
        directory
    }

    /// `lib.h`: an include of `types.h`, then `body`.
    fn lib_h(&self, body: &str) -> String {
        format!("#include \"{}\"\n{body}", self.0.join("types.h").display())
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The body of `lib.h` for rule 1 and rule 2 (acceptance item 2).
const LIB_BODY: &str = "#include <stdint.h>
static const GLfloat K = 0.5f;
static const GLuint MASK = 0xFFFFFFFFu;
static const GLbitfield BIT = 0x4000;
static const Real R = 0.25;
static const GLint NEG = -7;
#define MK ((GLuint)3)
#define MF ((GLfloat)2.5f)
static const GLushort US = 9;
static const GLbyte SB = -3;
static const GLsizeiptr SZ = 16;
typedef uint32_t LocalFlags;
static const LocalFlags LF = 2;
typedef GLuint MyFlags;
static const MyFlags MYF = 1;
static const uint8_t SMALL = 5;
";

/// §369 rules 1, 2, and 4: each constant and each macro of an included
/// typedef has the scalar of its canonical C type. The controls of
/// §369 problem 5 keep their types.
#[test]
fn a_constant_of_an_included_typedef_has_its_canonical_scalar() {
    let directory = Directory::new("scalar");
    let mirror = generate_for_header(&directory.lib_h(LIB_BODY), "lib.h")
        .unwrap_or_else(|error| panic!("{}", error.0));
    let size = if std::mem::size_of::<std::ffi::c_ulong>() == 8 {
        "u64"
    } else {
        "u32"
    };
    for expect in [
        "declare const K: f32 & 0.5;".to_string(),
        "declare const MASK: u32 & 4294967295;".to_string(),
        "declare const BIT: u32 & 16384;".to_string(),
        "declare const R: f64 & 0.25;".to_string(),
        "declare const NEG: i32 & -7;".to_string(),
        "declare const MK: u32 & 3;".to_string(),
        "declare const MF: f32 & 2.5;".to_string(),
        "declare const US: u16 & 9;".to_string(),
        "declare const SB: i8 & -3;".to_string(),
        format!("declare const SZ: {size} & 16;"),
        "type LocalFlags = u32;".to_string(),
        "declare const LF: LocalFlags & 2;".to_string(),
        "type MyFlags = u32;".to_string(),
        "declare const MYF: MyFlags & 1;".to_string(),
        "declare const SMALL: u8 & 5;".to_string(),
    ] {
        assert!(mirror.contains(&expect), "missing `{expect}` in:\n{mirror}");
    }
}

/// §369 rule 2: a canonical C type of plain `char`, `_Bool`, an enum type,
/// or `long double` gives no scalar. The constant is not in the mirror, and
/// `bind` gives no error. The `GLuint` constant of the same header is the
/// control.
#[test]
fn a_canonical_type_with_no_scalar_gives_no_constant() {
    let directory = Directory::new("none");
    let mirror = generate_for_header(
        &directory.lib_h(
            "static const GLchar CH = 'a';\n\
             static const GLboolean BO = 1;\n\
             static const GLmode MO = GL_MODE_B;\n\
             static const GLlongdouble LD = 1.5L;\n\
             #define MCH ((GLchar)'b')\n\
             static const GLuint CONTROL = 4;\n",
        ),
        "lib.h",
    )
    .unwrap_or_else(|error| panic!("{}", error.0));
    assert!(
        mirror.contains("declare const CONTROL: u32 & 4;"),
        "{mirror}"
    );
    for name in ["CH", "BO", "MO", "LD", "MCH"] {
        assert!(
            !mirror.contains(&format!("declare const {name}:")),
            "`{name}` is in:\n{mirror}"
        );
    }
}

/// §369 rule 6: a constant whose type name is a `@subscript-external` type
/// has the scalar of its canonical C type. The signature keeps the name.
#[test]
fn a_constant_of_an_external_type_has_its_canonical_scalar() {
    let directory = Directory::new("external");
    let mirror = generate_for_header(
        &directory.lib_h(
            "/* @subscript-external GLuint */\n\
             void takeUint(GLuint value);\n\
             static const GLuint EXT = 6;\n",
        ),
        "lib.h",
    )
    .unwrap_or_else(|error| panic!("{}", error.0));
    assert!(mirror.contains("value: GLuint"), "{mirror}");
    assert!(mirror.contains("declare const EXT: u32 & 6;"), "{mirror}");
}

/// §369 rule 7: a type name of an included header in a function signature
/// with no external directive keeps its diagnostic.
#[test]
fn a_signature_with_an_included_typedef_keeps_its_error() {
    let directory = Directory::new("signature");
    let error = generate_for_header(
        &directory.lib_h("void takeFloat(GLfloat value);\nstatic const GLfloat KF = 1.5f;\n"),
        "lib.h",
    )
    .expect_err("an included typedef in a signature fails loud");
    assert!(
        error.0.contains("GLfloat") && error.0.contains("@subscript-external GLfloat"),
        "{}",
        error.0
    );
}
