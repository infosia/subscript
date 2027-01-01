//! §143 rule 1a: every value-shape test reads the apparent type.
//! The source scan uses Rust token groups, so comments and strings do not count.
//! It checks match arms, patterns, variant equality, typed comparisons, collection searches, and derived Type helpers.
//! Measured cost: 832 sites in 0.46 seconds; 25 named groups pin 66 justified raw-test functions.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::Instant,
};

#[path = "apparent_type_shapes/comparisons.rs"]
mod comparisons;

#[derive(Clone)]
struct Token {
    text: String,
    start: usize,
    end: usize,
    children: Vec<Token>,
}

fn tokens(source: &str, offset: &mut usize, close: Option<u8>) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut result = Vec::new();
    while *offset < bytes.len() {
        let start = *offset;
        let byte = bytes[start];
        if Some(byte) == close {
            *offset += 1;
            break;
        }
        if byte.is_ascii_whitespace() {
            *offset += 1;
            continue;
        }
        if source[start..].starts_with("//") {
            *offset += source[start..].find('\n').unwrap_or(bytes.len() - start);
            continue;
        }
        if source[start..].starts_with("/*") {
            *offset += 2;
            let mut depth = 1;
            while depth > 0 && *offset < bytes.len() {
                if source[*offset..].starts_with("/*") {
                    depth += 1;
                    *offset += 2;
                } else if source[*offset..].starts_with("*/") {
                    depth -= 1;
                    *offset += 2;
                } else {
                    *offset += source[*offset..].chars().next().unwrap().len_utf8();
                }
            }
            continue;
        }
        let raw_hashes = if byte == b'r' {
            bytes[start + 1..]
                .iter()
                .take_while(|b| **b == b'#')
                .count()
        } else {
            0
        };
        let raw = byte == b'r' && bytes.get(start + 1 + raw_hashes) == Some(&b'"');
        let character = byte == b'\''
            && (bytes.get(start + 2) == Some(&b'\'')
                || (bytes.get(start + 1) == Some(&b'\\') && bytes.get(start + 3) == Some(&b'\'')));
        if raw {
            let terminator = format!("\"{}", "#".repeat(raw_hashes));
            *offset = start + 2 + raw_hashes;
            *offset += source[*offset..].find(&terminator).unwrap() + terminator.len();
            continue;
        }
        if byte == b'"' || character {
            *offset += 1;
            while *offset < bytes.len() {
                let b = bytes[*offset];
                *offset += 1;
                if b == b'\\' {
                    *offset += 1;
                } else if b == byte {
                    break;
                }
            }
            continue;
        }
        let children = match byte {
            b'(' | b'[' | b'{' => {
                *offset += 1;
                let end = match byte {
                    b'(' => b')',
                    b'[' => b']',
                    _ => b'}',
                };
                tokens(source, offset, Some(end))
            }
            _ => {
                if byte.is_ascii_alphabetic() || byte == b'_' {
                    *offset += 1;
                    while *offset < bytes.len()
                        && (bytes[*offset].is_ascii_alphanumeric() || bytes[*offset] == b'_')
                    {
                        *offset += 1;
                    }
                } else if source[start..].starts_with("=>") || source[start..].starts_with("::") {
                    *offset += 2;
                } else {
                    *offset += source[start..].chars().next().unwrap().len_utf8();
                }
                Vec::new()
            }
        };
        result.push(Token {
            text: source[start..*offset].to_string(),
            start,
            end: *offset,
            children,
        });
    }
    result
}

