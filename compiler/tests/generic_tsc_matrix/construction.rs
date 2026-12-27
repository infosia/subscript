//! Constructs generic matrix cells and concrete controls under compiler.md §143 rule 4.

use super::*;

pub(super) fn build_cell(input: CellInput<'_>) -> Cell {
    let column = if input.instance {
        "instance"
    } else {
        "no-instance"
    };
    Cell {
        name: format!("{}-{column}", input.name),
        source: format!(
            "{}\nexport function main(): void {{ {} }}\n",
            input.declaration, input.main_body
        ),
        divergence: input.divergence,
        concrete_source: input.concrete_source,
    }
}

pub(super) fn form_declaration(kind: &Kind, form: &Form) -> String {
    let constraint = kind.constraint;
    let ty = kind.value_type;
    let body = form.body;
    let extra = if form.name == "fixed-array-large-layout" {
        ", large: FixedArray<T, 2147483647>"
    } else {
        ""
    };
    format!(
        "class Box {{ v: i32 = 1; get(): i32 {{ return this.v; }} }}\n\
         function take<A extends Box>(a: A): void {{}}\n\
         function g<T{constraint}, U{constraint}>(\
         x: {ty}, y: {ty}, u: U, s: string, b: boolean, box: Box, \
         numbers: i32[], values: T[]{extra}): void {{ {body} }}"
    )
}

pub(super) fn form_main(ty: &str, value: &str) -> String {
    format!(
        "g<{ty}, {ty}>({value}, {value}, {value}, \
         \"s\", true, new Box(), [3], [{value}]);"
    )
}

pub(super) fn replace_parameter_names(source: &str, ty: &str) -> String {
    let mut result = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            result.push_str(if word == "T" || word == "U" || word == "V" {
                ty
            } else {
                &word
            });
            word.clear();
            result.push(c);
        }
    }
    result
}

