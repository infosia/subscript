//! compiler.md §424: deterministic guards for lookup use and construction.
//! Cost: each test scans two source trees; measured costs are recorded below.
type Tokens = Vec<(String, usize)>;
type Sources = Vec<(String, Tokens)>;

use std::{collections::BTreeMap, fs, path::Path};

// Tokens retain line numbers. Comments and strings are skipped. Files named
// tests.rs, *_tests.rs and files under tests/ are excluded; #[cfg(test)] items
// (inline modules or out-of-line declarations) are skipped by balanced braces.
fn tokens(source: &str) -> Vec<(String, usize)> {
    let b = source.as_bytes();
    let (mut i, mut line) = (0, 1);
    let mut out = Vec::new();
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            line += usize::from(b[i] == b'\n');
            i += 1;
            continue;
        }
        if source[i..].starts_with("//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if source[i..].starts_with("/*") {
            i += 2;
            let mut depth = 1;
            while i < b.len() && depth > 0 {
                if source[i..].starts_with("/*") {
                    depth += 1;
                    i += 2;
                } else if source[i..].starts_with("*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    line += usize::from(b[i] == b'\n');
                    i += source[i..].chars().next().unwrap().len_utf8();
                }
            }
            continue;
        }
        // A char literal is distinct from a lifetime such as 'a.
        if b[i] == b'\'' {
            let mut end = i + 1;
            if b.get(end) == Some(&b'\\') {
                end += 2;
                if b.get(end) == Some(&b'{') {
                    while end < b.len() && b[end] != b'}' {
                        end += 1;
                    }
                    end += 1;
                }
            } else if end < b.len() {
                end += source[end..].chars().next().unwrap().len_utf8();
            }
            if b.get(end) == Some(&b'\'') {
                line += source[i..=end]
                    .bytes()
                    .filter(|&byte| byte == b'\n')
                    .count();
                i = end + 1;
                continue;
            }
        }
        if b[i] == b'r' {
            let mut quote = i + 1;
            while b.get(quote) == Some(&b'#') {
                quote += 1;
            }
            if b.get(quote) == Some(&b'"') {
                let closing = format!("\"{}", "#".repeat(quote - i - 1));
                let end = source[quote + 1..]
                    .find(&closing)
                    .map_or(b.len(), |n| quote + 1 + n + closing.len());
                line += source[i..end].bytes().filter(|&byte| byte == b'\n').count();
                i = end;
                continue;
            }
        }
        if b[i] == b'"' {
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    line += usize::from(b.get(i + 1) == Some(&b'\n'));
                    i += 2;
                } else if b[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    line += usize::from(b[i] == b'\n');
                    i += 1;
                }
            }
            continue;
        }
        let start = i;
        if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
        } else {
            i += source[i..].chars().next().unwrap().len_utf8();
        }
        out.push((source[start..i].to_owned(), line));
    }
    let mut production = Vec::new();
    let mut i = 0;
    while i < out.len() {
        if out[i..]
            .iter()
            .take(7)
            .map(|t| t.0.as_str())
            .eq(["#", "[", "cfg", "(", "test", ")", "]"])
        {
            i += 7;
            let mut groups = 0;
            while i < out.len() {
                match out[i].0.as_str() {
                    "(" | "[" => groups += 1,
                    ")" | "]" => groups -= 1,
                    "{" | ";" | "," if groups == 0 => break,
                    _ => {}
                }
                i += 1;
            }
            if i < out.len() && out[i].0 == "{" {
                let mut depth = 1;
                i += 1;
                while i < out.len() && depth > 0 {
                    match out[i].0.as_str() {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
            } else {
                i += 1;
            }
        } else {
            production.push(out[i].clone());
            i += 1;
        }
    }
    production
}
fn sources() -> Sources {
    fn walk(root: &Path, dir: &Path, out: &mut Sources) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if name == "tests" || name == "tests.rs" || name.ends_with("_tests.rs") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push((
                    path.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    tokens(&fs::read_to_string(&path).unwrap()),
                ));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut out = Vec::new();
    for dir in ["compiler/src", "codegen/src"] {
        walk(root, &root.join(dir), &mut out);
    }
    // Resolve out-of-line cfg(test) modules too, including #[path] overrides.
    let mut excluded = Vec::new();
    for (file, _) in &out {
        let path = root.join(file);
        let source = fs::read_to_string(&path).unwrap();
        let mut test = false;
        let mut override_path = None;
        for line in source.lines().map(str::trim) {
            if line == "#[cfg(test)]" {
                test = true;
                continue;
            }
            if !test || line.is_empty() || line.starts_with("//") {
                continue;
            }
            if line.starts_with("#[path =") {
                override_path = line.split('"').nth(1).map(str::to_owned);
                continue;
            }
            if let Some(module) = line.strip_prefix("mod ").and_then(|s| s.strip_suffix(';')) {
                let parent = path.parent().unwrap();
                if let Some(relative) = override_path.take() {
                    excluded.push(parent.join(relative));
                } else {
                    let stem = path.file_stem().unwrap().to_str().unwrap();
                    let base = if matches!(stem, "mod" | "lib" | "main") {
                        parent.to_path_buf()
                    } else {
                        parent.join(stem)
                    };
                    excluded.push(base.join(format!("{module}.rs")));
                    excluded.push(base.join(module));
                }
            }
            test = false;
        }
    }
    out.retain(|(file, _)| {
        !excluded
            .iter()
            .any(|path| root.join(file).starts_with(path))
    });
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
fn list(name: &str) -> bool {
    matches!(
        name,
        "classes"
            | "constructor"
            | "functions"
            | "methods"
            | "foreign_functions"
            | "foreign_defs"
            | "foreign_fns"
    )
}

// Track brace scopes so closures inherit their containing fn and nested fn
// items temporarily replace it. A declaration ending in `;` has no body.
fn enclosing_functions<'a>(t: &[&'a str]) -> Vec<&'a str> {
    let mut scopes = vec!["<outside fn>"];
    let mut pending = None;
    let mut functions = Vec::with_capacity(t.len());
    for (i, token) in t.iter().enumerate() {
        functions.push(*scopes.last().unwrap());
        match *token {
            "fn" if t
                .get(i + 1)
                .is_some_and(|name| name.chars().all(|c| c.is_alphanumeric() || c == '_')) =>
            {
                pending = Some(t[i + 1])
            }
            "{" => scopes.push(pending.take().unwrap_or(*scopes.last().unwrap())),
            "}" => {
                scopes.pop();
            }
            ";" => pending = None,
            _ => {}
        }
    }
    functions
}

/// Cost: source scan only; measured 0.69 seconds in debug (including function scopes and counts).
#[test]
fn linear_searches_are_reviewed() {
    let start = std::time::Instant::now();
    let mut sites = BTreeMap::<String, Vec<String>>::new();
    for (file, tokens) in sources() {
        let t: Vec<_> = tokens.iter().map(|t| t.0.as_str()).collect();
        let functions = enclosing_functions(&t);
        // Propagate list aliases to a fixed point, including aliases of aliases.
        let mut aliases = BTreeMap::new();
        loop {
            let before = aliases.len();
            for i in 0..t.len() {
                if t[i] != "let" {
                    continue;
                }
                let name = i + 1 + usize::from(t.get(i + 1) == Some(&"mut"));
                let end = (name..t.len()).find(|&j| t[j] == ";").unwrap_or(t.len());
                if let Some(eq) = (name..end).find(|&j| t[j] == "=") {
                    let rhs = &t[eq + 1..end];
                    let rhs = rhs.strip_prefix(&["&"]).unwrap_or(rhs);
                    let rhs = rhs.strip_prefix(&["mut"]).unwrap_or(rhs);
                    let rhs = rhs.strip_suffix(&[".", "clone", "(", ")"]).unwrap_or(rhs);
                    if !rhs.is_empty()
                        && rhs.iter().enumerate().all(|(i, token)| {
                            if i % 2 == 1 {
                                *token == "."
                            } else {
                                token.chars().all(|c| c.is_alphanumeric() || c == '_')
                            }
                        })
                        && rhs
                            .last()
                            .is_some_and(|name| list(name) || aliases.contains_key(name))
                    {
                        let source = *rhs.last().unwrap();
                        let canonical = aliases.get(source).copied().unwrap_or(source);
                        aliases.insert(t[name], canonical);
                    }
                }
            }
            if before == aliases.len() {
                break;
            }
        }
        for i in 0..t.len() {
            if !list(t[i]) && !aliases.contains_key(t[i]) {
                continue;
            }
            if i > 0 && list(t[i]) && t[i - 1] != "." && !aliases.contains_key(t[i]) {
                continue;
            }
            let mut j = i + 1;
            // Permit indexing and borrowing between the list and iter().
            if t.get(j) == Some(&"[") {
                while j < t.len() && t[j] != "]" {
                    j += 1;
                }
                j += 1;
            }
            if t.get(j..j + 5) != Some(&[".", "iter", "(", ")", "."][..]) {
                continue;
            }
            j += 5;
            // Iterator adaptors before the search have balanced argument lists.
            loop {
                if j >= t.len() {
                    break;
                }
                if matches!(
                    t[j],
                    "find" | "position" | "any" | "rposition" | "find_map" | "filter"
                ) {
                    let key = format!(
                        "{file}:{}:{}:{}",
                        functions[i],
                        aliases.get(t[i]).copied().unwrap_or(t[i]),
                        t[j]
                    );
                    sites
                        .entry(key)
                        .or_default()
                        .push(format!("{file}:{}", tokens[i].1));
                    break;
                }
                if t.get(j + 1) != Some(&"(") {
                    break;
                }
                j += 2;
                let mut depth = 1;
                while j < t.len() && depth > 0 {
                    match t[j] {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if t.get(j) != Some(&".") {
                    break;
                }
                j += 1;
            }
        }
    }
    let mut failures = Vec::new();
    for &(file, function, list, operation, count, reason) in ALLOW {
        assert!(!reason.is_empty());
        let key = format!("{file}:{function}:{list}:{operation}");
        match sites.remove(&key) {
            None => failures.push(format!("stale allow row: {key} (expected {count})")),
            Some(lines) if lines.len() != count => failures.push(format!(
                "unreviewed linear search count: {key}: expected {count}, found {}: {}",
                lines.len(),
                lines.join(", ")
            )),
            Some(_) => {}
        }
    }
    for (key, lines) in sites {
        failures.push(format!(
            "unreviewed linear search: {key}: {}",
            lines.join(", ")
        ));
    }
    eprintln!("linear search scan: {:?}", start.elapsed());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const ALLOW: &[(&str, &str, &str, &str, usize, &str)] = &[
    (
        "codegen/src/cemit/emitter.rs",
        "has_closure_environments",
        "functions",
        "any",
        1,
        "Closure environment presence is a module-wide emission fact.",
    ),
    (
        "codegen/src/cemit/emitter.rs",
        "emit",
        "functions",
        "filter",
        1,
        "Emission selects all free functions and referenced helpers.",
    ),
    (
        "codegen/src/cemit/emitter.rs",
        "emit",
        "foreign_functions",
        "filter",
        1,
        "Emission filters foreign headers for deduplication.",
    ),
    (
        "codegen/src/cemit/emitter.rs",
        "emit",
        "foreign_functions",
        "any",
        1,
        "Emission detects foreign half-precision results for the header preamble.",
    ),
    (
        "codegen/src/cemit/emitter.rs",
        "emit_prototypes",
        "functions",
        "filter",
        1,
        "Emission enumerates borrowed lambda wrappers.",
    ),
    (
        "codegen/src/lir/collection_poll.rs",
        "of_module",
        "functions",
        "filter",
        1,
        "Polling enumerates all generator bodies.",
    ),
    (
        "codegen/src/lower/host_entries.rs",
        "reserve_slots",
        "functions",
        "filter",
        1,
        "Host entry lowering enumerates free functions.",
    ),
    (
        "codegen/src/reload.rs",
        "declaration_hash",
        "methods",
        "filter",
        1,
        "Reload enumerates non-instance methods.",
    ),
    (
        "codegen/src/reload.rs",
        "declaration_hash",
        "functions",
        "filter",
        2,
        "Reload enumerates non-instance free functions. Reload counts declarations with the same display name for diagnostics.",
    ),
    (
        "codegen/src/reload/instances.rs",
        "signatures",
        "functions",
        "filter",
        1,
        "Reload enumerates all instance functions.",
    ),
    (
        "compiler/src/check/expr/entry.rs",
        "embedded_header_projection",
        "foreign_defs",
        "any",
        1,
        "Nullable validation checks every foreign parameter type.",
    ),
    (
        "compiler/src/check/init_effects.rs",
        "module_initializer_diagnostics",
        "functions",
        "filter",
        2,
        "Initializer effects enumerate generator functions. Initializer diagnostics enumerate functions with parameter defaults.",
    ),
    (
        "compiler/src/check/init_effects.rs",
        "module_initializer_diagnostics",
        "methods",
        "filter",
        1,
        "Initializer effects enumerate generator methods.",
    ),
    (
        "compiler/src/check/nullable_alias.rs",
        "represent",
        "functions",
        "filter",
        1,
        "Nullable validation enumerates async declarations.",
    ),
    (
        "compiler/src/check/pipeline.rs",
        "run_with_effects",
        "functions",
        "filter",
        1,
        "Module construction collects every synthesized helper.",
    ),
    (
        "compiler/src/hir/sites.rs",
        "trap_sites_with_lookup",
        "foreign_fns",
        "any",
        1,
        "Trap facts check every foreign parameter for nullable boundary types.",
    ),
    ("codegen/src/cemit.rs", "render_allocation_metadata_definitions", "classes", "filter", 1, "Once per module, each class compares its name against all module classes to select allocation metadata."),
    ("codegen/src/cemit/emitter.rs", "emit", "classes", "any", 1, "Once per module emission, unless foreign signatures already require half helpers, this scans classes through the first boundary class with a half field."),
    ("codegen/src/cemit/graph.rs", "emit_instruction", "classes", "find", 1, "For each host completion, this scans classes through the first Error class."),
    ("codegen/src/lir/async_defaults.rs", "default_error_type", "classes", "position", 1, "For each async call with a default that can raise, this scans classes through Error."),
    ("codegen/src/lir/completion.rs", "c_result_layout", "classes", "find", 1, "For each host completion whose C result is not a scalar that `c_kind` knows, this scans at most all module classes through the boundary class with the requested name."),
    ("codegen/src/lir/completion.rs", "host_completion_kind", "classes", "find", 1, "For each lowered host completion, this scans classes through Error."),
    ("codegen/src/lir/completion.rs", "verify_host_completion", "classes", "find", 1, "For each verified host completion, this scans classes through Error."),
    ("codegen/src/lir/using.rs", "lower_finalizer_exception", "classes", "find", 1, "For each finalizer with an exception edge, this scans classes through Error."),
    ("codegen/src/reload.rs", "declaration_hash", "classes", "filter", 1, "Once per module hash, each class compares names against all module classes."),
    ("compiler/src/check/expr/entry.rs", "embedded_header_projection", "classes", "any", 1, "For each boundary value class field expression, this scans at most all classes for an embedded header link."),
    ("compiler/src/check/interface.rs", "declares_interface", "classes", "find", 1, "For each type argument with an interface constraint, this scans only the implements class list through the matching class."),
    ("compiler/src/check/nullable_alias.rs", "represent", "classes", "filter", 1, "Once per module representation pass, this filters all descriptor classes."),
    ("compiler/src/check/type_rules.rs", "type_name", "classes", "any", 1, "On diagnostic paths, for each new generic or `Promise.resolve` helper instance, and for the type labels of `JSON.parse` and its validators, this scans at most all classes."),
    ("compiler/src/hir/sites.rs", "trap_sites_with_lookup", "classes", "any", 1, "For each field-read argument of a foreign call whose parameter is a nullable value class, this scans at most all classes."),
];

/// compiler.md §424: a dependency's cfg(test) counter is absent when codegen
/// links the compiler, so guard the exact production constructor call counts.
/// Cost: source scan only; measured 0.57 seconds in debug.
#[test]
fn table_constructor_calls_are_reviewed() {
    let mut calls = BTreeMap::new();
    for (file, tokens) in sources() {
        let t: Vec<_> = tokens.iter().map(|t| t.0.as_str()).collect();
        // The two local symbol indices and the incremental foreign-completion
        // set use collection constructors rather than named lookup types.
        for (i, token) in t.iter().enumerate() {
            if matches!(
                *token,
                "function_indices" | "method_positions" | "field_definitions"
            ) && i > 0
                && t[i - 1] == "mut"
            {
                *calls.entry(format!("{file}:{token}")).or_insert(0) += 1;
            }
            if *token == "foreign_completion_names"
                && t.get(i + 1) == Some(&":")
                && t.get(i + 2) == Some(&"HashSet")
                && t.get(i + 5) == Some(&"new")
            {
                *calls
                    .entry(format!("{file}:foreign_completion_names"))
                    .or_insert(0) += 1;
            }
        }
        for (i, token) in t.iter().enumerate() {
            if *token == "closure_environment_layout"
                && t.get(i + 1) == Some(&"(")
                && i > 0
                && !matches!(t[i - 1], "fn" | ".")
            {
                *calls
                    .entry(format!("{file}:closure_environment_layout"))
                    .or_insert(0) += 1;
            }
        }
        for w in t.windows(5) {
            if matches!(w[0], "MethodBodies" | "FieldDefinitions")
                && matches!(
                    &w[1..],
                    [":", ":", "of_module", "("] | [":", ":", "of_classes", "("]
                )
            {
                *calls.entry(format!("{file}:{}", w[0])).or_insert(0) += 1;
            }
            if matches!(
                w[0],
                "FunctionLookup" | "FunctionIndex" | "FunctionTables" | "ModuleEffectScanner"
            ) && w[1..] == [":", ":", "new", "("]
            {
                *calls.entry(format!("{file}:{}", w[0])).or_insert(0) += 1;
            }
        }
    }
    let expected = BUILDS
        .iter()
        .map(|(file, count, reason)| {
            assert!(!reason.is_empty());
            ((*file).to_owned(), *count)
        })
        .collect();
    assert_eq!(calls, expected, "unreviewed table constructor calls");
}
const BUILDS: &[(&str, usize, &str)] = &[
    (
        "codegen/src/lower/mod.rs:field_definitions",
        1,
        "One field index per JIT lowering.",
    ),
    (
        "codegen/src/lir.rs:FieldDefinitions",
        1,
        "One field index per verification.",
    ),
    (
        "codegen/src/lir/lowering.rs:FieldDefinitions",
        1,
        "One field index per lowering, extended for environments.",
    ),
    (
        "codegen/src/lower/func.rs:closure_environment_layout",
        2,
        "Two lazy initialization sites share one cell per lowering.",
    ),
    (
        "compiler/src/check/host_entries.rs:function_indices",
        1,
        "One symbol index for host-entry population.",
    ),
    (
        "compiler/src/check/undefined_spelling.rs:function_indices",
        1,
        "One symbol index for export spelling diagnostics.",
    ),
    (
        "compiler/src/check/pipeline.rs:foreign_completion_names",
        1,
        "One incremental completion-name set for the checker.",
    ),
    (
        "compiler/src/check/init_effects.rs:ModuleEffectScanner",
        1,
        "One method table shared by fresh initializer scanners.",
    ),
    (
        "codegen/src/lir.rs:FunctionLookup",
        1,
        "One table for the lowering.",
    ),
    (
        "compiler/src/check/capture.rs:FunctionLookup",
        1,
        "One table for capture analysis.",
    ),
    (
        "compiler/src/check/element_receiver.rs:FunctionLookup",
        1,
        "One table for receiver analysis.",
    ),
    (
        "compiler/src/hir/value_box.rs:FunctionLookup",
        1,
        "One table for value-box facts.",
    ),
    (
        "compiler/src/raise_sites.rs:FunctionLookup",
        3,
        "One table per raise fixed point, lambda facts, and initializer analysis.",
    ),
    (
        "codegen/src/cemit/emitter.rs:MethodBodies",
        1,
        "One table per stage analysis.",
    ),
    (
        "codegen/src/interpreter.rs:MethodBodies",
        1,
        "One table per stage analysis.",
    ),
    (
        "codegen/src/lir.rs:MethodBodies",
        1,
        "One table per stage analysis.",
    ),
    (
        "codegen/src/lir/allocation.rs:MethodBodies",
        1,
        "One table per stage analysis.",
    ),
    (
        "codegen/src/lower/mod.rs:MethodBodies",
        1,
        "One table per stage analysis.",
    ),
    (
        "codegen/src/lower/mod.rs:method_positions",
        1,
        "One method position index for JIT symbols.",
    ),
];
