use super::top_level_facts::TopLevelFacts;
use super::*;

/// The owner of generic instance bodies (compiler.md §418 rules 4 and 8).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BodyPhase {
    Queued,
    Immediate,
}

impl<'p> Checker<'p> {
    pub(super) fn enter_independent_body(&mut self) -> [bool; 16] {
        [
            std::mem::take(&mut self.in_for_of_subject),
            std::mem::take(&mut self.in_json_argument),
            self.suspend_container_context(),
            std::mem::take(&mut self.function_value_decision),
            std::mem::take(&mut self.inferring_result_operand),
            std::mem::take(&mut self.in_assoc_key),
            std::mem::take(&mut self.in_boundary),
            std::mem::take(&mut self.index_accessor_method),
            std::mem::take(&mut self.undefined_result),
            std::mem::take(&mut self.allow_wire_alias_boundary),
            std::mem::take(&mut self.generic_callback_context),
            std::mem::take(&mut self.lambda_void_context),
            std::mem::take(&mut self.lambda_called_at_once),
            std::mem::take(&mut self.task_group_type),
            std::mem::take(&mut self.task_group_local),
            std::mem::take(&mut self.task_group_parameters),
        ]
    }

    pub(super) fn leave_independent_body(&mut self, saved: [bool; 16]) {
        self.in_for_of_subject = saved[0];
        self.in_json_argument = saved[1];
        self.in_poisoned_context = saved[2];
        self.function_value_decision = saved[3];
        self.inferring_result_operand = saved[4];
        self.in_assoc_key = saved[5];
        self.in_boundary = saved[6];
        self.index_accessor_method = saved[7];
        self.undefined_result = saved[8];
        self.allow_wire_alias_boundary = saved[9];
        self.generic_callback_context = saved[10];
        self.lambda_void_context = saved[11];
        self.lambda_called_at_once = saved[12];
        self.task_group_type = saved[13];
        self.task_group_local = saved[14];
        self.task_group_parameters = saved[15];
    }

