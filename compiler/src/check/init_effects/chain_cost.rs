//! Checks for compiler.md §382, §400, and §405.

thread_local! {
    static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
    static ROUTE_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn route_visit() {
    ROUTE_VISITS.with(|count| count.set(count.get() + 1));
}

pub(super) fn visit() {
    VISITS.with(|count| count.set(count.get() + 1));
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn chain(count: usize) -> String {
        let mut source = String::new();
        for index in 0..count {
            let value = if index == 0 {
                "1".to_string()
            } else {
                format!("k{} + 1", index - 1)
            };
            source.push_str(&format!("const k{index}: i32 = {value};\n"));
        }
        source
    }

    fn indirect_chain(count: usize) -> String {
        let mut source = "function invoke(f: () => i32): i32 { return f(); }\nconst handler: () => i32 = (): i32 => 1;\n".to_string();
        for index in 0..count {
            let value = if index == 0 {
                "1".to_string()
            } else {
                format!(
                    "k{} + {}",
                    index - 1,
                    if index % 10 == 0 {
                        "invoke(handler)"
                    } else {
                        "1"
                    }
                )
            };
            source.push_str(&format!("const k{index}: i32 = {value};\n"));
        }
        source
    }

    fn lambda_chain(count: usize) -> String {
        let mut source =
            "function invoke(f: () => i32): i32 { return f(); }\nconst k0: i32 = 1;\n".to_string();
        for index in 1..count {
            source.push_str(&format!(
                "const k{index}: i32 = k{} + invoke((): i32 => {index});\n",
                index - 1
            ));
        }
        source
    }

    #[test]
    fn lambda_chain_has_linear_route_cost() {
        // compiler.md §405 rule 1: two driver checks cover 300 constants.
        fn visits(count: usize) -> usize {
            super::ROUTE_VISITS.with(|value| value.set(0));
            super::VISITS.with(|value| value.set(0));
            crate::check_program(&[crate::SourceFile::entry(
                "main.ts",
                lambda_chain(count) + "export function main(): void {}",
            )])
            .expect("valid lambda chain");
            eprintln!(
                "lambda flow visits: {count}={}",
                super::VISITS.with(|value| value.get())
            );
            super::ROUTE_VISITS.with(|value| value.get())
        }
        let small = visits(100);
        let large = visits(200);
        eprintln!("lambda route visits: 100={small}, 200={large}");
        assert!(small > 0);
        assert!(large * 10 <= small * 22);
    }

    #[test]
    fn lambda_chain_keeps_parameter_call_diagnostic() {
        // compiler.md §405 rules 2 and 3: four checks cover at most 50 constants each.
        let tail = "const result: i32 = invoke((): i32 => LATER);\nconst LATER: i32 = 7;\nexport function main(): void {}";
        let mut baseline = None;
        for count in [0, 50] {
            let prefix = lambda_chain(count.max(1));
            let lines = prefix.lines().count() as u32;
            let errors =
                crate::check_program(&[crate::SourceFile::entry("main.ts", prefix.clone() + tail)])
                    .expect_err("later read");
            assert_eq!(errors.len(), 1);
            let error = &errors[0];
            assert_eq!(error.code, crate::RuleCode::S100);
            let diagnostic = (
                error.code,
                error.pos.line - lines,
                error.pos.col,
                error.message.clone(),
            );
            if let Some(expected) = &baseline {
                assert_eq!(&diagnostic, expected);
            } else {
                assert!(error.message.contains("indirect call"));
                baseline = Some(diagnostic);
            }
            let control = "const LATER: i32 = 7;\n".to_string()
                + &tail.replace("const LATER: i32 = 7;\n", "");
            crate::check_program(&[crate::SourceFile::entry("main.ts", prefix + &control)])
                .expect("earlier read");
        }
    }

    #[test]
    fn retained_lambda_keeps_call_order_diagnostic() {
        // compiler.md §405 rule 2: one driver check covers two calls and a retained lambda.
        let source = "function invoke(f: () => i32): i32 { return f(); }\nconst held: () => i32 = (): i32 => LATER;\nconst a: i32 = invoke((): i32 => 1);\nconst b: i32 = invoke(held);\nconst LATER: i32 = 7;\nexport function main(): void {}";
        let errors = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
            .expect_err("retained lambda reads later global");
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, crate::RuleCode::S100);
        assert_eq!(errors[0].pos.line, 4);
        assert_eq!(errors[0].pos.col, 16);
        assert_eq!(
            errors[0].message,
            "`LATER` is accessed before its declaration, through `invoke` -> an indirect call"
        );
    }

    #[test]
    fn indirect_chain_has_linear_flow_cost() {
        // compiler.md §400 rules 1 and 2: two driver checks cover 300 constants.
        fn visits(count: usize) -> usize {
            super::VISITS.with(|value| value.set(0));
            crate::check_program(&[crate::SourceFile::entry(
                "main.ts",
                indirect_chain(count) + "export function main(): void {}",
            )])
            .expect("valid chain");
            super::VISITS.with(|value| value.get())
        }
        let small = visits(100);
        let large = visits(200);
        eprintln!("indirect solver source visits: 100={small}, 200={large}");
        assert!(small > 0);
        assert!(large * 10 <= small * 22);
    }

    #[test]
    fn indirect_chain_keeps_parameter_call_diagnostic() {
        // compiler.md §400 rules 3 and 4: four driver checks cover at most 50 constants each.
        let tail = "function read(f: () => i32): i32 { return f(); }\nconst result: i32 = read((): i32 => LATER);\nconst LATER: i32 = 7;\nexport function main(): void {}";
        let mut baseline = None;
        for count in [0, 50] {
            let prefix = if count == 0 {
                String::new()
            } else {
                indirect_chain(count)
            };
            let lines = prefix.lines().count() as u32;
            let errors =
                crate::check_program(&[crate::SourceFile::entry("main.ts", prefix.clone() + tail)])
                    .expect_err("later read");
            assert_eq!(errors.len(), 1);
            let error = &errors[0];
            assert_eq!(error.code, crate::RuleCode::S100);
            let diagnostic = (
                error.code,
                error.pos.line - lines,
                error.pos.col,
                error.message.clone(),
            );
            if let Some(expected) = &baseline {
                assert_eq!(&diagnostic, expected);
            } else {
                assert!(error.message.contains("indirect call"));
                baseline = Some(diagnostic);
            }
            let control = "const LATER: i32 = 7;\n".to_string()
                + &tail.replace("const LATER: i32 = 7;\n", "");
            crate::check_program(&[crate::SourceFile::entry("main.ts", prefix + &control)])
                .expect("earlier read");
        }
    }

    #[test]
    fn parameter_updates_revisit_recursive_calls() {
        // compiler.md §400 rules 1 and 3: two driver checks cover a recursive parameter cycle.
        parameter_update_diagnostic(
            "function pa(f: () => i32, n: i32): i32 { if (n <= 0) { return f(); } return pb(f, n - 1); }\nfunction pb(f: () => i32, n: i32): i32 { return pa(f, n - 1); }\nconst a: i32 = pa((): i32 => 1, 3);\nconst b: i32 = pb((): i32 => LATER, 3);\n",
            4,
        );
    }

    #[test]
    fn parameter_updates_revisit_forwarded_calls() {
        // compiler.md §400 rules 1 and 3: two driver checks cover three parameter transfers.
        parameter_update_diagnostic(
            "function run(f: () => i32): i32 { return f(); }\nfunction mid(f: () => i32): i32 { return run(f); }\nfunction top(f: () => i32): i32 { return mid(f); }\nconst a: i32 = run((): i32 => 1);\nconst b: i32 = mid((): i32 => 2);\nconst c: i32 = top((): i32 => LATER);\n",
            6,
        );
    }

    fn parameter_update_diagnostic(prefix: &str, line: u32) {
        let source = format!("{prefix}const LATER: i32 = 5;\nexport function main(): void {{}}");
        let errors = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
            .expect_err("later parameter read");
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, crate::RuleCode::S100);
        assert_eq!(errors[0].pos.line, line);
        let control = format!("const LATER: i32 = 5;\n{prefix}export function main(): void {{}}");
        crate::check_program(&[crate::SourceFile::entry("main.ts", control)])
            .expect("earlier parameter read");
    }

    #[test]
    fn constant_chain_has_linear_flow_cost() {
        // compiler.md §382 rules 1 and 2: cost is two checks and two route scans, with 300 constants in total.
        fn visits(count: usize) -> usize {
            let source = chain(count) + "export function main(): void {}";
            let module = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
                .expect("the chain reads earlier constants");
            let mut roots = Vec::new();
            let mut scan = ModuleRouteScan::default();
            for global in &module.globals {
                scan.flow.globals.insert(
                    global.symbol.clone(),
                    ModuleEffectScanner::new(&module.classes).values(&global.init),
                );
                let mut scanner = ModuleEffectScanner::new(&module.classes);
                scanner.expr(&global.init);
                roots.push(scanner.effects);
            }
            scan.flow.preload_escapes(roots.iter());
            for root in &roots {
                scan.resolve(root, &HashMap::new()).expect("valid roots");
            }
            scan.flow.source_visits
        }
        let small = visits(100);
        let large = visits(200);
        eprintln!("solver source visits: 100={small}, 200={large}");
        assert!(large * 10 <= small * 22);
        assert_eq!((small, large), (0, 0));
    }

    #[test]
    fn a_chain_keeps_the_indirect_call_diagnostic() {
        // compiler.md §382 rules 3 and 4: cost is four checks, with at most 50 constants per check.
        let tail = "const callback: () => i32 = (): i32 => LATER;\nconst result: i32 = callback();\nconst LATER: i32 = 7;\nexport function main(): void {}";
        let mut baseline = None;
        for count in [0, 50] {
            let source = chain(count) + tail;
            let errors = crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
                .expect_err("the callback reads a later global");
            assert_eq!(errors.len(), 1);
            let error = &errors[0];
            assert_eq!(error.code, crate::RuleCode::S100);
            let diagnostic = (
                error.code,
                error.pos.line - count as u32,
                error.pos.col,
                error.message.clone(),
            );
            if let Some(expected) = &baseline {
                assert_eq!(&diagnostic, expected);
            } else {
                assert!(error.message.contains("an indirect call"));
                baseline = Some(diagnostic);
            }
            let control = tail.replace("const LATER: i32 = 7;\n", "");
            let source = chain(count) + "const LATER: i32 = 7;\n" + &control;
            crate::check_program(&[crate::SourceFile::entry("main.ts", source)])
                .expect("the callback reads an earlier global");
        }
    }
}
