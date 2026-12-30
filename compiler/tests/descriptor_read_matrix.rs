//! §441.3: operand positions derive from the checker's HIR expression and statement declarations.
//! The test checks programs only. The adjacent record stores measured stock TypeScript diagnostics.
//! To dump sources, set SUBSCRIPT_DESCRIPTOR_MATRIX_DUMP to an existing directory and run this test.
//! For each dumped file, run `tsc -p config.json --pretty false` with root tsconfig options.
//! Each config lists only prelude/lang.d.ts and that file. Separate programs retain all diagnostic codes.
//! Run `node compiler/tests/descriptor_read_matrix_record.cjs DUMP_DIRECTORY` to write the complete record.
//! The TSV columns are cell ID, FNV-1a source hash, and all sorted TS codes without the TS prefix.
//! Measured debug cost: 2,384 programs in 3.08 seconds without a backend or TypeScript process.
//! The test runs no backend or TypeScript process.
//! Controls record this checker output and detect changes; they do not prove rejection reasons.
//! SUBSCRIPT_DESCRIPTOR_CONTROLS_DUMP writes that record to the specified file.
use std::collections::BTreeMap;
use subscript_compiler::{check_program, SourceFile};

fn axes(source: &str, name: &str) -> Vec<String> {
    let declaration = source
        .split(&format!("pub enum {name} {{"))
        .nth(1)
        .unwrap()
        .split("\n}\n")
        .next()
        .unwrap();
    let mut kind = String::new();
    let mut result = Vec::new();
    for line in declaration.lines().filter(|l| !l.trim().starts_with("//")) {
        if line.starts_with("    ")
            && !line.starts_with("     ")
            && line.trim().chars().next().is_some_and(char::is_uppercase)
        {
            kind = line
                .trim()
                .split([' ', '(', ','])
                .next()
                .unwrap()
                .to_string();
            if line.contains("Expr") || line.contains("TplPart") || line.contains("ArrayLitElem") {
                result.push(format!("{name}.{kind}.0"));
            }
        } else if line.contains("Expr") || line.contains("TplPart") || line.contains("ArrayLitElem")
        {
            let field = line.trim().split(':').next().unwrap();
            result.push(format!("{name}.{kind}.{field}"));
        }
    }
    result
}

// Each omitted HIR operand has no direct source operand of one of the nine member types.
fn omitted(axis: &str) -> Option<&'static str> {
    match axis {
        "ExprKind.BoxValue.0"
        | "ExprKind.Prefix.value"
        | "ExprKind.Seq.effects"
        | "ExprKind.Seq.value" => Some("checker-generated operand; no direct source form"),

        "ExprKind.TaskGroup.args"
        | "ExprKind.AsyncAll.jobs"
        | "ExprKind.AsyncHandleAwait.0"
        | "ExprKind.AsyncHandleTransfer.value" => {
            Some("requires a task or handle, outside the nine member types")
        }
        "Stmt.GeneratorForOf.subject" => {
            Some("requires a generator, outside the nine member types")
        }
        _ => None,
    }
}

