//! Interpreter profile tests compare corpus output and declared trap sites with their goldens.

use super::*;

const FULL_INTERPRETER_SWEEP_ENV: &str = "SUBSCRIPT_FULL_INTERPRETER_SWEEP";

/// Reachable trap semantics kept in the debug profile beside the accepted
/// subset. Each entry proves both the trap kind/site and trap-stop stdout.
#[cfg(debug_assertions)]
const DEBUG_INTERPRETER_TRAPS: &[(&str, &str, &str, u32, u32)] = &[
    ("t137-lambda-default-index-owner", "compiler.md §440 rule 5 owner index scope", "index-out-of-bounds", 14, 34),
    ("t131-json-nullable-value-class-non-finite", "§427 nullable JSON value", "json-non-finite-number", 14, 9),
    ("t127-json-shared-helper-non-finite", "§426 shared JSON caller", "json-non-finite-number", 13, 9),
    ("t128-json-shared-helper-cycle", "§426 shared JSON caller", "json-cycle", 12, 9),
    ("t129-json-shared-helper-child-fault", "§426 shared JSON caller", "json-non-finite-number", 17, 9),
    ("t130-json-shared-helper-parse-uncaught", "§426 shared JSON caller", "uncaught-exception", 13, 13),

    ("t110-pad-start-cut-inside-sequence", "compiler.md §191 padStart cut inside a sequence", "string-slice", 13, 23),
    ("t125-double-free-closure-q6", "compiler.md §423 second free", "double-delete", 13, 3),
    ("t126-regex-test-after-free-q6", "compiler.md §423 regex after free", "use-after-delete", 12, 3),
    ("t121-double-free-array-q6", "compiler.md §358 rule 7 a second free of an array", "double-delete", 12, 3),
    ("t122-element-read-after-free-q6", "compiler.md §358 rule 7 an element read after the free", "use-after-delete", 12, 12),
    ("t123-scalar-bytes-range", "compiler.md §360 rule 7 a scalar byte read past the array", "index-out-of-bounds", 10, 22),
    ("t111-pad-end-cut-inside-sequence", "compiler.md §191 padEnd cut inside a sequence", "string-slice", 13, 23),
    ("t112-enum-switch-non-member-value", "compiler.md §200.1 rule 2 a non-member value reaches the switch trap", "unreachable-reached", 20, 3),
    ("t105-dropped-generator-break", "break releases the failed task through its generator", "uncaught-exception", 12, 39),
    ("t109-generator-close-throws", "a generator close finalizer traps at its throw", "uncaught-exception", 11, 13),
    ("t106-dropped-generator-local", "the block exit releases the failed task through its generator", "uncaught-exception", 12, 39),
    ("t102-zero-length-store", "a clear releases a failed element", "uncaught-exception", 10, 40),
    ("t101-unused-coroutine-parameter", "an unused parameter stays rooted until completion", "uncaught-exception", 19, 79),
    ("t102-generator-parameter", "a generator parameter stays rooted until completion", "uncaught-exception", 24, 5),
    ("t103-unstarted-generator-parameter", "an unstarted generator roots its unused parameter", "uncaught-exception", 22, 5),
    ("t104-coroutine-closure-environment", "a closure environment stays rooted until completion", "uncaught-exception", 21, 61),
    ("t100-conditional-await-collect", "a suspend parameter does not root the previous loop holder", "uncaught-exception", 17, 5),
    ("t99-loop-result-collect", "an unfinished loop call does not root its previous result", "uncaught-exception", 13, 3),
    ("t87-discarded-counted-shift", "counted removal releases a failed element", "uncaught-exception", 10, 40),
    ("t88-parameter-counted-pop", "counted parameter removal releases a failed element", "uncaught-exception", 10, 40),
    ("t89-counted-array-completion", "completion release frees the failed element", "uncaught-exception", 10, 40),
    ("t90-nested-counted-array", "nested holder release frees the failed element", "uncaught-exception", 10, 40),
    ("t91-fixed-counted-array", "inline holder release frees the failed element", "uncaught-exception", 10, 40),
    ("t92-counted-generator-holder", "result holder release frees the failed element", "uncaught-exception", 10, 40),
    ("t80-generator-done-wire-alias", "compiler.md §145 wire zero excludes zero", "generator-done-value", 21, 18),
    ("t81-generator-done-fixed-wire-alias", "compiler.md §145 inline wire zero", "generator-done-value", 15, 15),
    ("t77-generator-done-fixed-reference", "compiler.md §145 inline reference", "generator-done-value", 15, 15),
    ("t78-generator-done-string", "compiler.md §145 null string", "generator-done-value", 14, 23),
    ("t75-generator-done-value-member", "compiler.md §145 reference read", "generator-done-value", 16, 20),
    ("t76-generator-done-value-store", "compiler.md §145 reference escape", "generator-done-value", 16, 20),
    ("t72-narrowing-boundary-getter", "getter clears the boundary box", "null-narrowing", 13, 44),
    ("t68-narrowing-accessor-compound", "getter changes the narrowed field", "null-narrowing", 13, 34),
    ("t69-narrowing-static-accessor-compound", "static getter changes the narrowed field", "null-narrowing", 13, 34),
    ("t70-narrowing-optional-getter", "optional getter changes the narrowed field", "null-narrowing", 17, 16),
    ("t71-narrowing-destructuring-getter", "destructuring getter changes the narrowed field", "null-narrowing", 16, 16),
    (
        "t63-exception-leaves-async",
        "an exception that leaves a host-kicked async export becomes the uncaught-exception trap there",
        "uncaught-exception",
        16,
        5,
    ),
    (
        "t66-unobserved-async-exception",
        "a handle whose unobserved exception reaches a zero count traps at the throw position",
        "uncaught-exception",
        9,
        3,
    ),
    (
        "t67-exception-exit-releases-its-handle",
        "an exception exit releases an unobserved failed handle",
        "uncaught-exception",
        8,
        40,
    ),
    (
        "t64-exception-leaves-generator",
        "an exception that leaves a generator body becomes the uncaught-exception trap there",
        "uncaught-exception",
        10,
        7,
    ),
    (
        "t61-uncaught-exception",
        "an exception no handler catches becomes the uncaught-exception trap at the throw",
        "uncaught-exception",
        9,
        5,
    ),
    (
        "t62-hook-raises-during-exit",
        "a dispose hook that raises while an exception is pending traps at its binding",
        "dispose-raised-during-exit",
        26,
        9,
    ),
    (
        "t08-div-zero-expression",
        "integer division-by-zero check in expression position",
        "division-by-zero",
        10,
        25,
    ),
    (
        "t16-array-write-oob",
        "checked dynamic-array write address and stop-before-write behavior",
        "index-out-of-bounds",
        11,
        3,
    ),
    (
        "t17-fixed-array-read-oob",
        "checked fixed-array read uses its captured element count",
        "index-out-of-bounds",
        8,
        10,
    ),
    (
        "t18-fixed-array-write-oob",
        "checked fixed-array write traps before its store",
        "index-out-of-bounds",
        8,
        3,
    ),
    (
        "t27-dynamic-value-field-write-oob",
        "materialized dynamic value-field place retains the index site",
        "index-out-of-bounds",
        25,
        3,
    ),
    (
        "t47-unreachable-reached",
        "explicit unreachable terminator and trap-stop behavior",
        "unreachable-reached",
        10,
        3,
    ),
    (
        "t52-static-map-callback-fault",
        "static map callback direct-call trap and stop behavior",
        "index-out-of-bounds",
        9,
        18,
    ),
    (
        "t53-value-map-callback-fault",
        "function-value map callback intrinsic trap and stop behavior",
        "index-out-of-bounds",
        9,
        18,
    ),
    (
        "t54-async-start-fault",
        "async body traps at the call before the caller continues",
        "unreachable-reached",
        9,
        3,
    ),
    (
        "t55-async-trap-after-settled-await",
        "async body traps inside the checkpoint that runs its continuation",
        "unreachable-reached",
        15,
        3,
    ),
];