fn has_type(tokens: &[Token]) -> bool {
    tokens
        .windows(2)
        .any(|pair| pair[0].text == "Type" && pair[1].text == "::")
        || tokens.iter().any(|token| has_type(&token.children))
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

struct Site {
    function: String,
    expression: String,
    pattern: String,
    line: usize,
    routed: bool,
}

fn routed(expression: &str, prefix: &str) -> bool {
    let expression = compact(expression);
    let expression = expression.trim_start_matches('&');
    if expression.starts_with('(') && expression.ends_with(')') {
        let nodes = tokens(expression, &mut 0, None);
        let contents = &nodes[0].children;
        return contents
            .split(|token| token.text == ",")
            .filter(|part| !part.is_empty())
            .all(|part| routed(&expression[part[0].start..part.last().unwrap().end], prefix));
    }
    if [
        "self.apparent_type(",
        "checker.apparent_type(",
        "apparent_type(",
        "self.apparent_expr(",
    ]
    .iter()
    .any(|call| expression.starts_with(call))
    {
        return true;
    }
    if expression.contains(".map(|ty|self.apparent_type(ty))") {
        return true;
    }
    let root = expression
        .trim_start_matches(['&', '*'])
        .split('.')
        .next()
        .unwrap();
    let prefix = compact(prefix);
    let needle = format!("let{root}=");
    let Some((before, binding)) = prefix.rsplit_once(&needle) else {
        return false;
    };
    let initializer = binding.split(';').next().unwrap();
    if initializer.starts_with('&') && !initializer.contains('{') {
        return routed(initializer, before);
    }
    (initializer.starts_with("self.apparent_type(")
        || initializer.starts_with("checker.apparent_type(")
        || initializer.starts_with("self.apparent_expr("))
        && !expression.contains("contained_types")
}

fn routed_pattern(expression: &str, pattern: &str, prefix: &str) -> bool {
    let input = tokens(expression, &mut 0, None);
    let patterns = tokens(pattern, &mut 0, None);
    if input.len() == 1 && input[0].text.starts_with('(') {
        let inputs: Vec<_> = input[0].children.split(|t| t.text == ",").collect();
        let tuples: Vec<_> = patterns
            .iter()
            .filter(|t| t.text.starts_with('('))
            .collect();
        if !tuples.is_empty() {
            return tuples.iter().all(|tuple| {
                tuple
                    .children
                    .split(|t| t.text == ",")
                    .enumerate()
                    .all(|(index, part)| {
                        if !has_type(part) {
                            return true;
                        }
                        let Some(input) = inputs.get(index).filter(|part| !part.is_empty()) else {
                            return false;
                        };
                        routed(
                            &expression[input[0].start..input.last().unwrap().end],
                            prefix,
                        )
                    })
            });
        }
    }
    routed(expression, prefix)
}

#[derive(Default)]
struct ShapeHelpers {
    methods: HashSet<String>,
    functions: HashMap<String, Vec<usize>>,
}

fn shape_helpers(source: &str) -> ShapeHelpers {
    fn tests_input(nodes: &[Token], input: &str) -> bool {
        nodes.iter().enumerate().any(|(index, token)| {
            (token.text == "match" && nodes.get(index + 1).is_some_and(|t| t.text == input))
                || (token.text == "matches"
                    && nodes.get(index + 1).is_some_and(|t| t.text == "!")
                    && nodes.get(index + 2).is_some_and(|t| {
                        t.children
                            .iter()
                            .find(|t| t.text != "&" && t.text != "*")
                            .is_some_and(|t| t.text == input)
                    }))
                || tests_input(&token.children, input)
        })
    }
    fn collect(nodes: &[Token], in_type: bool, helpers: &mut ShapeHelpers) {
        for (index, token) in nodes.iter().enumerate() {
            if token.text == "impl" && nodes.get(index + 1).is_some_and(|t| t.text == "Type") {
                if let Some(body) = nodes[index + 2..].iter().find(|t| t.text.starts_with('{')) {
                    collect(&body.children, true, helpers);
                }
            }
            if token.text != "fn" {
                continue;
            }
            let name = &nodes[index + 1].text;
            let Some(params) = nodes[index + 2..].iter().find(|t| t.text.starts_with('(')) else {
                continue;
            };
            let Some(body) = nodes[index + 2..].iter().find(|t| t.text.starts_with('{')) else {
                continue;
            };
            if in_type && tests_input(&body.children, "self") {
                helpers.methods.insert(name.clone());
            } else if !in_type {
                for (position, parameter) in params.children.split(|t| t.text == ",").enumerate() {
                    if parameter
                        .iter()
                        .position(|t| t.text == "&")
                        .is_some_and(|reference| {
                            let mut target = reference + 1;
                            if parameter.get(target).is_some_and(|t| t.text == "'") {
                                target += 2;
                            }
                            parameter.get(target).is_some_and(|t| t.text == "Type")
                        })
                        && parameter
                            .first()
                            .is_some_and(|t| tests_input(&body.children, &t.text))
                    {
                        helpers
                            .functions
                            .entry(name.clone())
                            .or_default()
                            .push(position);
                    }
                }
            }
        }
    }
    let mut helpers = ShapeHelpers::default();
    collect(&tokens(source, &mut 0, None), false, &mut helpers);
    helpers
}

fn scan(source: &str) -> Vec<Site> {
    let types =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/types.rs")).unwrap();
    scan_with_helpers(source, &shape_helpers(&types))
}

fn scan_with_helpers(source: &str, helpers: &ShapeHelpers) -> Vec<Site> {
    fn walk(
        nodes: &[Token],
        source: &str,
        function: &str,
        bindings: &HashMap<String, bool>,
        out: &mut Vec<Site>,
        helpers: &ShapeHelpers,
    ) {
        let mut function = function.to_string();
        let mut bindings = bindings.clone();
        for (index, token) in nodes.iter().enumerate() {
            if token.text == "fn" {
                function = nodes[index + 1].text.clone();
                bindings.clear();
            }
            let prefix = bindings
                .iter()
                .filter(|(_, route)| **route)
                .map(|(name, _)| format!("let{name}=self.apparent_type(dummy);"))
                .collect::<String>();
            if token.text == "let" && nodes.get(index + 2).is_some_and(|t| t.text == "=") {
                let end = nodes[index + 3..]
                    .iter()
                    .position(|t| t.text == ";")
                    .map_or(nodes.len(), |end| index + 3 + end);
                if end > index + 3 {
                    let expression = &source[nodes[index + 3].start..nodes[end - 1].end];
                    bindings.insert(nodes[index + 1].text.clone(), routed(expression, &prefix));
                }
            }
            let mut add = |input: &[Token], pattern: &[Token]| {
                if input.is_empty() || !has_type(pattern) {
                    return;
                }
                let expression = &source[input[0].start..input.last().unwrap().end];
                let pattern = &source[pattern[0].start..pattern.last().unwrap().end];
                out.push(Site {
                    function: function.clone(),
                    expression: compact(expression),
                    pattern: compact(pattern),
                    line: source[..token.start].lines().count(),
                    routed: routed_pattern(expression, pattern, &prefix),
                });
            };
            if token.text == "matches" && nodes.get(index + 1).is_some_and(|t| t.text == "!") {
                let arguments = &nodes[index + 2].children;
                let comma = arguments.iter().position(|t| t.text == ",").unwrap();
                add(&arguments[..comma], &arguments[comma + 1..]);
            }
            if token.text == "let" {
                if let Some(equal) = nodes[index + 1..].iter().position(|t| t.text == "=") {
                    let equal = index + 1 + equal;
                    let pattern = &nodes[index + 1..equal];
                    if has_type(pattern) {
                        let end = nodes[equal + 1..]
                            .iter()
                            .position(|t| {
                                matches!(t.text.as_str(), ";" | "else") || t.text.starts_with('{')
                            })
                            .map_or(nodes.len(), |end| equal + 1 + end);
                        add(&nodes[equal + 1..end], pattern);
                    }
                }
            }
            if token.text == "match" {
                if let Some(body) = nodes[index + 1..]
                    .iter()
                    .position(|t| t.text.starts_with('{'))
                {
                    let body = index + 1 + body;
                    let arms = &nodes[body].children;
                    let mut start = 0;
                    let mut in_body = false;
                    for (arm_index, arm) in arms.iter().enumerate() {
                        if arm.text == "=>" {
                            add(&nodes[index + 1..body], &arms[start..arm_index]);
                            in_body = true;
                        } else if arm.text == "," || (in_body && arm.text.starts_with('{')) {
                            start = arm_index + 1;
                            in_body = false;
                        }
                    }
                }
            }
            if token.text == "Type"
                && index >= 3
                && nodes[index - 1].text == "="
                && matches!(nodes[index - 2].text.as_str(), "=" | "!")
                && nodes.get(index + 1).is_some_and(|t| t.text == "::")
            {
                let end = index - 3;
                let mut begin = end;
                loop {
                    if nodes[begin].text.starts_with('(')
                        && begin > 0
                        && nodes[begin - 1]
                            .text
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '_')
                    {
                        begin -= 1;
                    } else if begin >= 2 && nodes[begin - 1].text == "." {
                        begin -= 2;
                    } else if begin > 0
                        && (nodes[begin - 1].text == "*"
                            || (nodes[begin - 1].text == "&"
                                && (begin < 2 || nodes[begin - 2].text != "&")))
                    {
                        begin -= 1;
                    } else {
                        break;
                    }
                }
                let expression = &source[nodes[begin].start..nodes[end].end];
                out.push(Site {
                    function: function.clone(),
                    expression: compact(expression),
                    pattern: format!("{}=Type::{}", nodes[index - 2].text, nodes[index + 2].text),
                    line: source[..token.start].lines().count(),
                    routed: routed(expression, &prefix),
                });
            }
            if token.text == "Type" && nodes.get(index + 1).is_some_and(|t| t.text == "::") {
                let mut operator = index + 3;
                if nodes.get(operator).is_some_and(|t| t.text.starts_with('(')) {
                    operator += 1;
                }
                if nodes
                    .get(operator)
                    .is_some_and(|t| matches!(t.text.as_str(), "=" | "!"))
                    && nodes.get(operator + 1).is_some_and(|t| t.text == "=")
                {
                    let begin = operator + 2;
                    if begin < nodes.len() {
                        let mut end = begin;
                        while nodes
                            .get(end + 1)
                            .is_some_and(|t| t.text == "." || t.text.starts_with('('))
                        {
                            end += if nodes[end + 1].text == "." { 2 } else { 1 };
                        }
                        if end < nodes.len() {
                            let expression = &source[nodes[begin].start..nodes[end].end];
                            out.push(Site {
                                function: function.clone(),
                                expression: compact(expression),
                                pattern: format!(
                                    "Type::{}{}=",
                                    nodes[index + 2].text,
                                    nodes[operator].text
                                ),
                                line: source[..token.start].lines().count(),
                                routed: routed(expression, &prefix),
                            });
                        }
                    }
                }
            }
            // Methods that test a Type shape also require the resolver.
            if helpers.methods.contains(&token.text) && index >= 2 && nodes[index - 1].text == "." {
                let mut begin = index - 2;
                loop {
                    if nodes[begin].text.starts_with('(')
                        && begin > 0
                        && nodes[begin - 1]
                            .text
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '_')
                    {
                        begin -= 1;
                    } else if begin >= 2 && nodes[begin - 1].text == "." {
                        begin -= 2;
                    } else {
                        break;
                    }
                }
                let expression = &source[nodes[begin].start..nodes[index - 2].end];
                out.push(Site {
                    function: function.clone(),
                    expression: compact(expression),
                    pattern: token.text.clone(),
                    line: source[..token.start].lines().count(),
                    routed: routed(expression, &prefix),
                });
            }
            if helpers.functions.contains_key(&token.text)
                && nodes
                    .get(index + 1)
                    .is_some_and(|t| t.text.starts_with('('))
                && (index == 0 || nodes[index - 1].text != "fn")
            {
                let arguments = &nodes[index + 1].children;
                for &position in &helpers.functions[&token.text] {
                    let input = arguments
                        .split(|t| t.text == ",")
                        .nth(position)
                        .unwrap_or(&[]);
                    if let (Some(first), Some(last)) = (input.first(), input.last()) {
                        let expression = &source[first.start..last.end];
                        out.push(Site {
                            function: function.clone(),
                            expression: compact(expression),
                            pattern: token.text.clone(),
                            line: source[..token.start].lines().count(),
                            routed: routed(expression, &prefix),
                        });
                    }
                }
            }
            if !token.children.is_empty() {
                walk(&token.children, source, &function, &bindings, out, helpers);
            }
        }
    }
    let nodes = tokens(source, &mut 0, None);
    let mut result = Vec::new();
    walk(
        &nodes,
        source,
        "module",
        &HashMap::new(),
        &mut result,
        helpers,
    );
    result.extend(comparisons::scan(source));
    result
}