// §143 rule 4 requires an accepted concrete instance. The tracking note lists each omission.
pub(super) fn instance_argument(kind: &Kind, form: &Form) -> Option<(&'static str, &'static str)> {
    let new_numeric_form = matches!(
        form.name,
        "s-add-x"
            | "s-subtract-x"
            | "s-bitand-x"
            | "field-add-x"
            | "iteration-compound"
            | "remainder-equality"
            | "fresh-equality"
            | "fresh-index"
            | "fresh-bitand"
            | "minus-string-equality"
    );
    if form.name == "callback-condition"
        || form.name == "minus-string-equality"
        || (new_numeric_form && matches!(kind.name, "class" | "array" | "nullable"))
    {
        return None;
    }
    let omitted: &[&str] = match kind.name {
        "plain" => &[
            "relational-string",
            "relational-boolean",
            "fixed-array-large-layout",
            "map-nullable-key",
            "set-nullable-key",
            "relational-class",
            "logical-relational",
            "nullish-relational",
            "assert-to-parameter",
        ],
        "class" => &[
            "call",
            "add-literal",
            "add-same",
            "add-string",
            "subtract",
            "multiply",
            "divide",
            "remainder",
            "bitwise",
            "shift",
            "relational-literal",
            "relational-same",
            "relational-distinct",
            "relational-string",
            "relational-boolean",
            "equality-number",
            "assert-number",
            "assert-distinct",
            "logical-or",
            "logical-and",
            "logical-or-mismatch",
            "logical-and-mismatch",
            "logical-right-mismatch",
            "logical-identity",
            "unary-minus",
            "unary-tilde",
            "unary-bang",
            "unary-mismatch",
            "fresh-number-tilde",
            "fresh-number-pair",
            "fresh-number-literal",
            "fresh-number-compare",
            "fresh-number-array",
            "template",
            "array-join",
            "fixed-array-large-layout",
            "map-nullable-key",
            "set-nullable-key",
            "string-mismatch",
            "nullish-same",
            "nullish-box",
            "nullish-mismatch",
            "narrowing",
            "iteration",
            "spread",
            "index",
            "update",
            "switch-same",
            "switch-number",
            "switch-string",
            "conditional",
            "if-condition",
            "string-compound",
            "logical-and-right",
            "relational-class",
            "relational-fresh",
            "logical-relational",
            "nullish-relational",
            "while-condition",
            "do-condition",
            "for-condition",
            "assert-to-parameter",
        ],
        "numeric" | "f64" | "u8" => &[
            "member-read",
            "member-write",
            "method",
            "call",
            "add-string",
            "relational-string",
            "relational-boolean",
            "logical-or",
            "logical-and",
            "logical-or-mismatch",
            "logical-and-mismatch",
            "logical-right-mismatch",
            "logical-identity",
            "unary-bang",
            "fixed-array-large-layout",
            "array-nullable-element",
            "map-nullable-value",
            "map-nullable-key",
            "set-nullable-key",
            "array-find",
            "map-get",
            "string-mismatch",
            "constraint-to-parameter",
            "parameter-to-constraint",
            "nullable-declaration",
            "nullish-same",
            "nullish-box",
            "nullish-mismatch",
            "narrowing",
            "iteration",
            "spread",
            "switch-string",
            "conditional",
            "if-condition",
            "string-compound",
            "logical-and-right",
            "relational-class",
            "logical-relational",
            "nullish-relational",
            "while-condition",
            "do-condition",
            "for-condition",
            "assert-to-parameter",
            "nested-constraint",
        ],
        "array" => &[
            "member-read",
            "member-write",
            "method",
            "call",
            "add-literal",
            "add-same",
            "add-string",
            "subtract",
            "multiply",
            "divide",
            "remainder",
            "bitwise",
            "shift",
            "relational-literal",
            "relational-same",
            "relational-distinct",
            "relational-string",
            "relational-boolean",
            "equality-same",
            "equality-distinct",
            "equality-number",
            "assert-number",
            "assert-distinct",
            "logical-or",
            "logical-and",
            "logical-or-mismatch",
            "logical-and-mismatch",
            "logical-right-mismatch",
            "logical-identity",
            "unary-minus",
            "unary-tilde",
            "unary-bang",
            "unary-mismatch",
            "fresh-number-tilde",
            "fresh-number-pair",
            "fresh-number-literal",
            "fresh-number-compare",
            "fresh-number-array",
            "template",
            "array-join",
            "set-annotation",
            "map-key-annotation",
            "fixed-array-large-layout",
            "map-copy",
            "map-group-key",
            "map-set",
            "set-add",
            "array-nullable-element",
            "map-nullable-value",
            "map-nullable-key",
            "set-nullable-key",
            "map-key",
            "set-key",
            "string-mismatch",
            "constraint-to-parameter",
            "parameter-to-constraint",
            "nullable-declaration",
            "nullish-same",
            "nullish-box",
            "nullish-mismatch",
            "narrowing",
            "index",
            "update",
            "switch-same",
            "switch-number",
            "switch-string",
            "conditional",
            "if-condition",
            "string-compound",
            "logical-and-right",
            "relational-class",
            "relational-fresh",
            "logical-relational",
            "nullish-relational",
            "while-condition",
            "do-condition",
            "for-condition",
            "assert-to-parameter",
            "nested-constraint",
        ],
        "nullable" => &[
            "identity",
            "member-read",
            "member-write",
            "method",
            "call",
            "add-literal",
            "add-same",
            "add-string",
            "subtract",
            "multiply",
            "divide",
            "remainder",
            "bitwise",
            "shift",
            "relational-literal",
            "relational-same",
            "relational-distinct",
            "relational-string",
            "relational-boolean",
            "equality-same",
            "equality-distinct",
            "equality-number",
            "assert-number",
            "assert-distinct",
            "logical-or",
            "logical-and",
            "logical-or-mismatch",
            "logical-and-mismatch",
            "logical-right-mismatch",
            "logical-identity",
            "unary-minus",
            "unary-tilde",
            "unary-bang",
            "unary-mismatch",
            "fresh-number-tilde",
            "fresh-number-pair",
            "fresh-number-literal",
            "fresh-number-compare",
            "fresh-number-array",
            "template",
            "array-join",
            "array-push",
            "fixed-array-annotation",
            "fixed-array-large-layout",
            "map-set",
            "set-add",
            "array-of",
            "map-nullable-key",
            "set-nullable-key",
            "array-map-output",
            "array-reduce",
            "array-reduce-right",
            "array-includes",
            "string-mismatch",
            "parameter-to-constraint",
            "iteration",
            "spread",
            "index",
            "update",
            "switch-same",
            "switch-number",
            "switch-string",
            "conditional",
            "if-condition",
            "string-compound",
            "logical-and-right",
            "relational-class",
            "relational-fresh",
            "logical-relational",
            "nullish-relational",
            "while-condition",
            "do-condition",
            "for-condition",
            "assert-to-parameter",
            "nested-constraint",
        ],
        _ => unreachable!("matrix kind"),
    };
    let operand_form = match form.name {
        "loose-equality" | "loose-inequality" => "equality-same",
        name => name,
    };
    if omitted.contains(&operand_form) {
        return None;
    }
    if kind.name == "plain" {
        let argument = match form.name {
            "call" => ("() => void", "(): void => {}"),
            "member-read" => ("Box", "new Box()"),
            "member-write" => ("Box", "new Box()"),
            "method" => ("Box", "new Box()"),
            "array-nullable-element" => ("Box", "new Box()"),
            "map-nullable-value" => ("Box", "new Box()"),
            "array-find" => ("Box", "new Box()"),
            "map-get" => ("Box", "new Box()"),
            "constraint-to-parameter" => ("Box", "new Box()"),
            "parameter-to-constraint" => ("Box", "new Box()"),
            "nullable-declaration" => ("Box", "new Box()"),
            "nested-constraint" => ("Box", "new Box()"),
            "add-string" => ("string", "\"s\""),
            "string-mismatch" => ("string", "\"s\""),
            "iteration" => ("string", "\"s\""),
            "spread" => ("string", "\"s\""),
            "switch-string" => ("string", "\"s\""),
            "string-compound" => ("string", "\"s\""),
            "logical-or" => ("boolean", "true"),
            "logical-and" => ("boolean", "true"),
            "logical-or-mismatch" => ("boolean", "true"),
            "logical-and-mismatch" => ("boolean", "true"),
            "logical-right-mismatch" => ("boolean", "true"),
            "logical-identity" => ("boolean", "true"),
            "unary-bang" => ("boolean", "true"),
            "conditional" => ("boolean", "true"),
            "if-condition" => ("boolean", "true"),
            "logical-and-right" => ("boolean", "true"),
            "while-condition" => ("boolean", "true"),
            "do-condition" => ("boolean", "true"),
            "for-condition" => ("boolean", "true"),
            "nullish-same" => ("Box | null", "null"),
            "nullish-box" => ("Box | null", "null"),
            "nullish-mismatch" => ("Box | null", "null"),
            "narrowing" => ("Box | null", "null"),
            _ => (kind.argument_type, kind.argument),
        };
        return Some(argument);
    }
    Some((kind.argument_type, kind.argument))
}

