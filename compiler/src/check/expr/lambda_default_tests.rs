//! Parameter-default owners (compiler.md §438).
//! Cost: 66 in-process checker calls; measured test time: 0.10 seconds.

use crate::{check_program, SourceFile};

#[test]
fn parameter_defaults_share_initializer_rejections() {
    let prefix = r#"
class K { s: string | null = null; b: boolean = false; n: i32 = 0; }
function gns(): string | null { return null; }
function gk(): K { return new K(); }
function maybe(): K | null { return null; }
const xs: i32[] = [];
function gx(): i32[] { return xs; }
function next(): i32 { return 1; }
const N: string | null = null;
function dflt(): string { return gns() ?? "d"; }
"#;
    // This table lists SyntheticUse variants and operator controls by hand.
    // Operand carries an operator string, so the enum cannot enumerate the source expressions.
    let cases = [
        ("string", "gns() ?? \"d\"", true),
        ("string", "maybe()?.s ?? \"d\"", true),
        ("boolean", "(gk().b ||= true)", true),
        ("boolean", "(gk().b &&= true)", true),
        ("string", "(gk().s ??= \"d\")", true),
        ("i32", "(gk().n += 1)", false),
        ("i32", "gx().push(1, 2)", true),
        ("i32", "xs.push(next(), 2)", true),
        ("i32", "gx().push(1)", false),
        ("string", "N ?? \"d\"", false),
        ("string", "dflt()", false),
    ];
    for (ty, expr, rejects) in cases {
        let param = format!("v: {ty} = {expr}");
        let owners = [
            format!("function f({param}): {ty} {{ return v; }}"),
            format!("const f = ({param}): {ty} => v;"),
            format!("function outer(): void {{ const f = ({param}): {ty} => v; }}"),
            format!("const f = async ({param}): Promise<{ty}> => v;"),
            format!("class C {{ f = ({param}): {ty} => v; }}"),
            format!(
                "function call(f: (v: {ty}) => {ty}, value: {ty}): {ty} {{ return f(value); }}\n\
                 function outer(value: {ty}): {ty} {{ return call(({param}): {ty} => v, value); }}"
            ),
        ];
        let mut reference = None;
        for owner in owners {
            let result = check_program(&[SourceFile::new("test.ts", format!("{prefix}{owner}"))]);
            if rejects {
                let diagnostics = result.expect_err(&owner);
                let diagnostic = diagnostics
                    .iter()
                    .find(|d| d.message.contains("initializer"))
                    .expect("initializer diagnostic");
                assert_eq!(diagnostic.code.to_string(), "S100");
                let identity = (diagnostic.code, diagnostic.message.clone());
                if let Some(expected) = &reference {
                    assert_eq!(&identity, expected, "{owner}");
                }
                reference = Some(identity);
            } else {
                result.expect(&owner);
            }
        }
    }
}
