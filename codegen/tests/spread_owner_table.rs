//! Owner table: 128 original/reference forms and 167 relation pairs cover six sources and 13 elements.
//! Cost: 10.89–10.94 s in a warm debug build; 13 dev batches and one ship C compile.
//! The public JIT source API repeats check and lowering. JIT calls dominate the cost.
use subscript_codegen::{interpreter::interpret, lir::lower_module, run_c_aot, run_jit};
use subscript_compiler::{types::CountedType, RuleCode, SourceFile};

// Each compiler sample must have a program.
fn counted_case(kind: CountedType) -> Option<(&'static str, &'static str, &'static str)> {
    match kind {
        CountedType::Handle => Some(("Promise<i32>", "j(n)", "await x")),
        CountedType::Generator => Some(("Generator<i32>", "g(n)", "x.next().value")),
        CountedType::Array(_) => Some(("Generator<i32>[]", "[g(n)]", "x[0].next().value")),
        CountedType::FixedArray(_, _) => Some((
            "FixedArray<Generator<i32>,1>",
            "[g(n)]",
            "x[0].next().value",
        )),
        CountedType::IterResult(_) => Some(("T", "outer(n).next()", "read(x)")),
        _ => None,
    }
}

// The expected checker result comes from the element and collection contracts.
fn expected_status(ty: &str, source: usize, relation: usize) -> Option<RuleCode> {
    let counted = matches!(
        ty,
        "Promise<i32>" | "Generator<i32>" | "Generator<i32>[]" | "FixedArray<Generator<i32>,1>"
    );
    if relation > 0 && (counted || ty == "i32") {
        Some(RuleCode::S011)
    } else if source == 2
        && (counted || matches!(ty, "Alias" | "Wire" | "()=>i32" | "Value") || relation == 2)
    {
        Some(RuleCode::S014)
    } else {
        None
    }
}

#[derive(Default)]
struct Batch {
    body: String,
    calls: String,
    entries: Vec<(String, String)>,
}

impl Batch {
    fn add(&mut self, body: &str, expected: &str, context: String) {
        let name = format!("case{}", self.entries.len());
        let entry = body
            .replace(
                "export async function main",
                &format!("async function {name}"),
            )
            .replace("make", &format!("make{name}"))
            .replace("pair", &format!("pair{name}"))
            .replace("Holder", &format!("Holder{name}"))
            .replace("sample", &format!("sample{name}"));
        self.body.push_str(&entry);
        self.calls.push_str(&format!("await {name}();"));
        self.entries.push((context, expected.to_string()));
    }

    fn run(self, prelude: &str) {
        let contexts = self
            .entries
            .iter()
            .map(|(c, _)| c.as_str())
            .collect::<Vec<_>>();
        let files = [SourceFile::new(
            "batch.ts",
            format!(
                "{prelude}{} export async function main():Promise<void>{{{}}}",
                self.body, self.calls
            ),
        )];
        let hir = subscript_compiler::check_program(&files)
            .unwrap_or_else(|e| panic!("expected acceptance {contexts:?}: {e:?}"));
        let lir = lower_module(&hir).unwrap_or_else(|e| panic!("lower {contexts:?}: {e:?}"));
        let interpreted =
            interpret(&lir).unwrap_or_else(|e| panic!("interpreter {contexts:?}: {e:?}"));
        // The public JIT API accepts source files, so it repeats check and lowering.
        let dev = run_jit(&files).unwrap_or_else(|e| panic!("dev {contexts:?}: {e:?}"));
        for (tier, bytes) in [("interpreter", interpreted), ("dev", dev)] {
            let mut offset = 0;
            for (context, expected) in &self.entries {
                assert_eq!(
                    bytes.get(offset..offset + expected.len()),
                    Some(expected.as_bytes()),
                    "{tier} {context}"
                );
                offset += expected.len();
            }
            assert_eq!(bytes.len(), offset, "{tier} trailing output {contexts:?}");
        }
    }
}

