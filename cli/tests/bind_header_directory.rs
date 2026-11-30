//! compiler.md §265 rules 1–4: source paths preserve quoted includes and mirror bytes.
//! compiler.md §369 acceptance item 6: the mirror of a header that includes
//! another header passes `check`.
//! Cost: four CLI processes and six libclang parses; one in-process
//! `check_program` run; no C compiler or tsc.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn bind(directory: &Path, header: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_subscript"))
        .current_dir(directory)
        .arg("bind")
        .arg(header)
        .output()
        .expect("run bind")
}

#[test]
fn header_directory_preserves_includes_and_mirror_bytes() {
    let directory = TestDir(
        std::env::temp_dir().join(format!("subscript-header-directory-{}", std::process::id())),
    );
    let headers = directory.0.join("headers");
    let caller = directory.0.join("caller");
    std::fs::create_dir_all(&headers).unwrap();
    std::fs::create_dir_all(&caller).unwrap();
    std::fs::write(
        headers.join("types.h"),
        "typedef int SiblingInt;\nvoid sibling_only(void);\n",
    )
    .unwrap();
    std::fs::write(
        headers.join("api.h"),
        "#include \"types.h\"\n/* @subscript-external SiblingInt */\nSiblingInt api(SiblingInt value);\n",
    ).unwrap();
    let baseline = bind(&headers, Path::new("api.h"));
    let error = String::from_utf8_lossy(&baseline.stderr);
    assert!(baseline.status.success(), "{error}");
    let mirror = String::from_utf8_lossy(&baseline.stdout);
    assert!(mirror.contains("api"), "{mirror}");
    assert!(!mirror.contains("type SiblingInt"), "{mirror}");
    assert!(!mirror.contains("sibling_only"), "{mirror}");
    for header in [PathBuf::from("../headers/api.h"), headers.join("api.h")] {
        let result = bind(&caller, &header);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, baseline.stdout);
    }
    std::fs::write(headers.join("missing.h"), "#include \"absent-s265.h\"\n").unwrap();
    let missing = bind(&caller, &headers.join("missing.h"));
    assert_eq!(missing.status.code(), Some(1));
    let error = String::from_utf8_lossy(&missing.stderr);
    assert!(
        error.contains("libclang:") && error.contains("'absent-s265.h' file not found"),
        "{error}"
    );
    assert!(missing.stdout.is_empty());
}

/// compiler.md §369 acceptance item 6: each constant of a typedef of an
/// included header has the scalar of its canonical C type, and a program
/// that reads each constant in a place of its type passes `check`. The
/// bind and the check run in this process.
#[test]
fn constants_of_included_typedefs_pass_check() {
    let directory =
        TestDir(std::env::temp_dir().join(format!("subscript-s369-check-{}", std::process::id())));
    std::fs::create_dir_all(&directory.0).unwrap();
    std::fs::write(
        directory.0.join("types.h"),
        "typedef float GLfloat;\ntypedef unsigned int GLuint;\ntypedef GLuint GLbitfield;\n\
         typedef double Real;\ntypedef int GLint;\ntypedef unsigned short GLushort;\n\
         typedef signed char GLbyte;\ntypedef unsigned long GLsizeiptr;\n",
    )
    .unwrap();
    let header = format!(
        "#include \"{}\"\n#include <stdint.h>\n\
         static const GLfloat K = 0.5f;\nstatic const GLuint MASK = 0xFFFFFFFFu;\n\
         static const GLbitfield BIT = 0x4000;\nstatic const Real R = 0.25;\n\
         static const GLint NEG = -7;\n#define MK ((GLuint)3)\n#define MF ((GLfloat)2.5f)\n\
         static const GLushort US = 9;\nstatic const GLbyte SB = -3;\n\
         static const GLsizeiptr SZ = 16;\ntypedef uint32_t LocalFlags;\n\
         static const LocalFlags LF = 2;\ntypedef GLuint MyFlags;\nstatic const MyFlags MYF = 1;\n\
         static const uint8_t SMALL = 5;\n",
        directory.0.join("types.h").display()
    );
    let mirror = subscript_bindgen::generate_for_header(&header, "lib.h")
        .unwrap_or_else(|error| panic!("{}", error.0));
    for name in ["K", "MASK", "BIT", "R", "MK", "MF"] {
        assert!(
            mirror.contains(&format!("declare const {name}: ")),
            "`{name}` is not in:\n{mirror}"
        );
    }
    let program = "export function main(): void {\n\
                   const k: f32 = K; const mask: u32 = MASK; const bit: u32 = BIT;\n\
                   const r: f64 = R; const neg: i32 = NEG; const mk: u32 = MK; const mf: f32 = MF;\n\
                   const us: u16 = US; const sb: i8 = SB; const sz: u64 = SZ;\n\
                   const lf: LocalFlags = LF; const myf: MyFlags = MYF; const small: u8 = SMALL;\n\
                   print(`${k} ${mask} ${bit} ${r} ${neg} ${mk} ${mf} ${us} ${sb} ${sz}`);\n\
                   print(`${lf} ${myf} ${small}`);\n}\n";
    subscript_compiler::check_program(&[
        subscript_compiler::SourceFile::ambient("lib.generated.d.ts", &mirror),
        subscript_compiler::SourceFile::entry("main.ts", program),
    ])
    .unwrap_or_else(|errors| panic!("{errors:?}\n{mirror}"));
}
