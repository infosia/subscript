//! Counts body checks for compiler.md §140 acceptance 4.

use oxc_span::Span;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static CHECKS: Cell<usize> = const { Cell::new(0) };
    static LOOP_CHECKS: RefCell<BTreeMap<u32, usize>> = const { RefCell::new(BTreeMap::new()) };
    static PATH_CHECKS: Cell<usize> = const { Cell::new(0) };
    static WRITE_SITE_CHECKS: Cell<usize> = const { Cell::new(0) };
    static ASSUMED_REGION_CHECKS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn record_assumed_region() {
    ASSUMED_REGION_CHECKS.with(|checks| checks.set(checks.get() + 1));
}

pub(super) fn record_write_site() {
    WRITE_SITE_CHECKS.with(|checks| checks.set(checks.get() + 1));
}

/// compiler.md §376.2 item 11: the stability test of a capture reads each
/// distinct region of the writes one time, not each write, so its count
/// does not grow with the writes. Each program has one binding with
/// `writes` writes, half of them in two loops, and 20 captures after them.
/// Cost: 2 programs, 0.2 seconds; no engine subprocess.
#[test]
fn the_stability_test_does_not_grow_with_the_writes() {
    let mut counts = Vec::new();
    for writes in [1000, 2000] {
        let mut source = String::from("export function main(): void {\nlet x: i32 = 0;\n");
        for loop_index in 0..2 {
            source.push_str(&format!(
                "for (let i{loop_index}: i32 = 0; i{loop_index} < 2; i{loop_index}++) {{\n"
            ));
            for _ in 0..writes / 4 {
                source.push_str("x += 1;\n");
            }
            source.push_str("}\n");
        }
        for _ in 0..writes / 2 {
            source.push_str("x += 1;\n");
        }
        for index in 0..20 {
            source.push_str(&format!(
                "const g{index} = (): i32 => x + {index};\nprint(`${{g{index}()}}`);\n"
            ));
        }
        source.push_str("}\n");
        WRITE_SITE_CHECKS.with(|checks| checks.set(0));
        crate::check_program(&[crate::SourceFile::new("main.ts", source)])
            .expect("captures after the last write");
        let checks = WRITE_SITE_CHECKS.with(Cell::get);
        println!("s376 {writes} writes, 20 captures: {checks} region checks");
        counts.push(checks);
    }
    assert_eq!(counts[0], counts[1], "{counts:?}");
    // Two regions for each capture in each of the two checker runs.
    assert!(counts[0] <= 2 * 2 * 20, "{counts:?}");
}

/// compiler.md §376.2 item 11: a write in each of `writes` staying
/// callbacks and `writes` captures after them. The stability test searches
/// the function regions, and the check of the staying lambdas reads each
/// region one time for each set of writes, so the count grows with the
/// writes plus the captures, not with their product.
/// Cost: 2 programs, 0.2 seconds; no engine subprocess.
#[test]
fn the_staying_regions_do_not_grow_with_the_writes_times_the_captures() {
    let mut counts = Vec::new();
    for writes in [100, 200] {
        let mut source = String::from(
            "let kept: Array<() => i32> = [];\n\
             function keep(f: () => i32): i32 { kept.push(f); return 1; }\n\
             export function main(): void {\nconst xs: i32[] = [1, 2];\nlet n: i32 = 0;\n",
        );
        for _ in 0..writes {
            source.push_str("xs.forEach((x: i32): void => { n += x; });\n");
        }
        for _ in 0..writes {
            source.push_str("keep((): i32 => n);\n");
        }
        source.push_str("}\n");
        WRITE_SITE_CHECKS.with(|checks| checks.set(0));
        ASSUMED_REGION_CHECKS.with(|checks| checks.set(0));
        crate::check_program(&[crate::SourceFile::new("main.ts", source)])
            .expect("captures after the last write in a staying callback");
        let checks = WRITE_SITE_CHECKS.with(Cell::get) + ASSUMED_REGION_CHECKS.with(Cell::get);
        println!("s376 {writes} staying writes, {writes} captures: {checks} region checks");
        counts.push(checks);
    }
    // A linear count doubles; a count of the product grows four times.
    assert!(counts[1] <= 2 * counts[0] + 16, "{counts:?}");
}