    pub(super) fn decided_call_signature(&mut self, name: &str) -> Option<FnSig<'p>> {
        let mut sig = self.fn_sigs.get(name)?.clone();
        if sig.is_generator && !sig.yield_known {
            self.decide_generator_body(name);
            if let Some(decided) = self.fn_sigs.get(name) {
                sig = decided.clone();
            }
        }
        Some(sig)
    }

    // compiler.md §418 rule 10: preserve global output order independently of flow order.
    pub(super) fn order_flow_globals(&mut self, segments: &mut [Option<hir::InitializerSegment>]) {
        let owned: HashSet<_> = segments
            .iter()
            .flatten()
            .flat_map(|s| s.globals.iter().copied())
            .collect();
        let order: Vec<_> = (0..self.globals.len())
            .filter(|i| !owned.contains(i))
            .chain(
                segments
                    .iter()
                    .flatten()
                    .flat_map(|s| s.globals.iter().copied()),
            )
            .collect();
        let mut remap = vec![0; self.globals.len()];
        for (new, &old) in order.iter().enumerate() {
            remap[old] = new;
        }
        let mut globals: Vec<_> = std::mem::take(&mut self.globals)
            .into_iter()
            .enumerate()
            .collect();
        globals.sort_by_key(|(old, _)| remap[*old]);
        self.globals = globals.into_iter().map(|(_, global)| global).collect();
        for segment in segments.iter_mut().flatten() {
            for index in &mut segment.globals {
                *index = remap[*index];
            }
        }
    }

    pub(super) fn check_top_level_flow(&mut self, file: usize) {
        let module = &self.prog.files[file].module;
        // compiler.md §418 rule 1: the statements at the top
        // level are one flow. Each statement has its own context, so the
        // facts of the places with a global root pass from one to the next.
        let mut facts = TopLevelFacts::default();
        for item in &module.body {
            match item {
                ast::Statement::ExportDeclaration(export) => {
                    self.check_flow_decl(&export.declaration, &mut facts)
                }
                item if item.as_declaration().is_some() => {
                    if let Some(declaration) = item.as_declaration() {
                        self.check_flow_decl(declaration, &mut facts);
                    }
                }
                item if !item.is_module_declaration() => {
                    let s = item;
                    let mut fx = FnCtx::new(
                        Type::Void,
                        false,
                        None,
                        Evaluation::AtOnce,
                        self.diags.clone(),
                    );
                    facts.enter(&mut fx);
                    let mut out = Vec::new();
                    self.check_stmt(s, &mut fx, &mut out);
                    facts.leave(&fx);
                    let out = if has_dispose_binding(&out) {
                        using_scope::structure(out, &mut self.next_using_switch_id)
                    } else {
                        out
                    };
                    self.top_level.extend(out);
                }
                _ => {}
            }
        }
    }

    fn check_flow_decl(&mut self, decl: &ast::Declaration, facts: &mut TopLevelFacts) {
        match decl {
            // compiler.md §418 rule 7: keep completed generators at their source position.
            ast::Declaration::FunctionDeclaration(f)
                if f.type_parameters.is_none() && f.generator =>
            {
                let name = self.declaration_symbol(self.cur_file, f.declaration_name().as_ref());
                if self.fn_sigs.get(&name).is_some_and(|sig| !sig.yield_known) {
                    self.decide_generator_body(&name);
                }
            }
            ast::Declaration::ClassDeclaration(c) if c.type_parameters.is_none() => {
                let name = self.declaration_symbol(self.cur_file, c.declaration_name().as_ref());
                if let Some(&id) = self.class_ids.get(&name) {
                    let first = self.globals.len();
                    self.check_static_initializers(id, c);
                    self.run_static_initializers(first, facts);
                }
            }
            ast::Declaration::VariableDeclaration(v) => {
                if v.kind == ast::VariableDeclarationKind::Var {
                    let pos = self.pos(v.span);
                    self.reject_subset(
                        RejectionSite::ModuleVarDeclaration,
                        "`var` is not in the language; use `let` or `const`",
                        pos,
                    );
                    return;
                }
                for d in &v.declarations {
                    let ast::BindingPattern::BindingIdentifier(binding) = &d.id else {
                        continue;
                    };
                    let name = self.declaration_symbol(self.cur_file, binding.name.as_ref());
                    let mut entry = FnCtx::new(
                        Type::Void,
                        false,
                        None,
                        Evaluation::AtOnce,
                        self.diags.clone(),
                    );
                    facts.enter(&mut entry);
                    facts.leave(&entry);
                    self.decide_global_with_entry(&name, self.pos(binding.span), Some(entry));
                    let Some(mut sig) = self.global_sigs.get(&name).cloned() else {
                        continue;
                    };
                    let pos = self.pos(binding.span);
                    let mut fx = FnCtx::new(
                        Type::Void,
                        false,
                        None,
                        Evaluation::AtOnce,
                        self.diags.clone(),
                    );
                    facts.enter(&mut fx);
                    let cached = self.finish_initializer(&mut sig.initializer);
                    let init = if let Some(value) = cached {
                        value
                    } else {
                        match &d.init {
                            Some(init) => {
                                fx.with_synthetic_owner(
                                    SyntheticOwnerKind::Initializer(self.pos(init.span())),
                                    |fx| {
                                        let mut e = self.check_expr(init, Some(sig.ty()), fx);
                                        self.require_expr_assignable(
                                            &mut e,
                                            sig.ty(),
                                            fx,
                                            "the initializer",
                                        );
                                        e
                                    },
                                )
                                .0
                            }
                            None => {
                                self.reject_subset(
                                    RejectionSite::ModuleInitializerMissing,
                                    "module-level variables require an initializer",
                                    pos.clone(),
                                );
                                hir::Expr {
                                    pending_work: None,
                                    kind: hir::ExprKind::Null,
                                    ty: Type::Error,
                                    pos: pos.clone(),
                                }
                            }
                        }
                    };
                    let literal_null = matches!(
                        d.init.as_ref().map(super::expr::unparen_expr),
                        Some(ast::Expression::NullLiteral(_))
                    );
                    self.declare_top_level_global(
                        (&super::expr::global_path_key(&name), sig.ty(), sig.mutable),
                        (literal_null, self.pos(v.span).line),
                        &init,
                        &mut fx,
                    );
                    facts.leave(&fx);
                    self.globals.push(hir::Global {
                        symbol: hir::Symbol::from_full_text(name.clone()),
                        name: source_name(&name),
                        ty: sig.ty().clone(),
                        mutable: sig.mutable,
                        init,
                        initializer_index: self.top_level.len(),
                        pos,
                    });
                }
            }
            _ => {}
        }
    }

    // compiler.md §418 rule 7: recursive demands keep the unknown-yield rejection.
    pub(super) fn decide_generator_body(&mut self, name: &str) {
        if self
            .flow_generator_started
            .insert(name.to_owned(), ())
            .is_some()
        {
            return;
        }
        let context = self.enter_independent_body();
        let saved_file = self.cur_file;
        let saved_deciding = std::mem::replace(&mut self.deciding_type, false);
        let saved_subst = self.subst.clone();
        for file in 0..self.prog.files.len() {
            for item in &self.prog.files[file].module.body {
                let Some(ast::Declaration::FunctionDeclaration(f)) = module_decl(item) else {
                    continue;
                };
                if !f.generator
                    || f.type_parameters.is_some()
                    || self.declaration_symbol(file, f.declaration_name().as_ref()) != name
                {
                    continue;
                }
                self.cur_file = file;
                self.subst.clear();
                self.decide_function_parameters(name);
                let pos = self.pos(f.declaration_name_span());
                if let Some(sig) = self.fn_sigs.get(name).cloned() {
                    if let Some(function) = self.check_function(
                        f,
                        name,
                        matches!(item, ast::Statement::ExportDeclaration(_)),
                        &sig,
                        (None, None),
                        false,
                        pos,
                    ) {
                        self.flow_generators.insert(name.to_owned(), function);
                    }
                }
            }
        }
        self.cur_file = saved_file;
        self.deciding_type = saved_deciding;
        self.subst = saved_subst;
        self.leave_independent_body(context);
    }

    // compiler.md §418 rule 6: static initializers start without carried facts.
    fn check_static_initializers(&mut self, id: ClassId, class: &ast::Class) {
        if self.classes[id.0].is_descriptor {
            return;
        }
        for member in &class.body.body {
            let ast::ClassElement::PropertyDefinition(prop) = member else {
                continue;
            };
            if !prop.r#static {
                continue;
            }
            let ast::PropertyKey::StaticIdentifier(key) = &prop.key else {
                continue;
            };
            let name = key.name.to_string();
            let symbol = static_member_symbol(id, &self.classes[id.0].name, &name);
            self.decide_global(&symbol, self.pos(key.span));
            if let Some(sig) = self.global_sigs.get(&symbol).cloned() {
                self.class_sigs[id.0]
                    .static_fields
                    .insert(name.clone(), sig);
            }
            let Some(mut signature) = self.class_sigs[id.0].static_fields.get(&name).cloned()
            else {
                continue;
            };
            let pos = self.pos(key.span);
            let mut fx = FnCtx::new(
                Type::Void,
                false,
                None,
                Evaluation::AtOnce,
                self.diags.clone(),
            );
            fx.lexical_class = Some(id);
            fx.frames[0].missing_this_site = Some(RejectionSite::ThisStaticField);
            let cached = self.finish_initializer(&mut signature.initializer);
            let init = if let Some(value) = cached {
                value
            } else {
                match &prop.value {
                    Some(value) => {
                        fx.with_synthetic_owner(
                            SyntheticOwnerKind::Initializer(self.pos(value.span())),
                            |fx| {
                                let mut expression =
                                    self.check_expr(value, Some(signature.ty()), fx);
                                self.require_expr_assignable(
                                    &mut expression,
                                    signature.ty(),
                                    fx,
                                    "the static field initializer",
                                );
                                expression
                            },
                        )
                        .0
                    }
                    None => {
                        self.reject_subset(
                            RejectionSite::StaticFieldInitializerMissing,
                            "static fields require an initializer",
                            pos.clone(),
                        );
                        hir::Expr {
                            pending_work: None,
                            kind: hir::ExprKind::Null,
                            ty: Type::Error,
                            pos: pos.clone(),
                        }
                    }
                }
            };
            self.globals.push(hir::Global {
                symbol: hir::Symbol::from_full_text(static_member_symbol(
                    id,
                    &self.classes[id.0].name,
                    &name,
                )),
                name: format!("{}.{}", self.classes[id.0].name, source_name(&name)),
                ty: signature.ty().clone(),
                mutable: signature.mutable,
                init,
                initializer_index: self.top_level.len(),
                pos,
            });
        }
    }
}
