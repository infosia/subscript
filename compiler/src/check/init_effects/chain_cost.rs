//! Checks for compiler.md §382 rules 1 to 4.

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