#[test]
fn every_source_element_and_literal_has_an_independent_oracle() {
    let mut cases = CountedType::samples()
        .into_iter()
        .map(|kind| counted_case(kind).expect("every counted sample needs a program"))
        .collect::<Vec<_>>();
    cases.extend([
        ("i32", "n", "x"),
        (
            "Alias",
            "n === 1 ? \"1\" : n === 2 ? \"2\" : n === 3 ? \"3\" : \"4\"",
            "x",
        ),
        (
            "Wire",
            "n === 1 ? \"1\" : n === 2 ? \"2\" : n === 3 ? \"3\" : \"4\"",
            "x",
        ),
        ("string", "`${n}`", "x"),
        ("Box", "new Box(n)", "x.n"),
        ("()=>i32", "():i32=>n", "x()"),
        ("Value", "new Value(n)", "x.n"),
        ("string|null", "n === 2 ? null : `${n}`", "x ?? \"null\""),
    ]);
    let prelude = "type Alias=\"1\"|\"2\"|\"3\"|\"4\"; type Wire=CEnum<{\"1\":11;\"2\":12;\"3\":13;\"4\":14}>; class Box { constructor(public n:i32){} } @ValueType class Value { constructor(public n:i32){} } async function j(n:i32):Promise<i32>{return n;} function* g(n:i32):Generator<i32>{while(true){yield n;}} function* outer(n:i32):Generator<Generator<i32>>{yield g(n);}";
    let mut ship = prelude.to_string();
    let mut calls = String::new();
    let mut ship_expected = String::new();
    let mut batches = (0..cases.len())
        .map(|_| Batch::default())
        .collect::<Vec<_>>();
    for (index, (ty, make, read)) in cases.iter().enumerate() {
        for source in 0..4 {
            for literal in 0..3 {
                // The relation table covers this form for each concrete source.
                if literal == 0 && *ty != "T" && *ty != "string|null" {
                    continue;
                }
                let array = if source == 0 {
                    format!("({ty})[]")
                } else {
                    format!("FixedArray<{ty},2>")
                };
                let setup = match source {
                    0 | 1 => format!("const s:{array}=[make(1),make(2)];"),
                    2 => "const holder=new Holder();".to_string(),
                    3 => String::new(),
                    _ => unreachable!(),
                };
                let src = if source == 2 {
                    "holder.s"
                } else if source == 3 {
                    "pair()"
                } else {
                    "s"
                };
                let (expr, sequence): (String, &[i32]) = match literal {
                    0 => (format!("[...{src},f()]"), &[1, 2, 3]),
                    1 => (format!("[...{src},f(),...{src}]"), &[1, 2, 3, 1, 2]),
                    2 => (format!("[f(),...{src},h()]"), &[3, 1, 2, 4]),
                    _ => unreachable!(),
                };
                let expected = sequence
                    .iter()
                    .map(|n| {
                        if *ty == "string|null" && *n == 2 {
                            "null\n".to_string()
                        } else {
                            format!("{n}\n")
                        }
                    })
                    .collect::<String>();
                let mut body = format!("function make(n:i32):{ty}{{return {make};}} function pair():{array}{{return [make(1),make(2)];}} class Holder{{s:{array}=[make(1),make(2)];}} export async function main():Promise<void>{{ {setup} const f=():{ty}=>make(3); const h=():{ty}=>make(4); const r={expr}; for(const x of r) print(`${{{read}}}`); }}");
                if *ty == "T" {
                    let setup = match source {
                        0 => "const s:T[]=[make(1),make(2)];",
                        1 => "const s:FixedArray<T,2>=[make(1),make(2)];",
                        2 => "const holder=new Holder<T>([make(1),make(2)]);",
                        _ => "",
                    };
                    let expr = expr.replace("pair()", "pair(make)");
                    body = format!("class Holder<T>{{constructor(public s:FixedArray<T,2>){{}}}} function pair<T>(make:(n:i32)=>T):FixedArray<T,2>{{return [make(1),make(2)];}} async function sample<T>(make:(n:i32)=>T,read:(x:T)=>i32):Promise<void>{{{setup} const f=():T=>make(3); const h=():T=>make(4); const r={expr}; for(const x of r) print(`${{read(x)}}`);}} export async function main():Promise<void>{{await sample((n:i32)=>outer(n).next(), x=>x.value.next().value);}}");
                }
                let context = format!(
                    "element={ty} source={source} relation=exact literal={literal} form=ordered"
                );
                batches[index].add(&body, &expected, context);
                if literal == 0 && (*ty == "T" || *ty == "string|null") {
                    let reference_source = if source == 3 && *ty == "T" {
                        "pair(make)"
                    } else {
                        src
                    };
                    let reference_expr = format!("[...{reference_source},f()]");
                    let reference = body.replace(
                        &format!("const r={reference_expr};"),
                        &format!("const cached={reference_source};const tail=make(3);const r=[...cached,tail];"),
                    );
                    assert_ne!(reference, body, "reference must remove the later call");
                    batches[index].add(&reference, &expected, format!("element={ty} source={source} relation=exact literal={literal} form=reference"));
                }
                if source == 1 && literal == 1 {
                    let sample = body
                        .replace(
                            "export async function main",
                            &format!("async function entry{index}"),
                        )
                        .replace("make", &format!("make{index}"))
                        .replace("pair", &format!("pair{index}"))
                        .replace("Holder", &format!("Holder{index}"))
                        .replace("sample", &format!("sample{index}"));
                    ship.push_str(&sample);
                    calls.push_str(&format!("await entry{index}();"));
                    ship_expected.push_str(&expected);
                }
            }
        }
    }

    let mut accepted = 0;
    let mut rejected = 0;
    // Compare ordered and one-instruction forms for each source and destination relation.
    for (index, (ty, make, read)) in cases.iter().enumerate() {
        if *ty == "T" || *ty == "string|null" {
            continue;
        }
        for source in 0..6 {
            if source == 3 && *ty != "string" {
                continue;
            }
            for relation in 0..3 {
                let destination = if relation == 0 {
                    ty.to_string()
                } else {
                    format!("({ty})|null")
                };
                let source_ty = if relation == 2 { "null" } else { ty };
                if source == 3 && relation == 2 {
                    continue;
                }
                let values = if relation == 2 {
                    "null,null".to_string()
                } else {
                    "make(1),make(2)".to_string()
                };
                let setup = match source {
                    0 => format!("const s:({source_ty})[]=[{values}];"),
                    1 => format!("const s:FixedArray<{source_ty},2>=[{values}];"),
                    2 => format!(
                        "const s=new Set<{source_ty}>();s.add({});s.add({});",
                        if relation == 2 { "null" } else { "make(1)" },
                        if relation == 2 { "null" } else { "make(2)" }
                    ),
                    3 => "const s=\"12\";".to_string(),
                    4 => "const holder=new AxisHolder();".to_string(),
                    _ => format!("const pair=():FixedArray<{source_ty},2>=>[{values}];"),
                };
                let src = match source {
                    4 => "holder.s",
                    5 => "pair()",
                    _ => "s",
                };
                let holder = if source == 4 {
                    format!("class AxisHolder{{s:FixedArray<{source_ty},2>=[{values}];}}")
                } else {
                    String::new()
                };
                let output = if relation == 0 {
                    format!("print(`${{{read}}}`);")
                } else {
                    format!("if(x===null)print(\"null\");else print(`${{{read}}}`);")
                };
                let status = expected_status(ty, source, relation);
                if status.is_some() {
                    rejected += 1;
                } else {
                    accepted += 1;
                }
                for ordered in [false, true] {
                    let last = if ordered { "f()" } else { "tail" };
                    let body = format!("function make(n:i32):{ty}{{return {make};}} {holder} export async function main():Promise<void>{{{setup} const tail:{destination}=make(3);const f=():{destination}=>tail; const r:({destination})[]=[...{src},{last}];for(const x of r){{{output}}}}}");
                    let context = format!("element={ty} source={source} relation={relation} literal=spread-tail form={ordered}");
                    if let Some(code) = status {
                        let files = [SourceFile::new("axis.ts", format!("{prelude}{body}"))];
                        let errors = subscript_compiler::check_program(&files)
                            .expect_err(&format!("expected rejection {context}"));
                        assert_eq!(errors[0].code, code, "first diagnostic {context}");
                        if *ty == "Promise<i32>" && relation == 2 {
                            assert!(
                                errors.iter().any(|e| e.code == RuleCode::S013),
                                "missing S013 {context}"
                            );
                        }
                    } else {
                        let expected = if relation == 2 {
                            "null\nnull\n3\n"
                        } else {
                            "1\n2\n3\n"
                        };
                        batches[index].add(&body, expected, context);
                        if ordered
                            && ((source == 0 && relation > 0)
                                || (index == 8 && relation == 0)
                                || source == 3)
                        {
                            let name = format!("axis{index}_{source}_{relation}");
                            ship.push_str(
                                &body
                                    .replace(
                                        "export async function main",
                                        &format!("async function {name}"),
                                    )
                                    .replace("make", &format!("make{name}")),
                            );
                            calls.push_str(&format!("await {name}();"));
                            ship_expected.push_str(expected);
                        }
                    }
                }
            }
        }
    }
    assert_eq!((accepted, rejected), (99, 68), "relation combinations");
    for batch in batches {
        batch.run(prelude);
    }
    ship.push_str(&format!(
        "export async function main():Promise<void>{{{calls}}}"
    ));
    assert_eq!(
        run_c_aot(&[SourceFile::new("ship.ts", ship)]).expect("ship table"),
        ship_expected.as_bytes()
    );
}
