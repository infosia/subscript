//! §454: truth permits name operands; branch reads retain never facts.
use super::*;

// Cost: 24 checker calls, no runtime or filesystem work.
#[test]
fn truth_operands_and_controls() {
    for absence in ["null", "undefined"] {
        for (body, code) in [
            ("if (o) { use(o); }", None),
            ("if ((o)) { use(o); }", None),
            ("if (!!o) { use(o); }", None),
            ("if (!o) { return; } use(o);", None),
            ("o && use(o);", None),
            ("const b = o ? true : false;", None),
            ("if (o) { print(`${o.x}`); }", Some("S011")),
            ("if (o.x > 0) {}", Some("S011")),
            ("if (!o) { return; } print(`${o.x}`);", Some("S011")),
            ("const c = o; if (c) {}", Some("S100")),
            ("const v = o && true;", Some("S011")),
            ("o ||= new A();", None),
        ] {
            let src = format!("class A {{ x: i32 = 1; }} function use(a: A): void {{}} export function main(): void {{ let o: A | {absence} = {absence}; [new A()].forEach((a: A): void => {{ o = a; }}); if (o !== {absence}) {{ {body} }} }}");
            let result = check_one(&src);
            match code {
                None => assert!(result.is_ok(), "{body}: {:?}", result.err()),
                Some(code) => {
                    let diagnostics = result.expect_err(body);
                    if !body.contains("&& true") && !body.contains("||=") {
                        assert_eq!(diagnostics.len(), 1, "{body}: {diagnostics:?}");
                    }
                    assert_eq!(format!("{:?}", diagnostics[0].code), code, "{body}");
                }
            }
        }
    }
}

// Cost: four checker calls; the written tests are the controls.
#[test]
fn false_values_and_undefined_places() {
    for test in ["o", "o !== null"] {
        let source = format!("export function main(): void {{ let o: string | null = null; [\"x\"].forEach((v: string): void => {{ o = v; }}); if (o !== null) {{ if ({test}) {{}} }} }}");
        let result = check_one(&source);
        if test == "o" {
            let diagnostics = result.expect_err("false string value");
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, RuleCode::S100);
            assert!(diagnostics[0].example.is_some());
        } else {
            assert!(result.is_ok(), "{:?}", result.err());
        }
    }
    for test in ["!!o", "o !== undefined"] {
        let source = format!("class A {{ x: i32 = 1; }} function f(o?: A): void {{ if (o === undefined) {{ if (o !== undefined) {{ if ({test}) {{}} }} }} }} export function main(): void {{ f(new A()); }}");
        let result = check_one(&source);
        assert!(result.is_ok(), "{source}: {:?}", result.err());
    }
}