pub(super) fn record_path() {
    PATH_CHECKS.with(|checks| checks.set(checks.get() + 1));
}

/// compiler.md §375 rule 4: the storing member facts come from one
/// derivation while the class vector does not change, so the path checks
/// grow with the members plus the bindings, not with their product.
/// Cost: 3 programs, 0.1 seconds; no engine subprocess.
#[test]
fn path_store_checks_are_linear_in_members_and_bindings() {
    for (members, bindings) in [(50, 50), (50, 100), (100, 50)] {
        let mut source = String::from("@ValueType class V {\nx: i32 = 0;\n");
        for index in 0..members - 1 {
            source.push_str(&format!("m{index}(): void {{ this.m{}(); }}\n", index + 1));
        }
        source.push_str(&format!(
            "m{}(): void {{ this.x += 1; }}\n}}\n",
            members - 1
        ));
        for index in 0..bindings {
            source.push_str(&format!(
                "function f{index}(): i32 {{ const w = new V(); w.m0(); return w.x; }}\n"
            ));
        }
        source.push_str("export function main(): void { print(`${f0()}`); }\n");
        PATH_CHECKS.with(|checks| checks.set(0));
        crate::check_program(&[crate::SourceFile::new("main.ts", source)])
            .expect("a chain of storing methods");
        let checks = PATH_CHECKS.with(Cell::get);
        println!("s375 {members} members, {bindings} bindings: {checks} path checks");
        // Each of the two checker runs checks each member path at most
        // twice, and each binding path one time in each of its two body
        // checks.
        assert!(checks <= 4 * (members + bindings), "{checks}");
    }
}

pub(super) fn record_loop(span: Span) {
    LOOP_CHECKS.with(|checks| *checks.borrow_mut().entry(span.start).or_default() += 1);
}

/// §315 acceptance 7: count checks, independently of machine speed.
/// Cost: 0.04 seconds for three programs; no engine subprocess.
#[test]
fn failed_nested_loop_assumptions_have_linear_body_check_cost() {
    for depth in [1, 5, 10] {
        let mut source = String::from("class A{x:i32=1;} function mk():A|null{return null;} function read(e:A|null):void{if(e===null){return;}");
        for level in 0..depth {
            source.push_str(&format!(
                "for(let i{level}=0;i{level}<3;i{level}++){{e.x; e=new A();"
            ));
        }
        for _ in 0..depth {
            source.push_str("e=mk();}");
        }
        source.push('}');
        let files = [crate::SourceFile::new("nested.ts", source)];
        LOOP_CHECKS.with(|checks| checks.borrow_mut().clear());
        let started = std::time::Instant::now();
        let errors = crate::check_program(&files).expect_err("nullable back edges");
        let elapsed = started.elapsed();
        assert!(
            errors.iter().all(|error| error.code.as_str() == "S011"),
            "{errors:?}"
        );
        let checks =
            LOOP_CHECKS.with(|checks| checks.borrow().values().copied().collect::<Vec<_>>());
        assert_eq!(checks.len(), depth);
        let innermost = checks[depth - 1];
        println!(
            "s315 depth {depth}: {innermost} innermost body checks, {elapsed:?}; all={checks:?}"
        );
        // One preliminary pass, one assumed pass, and at most one retry per level.
        assert_eq!(innermost, depth + 2);
    }
}

pub(super) fn record() {
    CHECKS.with(|checks| checks.set(checks.get() + 1));
}