pub(super) fn cells(controls: &mut Controls) -> Vec<Cell> {
    let mut cells = Vec::new();
    for kind in KINDS {
        for form in FORMS {
            let name = format!("{}-{}", kind.name, form.name);
            let declaration = form_declaration(kind, form);
            for instance in [false, true] {
                let main_body = if instance {
                    let Some((ty, value)) = instance_argument(kind, form) else {
                        continue;
                    };
                    form_main(ty, value)
                } else {
                    String::new()
                };
                cells.push(build_cell(CellInput {
                    name: &name,
                    declaration: &declaration,
                    main_body: &main_body,
                    instance,
                    concrete_source: if instance {
                        let (ty, _) = instance_argument(kind, form).unwrap();
                        let replacement = if ty.contains('|') || ty.contains("=>") {
                            format!("({ty})")
                        } else {
                            ty.to_string()
                        };
                        let concrete = declaration.replace(
                            &format!("g<T{}, U{}>", kind.constraint, kind.constraint),
                            "g",
                        );
                        Some(format!(
                            "{}\nexport function main(): void {{ {} }}",
                            replace_parameter_names(&concrete, &replacement),
                            main_body.replace(&format!("g<{ty}, {ty}>"), "g")
                        ))
                    } else {
                        None
                    },
                    divergence: None,
                }));
            }
        }
    }
    let extra = [
        (
            "measured-relational-literal",
            "function gf<T>(x: T): boolean { return x > 1; }",
            Some("gf<i32>(3);"),
            None,
        ),
        (
            "nullable-constraint-minus",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends Box | null>(x: T): ",
                "void { const a = -x; }",
            ),
            None,
            None,
        ),
        (
            "nullable-constraint-tilde",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends Box | null>(x: T): ",
                "void { const a = ~x; }",
            ),
            None,
            None,
        ),
        (
            "forward-constraint",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends U, U extends Box>",
                "(x: T): i32 { return x.v; }",
            ),
            Some("g<Box, Box>(new Box());"),
            None,
        ),
        (
            "linked-parameter-copy",
            concat!("function g<U, T extends U>(x: T): U { return x; }",),
            Some("g<i32, i32>(3);"),
            None,
        ),
        (
            "linked-parameter-equality",
            concat!(
                "function g<U, T extends U>(x: T, y: U): boolean { return x === y; ",
                "}",
            ),
            Some("g<i32, i32>(3, 3);"),
            None,
        ),
        (
            "linked-parameter-cast",
            concat!("function g<U, T extends U>(x: T): U { return x as U; }",),
            Some("g<i32, i32>(3);"),
            None,
        ),
        (
            "deep-constraint-backward",
            concat!(
                "class Box { v: i32 = 1; } function g<V extends Box, U extends V, ",
                "T extends U>(x: T): U { return x; }"
            ),
            Some("g<Box, Box, Box>(new Box());"),
            None,
        ),
        (
            "deep-constraint-forward",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends U, U extends V, ",
                "V extends Box>(x: T): U { return x; }"
            ),
            Some("g<Box, Box, Box>(new Box());"),
            None,
        ),
        (
            "cyclic-self-constraint",
            "function g<T extends T>(x: T): i32 { return 0; }",
            None,
            None,
        ),
        (
            "cyclic-pair-constraint",
            "function g<T extends U, U extends T>(x: T): i32 { return 0; }",
            None,
            None,
        ),
        (
            "uninitialized-field",
            concat!("class G<T> { v: i32; w: T | null = null; }",),
            None,
            None,
        ),
        (
            "class-field-assignment",
            concat!(
                "class G<T> { v: i32 = 0; w: T; constructor(w: T) { this.w = w; } ",
                "run(): void { this.v = this.w; } }",
            ),
            Some("const a = new G<i32>(3); a.run();"),
            None,
        ),
        (
            "value-string-field",
            concat!(
                "@ValueType class G<T> { v: string = \"\"; w: T; constructor(w: T) { ",
                "this.w = w; } }",
            ),
            Some("const a = new G<i32>(3);"),
            Some(VALUE_FIELD),
        ),
        (
            "value-parameter-field",
            concat!("@ValueType class G<T> { w: T; constructor(w: T) { this.w = w; } }",),
            Some("const a = new G<i32>(3);"),
            None,
        ),
        (
            "value-fixed-parameter-field",
            concat!(
                "@ValueType class G<T> { w: FixedArray<T, 2>; constructor(w: ",
                "FixedArray<T, 2>) { this.w = w; } }",
            ),
            Some("const a = new G<i32>([3, 3]);"),
            None,
        ),
        (
            "nullable-constraint-narrowing",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends Box | null>(x: T): ",
                "i32 { if (x === null) return 0; return x.v; }",
            ),
            Some("g<Box | null>(null);"),
            None,
        ),
        (
            "nullable-constraint-nullish",
            concat!(
                "class Box { v: i32 = 1; } function g<T extends Box | null>(x: T, ",
                "b: Box): Box { return x ?? b; }",
            ),
            Some("g<Box | null>(null, new Box());"),
            None,
        ),
        (
            "boolean-constraint-and",
            concat!(
                "function g<T extends boolean>(x: T, y: T): boolean { return y && ",
                "x; }",
            ),
            Some("g<boolean>(true, false);"),
            None,
        ),
        (
            "boolean-constraint-bang",
            concat!("function g<T extends boolean>(x: T): boolean { return !x && x; }",),
            Some("g<boolean>(true);"),
            None,
        ),
        (
            "unknown-name",
            concat!("function g<T>(x: T): i32 { return nope(); }",),
            None,
            None,
        ),
        (
            "const-write",
            concat!("function g<T>(x: T): void { const a: i32 = 1; a = 2; }",),
            None,
            None,
        ),
    ];
    for (name, declaration, main_body, divergence) in extra {
        for instance in [false, true] {
            if instance && main_body.is_none() {
                continue;
            }
            cells.push(build_cell(CellInput {
                name,
                declaration,
                main_body: if instance { main_body.unwrap() } else { "" },
                instance,
                concrete_source: if instance {
                    Some(extra_concrete_source(name, declaration, main_body.unwrap()))
                } else {
                    None
                },
                divergence,
            }));
        }
    }
    cells.extend(controls.generate(product::cells));
    cells.extend(findings::cells());
    cells.extend(controls.generate(destinations::cells));
    cells.extend(controls.generate(api::cells));
    cells
}