fn forms(axis: &str, ty: &str, v: &str) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    let mut add = |name: &str, body: String, firing: bool| out.push((name.into(), body, firing));
    match axis {
        "Source.Binding" => {
            add("declaration", "const { x } = d;".into(), false);
            add("parameter", "function pattern({ x }: D): void {} pattern(d);".into(), false);
            add("for-of", "for (const { x } of [d]) {}".into(), false);
        }
        "Source.Chain" => {
            add("last", format!("function chain(q: D | null): {ty} {{ return q?.x ?? {v}; }}"), true);
            if ty == "string" {
                add("receiver", "function chain(q: D | null): i32 { return q?.x.length ?? 0; }".into(), false);
            }
        }
        "Source.LogicalAssign" => add("coalesce", format!("d.x ??= {v};"), false),
        "Source.Addition" if ty == "string" => add("two-reads", "d.x + d.x;".into(), false),
        "Source.Equality" if matches!(ty, "string" | "A") => add("presence", "const m: Map<string, string> = new Map<string, string>(); const got = m.get(\"x\"); if (got !== d.x) {} else { got.toUpperCase(); }".into(), false),
        // Scalars have no undefined form; other members have no supported comparison operand.
        "Source.Equality" => {},
        "Source.CoalescePlace" if ty == "V" => {
            add("store", "(d.x ?? control).k = 9;".into(), false);
            add("update", "(d.x ?? control).k++;".into(), false);
            add("compound", "(d.x ?? control).k += 9;".into(), false);
        }
        "Source.CoalescePlace" if ty == "FixedArray<i32, 1>" => add("index-store", "(d.x ?? control)[0] = 9;".into(), false),
        "Source.CoalescePlace" if ty == "Inner" => add("member-test", "if ((d.x ?? control).k !== null) { const z: i32 = (d.x ?? control).k; }".into(), false),
        "Source.Addition" | "Source.CoalescePlace" => {},
        "ExprKind.Yield.0" => add("yield", "yield d.x;".into(), false),
        "ExprKind.AsyncCall.args" => add("await-argument", "await asyncTake(d.x);".into(), false),
        "ExprKind.AsyncHandleCreate.args" => add(
            "handle-argument",
            "const h = asyncTake(d.x); await h;".into(),
            false,
        ),
        "ExprKind.Unary.operand" => {
            add("minus", "-d.x;".into(), false);
            add("not", "!d.x;".into(), matches!(ty, "boolean" | "R | null"));
            add(
                "not-return",
                "if (!d.x) { return 1; } else { return 2; }".into(),
                matches!(ty, "boolean" | "R | null"),
            );
            add(
                "not-assign",
                "let z: i32; if (!d.x) { z = 1; } else { z = 2; } z;".into(),
                matches!(ty, "boolean" | "R | null"),
            );
        }
        "ExprKind.Binary.left" | "ExprKind.Binary.right" => {
            let left = axis.ends_with("left");
            let v = "control";
            for op in [
                "+", "-", "*", "/", "%", "**", "<", "<=", ">", ">=", "===", "!==", "==", "!=",
                "&&", "||", "??", "&", "|", "^", "<<", ">>", ">>>",
            ] {
                if ty == "A" && matches!(op, "===" | "!==" | "==" | "!=") {
                    let test = |label: &str| {
                        if left {
                            format!("d.x {op} \"{label}\"")
                        } else {
                            format!("\"{label}\" {op} d.x")
                        }
                    };
                    let a = test("x");
                    let b = test("y");
                    add(
                        &format!("{op}-exhaustive-return"),
                        format!("if ({a}) {{ return 1; }} else if ({b}) {{ return 2; }}"),
                        true,
                    );
                    add(
                        &format!("{op}-exhaustive-assign"),
                        format!("let z: i32; if ({a}) {{ z = 1; }} else if ({b}) {{ z = 2; }} z;"),
                        true,
                    );
                }
                let expr = if left {
                    format!("d.x {op} ({v})")
                } else {
                    format!("({v}) {op} d.x")
                };
                let permitted = (matches!(op, "===" | "!==" | "==" | "!=") && ty != "i32[]")
                    || op == "+" && ty == "string"
                    || left && op == "??"
                    || left && matches!(op, "&&" | "||") && matches!(ty, "boolean" | "R | null");
                add(op, format!("{expr};"), permitted);
                if matches!(op, "===" | "!==" | "==" | "!=")
                    || matches!(op, "&&" | "||") && matches!(ty, "boolean" | "R | null")
                {
                    add(
                        &format!("{op}-test"),
                        format!("if ({expr}) {{}}"),
                        ty != "i32[]",
                    );
                    add(
                        &format!("{op}-return"),
                        format!("if ({expr}) {{ return 1; }} else {{ return 2; }}"),
                        ty != "i32[]",
                    );
                    add(
                        &format!("{op}-assign"),
                        format!("let z: i32; if ({expr}) {{ z = 1; }} else {{ z = 2; }} z;"),
                        ty != "i32[]",
                    );
                }
            }
        }
        "ExprKind.AbsenceTest.value" => add("undefined", "if (d.x !== undefined) {}".into(), false),
        "ExprKind.Assign.target" => {
            add("store", format!("d.x = {v};"), false);
            add("update", "d.x++;".into(), false);
            add("compound", format!("d.x += {v};"), false);
        }
        "ExprKind.Assign.value" => add("value", format!("let z: {ty} = {v}; z = d.x;"), false),
        "ExprKind.Cast.0" => add("cast", format!("d.x as {ty};"), false),
        "ExprKind.Call.args" => {
            add("required", "take(d.x);".into(), false);
            add("default", "fallback(d.x);".into(), true);
        }
        "ExprKind.New.args" => add("new", "new C(d.x);".into(), false),
        "ExprKind.DescriptorLit.fields" => add("optional", "const e: D = { x: d.x };".into(), true),
        "ExprKind.Field.obj" => add("field", "d.x.k;".into(), false),
        "ExprKind.Length.0" => add("length", "d.x.length;".into(), false),
        "ExprKind.Index.obj" => add("receiver", "d.x[0];".into(), false),
        "ExprKind.Index.index" => add("index", "const a: i32[] = [1]; a[d.x];".into(), false),
        "ExprKind.ArrayLit.0" => add("element", format!("const a: {ty}[] = [d.x];"), false),
        "ExprKind.ArraySpreadLit.0" => add("spread", "const a: i32[] = [...d.x];".into(), false),
        "ExprKind.Template.0" => add(
            "span",
            "`${d.x}`;".into(),
            matches!(ty, "string" | "i32" | "boolean" | "A"),
        ),
        "ExprKind.Cond.cond" | "Stmt.If.cond" | "Stmt.While.cond" | "Stmt.DoWhile.cond"
        | "Stmt.For.cond" => {
            let body = match axis {
                "ExprKind.Cond.cond" => "d.x ? 1 : 2;",
                "Stmt.If.cond" => "if (d.x) {}",
                "Stmt.While.cond" => "while (d.x) { break; }",
                "Stmt.DoWhile.cond" => "do {} while (d.x);",
                _ => "for (; d.x;) { break; }",
            };
            add("test", body.into(), matches!(ty, "boolean" | "R | null"));
            let flow = match axis {
                "ExprKind.Cond.cond" => "return d.x ? 1 : 2;",
                "Stmt.If.cond" => "if (d.x) { return 1; } else { return 2; }",
                "Stmt.While.cond" => "while (d.x) { return 1; }",
                "Stmt.DoWhile.cond" => "do { return 1; } while (d.x);",
                _ => "for (; d.x;) { return 1; }",
            };
            add("flow-return", flow.into(), matches!(ty, "boolean" | "R | null"));
            let flow = match axis {
                "ExprKind.Cond.cond" => "let z: i32; d.x ? (z = 1) : (z = 2); z;",
                "Stmt.If.cond" => "let z: i32; if (d.x) { z = 1; } else { z = 2; } z;",
                "Stmt.While.cond" => "let z: i32; while (d.x) { z = 1; break; } z;",
                "Stmt.DoWhile.cond" => "let z: i32; do { z = 1; } while (d.x); z;",
                _ => "let z: i32; for (; d.x;) { z = 1; break; } z;",
            };
            add("flow-assign", flow.into(), matches!(ty, "boolean" | "R | null"));
        }
        "ExprKind.Cond.then" => add("then", format!("const z: {ty} = true ? d.x : {v};"), false),
        "ExprKind.Cond.els" => add("else", format!("const z: {ty} = true ? {v} : d.x;"), false),
        "Stmt.Let.init" => {
            add("typed", format!("const z: {ty} = d.x;"), false);
            add("inferred", "const z = d.x;".into(), false);
        }
        "Stmt.Expr.0" => add("discard", "d.x;".into(), false),
        "Stmt.Return.value" => add("return", "return d.x;".into(), false),
        "Stmt.ForOf.subject" => add("iterate", "for (const z of d.x) {}".into(), false),
        "Stmt.Switch.disc" => {
            add(
                "default",
                "switch (d.x) { default: break; }".into(),
                matches!(ty, "i32" | "string" | "A"),
            );
            let cases = if ty == "A" {
                "case \"x\": $1 case \"y\": $2".into()
            } else {
                format!("case {v}: $1")
            };
            for default in [true, false] {
                let tail = if default { "default: $2" } else { "" };
                let skeleton = format!("switch (d.x) {{ {cases} {tail} }}");
                add(
                    if default {
                        "flow-return"
                    } else {
                        "no-default-return"
                    },
                    skeleton
                        .replace("$1", "return 1;")
                        .replace("$2", "return 2;"),
                    default && matches!(ty, "i32" | "string" | "A"),
                );
                add(
                    if default {
                        "flow-assign"
                    } else {
                        "no-default-assign"
                    },
                    format!(
                        "let z: i32; {} z;",
                        skeleton
                            .replace("$1", "z = 1; break;")
                            .replace("$2", "z = 2; break;")
                    ),
                    default && matches!(ty, "i32" | "string" | "A"),
                );
            }
        }
        "Stmt.Throw.value" => add("throw", "throw d.x;".into(), false),
        _ => panic!("operand needs a generator or an explicit omission reason: {axis}"),
    }
    out
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

