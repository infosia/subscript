//! An arrow with no capture is a worker entry (`specs/blocks/compiler.md` §362).

use super::*;

const DECLS: &str = "class Msg { v: i32 = 0; }\n";

/// The one diagnostic of `source`. It must be S100.
fn rejection(source: &str) -> Diagnostic {
    let diagnostics = check_one(source).expect_err("the program is rejected");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = diagnostics.into_iter().next().expect("one diagnostic");
    assert_eq!(diagnostic.code, RuleCode::S100, "{diagnostic:?}");
    diagnostic
}

fn worker_functions(module: &hir::Module) -> Vec<&hir::Function> {
    module
        .worker_entries
        .iter()
        .filter_map(|entry| {
            module
                .functions
                .iter()
                .find(|function| function.symbol == entry.function)
        })
        .collect()
}

#[test]
fn s362_each_arrow_site_is_one_worker_function() {
    let source = format!(
        "{DECLS}export function main(): void {{\n\
         \x20 const a = Worker.spawn<Msg, Msg>((i, o) => {{ i.wait(); }});\n\
         \x20 const b = Worker.spawn((i: Inbox<Msg>, o: Outbox<Msg>): void => {{ i.wait(); }});\n\
         \x20 a.close(); a.join(); b.close(); b.join();\n\
         }}\n"
    );
    let module = check_one(&source).expect("both arrow entries check");
    let functions = worker_functions(&module);
    assert_eq!(functions.len(), 2);
    assert_ne!(functions[0].symbol, functions[1].symbol);
    for function in functions {
        assert!(function.synthesized_helper);
        assert_eq!(function.params.len(), 2, "{:?}", function.params);
        assert_eq!(function.ret, Type::Void);
    }
}

#[test]
fn s362_an_arrow_that_reads_this_is_rejected() {
    let reads = format!(
        "{DECLS}class C {{ n: i32 = 1; start(): void {{ Worker.spawn<Msg, Msg>((i, o) => {{ const v = this.n; }}); }} }}\n\
         export function main(): void {{ new C().start(); }}\n"
    );
    let diagnostic = rejection(&reads);
    assert!(
        diagnostic.message.contains("entry captures `this`"),
        "{}",
        diagnostic.message
    );
    // Control: the same method with no read of `this` checks.
    let control = format!(
        "{DECLS}class C {{ n: i32 = 1; start(): void {{ Worker.spawn<Msg, Msg>((i, o) => {{ const v = 1; }}); }} }}\n\
         export function main(): void {{ new C().start(); }}\n"
    );
    check_one(&control).expect("an arrow in a method with no read of this checks");
}

#[test]
fn s362_an_arrow_that_captures_a_parameter_is_rejected() {
    let source = format!(
        "{DECLS}function start(k: i32): void {{ Worker.spawn<Msg, Msg>((i, o) => {{ const v = k; }}); }}\n\
         export function main(): void {{ start(1); }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic
            .message
            .contains("entry captures `k`; a worker runs in a Context of its own"),
        "{}",
        diagnostic.message
    );
    // Control: a read of a module-level const is not a capture.
    let control = format!(
        "{DECLS}const k: i32 = 1;\n\
         function start(): void {{ Worker.spawn<Msg, Msg>((i, o) => {{ const v = k; }}); }}\n\
         export function main(): void {{ start(); }}\n"
    );
    check_one(&control).expect("a module-level read checks");
}

#[test]
fn s362_the_first_capture_in_source_order_is_named() {
    let source = format!(
        "{DECLS}export function main(): void {{\n\
         \x20 const first: i32 = 1;\n\
         \x20 const second: i32 = 2;\n\
         \x20 Worker.spawn<Msg, Msg>((i, o) => {{ const v = second + first; }});\n\
         }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic.message.contains("entry captures `second`"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn s362_an_async_arrow_is_rejected() {
    let source = format!(
        "{DECLS}export function main(): void {{ Worker.spawn<Msg, Msg>(async (i, o) => {{}}); }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic.message.contains("entry must be synchronous"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn s362_an_arrow_entry_in_a_generic_body_is_rejected() {
    let function = format!(
        "{DECLS}function start<T>(): void {{ Worker.spawn<Msg, Msg>((i, o) => {{}}); }}\n\
         export function main(): void {{ start<i32>(); }}\n"
    );
    let method = format!(
        "{DECLS}class G<T> {{ start(): void {{ Worker.spawn<Msg, Msg>((i, o) => {{}}); }} }}\n\
         export function main(): void {{ new G<i32>().start(); }}\n"
    );
    for source in [function, method] {
        let diagnostic = rejection(&source);
        assert!(
            diagnostic
                .message
                .contains("in a generic function has no instance of its own"),
            "{}",
            diagnostic.message
        );
    }
    // Control: a named entry in a generic body checks.
    let control = format!(
        "{DECLS}function entry(i: Inbox<Msg>, o: Outbox<Msg>): void {{}}\n\
         function start<T>(): void {{ Worker.spawn<Msg, Msg>(entry); }}\n\
         export function main(): void {{ start<i32>(); }}\n"
    );
    check_one(&control).expect("a named entry in a generic body checks");
}

#[test]
fn s362_an_annotation_that_differs_from_the_type_arguments_is_rejected() {
    let source = format!(
        "{DECLS}class Other {{ w: i32 = 0; }}\n\
         export function main(): void {{ Worker.spawn<Msg, Msg>((i: Inbox<Other>) => {{}}); }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic
            .message
            .contains("type arguments must exactly match its entry's Inbox/Outbox message classes"),
        "{}",
        diagnostic.message
    );
    // Control: an annotation that agrees checks.
    let control = format!(
        "{DECLS}export function main(): void {{ Worker.spawn<Msg, Msg>((i: Inbox<Msg>) => {{}}); }}\n"
    );
    check_one(&control).expect("an annotation that agrees checks");
}

#[test]
fn s362_no_type_argument_and_no_annotation_is_the_entry_shape() {
    let source = format!(
        "{DECLS}export function main(): void {{ const w: Worker<Msg, Msg> = Worker.spawn((i, o) => {{}}); }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic
            .message
            .contains("assignable to `(inbox: Inbox<In>, outbox: Outbox<Out>) => void`"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn s362_a_local_that_holds_an_arrow_keeps_its_site() {
    let source = format!(
        "{DECLS}export function main(): void {{\n\
         \x20 const e = (i: Inbox<Msg>, o: Outbox<Msg>): void => {{}};\n\
         \x20 Worker.spawn(e);\n\
         }}\n"
    );
    let diagnostic = rejection(&source);
    assert!(
        diagnostic.message.contains("not a local function value"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn s362_a_member_read_is_not_a_worker_entry() {
    let source = format!(
        "{DECLS}class H {{ static e(i: Inbox<Msg>, o: Outbox<Msg>): void {{}} }}\n\
         export function main(): void {{ Worker.spawn(H.e); }}\n"
    );
    let diagnostic = rejection(&source);
    assert_eq!(
        diagnostic.message,
        "`Worker.spawn` entry must be a module-level function or an arrow with no capture"
    );
}