// Each group pins all raw tests by fingerprint; an additional raw test changes the fingerprint.
// Identity and assignability tests retain T itself under §143 rule 1b.
struct AllowGroup {
    name: &'static str,
    sites: &'static [(&'static str, &'static str, u64)],
    reason: &'static str,
}

const ALLOWLIST: &[AllowGroup] = &[
    AllowGroup {
        name: "undefined-storage-spelling",
        reason: "§455.1 rules 4, 6, 7 and 10 inspect the declared storage absence spelling before constraint projection.",
        sites: &[
            ("bodies.rs", "require_field_values", 0x1f55d7c0883f02f0),
            ("expr/literal.rs", "module_function_value", 0x0fcf0b13202f9357),
            ("json.rs", "visit", 0xb1b8631b756a7fea),
            ("signatures.rs", "resolve_param_pat_kind", 0xc28c23bf86fcb01f),
            ("stmt.rs", "check_storage_initializer", 0x1f55d7c0883f02f0),
        ],
    },
    AllowGroup {
        name: "nullable-truth-definition-parameter",
        reason: "The definition check identifies the unreplaced parameter before its constraint supplies the apparent type (§447 rule 1).",
        sites: &[("expr/entry.rs", "nullable_has_no_false_value", 0xfae26aedd1527077)],
    },
    AllowGroup {
        name: "mapped-alias-controls",
        reason: "These controls inspect represented HIR, after apparent types have been resolved (compiler.md §431 rule 4).",
        sites: &[
            ("nullable_alias_tests.rs", "alias_value_to_class_is_a_total_check_hit", 0x60c4f17bef01ea90),
            ("nullable_alias_tests.rs", "expression", 0x35a25430f5e847ec),
        ],
    },
    AllowGroup {
        name: "complete-member-function-type",
        reason: "The complete method type is constructed as Func and projected through the shared member rule (compiler.md §335 rule 1a).",
        sites: &[("constraint_call.rs", "member_signature", 0x41f5b508b2d6c477)],
    },
    AllowGroup {
        name: "instance-result-parameter-identity",
        reason: "The result template reads callee parameter identity and its own constraint before caller substitution (compiler.md §335 rule 1b).",
        sites: &[("constraint_call.rs", "instance_result_template", 0xd5d7b96687c15bfe)],
    },
    AllowGroup {
        name: "instance-constraint-type",
        reason: "The receiver retains its declared interface constraint before apparent_type selects the instance class (compiler.md §335 rules 1 and 2).",
        sites: &[
            ("constraint_call.rs", "check_constrained_method_call", 0x37a699478f014c1b),
            ("expr/namespace.rs", "check_receiver_of", 0x0c1e88cd9b565bdb),
        ],
    },
    AllowGroup {
        name: "concrete-spelling-walk",
        reason: "The absence spelling walk reads the assembled module, which holds no opaque instance (§135 rule 1, §195.1 rule 6).",
        sites: &[("undefined_spelling.rs", "type_diagnostic", 0x2c602b16c6c9e2fe)],
    },
    AllowGroup {
        name: "inferred-argument-identity",
        reason: "Inference compares declared candidate identities (§149 rules 2–4) and rejects the declared undefined spelling in type arguments (§455 rule 8). Instance edges preserve symbolic parameter identity before constraint projection (§140 rule 1). A contextual candidate reads the apparent type that contextual_instance returns (§197 rule 3). A contextual result candidate keeps a type parameter of the context, so its `| null` match reads the declared type (§212 rule 1).",
        sites: &[
            ("inference.rs", "infer_arguments", 0x87546be438e51b52),
            ("inference.rs", "join_candidates", 0xb463c42da0fab087),
            ("inference.rs", "contextual_result_candidates", 0x51a4525d7dde06e6),
            ("inference.rs", "infer_constructor_arguments", 0x7764f382d2239c63),
            ("inference.rs", "infer_container_arguments", 0x7bfed925f60a198f),
            ("inference.rs", "match_inference_type", 0x61533e6c62b4ba62),
            ("inference.rs", "inferred_parameter_edges", 0x2a5c38f7a71592ef),
        ],
    },
    AllowGroup {
        name: "undefined-token-spelling",
        reason: "§450 rules 2a and 10 preserve the declared absence spelling and symbolic type parameter identity.",
        sites: &[
            ("expr/assign.rs", "check_assign", 0x6d8d383c514e8dc0),
            ("expr/conditional.rs", "check_cond", 0x47bcea13e8fc28ec),
            ("expr/conditional.rs", "undefined_value_at", 0xf1154569839fc017),
            ("expr/nullable_operator.rs", "check_nullish", 0xe0e93fee50648d11),
            ("expr/nullable_operator.rs", "finish_nullish_plan", 0x107d9703c403584d),
        ],
    },
    AllowGroup {
        name: "conditional-type-identity",
        reason: "The conditional join compares declared concrete types and their absence spellings (§195.1 rule 2); check_cond routes all type parameters to generic_union (§143).",
        sites: &[("expr/conditional.rs", "conditional_join", 0x2de3f763f045956c)],
    },
    AllowGroup {
        name: "absence-spelling-join",
        reason: "The join reads the absence spelling of each union member and keeps T identity (§195.11 rule 5); the members of an apparent union are apparent shapes.",
        sites: &[
            ("expr/conditional.rs", "joins_null_and_undefined", 0xec43e1a1bee7238f),
            ("opaque.rs", "spelled_join", 0x704a65ba76c07d0b),
        ],
    },
    AllowGroup {
        name: "numeric-storage-constraint-identity",
        reason: "The numeric storage walk reads parameter identity to stop recursive constraints; each shape test uses the apparent type (§143 rule 1d).",
        sites: &[("opaque.rs", "instance_restriction", 0xf12696b35ade54b9)],
    },
    AllowGroup {
        name: "async-return-written-handle",
        reason: "An async return adopts the written `Promise<S>` type only; a type parameter that a `Promise` constrains keeps its diagnostic (compiler.md §236 rule 1).",
        sites: &[("async_return.rs", "adopt_returned_handle", 0x7410f2cebebcd5ea)],
    },
    AllowGroup {
        name: "json-graph-identity",
        reason: "JSON helper graphs exclude opaque types under §143 rule 2a; each key preserves its declared concrete type.",
        sites: &[
            ("json.rs", "collect_json_types", 0xa7eca4848d06428a),
            ("json.rs", "json_type_index", 0xaf5f77be458924fe),
        ],
    },
    AllowGroup { name: "numeric-literal-range", reason: "The numeric literal caller supplies a concrete apparent numeric target (§143 rule 1a).", sites: &[
        ("expr.rs", "synthesized_int_range", 0x862a788d604204fc),
    ] },
    AllowGroup { name: "constant-operation-value", reason: "The caller supplies the apparent type of the declaration to the value function of an operation (compiler.md §370 rule 3).", sites: &[
        ("constant_value.rs", "constant_operation_value", 0x4e158138c2d6dff6),
        ("constant_value.rs", "integer_bits", 0x862a788d604204fc),
        ("constant_value.rs", "integer_shape", 0xa9ee36bc9c1ed10f),
        ("mirror_constant.rs", "leaf_value", 0xe77037a070662f7f),
    ] },
    AllowGroup { name: "diagnostic-type-name", reason: "Diagnostic names preserve the declared parameter identity (§143 rule 1b).", sites: &[
        ("type_rules.rs", "type_name", 0x8245fa141bdc8bec),
    ] },
    AllowGroup { name: "element-receiver-walk", reason: "The element receiver check reads the assembled module, which holds no opaque instance (§135 rule 1, §221, §444).", sites: &[
        ("element_receiver_effects.rs", "other_effects", 0x7806739836f45124),
        ("element_receiver_effects.rs", "place_root", 0x45a76c64847fead7),
        ("element_receiver_effects.rs", "root_class", 0xe79dd781d274a148),
        ("element_receiver.rs", "callbacks", 0x53e4f9bb23e79090),
        ("element_receiver.rs", "cross_boundary", 0xdfe5697e2a0fecc7),
        ("element_receiver.rs", "crossed_element", 0xcc761ac0b9a48667),
        ("element_receiver.rs", "expr", 0x8e472868b7752ad2),
        ("element_receiver.rs", "dispose", 0xc04a44fcc997cb13),
        ("element_receiver.rs", "is_value_class", 0xcc141d822a5e2a22),
        ("element_receiver.rs", "method_call", 0x7b2a61fab99bb63f),
        ("element_receiver.rs", "temporary_diagnostics", 0x7806739836f45124),
        ("element_receiver.rs", "value_storage", 0xbac90b8d315b9642),
        ("method_temporary_tests.rs", "the_shared_walk_distinguishes_roots_and_stops_at_boxes", 0x1cb33d5ed69308c5),
        ("element_receiver.rs", "reach", 0x1e9b01d38520aca1),
        ("element_receiver.rs", "record_move", 0x7862a5a212353090),
    ]},
    AllowGroup { name: "optional-reference-parameters", reason: "The signatures and final HIR carry the declared nullable shape (§416 rule 1). Rule 5 requires the declared type parameter before constraint projection.", sites: &[
        ("expr/call.rs", "check_args_with_arguments", 0x3fc923cf472f88f5),
        ("expr/entry.rs", "reject_expr_form", 0x74b2c64c3ded253d),
        ("optional_parameter.rs", "optional_interface_method", 0x87380dc732e3426),
        ("optional_parameter.rs", "optional_type_parameter", 0x1187d40ed07f2618),
        ("optional_parameter_tests.rs", "undefined_parameter_without_question_token_is_storage", 0xf40156b567046afd),
        ("expr/call.rs", "presence_arguments", 0xd704f0e65076eae7),
        ("optional_parameter.rs", "optional_absence", 0x1f55d7c0883f02f0),
        ("optional_parameter_tests.rs", "reference_optional_parameter_has_one_nullable_parameter", 0xad1ef8cc1c27dec1),
        ("optional_parameter_tests.rs", "omitted_reference_argument_has_the_nullable_default_cost", 0x7fa05e2f0ecc2cc3),
    ] },
    AllowGroup { name: "concrete-captures", reason: "Capture validation runs on the final concrete HIR after opaque instances leave it (§135 rule 1).", sites: &[
        ("capture.rs", "expr", 0x4c573ebc382cad42),
        ("capture/blocks.rs", "flow_inputs", 0x80bc8ebc9b829d3a),
        ("capture.rs", "type_name", 0xdb23dc965253bee9),
        ("capture.rs", "array_index_source", 0x9609e7d1bcd72cce),
    ] },
    AllowGroup { name: "union-members", reason: "Union decomposition preserves T identity; each member then uses apparent_type (§143 rule 1c).", sites: &[
        ("expr/call.rs", "check_indirect_call_with_arguments", 0xd1d96b7d1c977bb1),
        ("expr/method_call.rs", "check_method_call_on", 0x193473593e642b0b),
        ("expr/member.rs", "member_on_raw", 0x7369cbb270ad7d20),
    ] },
    AllowGroup { name: "instance-identity", reason: "Instance keys compare declared type arguments and preserve T identity (§143 rule 1b).", sites: &[
        ("generics.rs", "numeric_normal_form", 0x717a414a03404ca1),
        ("generics.rs", "same_normal_form", 0x13ce99814da5bbaa),
        ("instance_chain.rs", "argument_has_error", 0xa9def2fd9d81a55),
    ] },
    AllowGroup { name: "interface-constraint", reason: "An interface is a declared constraint form, and a type argument declares an interface by its class identity; T identity stays (§143 rule 1b, §208.1 rule 4).", sites: &[
        ("generics.rs", "apply_type_parameter_constraints", 0xcd27572974ecfef5),
        ("generics.rs", "satisfies_constraint_through_parameters", 0x21e9bf6c03a557f6),
        ("interface.rs", "declares_interface", 0x592deb6e367505cd),
    ] },
    AllowGroup { name: "concrete-initializers", reason: "Initializer effect analysis runs on the final concrete HIR (§135 rule 1).", sites: &[
        ("init_effects/scanner.rs", "class_of", 0x4e311ebca16a4080),
    ] },
    AllowGroup { name: "json-number", reason: "The callers supply apparent_type to this scalar conversion-code selector.", sites: &[
        ("json.rs", "json_number_target", 0xb5c32cde6ace4634),
    ] },
    AllowGroup { name: "concrete-layout", reason: "Layout validation excludes opaque instances (§135 rule 1). A constrained instance uses its stored concrete type (compiler.md §335 rule 1).", sites: &[
        ("layout.rs", "expression_builds_into_destination", 0x749d74fbcd88c2ea),
        ("layout.rs", "has_managed_interior", 0x85b9753494a323a4),
        ("layout.rs", "is_managed", 0x21addcb1ee53ba12),
        ("layout.rs", "is_aggregate", 0x7641530cd3f750a2),
        ("layout.rs", "type_layout", 0x28e38fa293e1f772),
        ("layout.rs", "validate_expr_frame", 0xdfca9be927a9059),
    ] },
    AllowGroup { name: "storage-layout", reason: "Storage layout inspects the declared type form; T has no concrete layout (§143 rule 2a).", sites: &[
        ("layout.rs", "independent_type_layout", 0x2dc7ba25d703f629),
    ] },
    AllowGroup { name: "mirror-declarations", reason: "C mirror declarations have concrete boundary types and cannot declare type parameters.", sites: &[
        ("mirror_provenance.rs", "foreign_parameter_provenance", 0xdb604f5c10d571),
        ("signatures.rs", "resolve_mirror_signatures", 0x0d3c480cc3c6d265),
    ] },
    AllowGroup { name: "parameter-form", reason: "These tests resolve or preserve T identity; they do not select a value operation (§143 rules 1a–1d).", sites: &[
        ("opaque.rs", "constrain_opaque_param", 0xae68ef4a8c9974a),
        ("opaque.rs", "constraint_cycle", 0x7903218a6714cb24),
        ("opaque.rs", "generic_overlap", 0x626b3dfee7ea20d1),
        ("opaque.rs", "generic_union", 0x00bd1f8d43511104),
        ("opaque.rs", "involves_type_parameter", 0x73713f5554ee1dc7),
        ("initializer.rs", "default_contains_class_parameter", 0xd076751c8d5a2849),
        ("opaque.rs", "is_type_parameter", 0x291d692ffcac9b32),
        ("opaque.rs", "is_unconstrained_type_parameter", 0xc11d80573c40a67b),
        ("opaque.rs", "non_null_type", 0x585cfc2fd9141f7d),
        ("opaque.rs", "resolve_apparent_type", 0x733f6944b5102706),
    ] },
    AllowGroup { name: "operation-signatures", reason: "The operation dispatcher constructs these outer container, function, and Worker shapes before this pass.", sites: &[
        ("pipeline.rs", "normalize_operation_parameter_types", 0x3a8927e5a46cd33f),
    ] },
    AllowGroup { name: "closed-alias", reason: "The switch checker admits exhaustive aliases only from a declared StringAlias, never T.", sites: &[
        ("fallthrough.rs", "alias_switch_has_all_labels", 0x66b8dc65e0a0edb4),
        ("stmt.rs", "check_switch", 0x057ca974f326537a),
    ] },
    AllowGroup { name: "assignability", reason: "Assignability and its diagnostics must inspect T itself (§143 rule 1b). The nested-nominality guard requires a declared compound type (§173 rule 3).", sites: &[
        ("type_rules.rs", "assignable_through_constraints", 0x31a177474a276034),
        ("type_rules.rs", "report_not_assignable", 0xd7c7f7e9b3c2b68f),
    ] },
    AllowGroup { name: "wire-declarations", reason: "Wire boundary declarations come from concrete mirror types, which cannot declare type parameters.", sites: &[
        ("type_rules.rs", "contains_string_alias", 0xf9567ff408902747),
        ("type_rules.rs", "supported_wire_alias_boundary_type", 0xda2c3c78f1e6611c),
    ] },
    AllowGroup {
        name: "initializer-poison-identity",
        reason: "Declaration inference distinguishes the exact Error poison from a decided type; constraint projection cannot change this state (§156).",
        sites: &[
            ("class_shape.rs", "check_inferred_field_type", 0x290c3692806808c5),
            ("class_shape.rs", "resolve_class_shape", 0xf61b779abfbd6fdd),
            ("expr/lambda.rs", "check_lambda_with", 0x6501432f76082482),
            ("initializer.rs", "decided", 0x31bbf142683fd569),
            ("interface.rs", "poisoned", 0x9726368d86a6ab58),
        ],
    },
    AllowGroup {
        name: "signature-identity",
        reason: "These declarations and return checks require exactly Void; constraint projection changes that identity (§143 rule 1b).",
        sites: &[
            ("class_shape.rs", "resolve_class_method", 0x5debbbffdf4b6cb8),
            ("class_shape.rs", "validate_class_index_accessors", 0xbab0ce8cdbcb4a),
            ("expr/method.rs", "check_map_group_by", 0xe321a8c6ea280c71),
            ("host_entries.rs", "populate", 0x19f942a8ec1b1313),
            ("pipeline.rs", "visit_expr", 0x75033fbf73dc7e57),
            ("stmt.rs", "check_return", 0x18d87995307c7fdb),
        ],
    },

];