#[test]
fn descriptor_read_matrix() {
    let axes = axes(include_str!("../src/hir.rs"), "ExprKind")
        .into_iter()
        .chain(axes(include_str!("../src/hir/statement.rs"), "Stmt"))
        .chain(
            [
                "Source.Binding",
                "Source.Chain",
                "Source.LogicalAssign",
                "Source.Addition",
                "Source.Equality",
                "Source.CoalescePlace",
            ]
            .map(str::to_string),
        );
    let record: BTreeMap<_, _> = include_str!("descriptor_read_matrix.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (k, v) = l.split_once('\t').unwrap();
            (k.to_string(), v.to_string())
        })
        .collect();
    let dump = std::env::var_os("SUBSCRIPT_DESCRIPTOR_MATRIX_DUMP");
    let mut seen = BTreeMap::new();
    let mut counts = BTreeMap::<String, usize>::new();
    let exceptions: BTreeMap<_, _> = include_str!("descriptor_read_controls.tsv")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    let mut controls = Vec::new();
    let mut open = Vec::new();
    let mut failures = Vec::new();
    for axis in axes {
        if let Some(reason) = omitted(&axis) {
            assert!(!reason.is_empty());
            continue;
        }
        for (kind, ty, v) in [
            ("string", "string", "\"x\""),
            ("int", "i32", "1"),
            ("bool", "boolean", "true"),
            ("alias", "A", "\"x\""),
            ("nested", "Inner", "{ k: 1 }"),
            ("nullable", "R | null", "null"),
            ("array", "i32[]", "[1]"),
            ("value", "V", "new V()"),
            ("fixed", "FixedArray<i32, 1>", "[1]"),
        ] {
            for (form, body, firing) in forms(&axis, ty, v) {
                for required in [false, true] {
                    let id = format!(
                        "{axis}-{kind}-{form}-{}",
                        if required { "required" } else { "defaulted" }
                    )
                    .replace('/', "div");
                    let field = if required {
                        format!("x!: {ty};")
                    } else {
                        format!("x?: {ty} = {v};")
                    };
                    let init = if required {
                        format!("{{ x: {v} }}")
                    } else {
                        "{}".into()
                    };
                    let ret = if axis == "Stmt.Return.value" {
                        ty
                    } else if form.contains("return") {
                        "i32"
                    } else {
                        "void"
                    };
                    let source = format!("export {{}}; class R {{ k: i32 = 1; }} @ValueType class V {{ k: i32 = 1; }} type A = \"x\" | \"y\"; @Descriptor class Inner {{ k!: i32; }} @Descriptor class D {{ {field} }} class C {{ constructor(x: {ty}) {{}} }} function take(x: {ty}): void {{}} function fallback(x: {ty} = {v}): void {{}} export function main(): {ret} {{ const d: D = {init}; const control: {ty} = {v}; {body} }}");
                    let source = if axis == "ExprKind.Yield.0" {
                        source.replace(
                            "export function main(): void",
                            &format!("function* values(): Generator<{ty}>"),
                        ) + " export function main(): void {}"
                    } else if matches!(
                        axis.as_str(),
                        "ExprKind.AsyncCall.args" | "ExprKind.AsyncHandleCreate.args"
                    ) {
                        source.replace(
                            "export function main(): void",
                            "export async function main(): Promise<void>",
                        ) + &format!(" async function asyncTake(x: {ty}): Promise<void> {{}}")
                    } else {
                        source
                    };
                    let source = if axis == "Source.CoalescePlace" {
                        source.replace(
                            "class Inner { k!: i32; }",
                            "class Inner { k!: i32 | null; }",
                        )
                    } else {
                        source
                    };
                    let source = if ret != "void" {
                        source.replace(
                            &format!("export function main(): {ret}"),
                            &format!("function matrixBody(): {ret}"),
                        ) + " export function main(): void { matrixBody(); }"
                    } else {
                        source
                    };
                    let signature = format!("{:016x}", hash(&source));
                    assert!(
                        seen.insert(id.clone(), signature.clone()).is_none(),
                        "duplicate program: {id}"
                    );
                    if let Some(dir) = &dump {
                        std::fs::write(std::path::Path::new(dir).join(format!("{id}.ts")), &source)
                            .unwrap();
                        continue;
                    }
                    let entry = record
                        .get(&id)
                        .unwrap_or_else(|| panic!("missing record: {id}"));
                    let (record_hash, codes) = entry.split_once('\t').unwrap();
                    assert_eq!(record_hash, signature, "stale source: {id}");
                    let result = check_program(&[SourceFile::new("matrix.ts", &source)]);
                    if result.is_ok() && codes != "ok" {
                        open.push(format!("{id}: {codes}\n{source}"));
                    }
                    if result.is_err() && codes == "ok" {
                        let errors = result.as_ref().err().unwrap();
                        let reason = errors
                            .iter()
                            .map(|d| d.message.replace(['\n', '\t'], " "))
                            .collect::<Vec<_>>()
                            .join("; ");
                        if std::env::var_os("SUBSCRIPT_DESCRIPTOR_CONTROLS_DUMP").is_none()
                            && exceptions.get(id.as_str()).copied() != Some(reason.as_str())
                        {
                            failures.push(format!("control reason differs: {id}: {reason}"));
                        }
                        controls.push(format!("{id}\t{reason}"));
                        *counts
                            .entry(if required {
                                "required control rejection".into()
                            } else {
                                "defaulted control rejection".into()
                            })
                            .or_default() += 1;
                        if firing
                            && !required
                            && errors
                                .iter()
                                .any(|error| error.message.contains("tsc reads"))
                        {
                            failures.push(format!("permitted read rejected: {id}: {result:?}"));
                        }
                    }
                }
            }
        }
    }
    if dump.is_some() {
        return;
    }
    if let Some(path) = std::env::var_os("SUBSCRIPT_DESCRIPTOR_CONTROLS_DUMP") {
        std::fs::write(path, "# Checker output snapshot; detects changes, not rejection reasons.\n# SUBSCRIPT_DESCRIPTOR_CONTROLS_DUMP writes this record.\n".to_string() + &controls.join("\n") + "\n").unwrap();
        return;
    }
    assert_eq!(
        controls.len(),
        exceptions.len(),
        "control reason set differs"
    );
    assert_eq!(seen.len(), record.len(), "program set differs from record");
    for (reason, count) in counts {
        println!("{reason}: {count}");
    }
    for cell in &open {
        println!("OPEN {cell}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(open.is_empty(), "{} open cells", open.len());
}