#[test]
fn opaque_body_checks_are_linear_in_the_number_of_templates() {
    for templates in [30, 60, 120] {
        let mut source = String::new();
        for index in 0..templates {
            source.push_str(&format!("function f{index}<T>(x: T): void {{"));
            for next in index + 1..=(index + 3).min(templates - 1) {
                source.push_str(&format!("f{next}<T>(x);"));
            }
            source.push_str("}\n");
        }
        source.push_str("export function main(): void {}\n");
        CHECKS.with(|checks| checks.set(0));
        crate::check_program(&[crate::SourceFile::new("main.ts", source)])
            .expect("generic helpers with no program instance");
        let checks = CHECKS.with(Cell::get);
        println!("{templates} templates: {checks} body checks");

        // Both checker runs check each opaque root and main once (§140 rule 4a).
        assert_eq!(checks, 2 * (templates + 1), "{templates} templates");
    }
}

/// compiler.md §401 acceptance 4a: count finalizer checks without clock noise.
/// Cost: two programs, no engine subprocess.
#[test]
fn nested_finalizers_have_linear_check_cost() {
    let mut counts = Vec::new();
    for depth in [4, 8] {
        let mut source = String::from("export function main(): void {");
        for _ in 0..depth {
            source.push_str("try {} finally {");
        }
        source.push_str("print(\"one\");");
        for _ in 0..depth {
            source.push('}');
        }
        source.push('}');
        FINALIZER_CHECKS.with(|checks| checks.set(0));
        let started = std::time::Instant::now();
        let result = crate::check_program(&[crate::SourceFile::new("nested.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
        let count = FINALIZER_CHECKS.with(Cell::get);
        println!(
            "s401 depth {depth}: {count} finalizer checks, {:?}",
            started.elapsed()
        );
        assert!(count > 0);
        counts.push(count);
    }
    assert_eq!(counts[1], 2 * counts[0]);
}

thread_local! {
    static FINALIZER_CHECKS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn record_finalizer() {
    FINALIZER_CHECKS.with(|checks| checks.set(checks.get() + 1));
}

// Count the class entries that the projection copies or borrows.
pub(super) trait ProjectionWork {
    fn work(&self) -> usize;
}
impl ProjectionWork for &crate::hir::ClassDef {
    fn work(&self) -> usize {
        1
    }
}
impl ProjectionWork for crate::hir::ClassDef {
    fn work(&self) -> usize {
        1 + self.fields.len() + self.methods.len()
    }
}
thread_local! {
    static PROJECTION_WORK: Cell<usize> = const { Cell::new(0) };
}
pub(super) fn record_projection(definition: &impl ProjectionWork) {
    PROJECTION_WORK.with(|count| count.set(count.get() + definition.work()));
}

/// §420 rule 6: field projection work grows with field reads.
/// This test guards only the class lookup of `embedded_header_projection`.
/// It does not detect a copy in another reader.
/// Cost: two checker calls, 30 and 60 methods, ten statements per method; no subprocess.
#[test]
fn field_projection_work_is_linear_in_field_reads() {
    let mut counts = Vec::new();
    for methods in [30, 60] {
        let mut source = String::from("class C {");
        for index in 0..20 {
            source.push_str(&format!("f{index}: i32 = 1;"));
        }
        for index in 0..methods {
            source.push_str(&format!("m{index}(): void {{ let a: i32 = 0;"));
            for _ in 0..5 {
                source.push_str("a = a + this.f0 * this.f5; this.f0 = this.f1;");
            }
            source.push('}');
        }
        source.push_str("} export function main(): void {}");
        PROJECTION_WORK.with(|count| count.set(0));
        crate::check_program(&[crate::SourceFile::new("main.ts", source)])
            .expect("annotated fields");
        counts.push(PROJECTION_WORK.with(Cell::get));
    }
    println!("s420 projection work: {counts:?}");
    assert!(counts[0] > 0);
    assert!(counts[1] <= 2 * counts[0] + 16, "{counts:?}");
}
