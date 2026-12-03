//! compiler.md §398 rules 1 to 4. Cost: 26 checker calls, measured 2.3 s; no native build.
//! The boolean column records measured tsc 5.9.2 results with the repository prelude.
use subscript_compiler::{check_program, SourceFile};

const ROWS: &[(&str, &str, bool)] = &[
    ("value", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur = head; cur = new N(); }\n", false),
    ("null", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur = head; cur = null; }\n", true),
    ("annotated", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; cur = new N(); print(`${cur.v}`); }\n", true),
    ("member", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; while (cur !== null) { print(`${cur.v}`); cur = cur.next; } }\n", false),
    ("member_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = mk(); while (cur !== null) { print(`${cur.v}`); cur = cur.next; } }\n", true),
    ("copy", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; while (cur !== null) { print(`${cur.v}`); cur = cur; } }\n", false),
    ("copy_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = mk(); while (cur !== null) { print(`${cur.v}`); cur = cur; } }\n", true),
    ("other", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; const other = new N(); while (cur !== null) { print(`${cur.v}`); cur = other.next; } }\n", true),
    ("cascade", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; let other: N | null = head; let i = 0; while (i < 3) { if (cur !== null) { print(`${cur.v}`); } cur = other; other = mk(); i++; } }\n", true),
    ("cascade_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let head: N | null = null; const push = (): void => { head = new N(); }; push(); let cur: N | null = head; let other: N | null = head; let i = 0; while (i < 3) { if (cur !== null) { print(`${cur.v}`); } cur = other; other = cur; i++; } }\n", false),
    ("this_field", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nclass W { cur: N | null = null; fill(): void { this.cur = new N(); } walk(): void { this.cur = null; this.fill(); while (this.cur !== null) { print(`${this.cur.v}`); this.cur = this.cur.next; } } }\n", false),
    ("local_field", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); l.cur = null; while (l.cur !== null) { print(`${l.cur.v}`); l.cur = l.cur.next; } } class L { cur: N | null = null; }\n", false),
    ("field_copy", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); l.cur = null; let x: N | null = l.cur; while (x !== null) { print(`${x.v}`); x = l.cur; } } class L { cur: N | null = null; }\n", false),
    ("field_source", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); let head: N | null = null; l.cur = head; while (l.cur !== null) { print(`${l.cur.v}`); l.cur = l.cur.next; } } class L { cur: N | null = null; }\n", false),
    ("rule2_copy", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let cur: N | null = null; let other: N | null = null; while (cur !== null) { cur = other; break; } if (cur !== null) { print(`${cur.v}`); } }\n", false),
    ("this_field_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nclass W { cur: N | null = null as N | null; fill(): void { this.cur = new N(); } walk(): void { this.cur = null as N | null; this.fill(); while (this.cur !== null) { print(`${this.cur.v}`); this.cur = this.cur.next; } } }\n", true),
    ("local_field_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); l.cur = null as N | null; while (l.cur !== null) { print(`${l.cur.v}`); l.cur = l.cur.next; } } class L { cur: N | null = null as N | null; }\n", true),
    ("field_copy_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); l.cur = null as N | null; let x: N | null = l.cur; while (x !== null) { print(`${x.v}`); x = l.cur; } } class L { cur: N | null = null as N | null; }\n", true),
    ("field_source_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { const l = new L(); let head: N | null = null as N | null; l.cur = head; while (l.cur !== null) { print(`${l.cur.v}`); l.cur = l.cur.next; } } class L { cur: N | null = null as N | null; }\n", true),
    ("rule2_copy_control", "class N { v: i32 = 1; next: N | null = null; } function mk(): N | null { return new N(); }\nexport function main(): void { let cur: N | null = mk(); let other: N | null = mk(); while (cur !== null) { cur = other; break; } if (cur !== null) { print(`${cur.v}`); } }\n", true),
];
#[test]
fn cursor_types_and_controls() {
    for (name, source, accepted) in ROWS {
        let result = check_program(&[SourceFile::new("main.ts", *source)]);
        if *accepted {
            assert!(result.is_ok(), "{name}: {result:?}");
        } else {
            let errors = result.expect_err(name);
            assert_eq!(errors[0].code, subscript_compiler::RuleCode::S011, "{name}");
            assert_eq!(errors[0].pos.line, 2, "{name}");
        }
    }
}

// compiler.md §398 item 4a: compare twice the chain length; no native build.
#[test]
fn copy_chain_cost() {
    fn measure(count: usize) -> std::time::Duration {
        let mut source = String::from("class N { v: i32 = 1; } function mk(): N | null { return new N(); } export function main(): void {\n");
        for i in 0..count {
            source.push_str(&format!("let a{i}: N | null = null;\n"));
        }
        source.push_str("let i = 0; while (i < 3) {\n");
        for i in 0..count - 1 {
            source.push_str(&format!("a{i} = a{};\n", i + 1));
        }
        source.push_str(&format!("a{} = mk(); i++; }} }}", count - 1));
        let start = std::time::Instant::now();
        assert!(check_program(&[SourceFile::new("main.ts", source)]).is_ok());
        start.elapsed()
    }
    let small = (0..3).map(|_| measure(500)).min().unwrap();
    let large = (0..3).map(|_| measure(1000)).min().unwrap();
    eprintln!("copy chain: 500={small:?}, 1000={large:?}");
    assert!(
        large.as_secs_f64() < small.as_secs_f64() * 3.5,
        "500={small:?}, 1000={large:?}"
    );
}