fn interpreter_entries() -> Vec<(String, subscript_compiler::language_reference::CorpusHeader)> {
    let accept = corpus::corpus_accept();
    corpus::entry_ids(&accept)
        .into_iter()
        .map(|id| {
            let path = if accept.join(&id).is_dir() {
                accept.join(&id).join("main.ts")
            } else {
                accept.join(format!("{id}.ts"))
            };
            let source = std::fs::read_to_string(&path).expect("read corpus header");
            let header = subscript_compiler::language_reference::parse_header(&path, &source)
                .unwrap_or_else(|error| panic!("{error}"));
            (id, header)
        })
        .collect()
}

fn interpreter_skip_line(debug: bool, full_sweep: bool, runnable_count: usize) -> Option<String> {
    (!debug && !full_sweep).then(|| {
        format!(
            "gate-skip: lir_interpreter_profile_matches_corpus_goldens release omits {runnable_count} runnable entries; set {FULL_INTERPRETER_SWEEP_ENV}=1 for the full sweep"
        )
    })
}

#[test]
fn interpreter_skip_line_is_declared() {
    assert_eq!(
        interpreter_skip_line(false, false, 3).as_deref(),
        Some("gate-skip: lir_interpreter_profile_matches_corpus_goldens release omits 3 runnable entries; set SUBSCRIPT_FULL_INTERPRETER_SWEEP=1 for the full sweep")
    );
    assert_eq!(interpreter_skip_line(true, false, 3), None);
    assert_eq!(interpreter_skip_line(false, true, 3), None);
    assert_eq!(interpreter_skip_line(true, true, 3), None);
}

