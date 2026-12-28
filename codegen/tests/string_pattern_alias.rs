//! String parameter parity for §435.
//! Cost: 12 checker calls and three interpreter modules; debug parity takes 0.014–0.045 s.
use subscript_codegen::{interpreter::interpret, lir::lower_module};
use subscript_compiler::{
    check_program,
    hir::{StrFn, StrParam},
    SourceFile,
};

#[test]
fn string_parameters_have_alias_parity() {
    let started = std::time::Instant::now();
    let mut bodies = [String::new(), String::new(), String::new()];
    let mut positions = 0;
    for method in StrFn::ALL.into_iter().filter(|m| m.is_method()) {
        for (position, kind) in method.params().iter().enumerate() {
            if !matches!(kind, StrParam::Str) {
                continue;
            }
            positions += 1;
            for (variant, body) in bodies.iter_mut().enumerate() {
                let args = method
                    .params()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        if i == position {
                            if variant == 0 {
                                "s"
                            } else {
                                "a"
                            }
                        } else if matches!(p, StrParam::Str) {
                            "\"x\""
                        } else {
                            "1"
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                body.push_str(&format!(
                    "print(`${{\"xaxy\".{}({args})}}`);",
                    method.name()
                ));
            }
        }
    }
    let mut outputs = Vec::new();
    for (kind, body) in ["string", "\"x\" | \"y\"", "CEnum<{ x: -3; y: 7; }>"]
        .into_iter()
        .zip(bodies)
    {
        let source = format!("type A = {kind}; function pick(): A {{ return \"x\"; }} export function main(): void {{ const s: string = \"x\"; const a: A = pick(); {body} }}");
        let module =
            check_program(&[SourceFile::entry("parity.ts", source)]).expect("accepted positions");
        outputs.push(interpret(&lower_module(&module).expect("lower")).expect("interpret"));
    }
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0], outputs[2]);
    for name in ["match", "matchAll", "search"] {
        let mut verdicts = Vec::new();
        for kind in ["string", "\"x\" | \"y\"", "CEnum<{ x: -3; y: 7; }>"] {
            let source =
                format!("type A = {kind}; function f(a: A): void {{ \"xaxy\".{name}(a); }}");
            let result = check_program(&[SourceFile::new("reject.ts", source)]);
            verdicts.push((result.is_ok(), result.err().map(|errors| errors[0].code)));
        }
        assert!(!verdicts[0].0, "{name}: string pattern rejected");
        assert_eq!(verdicts[0], verdicts[1], "{name}: plain alias");
        assert_eq!(verdicts[0], verdicts[2], "{name}: wire-mapped alias");
    }
    eprintln!(
        "25 methods, {positions} positions, 12 checker calls: {:?}",
        started.elapsed()
    );
}
