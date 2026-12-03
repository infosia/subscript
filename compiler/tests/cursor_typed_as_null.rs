//! compiler.md §398 rules 1 to 4. Cost: 20 checker calls; no native build.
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
