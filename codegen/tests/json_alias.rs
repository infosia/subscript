//! Alias JSON comparisons and allocations (§432).
//! Measured cost: about 0.12 s; 100 warm parses retain 100 allocations for alias and
//! number fields, and 200 allocations for a string field.
use subscript_compiler::{check_program, SourceFile};

#[test]
fn alias_corpus_runs_in_interpreter() {
    let hir = check_program(&[SourceFile::new(
        "a580.ts",
        include_str!("../../corpus/accept/a580-json-string-alias.ts"),
    )])
    .unwrap();
    let lir = subscript_codegen::lir::lower_module(&hir).unwrap();
    subscript_codegen::lir::verify_module(&lir).unwrap();
    assert_eq!(
        subscript_codegen::interpreter::interpret(&lir).unwrap(),
        include_bytes!("../../corpus/accept/a580-json-string-alias.expected")
    );
}

/// Cost: three JIT sessions and one warmup plus 100 parses per session. Collection stays disabled.
#[test]
fn alias_parses_allocate_as_numbers() {
    let start = std::time::Instant::now();
    let measure = |field: &str, value: &str| {
        let source = format!("type A = \"x\" | \"y\"; class D {{ a: {field} = {value}; }} export function step(): void {{ const d = JSON.parse<D>('{{\"a\":{value}}}'); }} export function main(): void {{}}");
        let mut config = subscript_codegen::RunConfig::default();
        config.collection = Some((subscript_runtime::context::CollectionMode::Off, 0));
        let mut session = subscript_codegen::ReloadSession::new_configured(
            &[SourceFile::new("count.ts", source)],
            config,
        )
        .unwrap();
        // Intern the document and validator literals before measuring parse allocations.
        session.call_export("step").unwrap();
        let base = session.live_allocations();
        for _ in 0..100 {
            session.call_export("step").unwrap();
        }
        session.live_allocations() - base
    };
    let alias = measure("A", "\"y\"");
    let number = measure("i32", "1");
    let string = measure("string", "\"y\"");
    println!(
        "100 parses: alias={alias}, number={number}, string={string}; elapsed={:?}",
        start.elapsed()
    );
    assert_eq!(alias, number);
    assert!(string > alias);
}

#[test]
fn alias_mismatch_text_names_the_type_and_path() {
    let source = r#"type A = "x" | "y"; class D { a: A = "x"; }
export function main(): void {
 for (const s of ['{"a":"z"}', '{"a":1}', '{"a":null}']) {
  try { JSON.parse<D>(s); } catch(e) { if(e instanceof Error) { print(e.message); } }
 }
}"#;
    let hir = check_program(&[SourceFile::new("mismatch.ts", source)]).unwrap();
    let lir = subscript_codegen::lir::lower_module(&hir).unwrap();
    let expected = "JSON.parse: document does not match D at $.a: expected A, found string\nJSON.parse: document does not match D at $.a: expected A, found number\nJSON.parse: document does not match D at $.a: expected A, found null\n";
    assert_eq!(
        subscript_codegen::interpreter::interpret(&lir).unwrap(),
        expected.as_bytes()
    );
}

#[test]
fn alias_helper_counts_stay_equal_for_repeated_calls() {
    for operation in ["JSON.stringify(d)", "JSON.parse<D>('{}')"] {
        let count = |calls| {
            let source = format!("type A = \"x\" | \"y\"; class D {{ a: A = \"x\"; b: A | null = null; }} export function main(): void {{ const d = new D(); {} }}", format!("{operation};").repeat(calls));
            check_program(&[SourceFile::new("sharing.ts", source)])
                .unwrap()
                .functions
                .iter()
                .filter(|function| function.name.starts_with("[[json."))
                .count()
        };
        assert_eq!(count(1), count(20));
    }
}