fn fingerprint(sites: &[&Site]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for site in sites {
        for byte in format!("{}:{};", site.expression, site.pattern).bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn files(directory: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_value_shape_test_uses_the_apparent_type() {
    let start = Instant::now();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check");
    let types = fs::read_to_string(root.parent().unwrap().join("types.rs")).unwrap();
    let helpers = shape_helpers(&types);
    let mut paths = Vec::new();
    files(&root, &mut paths);
    paths.sort();
    let mut failures = Vec::new();
    let mut inventory = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        let file = path
            .strip_prefix(&root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        let source = fs::read_to_string(&path).unwrap();
        let sites = scan_with_helpers(&source, &helpers);
        let mut raw = HashMap::<&str, Vec<&Site>>::new();
        for site in &sites {
            inventory.push(format!(
                "| `{file}` | `{}` | {} | `{}` |",
                site.function,
                if site.routed { "routed" } else { "allowlisted" },
                site.expression.replace('|', "\\|")
            ));
            if !site.routed {
                raw.entry(&site.function).or_default().push(site);
            }
        }
        for (function, sites) in raw {
            let hash = fingerprint(&sites);
            let entry = ALLOWLIST.iter().find_map(|group| {
                group
                    .sites
                    .iter()
                    .find(|(f, name, _)| *f == file && *name == function)
                    .map(|(_, _, expected)| (*expected, group.reason))
            });
            if entry.is_some_and(|(expected, reason)| expected == hash && !reason.is_empty()) {
                seen.insert((file.to_string(), function.to_string()));
            } else {
                failures.push(format!(
                    "{file}::{function}: {hash:#x}, {} tests: {}",
                    sites.len(),
                    sites
                        .iter()
                        .map(|s| format!("{}: {} [{}]", s.line, s.expression, s.pattern))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
        }
    }
    for group in ALLOWLIST {
        assert!(!group.name.is_empty() && !group.reason.is_empty());
        for (file, function, _) in group.sites {
            if !seen.contains(&(file.to_string(), function.to_string())) {
                failures.push(format!("stale allowlist: {file}::{function}"));
            }
        }
    }
    if let Some(path) = std::env::var_os("SUBSCRIPT_SHAPE_INVENTORY") {
        fs::write(path, inventory.join("\n")).unwrap();
    }
    failures.sort();
    eprintln!(
        "shape scan: {} sites, {} allowlist groups, {:?}",
        inventory.len(),
        ALLOWLIST.len(),
        start.elapsed()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn raw_shapes_fail_and_apparent_shapes_pass() {
    let raw = scan("fn f() { matches!(x.ty, Type::Class(_)); match x.ty { Type::Array(_) => {}, _ => {} } if let Type::Func(f) = x.ty {} x.ty.is_numeric(); }");
    assert_eq!(raw.len(), 4);
    assert!(raw.iter().all(|site| !site.routed));
    let routed = scan("fn f() { matches!(self.apparent_type(&x.ty), Type::Class(_)); let x = self.apparent_expr(x); match x.ty { Type::Array(_) => {}, _ => {} } }");
    assert_eq!(routed.len(), 2);
    assert!(routed.iter().all(|site| site.routed));
    assert!(scan(
        "fn f() { let s = r#\"matches!(x, Type::Class(_))\"#; /* match x { Type::Str => {} } */ }"
    )
    .is_empty());
}

#[test]
fn a_route_for_one_tuple_member_does_not_cover_another() {
    let sites =
        scan("fn f() { matches!((self.apparent_type(&a), b), (Type::Class(_), Type::Class(_))); }");
    assert_eq!(sites.len(), 1);
    assert!(!sites[0].routed);
    assert!(!routed("choose(self.apparent_type(&a), b)", ""));
}

#[test]
fn an_additional_raw_test_changes_the_allowlist_fingerprint() {
    let first = scan("fn f() { matches!(ty, Type::Class(_)); }");
    let added = scan("fn f() { matches!(ty, Type::Class(_)); matches!(ty, Type::Str); }");
    assert_ne!(
        fingerprint(&first.iter().collect::<Vec<_>>()),
        fingerprint(&added.iter().collect::<Vec<_>>())
    );
}

#[test]
fn a_route_in_a_child_scope_does_not_cover_the_parent_value() {
    let sites = scan("fn f() { let x = raw; { let x = self.apparent_type(&x); matches!(x, Type::Str); } matches!(x, Type::Class(_)); }");
    assert_eq!(sites.len(), 2);
    assert!(sites[0].routed);
    assert!(!sites[1].routed);
}

#[test]
fn variant_equality_requires_a_route_in_both_orders() {
    let sites = scan("fn f() { x.ty == Type::Str; Type::Str != x.ty; self.apparent_type(&x.ty) == Type::Str; Type::Str == self.apparent_type(&x.ty); }");
    assert_eq!(sites.len(), 4);
    assert!(!sites[0].routed && !sites[1].routed);
    assert!(sites[2].routed && sites[3].routed);
}

#[test]
fn a_new_shape_helper_requires_an_apparent_type() {
    let helpers = shape_helpers("impl Type { fn new_shape(&self) -> bool { matches!(self, Type::Str) } } fn free_shape(ignored: bool, ty: &'a Type) -> bool { match ty { Type::Str => true, _ => false } }");
    assert!(helpers.methods.contains("new_shape"));
    assert!(helpers.functions.contains_key("free_shape"));
    let sites = scan_with_helpers("fn consume() { x.ty.new_shape(); free_shape(true, &x.ty); self.apparent_type(&x.ty).new_shape(); free_shape(true, &self.apparent_type(&x.ty)); }", &helpers);
    assert_eq!(sites.len(), 4);
    assert!(!sites[0].routed && !sites[1].routed);
    assert!(sites[2].routed && sites[3].routed);
}