pub(super) fn extra_concrete_source(name: &str, declaration: &str, main_body: &str) -> String {
    let (parameters, ty) = if name == "forward-constraint" {
        ("<T extends U, U extends Box>", "Box")
    } else if name == "deep-constraint-backward" {
        ("<V extends Box, U extends V, T extends U>", "Box")
    } else if name == "deep-constraint-forward" {
        ("<T extends U, U extends V, V extends Box>", "Box")
    } else if name.starts_with("linked-parameter-") {
        ("<U, T extends U>", "i32")
    } else if name.starts_with("nullable-constraint-") {
        ("<T extends Box | null>", "Box | null")
    } else if name.starts_with("boolean-constraint-") {
        ("<T extends boolean>", "boolean")
    } else {
        ("<T>", "i32")
    };
    let concrete = declaration.replace(parameters, "");
    let replacement = if ty.contains('|') || ty.contains("=>") {
        format!("({ty})")
    } else {
        ty.to_string()
    };
    let main = main_body
        .replace(&format!("<{ty}>"), "")
        .replace(&format!("<{ty}, {ty}>"), "")
        .replace(&format!("<{ty}, {ty}, {ty}>"), "");
    format!(
        "{}\nexport function main(): void {{ {main} }}",
        replace_parameter_names(&concrete, &replacement),
    )
}