#[test]
fn lir_interpreter_profile_matches_corpus_goldens() {
    let started = std::time::Instant::now();
    let accept = corpus::corpus_accept();
    let entries = interpreter_entries();
    let runnable = entries
        .iter()
        .filter(|(_, header)| header.interpreter_exclusion.is_none())
        .collect::<Vec<_>>();
    let excluded_count = entries.len() - runnable.len();

    if let Some(line) = interpreter_skip_line(
        cfg!(debug_assertions),
        std::env::var_os(FULL_INTERPRETER_SWEEP_ENV).is_some(),
        runnable.len(),
    ) {
        use std::io::Write;
        // Start a new line after any test harness prefix, outside its capture.
        writeln!(std::io::stdout().lock(), "\n{line}").expect("write the gate skip line");
        return;
    }

    let selected = runnable
        .iter()
        .filter(|(id, header)| {
            if cfg!(debug_assertions) && header.benchmark {
                use std::io::Write;
                writeln!(
                    std::io::stdout().lock(),
                    "\ngate-skip: lir_interpreter_profile_matches_corpus_goldens debug omits {id}: cost: benchmark"
                )
                .expect("write the gate skip line");
                false
            } else {
                true
            }
        })
        .map(|(id, _)| id.as_str())
        .collect::<Vec<_>>();
    eprintln!(
        "interpreter selection: {} runnable, {} selected",
        runnable.len(),
        selected.len()
    );

    // One entry per work item. The worker returns the entry's finding, if
    // it has one; this thread counts and asserts.
    let results = pool::map_in_order(&selected, |id: &&str| {
        let id = *id;
        let module = lower_entry(&accept, id);
        let golden = corpus::golden_bytes(&accept, id);
        match interpret(&module) {
            Ok(output) if output == golden => None,
            Ok(output) => Some(format!(
                "{id}: output mismatch\n  interpreter: {:?}\n  golden:      {:?}",
                String::from_utf8_lossy(&output),
                String::from_utf8_lossy(&golden)
            )),
            Err(error) => Some(format!(
                "{id}: interpreter error: {error}\n  interpreter: {:?}\n  golden:      {:?}",
                String::from_utf8_lossy(error.output()),
                String::from_utf8_lossy(&golden)
            )),
        }
    });
    let ran = results.len();
    let matched = results.iter().filter(|finding| finding.is_none()).count();
    let findings = results.into_iter().flatten().collect::<Vec<_>>();
    assert!(
        findings.is_empty(),
        "interpreter {profile} corpus: {ran} run, {matched} matched, {} findings, {} declared exclusions\n{}",
        findings.len(),
        excluded_count,
        findings.join("\n"),
        profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
    eprintln!(
        "interpreter {profile} corpus: {ran} run, {matched} matched, {} declared exclusions, {:.3} s",
        excluded_count,
        started.elapsed().as_secs_f64(),
        profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
}

#[cfg(debug_assertions)]
#[test]
fn lir_interpreter_debug_subset_traps_at_declared_sites() {
    let trap = trap_corpus::corpus_trap();
    let entries = trap_corpus::trap_ids(&trap);
    for (id, reason, expected_kind, expected_line, expected_column) in DEBUG_INTERPRETER_TRAPS {
        assert!(!reason.trim().is_empty(), "debug trap {id} has no reason");
        assert!(
            entries.iter().any(|entry| entry == id),
            "debug trap subset {id} has no trap corpus entry"
        );
        let sources = trap_corpus::trap_sources(&trap, id);
        let hir = check_program(&sources)
            .unwrap_or_else(|diagnostics| panic!("{id}: checker rejected: {diagnostics:?}"));
        let module =
            lower_module(&hir).unwrap_or_else(|error| panic!("{id}: lower failed: {error}"));
        let mut config = subscript_codegen::interpreter::InterpretConfig::default();
        config.freed_handle_diagnostics = trap_corpus::freed_handle_diagnostic(id);
        let error = subscript_codegen::interpreter::interpret_configured(&module, config)
            .expect_err("debug trap entry must trap");
        assert_eq!(
            error.output(),
            trap_corpus::trap_expected(&trap, id),
            "{id}: pre-trap stdout differs from the golden"
        );
        let subscript_codegen::interpreter::InterpretError::Execution { source, .. } = error else {
            panic!("{id}: interpreter did not preserve pre-trap execution output");
        };
        let subscript_codegen::interpreter::InterpretError::Trap { kind, pos, .. } = *source else {
            panic!("{id}: interpreter did not report a semantic trap");
        };
        assert_eq!(kind, *expected_kind, "{id}: wrong trap kind");
        assert_eq!(pos.file, format!("{id}.ts"), "{id}: wrong trap file");
        assert_eq!(pos.line, *expected_line, "{id}: wrong trap line");
        assert_eq!(pos.col, *expected_column, "{id}: wrong trap column");
    }
}
