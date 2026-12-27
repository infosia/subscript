//! First-entry semantics of compiler.md §424.

#[test]
fn function_tables_keep_the_first_symbol() {
    let mut module = crate::check_program(&[crate::SourceFile::new(
        "tables.ts",
        "class C { a(): void {} b(): void {} } function a(): void {} export function main(): void {}",
    )]).expect("declarations");
    let mut duplicate = module.functions[0].clone();
    duplicate.name = "duplicate".into();
    duplicate.is_async = true;
    module.functions.push(duplicate);
    let class = module
        .classes
        .iter()
        .position(|class| class.name == "C")
        .expect("C");
    let method = module.classes[class].methods[0].clone();
    module.classes[class].methods.push(method);
    let foreign = crate::hir::ForeignFn {
        name: "host".into(),
        params: Vec::new(),
        ret: crate::Type::Void,
        mirror: crate::hir::ForeignMirrorId(0),
        pos: crate::Pos::new("tables.ts", 1, 1),
        completion_result: None,
    };
    module.foreign_fns.push(foreign.clone());
    let mut completion = foreign;
    completion.completion_result = Some("void".into());
    module.foreign_fns.push(completion);
    let lookup = crate::hir::FunctionLookup::new(&module);
    assert!(std::ptr::eq(
        lookup.function(&module.functions[0].symbol).unwrap(),
        &module.functions[0]
    ));
    assert!(std::ptr::eq(
        lookup
            .method(
                &crate::Type::Class(crate::ClassId(class)),
                &module.classes[class].methods[0].symbol
            )
            .unwrap(),
        &module.classes[class].methods[0]
    ));
    assert!(lookup.has_async_function(&module.functions[0].symbol));
    assert!(lookup.foreign("missing").is_none());
    assert!(std::ptr::eq(
        lookup.foreign("host").unwrap(),
        &module.foreign_fns[0]
    ));
    assert!(lookup.has_completion("host"));
    assert!(!lookup.has_completion("missing"));
    assert!(lookup
        .method(&crate::Type::I32, &module.functions[0].symbol)
        .is_none());
    assert!(lookup
        .function(&crate::hir::Symbol::from_full_text("missing"))
        .is_none());
}
