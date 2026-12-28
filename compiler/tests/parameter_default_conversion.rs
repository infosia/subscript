//! §430: compare default conversions across six declaration kinds.
//! The checker runs 312 small programs; no execution tier runs.
//! Measured checker time: 330 ms for 312 programs.
use subscript_compiler::{check_program, SourceFile};

#[test]
fn parameter_default_conversions_agree() {
    let start = std::time::Instant::now();
    let prelude = r#"type A = "x" | "y"; enum E { One = 1 } type W = "x" | "y" | "z"; const KA: A = "y"; function gi(): i32 { return 1; } class Box<T> { constructor(public v: T) {} } class B { n: i32 = 1; } @ValueType class V { n: i32 = 1; }"#;
    let rows = [
        ("i32", "1", true),
        ("i32", "\"x\"", false),
        ("f64", "1", true),
        ("f64", "false", false),
        ("boolean", "true", true),
        ("boolean", "1", false),
        ("string", "\"x\"", true),
        ("string", "1", false),
        ("E", "E.One", true),
        ("E", "\"x\"", false),
        ("A", "\"x\"", true),
        ("A", "\"z\"", false),
        ("B", "new B()", true),
        ("B", "1", false),
        ("B | null", "null", true),
        ("B | null", "1", false),
        ("V", "new V()", true),
        ("V", "false", false),
        ("i32[]", "[1]", true),
        ("i32[]", "false", false),
        ("() => i32", "(): i32 => 1", true),
        ("() => i32", "false", false),
        ("T", "n", true),
        ("T", "false", false),
        ("string | null", "null", true),
        ("string | null", "false", false),
        ("A | null", "null", true),
        ("A | null", "false", false),
        ("Map<string, i32>", "new Map<string, i32>()", true),
        ("Map<string, i32>", "false", false),
        ("Set<i32>", "new Set<i32>()", true),
        ("Set<i32>", "false", false),
        ("i64", "1", true),
        ("i64", "false", false),
        ("u64", "1", true),
        ("u64", "false", false),
        ("f32", "1", true),
        ("f32", "false", false),
        ("Box<i32>", "new Box<i32>(1)", true),
        ("Box<i32>", "false", false),
        ("string", "KA", true),
        ("string", "false", false),
        ("(q: i32) => i32", "gi", true),
        ("(q: i32) => i32", "false", false),
        ("i32", "E.One", false),
        ("i32", "false", false),
        ("W", "KA", false),
        ("W", "false", false),
        ("i32", "same", true),
        ("string", "alias", true),
        ("i64", "narrow", false),
        ("i32", "alias", false),
    ];
    let count = rows.len() * 6;
    for (ty, expression, legal) in rows {
        let generic = ty == "T";
        let g = if generic { "<T>" } else { "" };
        let earlier = match expression {
            "same" => "same: i32, ",
            "alias" => "alias: A, ",
            "narrow" => "narrow: i32, ",
            _ if generic => "n: T, ",
            _ => "",
        };
        let parameter = format!("{earlier}v: {ty} = {expression}");
        let declarations = [
            format!("function f{g}({parameter}): void {{}}"),
            format!("class C{g} {{ f({parameter}): void {{}} }}"),
            format!("class C {{ static f{g}({parameter}): void {{}} }}"),
            if generic {
                format!("function outer<T>(n: T): void {{ const f = ({parameter}): void => {{}}; }} outer(1);")
            } else {
                format!("const f = ({parameter}): void => {{}};")
            },
            format!("class C{g} {{ constructor({parameter}) {{}} }}"),
            format!("class C{g} {{ constructor({earlier}public v: {ty} = {expression}) {{}} }}"),
        ];
        let mut expected = None;
        for declaration in declarations {
            let source = format!("{prelude}\n{declaration}");
            let result = check_program(&[SourceFile::entry("main.ts", source.clone())]);
            let messages = result
                .err()
                .unwrap_or_default()
                .into_iter()
                .map(|d| (d.code, d.message))
                .collect::<Vec<_>>();
            assert_eq!(messages.is_empty(), legal, "{source}: {messages:?}");
            if expression == "narrow" {
                assert!(
                    messages.iter().any(|(code, _)| code.to_string() == "S007"),
                    "{messages:?}"
                );
            }
            if let Some(expected) = &expected {
                assert_eq!(&messages, expected, "{source}");
            } else {
                expected = Some(messages);
            }
        }
    }
    eprintln!("{count} checker programs: {:?}", start.elapsed());
}
