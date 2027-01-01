use super::check_one;

// §456.2: checker-only rows, expected cost below 0.5 s per test.
#[test]
fn optional_chain_value_types_and_controls() {
    for (declaration, expression, accepted) in [
        ("k: B = new B();", "a?.k", true),
        ("k: B | undefined;", "a?.k", true),
        ("k: B | null = null;", "a?.k", false),
        ("k: i32 = 1;", "a?.k", false),
        ("k: f64 = 1.5;", "a?.k", false),
        ("k: boolean = true;", "a?.k", false),
        ("k: E = E.One;", "a?.k", false),
        ("k: V = new V();", "a?.k", false),
        ("k: V | undefined = undefined;", "a?.k", true),
        ("me(): V | undefined { return undefined; }", "a?.me()", true),
        ("me(): V { return new V(); }", "a?.me()", false),
        ("me(): void {}", "a?.me()", false),
        ("k: string = \"yes\";", "a?.k", true),
        ("k: B[] = [];", "a?.k", true),
        ("k: Map<string, B> = new Map<string, B>();", "a?.k", true),
        ("k: Box<B> = new Box<B>(new B());", "a?.k", true),
        ("k: () => i32 = (): i32 => 7;", "a?.k", true),
        ("k: L = \"yes\";", "a?.k", false),
    ] {
        let prefix = format!("type L = \"yes\" | \"no\"; class Box<T> {{ constructor(public value: T) {{}} }} enum E {{ One }} @ValueType class V {{ x: i32 = 1; }} class B {{ x: i32 = 1; }} class A {{ {declaration} }}");
        let source = format!("{prefix} function f(a: A | undefined): void {{ const v = {expression}; }} export function main(): void {{}}");
        let checked = check_one(&source);
        if accepted {
            assert!(checked.is_ok(), "{source}: {checked:?}");
        } else {
            assert!(
                checked
                    .expect_err("excluded leaf")
                    .iter()
                    .any(|d| d.code.as_str() == "S012"),
                "{source}"
            );
            let control = if expression == "a?.me()" {
                source.replace("const v = a?.me();", "new A().me();")
            } else {
                source.replace(expression, &expression.replace("a?.", "new A()."))
            };
            assert!(check_one(&control).is_ok(), "{control}");
        }
    }
}

#[test]
fn optional_chain_test_does_not_narrow_receiver() {
    let source = "class B { x: i32 = 1; } class A { k: B = new B(); } function f(a: A | undefined): void { if (a?.k !== undefined) { const v = a.k; } } export function main(): void {}";
    assert!(check_one(source).is_err());
    assert!(check_one(&source.replace("a?.k !== undefined", "a !== undefined")).is_ok());
}

#[test]
fn optional_chain_generic_context_and_unresolved_leaf() {
    let source = "class B { x: i32 = 1; } class A { make<T>(): T[] { return []; } } function f(a: A | undefined): void { const v: B[] | undefined = a?.make(); } export function main(): void {}";
    assert!(check_one(source).is_ok());
    assert!(
        check_one(&source.replace("const v: B[] | undefined", "const v"))
            .expect_err("no inference context")
            .iter()
            .any(|d| d.code.as_str() == "S100")
    );
    let source = "class A<T> { constructor(public k: T) {} } function f<T>(a: A<T> | undefined): void { const v = a?.k; } export function main(): void {}";
    assert!(check_one(source)
        .expect_err("type parameter leaf")
        .iter()
        .any(|d| d.code.as_str() == "S012"));
    assert!(check_one(&source.replace("a?.k", "a === undefined ? undefined : a.k")).is_ok());
}

// §456.1 rule 3: descriptor absence is a fact of the last member.
#[test]
fn optional_chain_descriptor_members() {
    for declaration in ["k?: string = \"yes\";", "k?: B = new B();", "k?: L;"] {
        let source = format!("type L = \"yes\" | \"no\"; class B {{ x: i32 = 1; }} @Descriptor class A {{ w!: string; {declaration} }} function f(a: A | null): void {{ if (a?.k === undefined) {{ print(\"absent\"); }} }} export function main(): void {{}}");
        assert!(check_one(&source)
            .expect_err("descriptor leaf")
            .iter()
            .any(|d| d.code.as_str() == "S012"));
        let control = source.replace(declaration, "k!: B;");
        assert!(check_one(&control).is_ok(), "{control}");
    }
}

// §456.1 rule 3: Promise results require a fallback or receiver test.
#[test]
fn optional_chain_promise_result() {
    let source = "class B { x: i32 = 1; } class A { async me(): Promise<B> { return new B(); } } async function f(a: A | undefined): Promise<void> { const v = a?.me(); } export function main(): void {}";
    assert!(check_one(source)
        .expect_err("Promise leaf")
        .iter()
        .any(|d| d.code.as_str() == "S012"));
    assert!(check_one(&source.replace(
        "const v = a?.me();",
        "if (a !== undefined) { const v = await a.me(); }"
    ))
    .is_ok());
}
