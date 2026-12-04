//! compiler.md §403 rules 1 to 3.
//! Cost: 51 checker calls; no native build. tsc: TS2339 for each row; each control accepts.
use subscript_compiler::{check_program, SourceFile};
#[test]
fn test_facts_and_store_controls() {
    let rows = [
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v === null) { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v === null) { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v == null) { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v == null) { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v !== null) {} else { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v !== null) {} else { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v != null) {} else { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v != null) {} else { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v !== null) { return; } if (v !== null) { print(`${v.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (v !== null) { return; } v = new A(); if (v !== null) { print(`${v.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nwhile (v !== null) { v = mk(); } if (v !== null) { print(`${v.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nwhile (v !== null) { v = mk(); } v = new A(); if (v !== null) { print(`${v.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (!(v !== null)) { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (!(v !== null)) { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (null === v) { if (v !== null) { print(`${v.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nlet v = mk();\nif (null === v) { v = new A(); if (v !== null) { print(`${v.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a === null) { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a === null) { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a == null) { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a == null) { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a !== null) {} else { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a !== null) {} else { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a != null) {} else { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a != null) {} else { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a !== null) { return; } if (h.a !== null) { print(`${h.a.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (h.a !== null) { return; } h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nwhile (h.a !== null) { h.a = mk(); } if (h.a !== null) { print(`${h.a.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nwhile (h.a !== null) { h.a = mk(); } h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (!(h.a !== null)) { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (!(h.a !== null)) { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (null === h.a) { if (h.a !== null) { print(`${h.a.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\nconst h = new H(); h.a = mk();\nif (null === h.a) { h.a = new A(); if (h.a !== null) { print(`${h.a.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g === null) { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g === null) { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g == null) { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g == null) { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g !== null) {} else { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g !== null) {} else { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g != null) {} else { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g != null) {} else { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g !== null) { return; } if (g !== null) { print(`${g.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (g !== null) { return; } g = new A(); if (g !== null) { print(`${g.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nwhile (g !== null) { g = mk(); } if (g !== null) { print(`${g.x}`); }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nwhile (g !== null) { g = mk(); } g = new A(); if (g !== null) { print(`${g.x}`); }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (!(g !== null)) { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (!(g !== null)) { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
        ("class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (null === g) { if (g !== null) { print(`${g.x}`); } }\n}\n", "class A { x: i32 = 7; } class H { a: A | null = null; } function mk(): A | null { return null; } function fill(h: H): void { h.a = new A(); } let g: A | null = null;\nfunction f(): void {\ng = mk();\nif (null === g) { g = new A(); if (g !== null) { print(`${g.x}`); } }\n}\n"),
    ];
    for (source, control) in rows {
        let errors = check_program(&[SourceFile::new("main.ts", source)]).expect_err(source);
        assert!(
            errors
                .iter()
                .any(|d| d.code.as_str() == "S011" && d.pos.line == 4),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|d| d.message.contains("line 4")),
            "{errors:?}"
        );
        let actual = check_program(&[SourceFile::new("main.ts", control)]);
        assert!(actual.is_ok(), "{control}: {actual:?}");
    }
}

// compiler.md §403 rules 1 and 2: a join retains the fact; a break has its own exit.
#[test]
fn joins_and_break_exit() {
    let errors = check_program(&[SourceFile::new("main.ts", "class A { x: i32 = 7; } function mk(): A | null { return null; }\nfunction f(v: A | null): void {\nif (v === null ||\n v === null) {\n if (v !== null) { print(`${v.x}`); }\n}\n}\n")]).expect_err("null join");
    assert!(
        errors
            .iter()
            .any(|d| d.code.as_str() == "S011" && d.pos.line == 5),
        "{errors:?}"
    );
    assert!(check_program(&[SourceFile::new("main.ts", "class A { x: i32 = 7; } function mk(): A | null { return null; }\nfunction f(v: A | null): void {\nif (v === null ||\n v === null) {\n v = new A(); if (v !== null) { print(`${v.x}`); }\n}\n}\n")]).is_ok());
    assert!(check_program(&[SourceFile::new("main.ts", "class A { x: i32 = 7; } function mk(): A | null { return null; }\nfunction f(v: A | null): void { while (v !== null) { break; } if (v !== null) { print(`${v.x}`); } }")]).is_ok());
}

// Cost: 12 checker calls; no native build.
// tsc: loop exits and the split-line read give TS2339; direct copies give TS2322.
// tsc accepts the conditional copy and all controls (compiler.md §403 rule 3a).
#[test]
fn loop_exit_sources_and_copy() {
    let prelude = "class A { x: i32 = 7; } function mk(): A | null { return null; }\nfunction f(): void {\nlet v = mk();\n";
    for condition in [
        "do { v = mk(); } while (v !== null);",
        "for (; v !== null; v = mk()) {}",
    ] {
        let source = format!("{prelude}{condition}\nif (v !== null) {{ print(`${{v.x}}`); }}\n}}");
        let errors = check_program(&[SourceFile::new("main.ts", &source)]).expect_err(&source);
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S011"
                && d.pos.line == 5
                && d.message.contains("test at line 4")),
            "{errors:?}"
        );
        let control = source.replace("\nif (v !== null)", "\nv = new A(); if (v !== null)");
        assert!(
            check_program(&[SourceFile::new("main.ts", &control)]).is_ok(),
            "{control}"
        );
    }
    for copy in [
        "let r = v;",
        "let q: A | null = v; let r = q;",
        "let q: A | null = v; let r = true ? q : v;",
    ] {
        let source = format!("{prelude}if (v !== null) {{ return; }}\n{copy}\nr = new A();\n}}");
        let errors = check_program(&[SourceFile::new("main.ts", &source)]).expect_err(&source);
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S011"
                && d.pos.line == 6
                && d.message.contains("test")
                && d.message.contains("line 4")
                && !d.message.contains("null store")),
            "{errors:?}"
        );
        let control = source.replace("let r =", "let r: A | null =");
        assert!(
            check_program(&[SourceFile::new("main.ts", &control)]).is_ok(),
            "{control}"
        );
    }
    let source =
        format!("{prelude}if (v === null) {{\nif (v !== null) {{ print(`${{v.x}}`); }}\n}}\n}}");
    let errors = check_program(&[SourceFile::new("main.ts", &source)]).expect_err(&source);
    assert!(
        errors
            .iter()
            .any(|d| d.pos.line == 5 && d.message.contains("test at line 4")),
        "{errors:?}"
    );
    let control = source.replace("\nif (v !== null)", "\nv = new A(); if (v !== null)");
    assert!(check_program(&[SourceFile::new("main.ts", &control)]).is_ok());
}
